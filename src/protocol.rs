use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use snow::{Builder, HandshakeState, TransportState};
use url::Url;

pub const MAX_DATA: usize = 2 * 1024 * 1024;
pub const MAX_PACKET: usize = MAX_DATA + 2048;
const NOISE_LIMIT: usize = 65_535;
const TAG: usize = 16;
const CHUNK: usize = NOISE_LIMIT - TAG - 1;
const INVITE_PREFIX: &str = "vd1.";
const PATTERN: &str = "Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s";

#[derive(Clone)]
pub struct Invite {
    room: [u8; 16],
    key: [u8; 32],
}

impl Invite {
    pub fn generate() -> Result<Self> {
        let mut bytes = [0; 48];
        getrandom::fill(&mut bytes).map_err(|err| anyhow::anyhow!("Random source: {err}"))?;
        Ok(Self::from_bytes(bytes))
    }

    fn from_bytes(bytes: [u8; 48]) -> Self {
        Self {
            room: bytes[..16].try_into().unwrap(),
            key: bytes[16..].try_into().unwrap(),
        }
    }

    pub fn encode(&self) -> String {
        let bytes = [self.room.as_slice(), self.key.as_slice()].concat();
        format!("{INVITE_PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let code = text
            .trim()
            .strip_prefix(INVITE_PREFIX)
            .context("Expected a VireDesk invite")?;
        ensure!(code.len() == 64, "The invite is incomplete");
        let bytes = URL_SAFE_NO_PAD.decode(code).context("Invalid invite")?;
        Ok(Self::from_bytes(bytes.try_into().unwrap()))
    }

    pub fn endpoint(&self, relay: &str, role: Role) -> Result<Url> {
        let mut url = Url::parse(relay.trim())
            .context("Enter a relay URL such as wss://relay.example.org")?;
        let loopback = match url.host() {
            Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
            Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
            Some(url::Host::Domain(domain)) => domain == "localhost",
            None => false,
        };
        ensure!(
            url.scheme() == "wss" || (url.scheme() == "ws" && loopback),
            "Use wss:// for a remote relay"
        );
        ensure!(
            url.host().is_some()
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none()
                && url.path() == "/",
            "Enter the relay origin without credentials, path or query"
        );
        let room: String = self.room.iter().map(|byte| format!("{byte:02x}")).collect();
        url.set_path(&format!("/room/{room}/{}", role.path()));
        Ok(url)
    }

    pub fn handshake(&self, role: Role) -> Result<HandshakeState> {
        let builder = Builder::new(PATTERN.parse()?)
            .prologue(b"viredesk/1")?
            .psk(0, &self.key)?;
        Ok(match role {
            Role::Host => builder.build_responder()?,
            Role::Viewer => builder.build_initiator()?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Host,
    Viewer,
}

impl Role {
    fn path(self) -> &'static str {
        match self {
            Self::Host => "host",
            Self::Viewer => "viewer",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Access {
    View,
    Control,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PointerButton {
    Left,
    Right,
    Middle,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Input {
    Move { x: u16, y: u16 },
    Button { button: PointerButton, down: bool },
    Wheel { x: i8, y: i8 },
    Key { code: enigo::Key, down: bool },
    ReleaseAll,
}

pub const ACCEPT_VIEW: u8 = 1;
pub const ACCEPT_CONTROL: u8 = 2;
pub const FRAME: u8 = 3;
pub const INPUT: u8 = 4;
pub const DECLINE: u8 = 5;
pub const HEARTBEAT: u8 = 6;
pub const FRAME_RECEIVED: u8 = 7;

pub fn seal(state: &mut TransportState, data: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        !data.is_empty() && data.len() <= MAX_DATA,
        "Packet is too large or empty"
    );
    let mut wire = Vec::with_capacity(data.len() + data.len().div_ceil(CHUNK) * (TAG + 1));
    let mut plain = Vec::with_capacity(CHUNK + 1);
    let mut encrypted = vec![0; NOISE_LIMIT.min(data.len() + TAG + 1)];
    let chunks = data.chunks(CHUNK);
    let count = chunks.len();
    for (i, chunk) in chunks.enumerate() {
        plain.clear();
        plain.push(u8::from(i + 1 == count));
        plain.extend_from_slice(chunk);
        let size = state.write_message(&plain, &mut encrypted)?;
        wire.extend_from_slice(&encrypted[..size]);
    }
    Ok(wire)
}

pub fn open(state: &mut TransportState, wire: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        !wire.is_empty() && wire.len() <= MAX_PACKET,
        "Invalid encrypted packet size"
    );
    let chunks = wire.chunks(NOISE_LIMIT);
    let count = chunks.len();
    let mut data = Vec::with_capacity(wire.len());
    let mut plain = vec![0; NOISE_LIMIT.min(wire.len())];
    for (i, chunk) in chunks.enumerate() {
        let size = state.read_message(chunk, &mut plain)?;
        ensure!(
            size > 1 && plain[0] == u8::from(i + 1 == count),
            "Incomplete encrypted packet"
        );
        data.extend_from_slice(&plain[1..size]);
    }
    ensure!(data.len() <= MAX_DATA, "Packet is too large");
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (TransportState, TransportState) {
        let invite = Invite::generate().unwrap();
        let mut host = invite.handshake(Role::Host).unwrap();
        let mut viewer = invite.handshake(Role::Viewer).unwrap();
        let mut wire = [0; 256];
        let mut plain = [0; 256];
        let n = viewer.write_message(&[], &mut wire).unwrap();
        host.read_message(&wire[..n], &mut plain).unwrap();
        let n = host.write_message(&[], &mut wire).unwrap();
        viewer.read_message(&wire[..n], &mut plain).unwrap();
        (
            host.into_transport_mode().unwrap(),
            viewer.into_transport_mode().unwrap(),
        )
    }

    #[test]
    fn relay_url_excludes_invite_secret() {
        let invite = Invite::generate().unwrap();
        let encoded = invite.encode();
        let parsed = Invite::parse(&encoded).unwrap();
        assert_eq!(parsed.encode(), encoded);
        let endpoint = parsed.endpoint("wss://relay.example", Role::Host).unwrap();
        assert!(endpoint.path().ends_with("/host"));
        assert!(!endpoint.as_str().contains(&encoded));
        assert!(parsed.endpoint("ws://relay.example", Role::Host).is_err());
        assert!(parsed.endpoint("ws://[::1]:8787", Role::Viewer).is_ok());
    }

    #[test]
    fn transports_full_frames_and_rejects_truncated_packets() {
        let (mut host, mut viewer) = pair();
        let frame = vec![42; MAX_DATA];
        let wire = seal(&mut host, &frame).unwrap();
        assert_eq!(open(&mut viewer, &wire).unwrap(), frame);
        let mut wire = seal(&mut host, &frame).unwrap();
        wire.truncate(NOISE_LIMIT);
        assert!(open(&mut viewer, &wire).is_err());
    }

    #[test]
    fn handshake_requires_the_invite_key() {
        let original = Invite::generate().unwrap();
        let mut other = original.clone();
        other.key[0] ^= 1;
        let mut host = original.handshake(Role::Host).unwrap();
        let mut viewer = other.handshake(Role::Viewer).unwrap();
        let mut wire = [0; 256];
        let mut plain = [0; 256];
        let n = viewer.write_message(&[], &mut wire).unwrap();
        assert!(host.read_message(&wire[..n], &mut plain).is_err());
    }
}
