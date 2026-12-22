#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod desktop;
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
    eframe::run_native(
        "VireDesk",
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_icon(icon)
                .with_app_id("viredesk")
                .with_inner_size([1100.0, 720.0])
                .with_min_inner_size([480.0, 480.0]),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(ui::App::new(cc)))),
    )
}
