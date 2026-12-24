use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use snow::{Builder, HandshakeState, TransportState};
use url::Url;

pub const MAX_DATA: usize = 2 * 1024 * 1024;
pub const MAX_PACKET: usize = MAX_DATA + 2048;
const NOISE_LIMIT: usize = 65_535;
const TAG: usize = 16;
const CHUNK: usize = NOISE_LIMIT - TAG - 1;
const PATTERN: &str = "Noise_NN_25519_ChaChaPoly_BLAKE2s";
const RESUME_PATTERN: &str = "Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s";

#[derive(Clone)]
pub struct Invite {
    room: [u8; 16],
}

impl Invite {
    pub fn generate() -> Result<Self> {
        loop {
            let mut bytes = [0; 4];
            getrandom::fill(&mut bytes).map_err(|err| anyhow::anyhow!("Random source: {err}"))?;
            let n = u32::from_be_bytes(bytes);
            if n < 4_200_000_000 {
                return Self::parse(&format!("{:08}", n % 100_000_000));
            }
        }
    }

    pub fn encode(&self) -> String {
        let n = u32::from_be_bytes(self.room[12..].try_into().unwrap());
        format!("{:04}-{:04}", n / 10_000, n % 10_000)
    }

    pub fn parse(text: &str) -> Result<Self> {
        let code: String = text.chars().filter(|c| !matches!(c, ' ' | '-')).collect();
        ensure!(
            code.len() == 8 && code.bytes().all(|c| c.is_ascii_digit()),
            "Enter the eight-digit invite code"
        );
        let number: u32 = code.parse().context("Invalid invite code")?;
        let mut room = [0; 16];
        room[12..].copy_from_slice(&number.to_be_bytes());
        Ok(Self { room })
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
        let builder = Builder::new(PATTERN.parse()?).prologue(b"viredesk/4")?;
        Ok(match role {
            Role::Host => builder.build_responder()?,
            Role::Viewer => builder.build_initiator()?,
        })
    }
}

/// Handshake for rejoining an approved session. The pre-shared key is the
/// random secret the host sent with its approval, so only the two original
/// peers can complete it; the relay never sees that secret.
pub fn resume_handshake(role: Role, secret: &[u8; 32]) -> Result<HandshakeState> {
    let builder = Builder::new(RESUME_PATTERN.parse()?)
        .prologue(b"viredesk/4-resume")?
        .psk(0, secret)?;
    Ok(match role {
        Role::Host => builder.build_responder()?,
        Role::Viewer => builder.build_initiator()?,
    })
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
/// UTF-8 clipboard text in pieces: `[CLIPBOARD, last, bytes..]`. The viewer
/// sends it before a paste; the host sends it when it shares its clipboard.
pub const CLIPBOARD: u8 = 8;
/// Host changed the access level during the session. Followed by `ACCEPT_VIEW` or `ACCEPT_CONTROL`.
pub const ACCESS: u8 = 9;
/// The sender is ending the session on purpose; do not try to reconnect.
pub const BYE: u8 = 10;
pub const MAX_CLIPBOARD: usize = 256 * 1024;
/// Relays cap viewer packets at 2048 bytes, so clipboard text travels in
/// pieces that stay under that once encrypted.
const CLIPBOARD_CHUNK: usize = 1536;

pub fn clipboard_packets(text: &str) -> Vec<Vec<u8>> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return vec![vec![CLIPBOARD, 1]];
    }
    let count = bytes.len().div_ceil(CLIPBOARD_CHUNK);
    bytes
        .chunks(CLIPBOARD_CHUNK)
        .enumerate()
        .map(|(i, piece)| {
            let mut packet = Vec::with_capacity(piece.len() + 2);
            packet.extend_from_slice(&[CLIPBOARD, u8::from(i + 1 == count)]);
            packet.extend_from_slice(piece);
            packet
        })
        .collect()
}

/// Reassembles clipboard pieces. Returns the text once the last piece arrives.
#[derive(Default)]
pub struct ClipboardBuffer(Vec<u8>);

impl ClipboardBuffer {
    pub fn push(&mut self, last: u8, piece: &[u8]) -> Result<Option<String>> {
        ensure!(last <= 1, "Invalid clipboard packet");
        ensure!(
            self.0.len() + piece.len() <= MAX_CLIPBOARD,
            "Clipboard text is too large"
        );
        self.0.extend_from_slice(piece);
        if last == 0 {
            return Ok(None);
        }
        let text = String::from_utf8(std::mem::take(&mut self.0))
            .context("Clipboard text is not valid UTF-8")?;
        Ok(Some(text))
    }
}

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
    fn invite_round_trip_and_relay_url() {
        let invite = Invite::generate().unwrap();
        let encoded = invite.encode();
        let parsed = Invite::parse(&encoded).unwrap();
        assert_eq!(parsed.encode(), encoded);
        let endpoint = parsed.endpoint("wss://relay.example", Role::Host).unwrap();
        assert!(endpoint.path().ends_with("/host"));
        assert!(!endpoint.as_str().contains(&encoded));
        assert!(parsed.endpoint("ws://relay.example", Role::Host).is_err());
        assert!(parsed.endpoint("ws://[::1]:8787", Role::Viewer).is_ok());
        assert_eq!(Invite::parse("0000 - 0023").unwrap().encode(), "0000-0023");
        assert!(Invite::parse("0000-002x").is_err());
        assert!(Invite::parse("1234").is_err());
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
    fn clipboard_pieces_fit_viewer_relay_limit_and_reassemble() {
        let (mut host, mut viewer) = pair();
        let text = "é".repeat(5000) + "end";
        let mut buffer = ClipboardBuffer::default();
        let mut result = None;
        for packet in clipboard_packets(&text) {
            let wire = seal(&mut viewer, &packet).unwrap();
            assert!(wire.len() <= 2048, "{} bytes", wire.len());
            let plain = open(&mut host, &wire).unwrap();
            assert_eq!(plain[0], CLIPBOARD);
            result = buffer.push(plain[1], &plain[2..]).unwrap().or(result);
        }
        assert_eq!(result.as_deref(), Some(text.as_str()));
        assert!(ClipboardBuffer::default().push(1, b"\xff").is_err());
    }

    #[test]
    fn resume_requires_the_same_secret() {
        let run = |a: [u8; 32], b: [u8; 32]| -> Result<()> {
            let mut host = resume_handshake(Role::Host, &a)?;
            let mut viewer = resume_handshake(Role::Viewer, &b)?;
            let (mut wire, mut plain) = ([0; 256], [0; 256]);
            let n = viewer.write_message(&[], &mut wire)?;
            host.read_message(&wire[..n], &mut plain)?;
            let n = host.write_message(&[], &mut wire)?;
            viewer.read_message(&wire[..n], &mut plain)?;
            let (mut host, mut viewer) =
                (host.into_transport_mode()?, viewer.into_transport_mode()?);
            let sealed = seal(&mut host, b"hello")?;
            ensure!(open(&mut viewer, &sealed)? == b"hello");
            Ok(())
        };
        assert!(run([7; 32], [7; 32]).is_ok());
        assert!(run([7; 32], [8; 32]).is_err());
    }

    #[test]
    fn handshake_fingerprints_match() {
        let invite = Invite::generate().unwrap();
        let mut host = invite.handshake(Role::Host).unwrap();
        let mut viewer = invite.handshake(Role::Viewer).unwrap();
        let mut wire = [0; 256];
        let mut plain = [0; 256];
        let n = viewer.write_message(&[], &mut wire).unwrap();
        host.read_message(&wire[..n], &mut plain).unwrap();
        let n = host.write_message(&[], &mut wire).unwrap();
        viewer.read_message(&wire[..n], &mut plain).unwrap();
        assert_eq!(host.get_handshake_hash(), viewer.get_handshake_hash());
        assert_eq!(host.get_handshake_hash().len(), 32);
    }
}
