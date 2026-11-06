// Kein Konsolenfenster unter Windows (Release-Build)
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod config;
#[cfg(feature = "demo")]
mod demo;
mod downloader;
mod soundcloud;
mod torbox;
mod trackers;
mod ui;
mod util;
mod webwin;

fn main() -> eframe::Result<()> {
    // Unterprozess: eingebautes RuTracker-Fenster
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|a| a.as_str()) == Some("--rutracker-window") {
        webwin::run(args.get(2).map(|s| s.as_str()).unwrap_or("https://rutracker.org"));
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Debrid Music")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([960.0, 600.0])
            .with_icon(std::sync::Arc::new(ui::theme::app_icon())),
        ..Default::default()
    };
    eframe::run_native("Debrid Music", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
