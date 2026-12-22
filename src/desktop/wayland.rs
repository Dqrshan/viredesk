mod video;

use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
use ashpd::{
    desktop::{
        PersistMode, Session, SessionPortal,
        remote_desktop::{Axis, DeviceType, KeyState, RemoteDesktop, SelectDevicesOptions},
        screencast::{CursorMode, Screencast, SelectSourcesOptions, SourceType, Stream},
    },
    zbus::Connection,
};
use futures_util::StreamExt;
use image::RgbImage;
use tokio::{sync::oneshot, task::JoinHandle};

use crate::protocol::{Access, Input, PointerButton};
use video::Video;

pub fn is_wayland() -> bool {
    std::env::var("XDG_SESSION_TYPE").is_ok_and(|value| value == "wayland")
        || std::env::var_os("WAYLAND_DISPLAY").is_some()
}

pub struct Desktop {
    video: Video,
    input: Option<PortalInput>,
    monitor: PortalMonitor,
}

impl Desktop {
    pub async fn open(bus: Connection, access: Access) -> Result<Self> {
        let cast = Screencast::with_connection(bus.clone())
            .await
            .context("The Wayland desktop needs a ScreenCast portal")?;
        let mut sources = SelectSourcesOptions::default()
            .set_sources(SourceType::MONITOR)
            .set_multiple(false);
        if cast
            .available_cursor_modes()
            .await?
            .contains(CursorMode::EMBEDDED)
        {
            sources = sources.set_cursor_mode(CursorMode::EMBEDDED);
        }

        let (video, monitor, input) = match access {
            Access::View => {
                let session = Arc::new(cast.create_session(Default::default()).await?);
                cast.select_sources(&session, sources.set_persist_mode(PersistMode::DoNot))
                    .await?
                    .response()?;
                let monitor = PortalMonitor::start(session.clone()).await?;
                let shared = cast.start(&session, None, Default::default()).await?;
                let video =
                    Self::video(&cast, session.as_ref(), shared.response()?.streams()).await?;
                (video, monitor, None)
            }
            Access::Control => {
                let remote = RemoteDesktop::with_connection(bus)
                    .await
                    .context("The Wayland desktop needs a RemoteDesktop portal for keyboard and mouse control")?;
                let devices = DeviceType::KEYBOARD | DeviceType::POINTER;
                ensure!(
                    remote.available_device_types().await?.contains(devices),
                    "The desktop portal does not offer keyboard and mouse control"
                );
                let session = Arc::new(remote.create_session(Default::default()).await?);
                remote
                    .select_devices(
                        &session,
                        SelectDevicesOptions::default().set_devices(devices),
                    )
                    .await?
                    .response()?;
                cast.select_sources(&session, sources).await?.response()?;
                let monitor = PortalMonitor::start(session.clone()).await?;
                let shared = remote.start(&session, None, Default::default()).await?;
                let shared = shared.response()?;
                ensure!(
                    shared.devices().contains(devices),
                    "The desktop granted incomplete input access. Approve both keyboard and pointer, or choose view only."
                );
                let [stream] = shared.streams() else {
                    bail!("Choose one monitor to share");
                };
                let video = Self::video(&cast, session.as_ref(), shared.streams()).await?;
                let input = PortalInput {
                    remote,
                    session,
                    node: stream.pipe_wire_node_id(),
                    logical_size: stream.size().and_then(valid_size),
                    frame_size: None,
                    buttons: Vec::new(),
                    keys: Vec::new(),
                };
                (video, monitor, Some(input))
            }
        };
        let mut desktop = Self {
            video,
            input,
            monitor,
        };
        desktop.wait_for_video().await?;
        Ok(desktop)
    }

    async fn video(
        cast: &Screencast,
        session: &Session<impl ashpd::desktop::screencast::IsScreencastSession>,
        streams: &[Stream],
    ) -> Result<Video> {
        let [stream] = streams else {
            bail!("Choose one monitor to share");
        };
        let fd = cast
            .open_pipe_wire_remote(session, Default::default())
            .await
            .context("The portal could not open its PipeWire connection")?;
        Video::start(fd, stream.pipe_wire_node_id(), stream.pipewire_serial())
    }

    async fn wait_for_video(&mut self) -> Result<()> {
        tokio::select! {
            biased;
            _ = &mut self.monitor.closed => bail!("Screen sharing was stopped in the desktop portal"),
            result = tokio::time::timeout(std::time::Duration::from_secs(10), self.video.ready()) => {
                result.context("PipeWire did not deliver a screen frame")?
            }
        }
    }

    pub fn check(&mut self) -> Result<()> {
        ensure!(
            matches!(
                self.monitor.closed.try_recv(),
                Err(oneshot::error::TryRecvError::Empty)
            ),
            "Screen sharing was stopped in the desktop portal"
        );
        self.video.check()
    }

    pub fn frame(&mut self) -> Result<Option<RgbImage>> {
        let frame = self.video.frame()?;
        if let (Some(screen), Some(input)) = (&frame, &mut self.input) {
            input.frame_size = Some(screen.dimensions());
        }
        Ok(frame)
    }

    pub async fn input(&mut self, input: Input) -> Result<()> {
        self.check()?;
        let control = self
            .input
            .as_mut()
            .context("Input is disabled for this session")?;
        if control.frame_size.is_some() {
            control
                .apply(input)
                .await
                .context("The desktop portal could not deliver remote input")?;
        }
        Ok(())
    }
}

struct PortalMonitor {
    closed: oneshot::Receiver<()>,
    task: JoinHandle<()>,
}

impl PortalMonitor {
    async fn start<T: SessionPortal + Send + Sync + 'static>(
        session: Arc<Session<T>>,
    ) -> Result<Self> {
        let (subscribed, ready) = oneshot::channel();
        let (closed, receiver) = oneshot::channel();
        let task = tokio::spawn(async move {
            match session.receive_closed().await {
                Ok(events) => {
                    let _ = subscribed.send(Ok(()));
                    let mut events = std::pin::pin!(events);
                    events.next().await;
                    let _ = closed.send(());
                }
                Err(error) => {
                    let _ = subscribed.send(Err(error));
                }
            }
        });
        let monitor = Self {
            closed: receiver,
            task,
        };
        ready.await??;
        Ok(monitor)
    }
}

impl Drop for PortalMonitor {
    fn drop(&mut self) {
        self.task.abort();
    }
}

struct PortalInput {
    remote: RemoteDesktop,
    session: Arc<Session<RemoteDesktop>>,
    node: u32,
    logical_size: Option<(u32, u32)>,
    frame_size: Option<(u32, u32)>,
    buttons: Vec<PointerButton>,
    keys: Vec<enigo::Key>,
}

impl PortalInput {
    async fn apply(&mut self, input: Input) -> Result<()> {
        match input {
            Input::Move { x, y } => {
                let (width, height) = self
                    .logical_size
                    .or(self.frame_size)
                    .context("No monitor geometry")?;
                self.remote
                    .notify_pointer_motion_absolute(
                        &self.session,
                        self.node,
                        logical_position(x, width),
                        logical_position(y, height),
                        Default::default(),
                    )
                    .await?;
            }
            Input::Button { button, down } if self.buttons.contains(&button) != down => {
                self.button(button, down).await?;
                if down {
                    self.buttons.push(button);
                } else {
                    self.buttons.retain(|held| *held != button);
                }
            }
            Input::Key { code, down } if self.keys.contains(&code) != down => {
                ensure!(!down || self.keys.len() < 32, "Too many keys held");
                self.key(code, down).await?;
                if down {
                    self.keys.push(code);
                } else {
                    self.keys.retain(|held| *held != code);
                }
            }
            Input::Wheel { x, y } => {
                for (axis, steps) in [(Axis::Horizontal, x), (Axis::Vertical, y)] {
                    if steps != 0 {
                        self.remote
                            .notify_pointer_axis_discrete(
                                &self.session,
                                axis,
                                i32::from(steps.clamp(-5, 5)),
                                Default::default(),
                            )
                            .await?;
                    }
                }
            }
            Input::ReleaseAll => {
                while let Some(button) = self.buttons.pop() {
                    self.button(button, false).await?;
                }
                while let Some(code) = self.keys.pop() {
                    self.key(code, false).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    async fn button(&self, button: PointerButton, down: bool) -> Result<()> {
        // Linux evdev BTN_LEFT, BTN_RIGHT and BTN_MIDDLE codes.
        let code = match button {
            PointerButton::Left => 0x110,
            PointerButton::Right => 0x111,
            PointerButton::Middle => 0x112,
        };
        Ok(self
            .remote
            .notify_pointer_button(&self.session, code, key_state(down), Default::default())
            .await?)
    }

    async fn key(&self, code: enigo::Key, down: bool) -> Result<()> {
        let keysym = xkeysym::Keysym::from(code).raw() as i32;
        Ok(self
            .remote
            .notify_keyboard_keysym(&self.session, keysym, key_state(down), Default::default())
            .await?)
    }
}

fn key_state(down: bool) -> KeyState {
    if down {
        KeyState::Pressed
    } else {
        KeyState::Released
    }
}

fn valid_size((width, height): (i32, i32)) -> Option<(u32, u32)> {
    (width > 0 && height > 0).then_some((width as u32, height as u32))
}

fn logical_position(value: u16, extent: u32) -> f64 {
    f64::from(value) / f64::from(u16::MAX) * f64::from(extent.saturating_sub(1))
}
