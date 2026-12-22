use std::{
    io::Cursor,
    os::fd::OwnedFd,
    sync::{Arc, Mutex},
    thread,
};

use anyhow::{Context, Result, bail, ensure};
use image::RgbImage;
use pipewire::{
    self as pw,
    context::ContextRc,
    main_loop::MainLoopRc,
    spa::{
        buffer::ChunkFlags,
        param::{
            ParamType,
            format::{FormatProperties, MediaSubtype, MediaType},
            video::{VideoFormat, VideoInfoRaw},
        },
        pod::{self, Pod, serialize::PodSerializer},
        utils::{Direction, Fraction, Rectangle, SpaTypes},
    },
    stream::{StreamFlags, StreamRc, StreamState},
};
use tokio::sync::watch;

#[derive(Clone)]
enum State {
    Starting,
    Ready,
    Failed(String),
}

#[derive(Default)]
struct Frame {
    layout: Option<Layout>,
    bytes: Vec<u8>,
}

#[derive(Clone, Copy)]
struct Layout {
    width: u32,
    height: u32,
    stride: usize,
    pixel_size: usize,
    bgr: bool,
}

pub struct Video {
    frames: Arc<Mutex<Frame>>,
    status: watch::Receiver<State>,
    stop: pw::channel::Sender<()>,
}

impl Video {
    pub fn start(fd: OwnedFd, node: u32, serial: Option<u64>) -> Result<Self> {
        let frames = Arc::new(Mutex::new(Frame::default()));
        let (state, status) = watch::channel(State::Starting);
        let (stop, stopped) = pw::channel::channel();
        let latest = frames.clone();
        thread::Builder::new()
            .name("viredesk-pipewire".into())
            .spawn(move || {
                let result = capture(fd, node, serial, stopped, latest, &state);
                if let Err(error) = result {
                    state.send_replace(State::Failed(format!("{error:#}")));
                }
            })?;
        Ok(Self {
            frames,
            status,
            stop,
        })
    }

    pub async fn ready(&mut self) -> Result<()> {
        self.status
            .wait_for(|state| !matches!(state, State::Starting))
            .await
            .context("The PipeWire capture thread stopped")?;
        self.check()
    }

    pub fn check(&self) -> Result<()> {
        if let State::Failed(error) = &*self.status.borrow() {
            bail!("PipeWire capture failed: {error}");
        }
        ensure!(
            self.status.has_changed().is_ok(),
            "The PipeWire capture thread stopped"
        );
        Ok(())
    }

    pub fn frame(&self) -> Result<Option<RgbImage>> {
        let mut frame = {
            let mut slot = self.frames.lock().unwrap();
            if slot.layout.is_none() {
                return Ok(None);
            }
            std::mem::take(&mut *slot)
        };
        let rgb = to_rgb(frame.layout.take().unwrap(), &frame.bytes)?;
        frame.bytes.clear();
        let mut slot = self.frames.lock().unwrap();
        if slot.layout.is_none() && slot.bytes.capacity() < frame.bytes.capacity() {
            slot.bytes = frame.bytes;
        }
        Ok(Some(rgb))
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        let _ = self.stop.send(());
    }
}

fn capture(
    fd: OwnedFd,
    node: u32,
    serial: Option<u64>,
    stop: pw::channel::Receiver<()>,
    frames: Arc<Mutex<Frame>>,
    state: &watch::Sender<State>,
) -> Result<()> {
    pw::init();
    let main_loop = MainLoopRc::new(None)?;
    let context = ContextRc::new(&main_loop, None)?;
    let core = context.connect_fd_rc(fd, None)?;
    let mut properties = pw::properties::properties! {
        "media.type" => "Video",
        "media.category" => "Capture",
        "media.role" => "Screen",
    };
    if let Some(serial) = serial {
        properties.insert("target.object", serial.to_string());
    }
    let stream = StreamRc::new(core, "VireDesk screen capture", properties)?;
    let state_listener = state.clone();
    let status = state.clone();
    let mut has_frame = false;
    let _stream_listener = stream
        .add_local_listener_with_user_data(None::<VideoInfoRaw>)
        .state_changed(move |_, _, old, new| match new {
            StreamState::Error(error) => {
                state_listener.send_replace(State::Failed(error));
            }
            StreamState::Unconnected if old != StreamState::Unconnected => {
                state_listener.send_replace(State::Failed("The screen stream disconnected".into()));
            }
            _ => {}
        })
        .param_changed(|_, format, id, param| {
            if id != ParamType::Format.as_raw() {
                return;
            }
            *format = param.and_then(|param| {
                let mut video = VideoInfoRaw::default();
                video.parse(param).ok()?;
                Some(video)
            });
        })
        .process(move |stream, format| {
            let Some(mut buffer) = stream.dequeue_buffer() else {
                return;
            };
            let Some(data) = buffer.datas_mut().first_mut() else {
                return;
            };
            let Some(format) = *format else { return };
            let chunk = data.chunk();
            if chunk.flags().contains(ChunkFlags::CORRUPTED) {
                return;
            }
            let (offset, length) = (chunk.offset() as usize, chunk.size() as usize);
            let Some(layout) = layout(format, chunk.stride()) else {
                return;
            };
            let Some(pixels) = data
                .data()
                .and_then(|bytes| bytes.get(offset..offset + length))
            else {
                return;
            };
            if pixels.len() < frame_length(layout) {
                return;
            }
            let mut frame = frames.lock().unwrap();
            frame.layout = Some(layout);
            frame.bytes.clear();
            frame
                .bytes
                .extend_from_slice(&pixels[..frame_length(layout)]);
            if !has_frame {
                status.send_replace(State::Ready);
                has_frame = true;
            }
        })
        .register()?;

    let bytes = video_format()?;
    let param = Pod::from_bytes(&bytes).context("Could not build the PipeWire video format")?;
    stream.connect(
        Direction::Input,
        if serial.is_some() { None } else { Some(node) },
        StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS | StreamFlags::DONT_RECONNECT,
        &mut [param],
    )?;
    let loop_to_quit = main_loop.clone();
    let _stop = stop.attach(main_loop.loop_(), move |()| loop_to_quit.quit());
    main_loop.run();
    Ok(())
}

fn video_format() -> Result<Vec<u8>> {
    let format = pod::object!(
        SpaTypes::ObjectParamFormat,
        ParamType::EnumFormat,
        pod::property!(FormatProperties::MediaType, Id, MediaType::Video),
        pod::property!(FormatProperties::MediaSubtype, Id, MediaSubtype::Raw),
        pod::property!(
            FormatProperties::VideoFormat,
            Choice,
            Enum,
            Id,
            VideoFormat::BGRx,
            VideoFormat::BGRx,
            VideoFormat::RGBx,
            VideoFormat::BGRA,
            VideoFormat::RGBA,
            VideoFormat::BGR,
            VideoFormat::RGB,
        ),
        pod::property!(
            FormatProperties::VideoSize,
            Choice,
            Range,
            Rectangle,
            Rectangle {
                width: 1920,
                height: 1080
            },
            Rectangle {
                width: 1,
                height: 1
            },
            Rectangle {
                width: 8192,
                height: 8192
            }
        ),
        pod::property!(
            FormatProperties::VideoFramerate,
            Choice,
            Range,
            Fraction,
            Fraction { num: 30, denom: 1 },
            Fraction { num: 0, denom: 1 },
            Fraction { num: 144, denom: 1 }
        ),
    );
    let (cursor, _) =
        PodSerializer::serialize(Cursor::new(Vec::new()), &pod::Value::Object(format))?;
    Ok(cursor.into_inner())
}

fn layout(format: VideoInfoRaw, stride: i32) -> Option<Layout> {
    let (pixel_size, bgr) = match format.format() {
        VideoFormat::RGBx | VideoFormat::RGBA => (4, false),
        VideoFormat::BGRx | VideoFormat::BGRA => (4, true),
        VideoFormat::RGB => (3, false),
        VideoFormat::BGR => (3, true),
        _ => return None,
    };
    let Rectangle { width, height } = format.size();
    let row = width as usize * pixel_size;
    let stride = if stride == 0 {
        row
    } else {
        usize::try_from(stride).ok()?
    };
    (width > 0
        && height > 0
        && stride >= row
        && u64::from(width) * u64::from(height) <= 40_000_000
        && stride.checked_mul(height as usize)? <= 192 * 1024 * 1024)
        .then_some(Layout {
            width,
            height,
            stride,
            pixel_size,
            bgr,
        })
}

fn frame_length(layout: Layout) -> usize {
    (layout.height as usize - 1) * layout.stride + layout.width as usize * layout.pixel_size
}

fn to_rgb(layout: Layout, bytes: &[u8]) -> Result<RgbImage> {
    ensure!(
        bytes.len() >= frame_length(layout),
        "Incomplete PipeWire image"
    );
    let row_size = layout.width as usize * layout.pixel_size;
    let mut rgb = Vec::with_capacity(layout.width as usize * layout.height as usize * 3);
    for row in bytes.chunks(layout.stride).take(layout.height as usize) {
        for pixel in row[..row_size].chunks_exact(layout.pixel_size) {
            if layout.bgr {
                rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
            } else {
                rgb.extend_from_slice(&pixel[..3]);
            }
        }
    }
    RgbImage::from_raw(layout.width, layout.height, rgb)
        .context("Invalid PipeWire image dimensions")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_bgrx_with_stride_and_optional_last_row_padding() {
        let layout = Layout {
            width: 1,
            height: 2,
            stride: 8,
            pixel_size: 4,
            bgr: true,
        };
        let bytes = [1, 2, 3, 0, 9, 9, 9, 9, 4, 5, 6, 0];
        let image = to_rgb(layout, &bytes).unwrap();
        assert_eq!(image.as_raw(), &[3, 2, 1, 6, 5, 4]);
        assert!(to_rgb(layout, &bytes[..11]).is_err());
    }
}
