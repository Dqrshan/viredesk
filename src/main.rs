#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod clipboard;
mod desktop;
mod hotkeys;
mod protocol;
mod session;
mod ui;
mod update;

fn main() -> eframe::Result {
    env_logger::init();
    let icon = image::load_from_memory(include_bytes!("../packaging/viredesk.png"))
        .expect("embedded icon")
        .into_rgba8();
    let icon = eframe::egui::IconData {
        width: icon.width(),
        height: icon.height(),
        rgba: icon.into_raw(),
    };
    #[allow(unused_mut)]
    let mut size = [1100.0, 720.0];
    #[cfg(debug_assertions)]
    if let Ok(preview) = std::env::var("VIREDESK_PREVIEW_SIZE")
        && let Some((w, h)) = preview.split_once('x')
        && let (Ok(w), Ok(h)) = (w.parse(), h.parse())
    {
        size = [w, h];
    }
    eframe::run_native(
        "VireDesk",
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_icon(icon)
                .with_app_id("viredesk")
                .with_inner_size(size)
                .with_min_inner_size([420.0, 460.0]),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(ui::App::new(cc)))),
    )
}
