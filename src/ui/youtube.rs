use egui::{CornerRadius, RichText, Vec2};

use super::theme::*;
use crate::app::{App, Tab};
use crate::config::YtMode;
use crate::util::human_count;
use crate::youtube::YtEntry;

enum Action {
    Download(YtEntry),
    DownloadMany(Vec<YtEntry>),
    Open(String),
}

fn duration(secs: f64) -> String {
    crate::util::human_duration_ms((secs * 1000.0) as u64)
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    heading(ui, "YouTube", "Videos und Musik suchen – oder einen YouTube-Link (Video, Playlist, Kanal) einfügen.");

    // Hinweis, wenn yt-dlp fehlt
    if let Some(None) = &app.ytdlp {
        egui::Frame::new().fill(YELLOW().gamma_multiply(0.12)).corner_radius(CornerRadius::same(8)).inner_margin(12).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("\u{E7BA} yt-dlp ist nicht installiert – das braucht der YouTube-Download.").color(YELLOW()));
                if app.ytdlp_busy {
                    ui.add(egui::Spinner::new().color(ACCENT()));
                    ui.label(muted("wird geladen …"));
                } else if accent_button(ui, "Jetzt installieren").clicked() {
                    app.install_ytdlp();
                }
            });
        });
        ui.add_space(6.0);
    }

    // Video braucht ffmpeg
    if app.cfg.yt_mode == YtMode::Video && matches!(app.ffmpeg, Some(None)) {
        egui::Frame::new().fill(YELLOW().gamma_multiply(0.12)).corner_radius(CornerRadius::same(8)).inner_margin(12).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("\u{E7BA} Für Videos wird ffmpeg gebraucht (YouTube liefert Bild und Ton getrennt).").color(YELLOW()));
                let mut actions = Vec::new();
                super::settings::ffmpeg_install_button(app.ffmpeg_install, ui, &mut actions);
                if !actions.is_empty() {
                    app.install_ffmpeg();
                }
            });
        });
        ui.add_space(6.0);
    }

    let mut do_search = false;
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 330.0).max(200.0);
        do_search |= search_bar(ui, &mut app.yt_query, "Song, Video, Kanal oder youtube.com-Link …", w);
        let mut changed = false;
        for m in [YtMode::Audio, YtMode::Video] {
            changed |= ui.selectable_value(&mut app.cfg.yt_mode, m, m.label()).changed();
        }
        if changed {
            app.mark_cfg_dirty();
        }
        if accent_button(ui, "Suchen").clicked() {
            do_search = true;
        }
    });
    ui.horizontal(|ui| {
        let what = match app.cfg.yt_mode {
            YtMode::Audio => match app.cfg.yt_audio_convert {
                crate::config::ConvertTarget::Mp3 => "Audio als MP3 320".to_string(),
                crate::config::ConvertTarget::Keep => "Audio in Originalqualität (Opus/M4A)".to_string(),
            },
            YtMode::Video => format!(
                "Video bis {}{}",
                crate::config::yt_height_label(app.cfg.yt_video_height),
                if app.cfg.yt_video_compat { " · MP4 (H.264)" } else { " · beste Codecs (MKV)" }
            ),
        };
        ui.label(RichText::new(format!("Lädt: {what}")).size(12.0).color(MUTED()));
        if ui.small_button("ändern").clicked() {
            app.tab = Tab::Settings;
        }
    });
    if do_search {
        app.yt_search();
    }
    ui.add_space(6.0);

    if let Some(e) = &app.yt_error {
        egui::Frame::new().fill(RED().gamma_multiply(0.12)).corner_radius(CornerRadius::same(8)).inner_margin(10).show(ui, |ui| {
            ui.colored_label(RED(), format!("\u{E7BA} {e}"));
        });
    }

    let mut actions = Vec::new();

    if !app.yt_results.is_empty() {
        ui.horizontal(|ui| {
            match &app.yt_playlist {
                Some(t) => {
                    badge(ui, "Playlist", YOUTUBE());
                    ui.label(RichText::new(t).strong());
                    ui.label(muted(format!("· {} Videos", app.yt_results.len())));
                }
                None => {
                    ui.label(muted(format!("{} Ergebnisse", app.yt_results.len())));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.yt_playlist.is_some() && colored_button(ui, "\u{E896} Ganze Playlist laden", YOUTUBE()).clicked() {
                    actions.push(Action::DownloadMany(app.yt_results.clone()));
                }
                let n = app.yt_selected.len();
                if ui.add_enabled(n > 0, egui::Button::new(format!("\u{E896} Ausgewählte laden ({n})"))).clicked() {
                    let sel: Vec<YtEntry> = app.yt_results.iter().filter(|e| app.yt_selected.contains(&e.id)).cloned().collect();
                    actions.push(Action::DownloadMany(sel));
                    app.yt_selected.clear();
                }
                if ui.button("Alle auswählen").clicked() {
                    if app.yt_selected.len() == app.yt_results.len() {
                        app.yt_selected.clear();
                    } else {
                        app.yt_selected = app.yt_results.iter().map(|e| e.id.clone()).collect();
                    }
                }
            });
        });
    }

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if app.yt_results.is_empty() && !app.yt_loading && app.yt_error.is_none() {
            if app.yt_gen == 0 {
                empty_state(ui, "\u{E768}", "Bereit", "Suche nach einem Song oder Video – oder füge einen Link ein.");
            } else {
                empty_state(ui, "\u{E721}", "Keine Treffer", "Versuch es mit einem anderen Suchbegriff.");
            }
        }
        for e in &app.yt_results {
            let mut sel = app.yt_selected.contains(&e.id);
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.checkbox(&mut sel, "");
                    ui.add(egui::Image::new(e.thumbnail()).fit_to_exact_size(Vec2::new(96.0, 54.0)).corner_radius(CornerRadius::same(6)));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.set_max_width((ui.available_width() - 150.0).max(120.0));
                        ui.add(egui::Label::new(RichText::new(&e.title).strong().size(15.0)).truncate());
                        let mut meta = Vec::new();
                        if !e.channel.is_empty() {
                            meta.push(e.channel.clone());
                        }
                        if let Some(d) = e.duration {
                            meta.push(duration(d));
                        }
                        if let Some(v) = e.views {
                            meta.push(format!("{} Aufrufe", human_count(v)));
                        }
                        ui.label(muted(meta.join("  ·  ")));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if colored_button(ui, "\u{E896} Laden", YOUTUBE()).clicked() {
                            actions.push(Action::Download(e.clone()));
                        }
                        if ui.button("\u{E71B}").on_hover_text("Im Browser öffnen").clicked() {
                            actions.push(Action::Open(e.url.clone()));
                        }
                    });
                });
            });
            if sel {
                app.yt_selected.insert(e.id.clone());
            } else {
                app.yt_selected.remove(&e.id);
            }
            ui.add_space(2.0);
        }
        if app.yt_loading {
            ui.vertical_centered(|ui| {
                ui.add_space(20.0);
                ui.add(egui::Spinner::new().size(28.0).color(YOUTUBE()));
            });
        }
        ui.add_space(20.0);
    });

    for a in actions {
        match a {
            Action::Download(e) => app.yt_download(&e),
            Action::DownloadMany(v) => app.yt_download_many(v),
            Action::Open(u) => {
                let _ = open::that(u);
            }
        }
    }
}
