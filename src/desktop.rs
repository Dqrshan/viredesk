use anyhow::{Context, Result, ensure};
use enigo::{Axis, Button, Coordinate, Direction, Enigo, Keyboard, Mouse, Settings};
use image::RgbImage;

use crate::protocol::{Access, FRAME, Input, MAX_DATA, PointerButton};

#[cfg(target_os = "linux")]
mod wayland;

#[derive(Default)]
pub struct DesktopSession {
    #[cfg(target_os = "linux")]
    portal_bus: Option<ashpd::zbus::Connection>,
}

impl DesktopSession {
    pub fn needs_permission() -> bool {
        #[cfg(target_os = "linux")]
        return wayland::is_wayland();
        #[cfg(not(target_os = "linux"))]
        false
    }

    pub async fn open(&mut self, access: Access) -> Result<HostDesktop> {
        #[cfg(target_os = "linux")]
        if Self::needs_permission() {
            let bus = ashpd::zbus::Connection::session()
                .await
                .context("Could not connect to the desktop portal session bus")?;
            self.portal_bus = Some(bus.clone());
            return Ok(HostDesktop::Wayland(
                wayland::Desktop::open(bus, access).await?,
            ));
        }
        let capture = Capture::new()?;
        let controller = if access == Access::Control {
            Some(Controller::new()?)
        } else {
            None
        };
        Ok(HostDesktop::Native(Box::new(NativeDesktop {
            capture,
            controller,
        })))
    }

    pub async fn close(self) {
        #[cfg(target_os = "linux")]
        if let Some(bus) = self.portal_bus {
            // This bus connection owns the portal's request and session, including
            // requests that were still awaiting local approval when the peer left.
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), bus.close()).await;
        }
    }
}

pub enum HostDesktop {
    Native(Box<NativeDesktop>),
    #[cfg(target_os = "linux")]
    Wayland(wayland::Desktop),
}

impl HostDesktop {
    pub fn check(&mut self) -> Result<()> {
        match self {
            Self::Native(_) => Ok(()),
            #[cfg(target_os = "linux")]
            Self::Wayland(desktop) => desktop.check(),
        }
    }

    pub fn frame(&mut self) -> Result<Option<RgbImage>> {
        let screen = match self {
            Self::Native(desktop) => {
                let screen = desktop.capture.source.capture()?;
                desktop.capture.bounds = Some(screen.dimensions());
                Some(screen)
            }
            #[cfg(target_os = "linux")]
            Self::Wayland(desktop) => desktop.frame()?,
        };
        Ok(screen)
    }

    pub async fn input(&mut self, input: Input) -> Result<()> {
        match self {
            Self::Native(desktop) => {
                let controller = desktop
                    .controller
                    .as_mut()
                    .context("Input is disabled for this session")?;
                if let Some(bounds) = desktop.capture.bounds {
                    controller.apply(input, bounds)?;
                }
                Ok(())
            }
            #[cfg(target_os = "linux")]
            Self::Wayland(desktop) => desktop.input(input).await,
        }
    }
}

pub const MAX_WIDTH: u32 = 1600;
pub const MAX_HEIGHT: u32 = 1000;

pub struct NativeDesktop {
    capture: Capture,
    controller: Option<Controller>,
}

struct Capture {
    source: Source,
    bounds: Option<(u32, u32)>,
}

impl Capture {
    fn new() -> Result<Self> {
        Ok(Self {
            source: Source::new()?,
            bounds: None,
        })
    }
}

pub fn encode_frame(screen: RgbImage) -> Result<Vec<u8>> {
    let (w, h) = screen.dimensions();
    let factor = (f64::from(MAX_WIDTH) / f64::from(w))
        .min(f64::from(MAX_HEIGHT) / f64::from(h))
        .min(1.0);
    let frame = if factor < 1.0 {
        image::imageops::thumbnail(
            &screen,
            ((f64::from(w) * factor) as u32).max(1),
            ((f64::from(h) * factor) as u32).max(1),
        )
    } else {
        screen
    };
    let mut packet = vec![FRAME];
    let jpeg = turbojpeg::compress(
        turbojpeg::Image {
            pixels: frame.as_raw(),
            width: frame.width() as usize,
            height: frame.height() as usize,
            pitch: frame.width() as usize * 3,
            format: turbojpeg::PixelFormat::RGB,
        },
        72,
        turbojpeg::Subsamp::Sub2x2,
    )?;
    packet.extend_from_slice(&jpeg);
    ensure!(
        packet.len() <= MAX_DATA,
        "Screen frame exceeds the packet budget"
    );
    Ok(packet)
}

struct Controller {
    enigo: Enigo,
    buttons: Vec<PointerButton>,
    keys: Vec<enigo::Key>,
}

impl Controller {
    pub fn new() -> Result<Self> {
        Ok(Self {
            enigo: Enigo::new(&Settings::default()).context("Could not open desktop input")?,
            buttons: Vec::new(),
            keys: Vec::new(),
        })
    }

    pub fn apply(&mut self, input: Input, bounds: (u32, u32)) -> Result<()> {
        let direction = |down| {
            if down {
                Direction::Press
            } else {
                Direction::Release
            }
        };
        match input {
            Input::Move { x, y } => {
                let map = |n: u16, extent: u32| {
                    (u64::from(n) * u64::from(extent.saturating_sub(1)) / u64::from(u16::MAX))
                        as i32
                };
                self.enigo
                    .move_mouse(map(x, bounds.0), map(y, bounds.1), Coordinate::Abs)?;
            }
            Input::Button { button, down } => {
                let held = self.buttons.contains(&button);
                if held != down {
                    self.enigo.button(native_button(button), direction(down))?;
                    if down {
                        self.buttons.push(button);
                    } else {
                        self.buttons.retain(|press| *press != button);
                    }
                }
            }
            Input::Key { code, down } => {
                let held = self.keys.contains(&code);
                if held != down {
                    ensure!(!down || self.keys.len() < 32, "Too many keys held");
                    self.enigo.key(code, direction(down))?;
                    if down {
                        self.keys.push(code);
                    } else {
                        self.keys.retain(|press| *press != code);
                    }
                }
            }
            Input::Wheel { x, y } => {
                if x != 0 {
                    self.enigo
                        .scroll(i32::from(x.clamp(-5, 5)), Axis::Horizontal)?;
                }
                if y != 0 {
                    self.enigo
                        .scroll(i32::from(y.clamp(-5, 5)), Axis::Vertical)?;
                }
            }
            Input::ReleaseAll => self.release(),
        }
        Ok(())
    }

    fn release(&mut self) {
        for button in self.buttons.drain(..) {
            let _ = self.enigo.button(native_button(button), Direction::Release);
        }
        for key in self.keys.drain(..).rev() {
            let _ = self.enigo.key(key, Direction::Release);
        }
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.release();
    }
}

fn native_button(button: PointerButton) -> Button {
    match button {
        PointerButton::Left => Button::Left,
        PointerButton::Right => Button::Right,
        PointerButton::Middle => Button::Middle,
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
struct Source(xcap::Monitor);

#[cfg(any(target_os = "windows", target_os = "macos"))]
impl Source {
    fn new() -> Result<Self> {
        let monitor = xcap::Monitor::all()?
            .into_iter()
            .find(|monitor| monitor.is_primary().unwrap_or(false))
            .context("No primary monitor found")?;
        Ok(Self(monitor))
    }

    fn capture(&self) -> Result<RgbImage> {
        Ok(image::DynamicImage::ImageRgba8(self.0.capture_image()?).into_rgb8())
    }
}

#[cfg(target_os = "linux")]
struct Source {
    connection: x11rb::rust_connection::RustConnection,
    screen: usize,
}

#[cfg(target_os = "linux")]
impl Source {
    fn new() -> Result<Self> {
        let (connection, screen) = x11rb::connect(None).context("No X11 desktop available")?;
        Ok(Self { connection, screen })
    }

    fn capture(&self) -> Result<RgbImage> {
        use x11rb::connection::Connection;
        use x11rb::protocol::xproto::{ConnectionExt, ImageFormat, ImageOrder};

        let setup = self.connection.setup();
        let root = &setup.roots[self.screen];
        let size = self.connection.get_geometry(root.root)?.reply()?;
        let (w, h) = (u32::from(size.width), u32::from(size.height));
        ensure!(
            w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 40_000_000,
            "Unsupported X11 desktop size"
        );
        let pixels = self
            .connection
            .get_image(
                ImageFormat::Z_PIXMAP,
                root.root,
                0,
                0,
                size.width,
                size.height,
                u32::MAX,
            )?
            .reply()?;
        let format = setup
            .pixmap_formats
            .iter()
            .find(|format| format.depth == pixels.depth)
            .context("Unknown X11 pixel format")?;
        let visual = root
            .allowed_depths
            .iter()
            .flat_map(|depth| &depth.visuals)
            .find(|visual| visual.visual_id == root.root_visual)
            .context("Unknown X11 color layout")?;
        let bytes = usize::from(format.bits_per_pixel / 8);
        let pad = usize::from(format.scanline_pad);
        ensure!(
            (2..=4).contains(&bytes) && pad > 0 && pad.is_multiple_of(8),
            "Unsupported X11 pixel format"
        );
        let stride = (w as usize * bytes * 8).div_ceil(pad) * (pad / 8);
        ensure!(
            pixels.data.len() >= stride * h as usize,
            "Incomplete X11 image"
        );

        let color = |mask: u32| -> Result<(u32, u32)> {
            ensure!(mask != 0, "X11 desktop must use direct RGB color");
            let shift = mask.trailing_zeros();
            Ok((shift, mask >> shift))
        };
        let channels = [
            color(visual.red_mask)?,
            color(visual.green_mask)?,
            color(visual.blue_mask)?,
        ];
        let little_endian = setup.image_byte_order == ImageOrder::LSB_FIRST;
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        for row in pixels.data.chunks_exact(stride).take(h as usize) {
            for pixel in row[..w as usize * bytes].chunks_exact(bytes) {
                let mut raw = [0; 4];
                let value = if little_endian {
                    raw[..bytes].copy_from_slice(pixel);
                    u32::from_le_bytes(raw)
                } else {
                    raw[4 - bytes..].copy_from_slice(pixel);
                    u32::from_be_bytes(raw)
                };
                rgb.extend(
                    channels
                        .map(|(shift, levels)| (((value >> shift) & levels) * 255 / levels) as u8),
                );
            }
        }
        RgbImage::from_raw(w, h, rgb).context("Could not construct the X11 frame")
    }
}
