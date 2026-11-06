use egui::RichText;

use super::theme::*;
use crate::app::{App, Tab};
use crate::torbox::TbTorrent;
use crate::util::{human_size, sanitize_filename};

enum Action {
    DownloadAll(TbTorrent),
    DownloadFile(u64, u64, String, u64),
    CopyLink(u64, Option<u64>),
    Control(u64, &'static str),
    Toggle(u64),
    OpenFolder(String),
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| heading(ui, "TorBox", "Deine Torrents in der TorBox-Cloud – fertige Dateien direkt auf den PC laden."));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("\u{E72C} Aktualisieren").clicked() {
                app.torbox_refresh();
                app.torbox_refresh_user();
            }
            ui.checkbox(&mut app.tb_auto, "Auto-Refresh");
            if app.tb_loading {
                ui.add(egui::Spinner::new().color(TORBOX()));
            }
            if let Some(Ok(u)) = &app.tb_user {
                badge(ui, &format!("{} · {}", u.plan_name(), u.email), TORBOX());
            }
        });
    });

    if app.cfg.torbox_api_key.trim().is_empty() {
        empty_state(ui, "\u{E8D7}", "Kein API-Key", "Trag deinen TorBox-API-Key unter Einstellungen → TorBox ein (torbox.app → Settings → API).");
        ui.vertical_centered(|ui| {
            if accent_button(ui, "Zu den Einstellungen").clicked() {
                app.tab = Tab::Settings;
            }
        });
        return;
    }
    if let Some(e) = &app.tb_error {
        ui.colored_label(RED(), format!("\u{E7BA} {e}"));
    }

    ui.add(egui::TextEdit::singleline(&mut app.tb_filter).hint_text("Filtern …").desired_width(260.0));
    ui.add_space(4.0);

    let filter = app.tb_filter.to_lowercase();
    let list: Vec<&TbTorrent> = app.tb_list.iter().filter(|t| filter.is_empty() || t.name.to_lowercase().contains(&filter)).collect();
    if list.is_empty() && !app.tb_loading {
        empty_state(ui, "\u{E7B8}", "Noch nichts in TorBox", "Such im Tab „Torrent-Suche“ nach Musik und klick auf „\u{E7B8} TorBox“.");
        return;
    }

    let mut actions = Vec::new();
    let download_dir = app.cfg.download_dir.clone();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for t in list {
            let open = app.tb_open.contains(&t.id);
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let ready = t.is_ready();
                    let (icon, color) = if ready { ("\u{E73E}", GREEN()) } else if t.download_state.contains("stalled") { ("\u{E769}", YELLOW()) } else { ("\u{E896}", TORBOX()) };
                    ui.label(RichText::new(icon).size(20.0).color(color));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.add(egui::Label::new(RichText::new(&t.name).strong().size(15.0)).truncate());
                        let mut meta = vec![human_size(t.size), t.state_label(), format!("{} Dateien", t.files.len())];
                        if !ready {
                            meta.push(format!("{}/s", human_size(t.download_speed)));
                            meta.push(format!("{} Seeds", t.seeds));
                            if t.eta > 0 && t.eta < 86_400 * 30 {
                                meta.push(format!("noch {}", crate::util::human_duration_ms(t.eta * 1000)));
                            }
                        }
                        ui.label(RichText::new(meta.join("  ·  ")).size(12.0).color(MUTED()));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button("\u{E712}", |ui| {
                            if ui.button("\u{E71B} ZIP-Link kopieren").clicked() {
                                actions.push(Action::CopyLink(t.id, None));
                                ui.close();
                            }
                            if ui.button("\u{E895} Reannounce").clicked() {
                                actions.push(Action::Control(t.id, "reannounce"));
                                ui.close();
                            }
                            if ui.button(RichText::new("\u{E74D} Aus TorBox löschen").color(RED())).clicked() {
                                actions.push(Action::Control(t.id, "delete"));
                                ui.close();
                            }
                        });
                        if ready {
                            if colored_button(ui, "\u{E896} Auf PC laden", TORBOX()).clicked() {
                                actions.push(Action::DownloadAll(t.clone()));
                            }
                            let folder = download_dir.join(sanitize_filename(&t.name));
                            if folder.exists() && ui.button("\u{E838}").on_hover_text("Ordner öffnen").clicked() {
                                actions.push(Action::OpenFolder(folder.to_string_lossy().into_owned()));
                            }
                        }
                        if !t.files.is_empty() && ui.button(if open { "\u{E70E} Dateien" } else { "\u{E70D} Dateien" }).clicked() {
                            actions.push(Action::Toggle(t.id));
                        }
                    });
                });
                if !t.is_ready() {
                    progress(ui, t.progress as f32, TORBOX(), Some(format!("{:.1} %", t.progress * 100.0)));
                }
                if open {
                    ui.separator();
                    for f in &t.files {
                        ui.horizontal(|ui| {
                            ui.label(muted("\u{E8D6}"));
                            ui.add(egui::Label::new(&f.short_name).truncate());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if t.is_ready() {
                                    if ui.small_button("\u{E71B}").on_hover_text("Link kopieren").clicked() {
                                        actions.push(Action::CopyLink(t.id, Some(f.id)));
                                    }
                                    if ui.small_button("\u{E896}").on_hover_text("Nur diese Datei laden").clicked() {
                                        let rel = if f.name.contains('/') { f.name.clone() } else { format!("{}/{}", t.name, f.short_name) };
                                        actions.push(Action::DownloadFile(t.id, f.id, rel, f.size));
                                    }
                                }
                                ui.label(muted(human_size(f.size)));
                            });
                        });
                    }
                }
            });
            ui.add_space(2.0);
        }
    });

    for a in actions {
        match a {
            Action::DownloadAll(t) => app.torbox_download_all(&t),
            Action::DownloadFile(tid, fid, rel, size) => {
                app.dl.enqueue_torbox(tid, Some(fid), rel, size);
                app.toast("Datei wird geladen", crate::app::ToastKind::Info);
            }
            Action::CopyLink(t, f) => app.torbox_copy_link(t, f),
            Action::Control(id, op) => app.torbox_control(id, op),
            Action::Toggle(id) => {
                if !app.tb_open.remove(&id) {
                    app.tb_open.insert(id);
                }
            }
            Action::OpenFolder(p) => {
                let _ = open::that(p);
            }
        }
    }
}
