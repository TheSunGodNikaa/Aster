#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod database;
mod date;
mod document_viewer;
mod invoice_export;
mod logging;
mod notifications;
mod preferences;
mod screens;
mod storage;
mod theme;
mod updater;
mod utils;
mod widgets;

fn app_icon() -> eframe::egui::IconData {
    let image = image::load_from_memory(include_bytes!("../assets/Aster-icon.png"))
        .expect("Aster-icon.png is not a valid image")
        .to_rgba8();
    let (width, height) = image.dimensions();
    eframe::egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    }
}

fn main() -> eframe::Result<()> {
    logging::log_message("INFO", "Starting ASTER Billing");

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(storage::title("ASTER · Select date and financial year"))
            .with_inner_size(app::MAIN_MIN_SIZE)
            .with_maximized(true)
            .with_min_inner_size(app::MAIN_MIN_SIZE)
            .with_icon(app_icon())
            .with_resizable(true),
        ..Default::default()
    };

    eframe::run_native(
        "ASTER Billing",
        options,
        Box::new(|cc| Ok(Box::new(app::AsterApp::new(cc)))),
    )
}
