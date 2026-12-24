use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use eframe::egui;
use futures_util::{SinkExt, StreamExt};
use snow::TransportState;
use tokio::{
    net::TcpStream,
    sync::{mpsc as async_mpsc, oneshot},
    time,
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async_with_config,
    tungstenite::{Error as SocketError, Message, protocol::WebSocketConfig},
};
use url::Url;

use crate::clipboard::HostClipboard;
use crate::desktop::{DesktopSession, HostDesktop, MAX_HEIGHT, MAX_WIDTH, encode_frame};
use crate::protocol::{
    self, ACCEPT_CONTROL, ACCEPT_VIEW, ACCESS, Access, CLIPBOARD, DECLINE, FRAME, FRAME_RECEIVED,
    HEARTBEAT, INPUT, Input, Invite, MAX_CLIPBOARD, MAX_PACKET, Role,
};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const INVITE_TIMEOUT: Duration = Duration::from_secs(300);
const APPROVAL_TIMEOUT: Duration = Duration::from_secs(45);
const DESKTOP_TIMEOUT: Duration = Duration::from_secs(60);
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(12);
const PEER_TIMEOUT: Duration = Duration::from_secs(36);
const FRAME_INTERVAL: Duration = Duration::from_millis(32);

#[derive(Clone, Debug)]
pub enum Status {
    Connecting,
    Waiting,
    Authenticating,
    VerifyPeer(String),
    WaitingVerification(String),
    Approval,
    DesktopPermission,
    Active(Access),
    Ended(String),
}

pub enum Command {
    Verify,
    Approve(Access),
    Decline,
    Input(Input),
    /// Viewer: put this text on the host clipboard before the next paste.
    Clipboard(String),
    /// Host: change the guest's access during the session.
    SetAccess(Access),
    /// Host: send text copied on this computer to the guest.
    ShareClipboard(bool),
}

pub struct Session {
    stop: Option<oneshot::Sender<()>>,
    commands: async_mpsc::Sender<Command>,
    pub events: mpsc::Receiver<Status>,
    pub frame: Arc<Mutex<Option<egui::ColorImage>>>,
    pub clipboard: Arc<Mutex<Option<String>>>,
}

impl Session {
    pub fn start(ctx: egui::Context, relay: Url, role: Role, invite: Invite) -> Result<Self> {
        let (stop, stopping) = oneshot::channel();
        let (commands, rx) = async_mpsc::channel(128);
        let (status, events) = mpsc::channel();
        let frame = Arc::new(Mutex::new(None));
        let clipboard = Arc::new(Mutex::new(None));
        let updates = Updates {
            ctx,
            status,
            frame: frame.clone(),
            clipboard: clipboard.clone(),
        };
        thread::Builder::new()
            .name("viredesk-session".into())
            .spawn(move || {
                let result = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .context("Could not start the session runtime")
                    .and_then(|runtime| {
                        runtime.block_on(async {
                            let mut desktop = DesktopSession::default();
                            let result = tokio::select! {
                                biased;
                                _ = stopping => Ok(()),
                                result = run(relay, role, invite, rx, &updates, &mut desktop) => result,
                            };
                            desktop.close().await;
                            result
                        })
                    });
                let reason = result
                    .err()
                    .map_or_else(|| "Session ended.".into(), |error| format!("{error:#}"));
                updates.send(Status::Ended(reason));
            })?;
        Ok(Self {
            stop: Some(stop),
            commands,
            events,
            frame,
            clipboard,
        })
    }

    pub fn send(&self, command: Command) -> bool {
        self.commands.try_send(command).is_ok()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

struct Updates {
    ctx: egui::Context,
    status: mpsc::Sender<Status>,
    frame: Arc<Mutex<Option<egui::ColorImage>>>,
    clipboard: Arc<Mutex<Option<String>>>,
}

impl Updates {
    fn send(&self, status: Status) {
        let _ = self.status.send(status);
        self.ctx.request_repaint();
    }

    fn frame(&self, frame: egui::ColorImage) {
        *self.frame.lock().unwrap() = Some(frame);
        self.ctx.request_repaint();
    }

    fn clipboard(&self, text: String) {
        *self.clipboard.lock().unwrap() = Some(text);
        self.ctx.request_repaint();
    }
}

async fn run(
    relay: Url,
    role: Role,
    invite: Invite,
    mut commands: async_mpsc::Receiver<Command>,
    updates: &Updates,
    desktop: &mut DesktopSession,
) -> Result<()> {
    let low_latency_relay = relay.host_str() != Some("viredesk-relay.darshanb.workers.dev");
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_PACKET))
        .max_frame_size(Some(MAX_PACKET))
        .max_write_buffer_size(2 * MAX_PACKET);
    let connected = time::timeout(
        CONNECT_TIMEOUT,
        connect_async_with_config(relay.as_str(), Some(config), true),
    )
    .await
    .context("Relay connection timed out")?;
    let (mut socket, _) = connected.map_err(|error| match &error {
        SocketError::Http(response) if response.status() == 404 => {
            anyhow::anyhow!("The invite has expired or the host is offline")
        }
        SocketError::Http(response) if response.status() == 409 => {
            anyhow::anyhow!("That session already has a peer")
        }
        _ => anyhow::anyhow!("Could not connect to the relay: {error}"),
    })?;

    time::timeout(INVITE_TIMEOUT, async {
        loop {
            match receive(&mut socket).await? {
                Message::Text(state) if state == "paired" => return Ok(()),
                Message::Text(state) if state == "waiting" && role == Role::Host => {
                    updates.send(Status::Waiting);
                }
                _ => bail!("Unexpected relay response"),
            }
        }
    })
    .await
    .context("The invite expired. Create a new invite to try again.")??;

    updates.send(Status::Authenticating);
    let (mut noise, fingerprint) = time::timeout(
        CONNECT_TIMEOUT,
        authenticate(&mut socket, role, invite),
    )
    .await
    .context("Peer authentication timed out")?
    .context(
        "Could not authenticate the other device. Make sure both devices run the latest VireDesk",
    )?;
    updates.send(Status::VerifyPeer(fingerprint.clone()));
    let decision = tokio::select! {
        biased;
        message = receive(&mut socket) => {
            // The peer may confirm first, but no desktop access is granted until both confirm.
            let message = message?;
            let Message::Binary(wire) = message else { bail!("Peer verification was interrupted") };
            ensure!(protocol::open(&mut noise, &wire)? == b"verified", "Peer verification was interrupted");
            true
        },
        decision = time::timeout(APPROVAL_TIMEOUT, commands.recv()) => {
            match decision.context("Peer verification timed out")? {
                Some(Command::Verify) => false,
                _ => bail!("Peer verification declined"),
            }
        }
    };
    if decision {
        match time::timeout(APPROVAL_TIMEOUT, commands.recv())
            .await
            .context("Peer verification timed out")?
        {
            Some(Command::Verify) => {}
            _ => bail!("Peer verification declined"),
        }
    }
    write(&mut socket, &mut noise, b"verified").await?;
    if !decision {
        updates.send(Status::WaitingVerification(fingerprint));
        let peer = time::timeout(APPROVAL_TIMEOUT, read(&mut socket, &mut noise))
            .await
            .context("Peer verification timed out")??;
        ensure!(peer == b"verified", "Peer verification declined");
    }
    updates.send(Status::Approval);

    match role {
        Role::Host => {
            // The socket is also polled here so a departed peer cannot leave a stale approval prompt.
            let decision = tokio::select! {
                biased;
                _ = receive(&mut socket) => bail!("The viewer left before approval"),
                decision = time::timeout(APPROVAL_TIMEOUT, commands.recv()) => decision.context("The approval request expired")?,
            };
            let access = match decision {
                Some(Command::Approve(access)) => access,
                Some(Command::Decline) => {
                    write(&mut socket, &mut noise, &[DECLINE]).await?;
                    return Ok(());
                }
                _ => return Ok(()),
            };
            if DesktopSession::needs_permission() {
                updates.send(Status::DesktopPermission);
            }
            let desktop = tokio::select! {
                biased;
                _ = receive(&mut socket) => bail!("The viewer left before sharing started"),
                opened = time::timeout(DESKTOP_TIMEOUT, desktop.open(access)) => {
                    opened.context("Desktop permission timed out")?
                        .context("Could not start desktop sharing")?
                }
            };
            let code = match access {
                Access::View => ACCEPT_VIEW,
                Access::Control => ACCEPT_CONTROL,
            };
            write(&mut socket, &mut noise, &[code]).await?;
            updates.send(Status::Active(access));
            host(socket, noise, desktop, commands, access, low_latency_relay).await
        }
        Role::Viewer => {
            let approval = time::timeout(
                APPROVAL_TIMEOUT + DESKTOP_TIMEOUT + CONNECT_TIMEOUT,
                read(&mut socket, &mut noise),
            )
            .await
            .context("The host did not approve the session in time")??;
            let access = match approval.as_slice() {
                [ACCEPT_VIEW] => Access::View,
                [ACCEPT_CONTROL] => Access::Control,
                [DECLINE] => bail!("The host declined the session"),
                _ => bail!("Unexpected session approval"),
            };
            updates.send(Status::Active(access));
            viewer(socket, noise, commands, updates, access).await
        }
    }
}

async fn authenticate(
    socket: &mut Socket,
    role: Role,
    invite: Invite,
) -> Result<(TransportState, String)> {
    let mut handshake = invite.handshake(role)?;
    let mut out = [0; 128];
    let mut unused = [0; 128];
    if role == Role::Viewer {
        let n = handshake.write_message(&[], &mut out)?;
        send(socket, Message::binary(out[..n].to_vec())).await?;
    }
    let wire = binary(socket).await?;
    ensure!(wire.len() <= out.len(), "Invalid handshake");
    ensure!(
        handshake.read_message(&wire, &mut unused)? == 0,
        "Unexpected handshake payload"
    );
    if role == Role::Host {
        let n = handshake.write_message(&[], &mut out)?;
        send(socket, Message::binary(out[..n].to_vec())).await?;
    }
    let fingerprint = handshake
        .get_handshake_hash()
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect();
    Ok((handshake.into_transport_mode()?, fingerprint))
}

async fn host(
    mut socket: Socket,
    mut noise: TransportState,
    mut desktop: HostDesktop,
    mut commands: async_mpsc::Receiver<Command>,
    granted: Access,
    low_latency_relay: bool,
) -> Result<()> {
    let mut access = granted;
    let mut clipboard = (granted == Access::Control).then(HostClipboard::start);
    let mut tick = time::interval(if low_latency_relay {
        FRAME_INTERVAL
    } else {
        Duration::from_millis(50)
    });
    tick.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let mut heartbeat = time::interval(HEARTBEAT_INTERVAL);
    heartbeat.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let mut peer_deadline = time::Instant::now() + PEER_TIMEOUT;
    let mut last_frame = Vec::new();
    let mut frames_in_flight = 0usize;
    let max_in_flight = if low_latency_relay { 3 } else { 1 };
    let mut encoding = None;
    loop {
        tokio::select! {
            _ = time::sleep_until(peer_deadline) => bail!("Viewer connection timed out"),
            _ = heartbeat.tick() => write(&mut socket, &mut noise, &[HEARTBEAT]).await?,
            packet = binary(&mut socket) => {
                let packet = protocol::open(&mut noise, &packet?)?;
                peer_deadline = time::Instant::now() + PEER_TIMEOUT;
                match packet.as_slice() {
                    [HEARTBEAT] => {}
                    [FRAME_RECEIVED] if frames_in_flight > 0 => frames_in_flight -= 1,
                    // Input that was in flight when control was paused is dropped.
                    [INPUT, body @ ..] if body.len() <= 1024 => if access == Access::Control {
                        time::timeout(CONNECT_TIMEOUT, desktop.input(serde_json::from_slice(body)?))
                            .await.context("Desktop input timed out")??;
                    },
                    [CLIPBOARD, text @ ..] if text.len() <= MAX_CLIPBOARD => {
                        if access == Access::Control && let Some(clipboard) = &clipboard {
                            clipboard.set(String::from_utf8(text.to_vec())?).await;
                        }
                    }
                    _ => bail!("Unexpected viewer packet"),
                }
            }
            command = commands.recv() => match command {
                Some(Command::SetAccess(next)) if granted == Access::Control && next != access => {
                    if next == Access::View {
                        time::timeout(CONNECT_TIMEOUT, desktop.input(Input::ReleaseAll))
                            .await.context("Desktop input timed out")??;
                    }
                    access = next;
                    let code = match access {
                        Access::View => ACCEPT_VIEW,
                        Access::Control => ACCEPT_CONTROL,
                    };
                    write(&mut socket, &mut noise, &[ACCESS, code]).await?;
                }
                Some(Command::ShareClipboard(enabled)) => {
                    if let Some(clipboard) = &clipboard {
                        clipboard.watch(enabled);
                    }
                }
                None => return Ok(()),
                _ => {}
            },
            text = async { clipboard.as_mut().unwrap().changes.recv().await }, if clipboard.is_some() => {
                match text {
                    Some(text) => {
                        let mut packet = vec![CLIPBOARD];
                        packet.extend_from_slice(text.as_bytes());
                        write(&mut socket, &mut noise, &packet).await?;
                    }
                    None => clipboard = None,
                }
            }
            _ = tick.tick() => {
                desktop.check()?;
                if frames_in_flight < max_in_flight && encoding.is_none()
                    && let Some(frame) = desktop.frame().context("Screen capture failed")?
                {
                    encoding = Some(tokio::task::spawn_blocking(move || encode_frame(frame)));
                }
            }
            encoded = async { encoding.as_mut().unwrap().await }, if encoding.is_some() => {
                encoding = None;
                let packet = encoded.context("Frame encoder stopped")??;
                if packet != last_frame {
                    write(&mut socket, &mut noise, &packet).await?;
                    last_frame = packet;
                    frames_in_flight += 1;
                }
            }
        }
    }
}

async fn viewer(
    mut socket: Socket,
    mut noise: TransportState,
    mut commands: async_mpsc::Receiver<Command>,
    updates: &Updates,
    mut access: Access,
) -> Result<()> {
    let mut heartbeat = time::interval(HEARTBEAT_INTERVAL);
    heartbeat.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let mut peer_deadline = time::Instant::now() + PEER_TIMEOUT;
    loop {
        tokio::select! {
            _ = time::sleep_until(peer_deadline) => bail!("Host connection timed out"),
            _ = heartbeat.tick() => write(&mut socket, &mut noise, &[HEARTBEAT]).await?,
            command = commands.recv() => match command {
                Some(Command::Input(input)) if access == Access::Control => {
                    let mut packet = vec![INPUT];
                    serde_json::to_writer(&mut packet, &input)?;
                    write(&mut socket, &mut noise, &packet).await?;
                }
                Some(Command::Clipboard(text)) if access == Access::Control && text.len() <= MAX_CLIPBOARD => {
                    let mut packet = vec![CLIPBOARD];
                    packet.extend_from_slice(text.as_bytes());
                    write(&mut socket, &mut noise, &packet).await?;
                }
                None => return Ok(()),
                _ => {}
            },
            packet = binary(&mut socket) => {
                let packet = protocol::open(&mut noise, &packet?)?;
                peer_deadline = time::Instant::now() + PEER_TIMEOUT;
                match packet.as_slice() {
                    [HEARTBEAT] => {}
                    [FRAME, jpeg @ ..] => {
                        updates.frame(decode_frame(jpeg)?);
                        write(&mut socket, &mut noise, &[FRAME_RECEIVED]).await?;
                    }
                    [ACCESS, ACCEPT_VIEW] => {
                        access = Access::View;
                        updates.send(Status::Active(access));
                    }
                    [ACCESS, ACCEPT_CONTROL] => {
                        access = Access::Control;
                        updates.send(Status::Active(access));
                    }
                    [CLIPBOARD, text @ ..] if text.len() <= MAX_CLIPBOARD => {
                        if let Ok(text) = std::str::from_utf8(text) {
                            updates.clipboard(text.to_owned());
                        }
                    }
                    _ => bail!("Unexpected host packet"),
                }
            }
        }
    }
}

fn decode_frame(jpeg: &[u8]) -> Result<egui::ColorImage> {
    let header = turbojpeg::read_header(jpeg).context("Invalid screen frame")?;
    ensure!(
        header.width > 0
            && header.height > 0
            && header.width <= MAX_WIDTH as usize
            && header.height <= MAX_HEIGHT as usize,
        "Invalid screen dimensions"
    );
    let frame = turbojpeg::decompress(jpeg, turbojpeg::PixelFormat::RGBA)
        .context("Invalid screen frame")?;
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [frame.width, frame.height],
        &frame.pixels,
    ))
}

async fn send(socket: &mut Socket, message: Message) -> Result<()> {
    time::timeout(CONNECT_TIMEOUT, socket.send(message))
        .await
        .context("The connection is too slow")??;
    Ok(())
}

async fn write(socket: &mut Socket, noise: &mut TransportState, data: &[u8]) -> Result<()> {
    send(socket, Message::binary(protocol::seal(noise, data)?)).await
}

async fn receive(socket: &mut Socket) -> Result<Message> {
    loop {
        match socket.next().await {
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
            Some(Ok(Message::Close(_))) | None | Some(Err(SocketError::ConnectionClosed)) => {
                bail!("The peer disconnected")
            }
            Some(Ok(Message::Text(state))) if state == "ended" => bail!("The peer disconnected"),
            Some(message) => return Ok(message?),
        }
    }
}

async fn binary(socket: &mut Socket) -> Result<tokio_tungstenite::tungstenite::Bytes> {
    match receive(socket).await? {
        Message::Binary(bytes) => Ok(bytes),
        _ => bail!("Expected an encrypted packet"),
    }
}

async fn read(socket: &mut Socket, noise: &mut TransportState) -> Result<Vec<u8>> {
    protocol::open(noise, &binary(socket).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Full host/viewer session through a local relay, including a live access change.
    /// Run with `VIREDESK_TEST_RELAY=ws://127.0.0.1:8788 cargo test -- --ignored`.
    /// It captures this desktop but sends no input.
    #[test]
    #[ignore]
    fn live_session_through_relay() {
        let Ok(relay) = std::env::var("VIREDESK_TEST_RELAY") else {
            return;
        };
        let wait = |session: &Session, want: &dyn Fn(&Status) -> bool| {
            let deadline = std::time::Instant::now() + Duration::from_secs(20);
            loop {
                let status = session
                    .events
                    .recv_timeout(deadline - std::time::Instant::now())
                    .expect("session status");
                assert!(!matches!(status, Status::Ended(_)), "{status:?}");
                if want(&status) {
                    return status;
                }
            }
        };
        let ctx = egui::Context::default();
        let invite = Invite::generate().unwrap();
        let code = invite.encode();
        let host = Session::start(
            ctx.clone(),
            invite.endpoint(&relay, Role::Host).unwrap(),
            Role::Host,
            invite,
        )
        .unwrap();
        wait(&host, &|s| matches!(s, Status::Waiting));
        let invite = Invite::parse(&code).unwrap();
        let viewer = Session::start(
            ctx,
            invite.endpoint(&relay, Role::Viewer).unwrap(),
            Role::Viewer,
            invite,
        )
        .unwrap();
        let Status::VerifyPeer(a) = wait(&host, &|s| matches!(s, Status::VerifyPeer(_))) else {
            unreachable!()
        };
        let Status::VerifyPeer(b) = wait(&viewer, &|s| matches!(s, Status::VerifyPeer(_))) else {
            unreachable!()
        };
        assert_eq!(a, b);
        assert!(host.send(Command::Verify) && viewer.send(Command::Verify));
        wait(&host, &|s| matches!(s, Status::Approval));
        assert!(host.send(Command::Approve(Access::Control)));
        wait(&viewer, &|s| matches!(s, Status::Active(Access::Control)));
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while viewer.frame.lock().unwrap().is_none() {
            assert!(std::time::Instant::now() < deadline, "no frame arrived");
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(host.send(Command::SetAccess(Access::View)));
        wait(&viewer, &|s| matches!(s, Status::Active(Access::View)));
        assert!(host.send(Command::SetAccess(Access::Control)));
        wait(&viewer, &|s| matches!(s, Status::Active(Access::Control)));
        // Clipboard sharing is off by default, so nothing may arrive.
        std::thread::sleep(Duration::from_millis(1600));
        assert!(viewer.clipboard.lock().unwrap().is_none());
    }

    #[test]
    fn decodes_old_and_new_jpeg_frames() {
        let source = image::RgbImage::from_pixel(32, 24, image::Rgb([32, 120, 210]));
        let mut legacy = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut legacy, 72)
            .encode_image(&source)
            .unwrap();
        assert_eq!(decode_frame(&legacy).unwrap().size, [32, 24]);

        let packet = crate::desktop::encode_frame(source).unwrap();
        assert_eq!(packet[0], FRAME);
        assert_eq!(decode_frame(&packet[1..]).unwrap().size, [32, 24]);
        assert!(decode_frame(&[]).is_err());
    }
}
