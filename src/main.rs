// Kein Konsolenfenster unter Windows (Release-Build)
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod config;
#[cfg(feature = "demo")]
mod demo;
mod downloader;
mod gdrive;
mod soundcloud;
mod torbox;
mod trackers;
mod ui;
mod util;
mod webwin;
mod youtube;

fn main() -> eframe::Result<()> {
    // Unterprozess: eingebautes RuTracker-Fenster
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|a| a.as_str()) == Some("--rutracker-window") {
        webwin::run(args.get(2).map(|s| s.as_str()).unwrap_or("https://rutracker.org"));
        return Ok(());
    }
    // Unterprozess: Anmeldefenster (Google Drive)
    if args.get(1).map(|a| a.as_str()) == Some("--web-window") {
        if let Some(url) = args.get(2) {
            webwin::run_plain(url, args.get(3).map(|s| s.as_str()).unwrap_or("Debrid Downloader"));
        }
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Debrid Downloader")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([960.0, 600.0])
            // Icon gleich im gespeicherten Theme, damit die Taskleiste nicht erst blau aufblitzt
            .with_icon(std::sync::Arc::new(ui::theme::app_icon_for(&ui::theme::palette_for(config::Settings::load().theme)))),
        ..Default::default()
    };
    eframe::run_native("Debrid Downloader", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
