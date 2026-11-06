use egui::RichText;

use super::theme::*;
use crate::app::App;
use crate::downloader::{Job, JobKind, JobStatus};
use crate::util::human_size;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let jobs: Vec<Job> = app.dl.jobs.lock().unwrap().clone();
    let drive = app.gdrive_ready();
    let mut upload: Vec<std::path::PathBuf> = Vec::new();
    ui.horizontal(|ui| {
        ui.vertical(|ui| heading(ui, "Downloads", &format!("Gespeichert in: {}", app.cfg.download_dir.display())));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("\u{EA99} Fertige entfernen").clicked() {
                app.dl.clear_finished();
            }
            if drive {
                if ui.button("\u{E898} Ordner zu Drive …").on_hover_text("Ganzen Ordner (mit Unterordnern) hochladen").clicked() {
                    if let Some(p) = rfd::FileDialog::new().set_directory(&app.cfg.download_dir).pick_folder() {
                        upload.push(p);
                    }
                }
                if ui.button("\u{E898} Dateien zu Drive …").clicked() {
                    if let Some(files) = rfd::FileDialog::new().set_directory(&app.cfg.download_dir).pick_files() {
                        upload.extend(files);
                    }
                }
            }
            if ui.button("\u{E838} Ordner öffnen").clicked() {
                let _ = std::fs::create_dir_all(&app.cfg.download_dir);
                let _ = open::that(&app.cfg.download_dir);
            }
            let failed: Vec<u64> = jobs.iter().filter(|j| matches!(j.status, JobStatus::Failed(_))).map(|j| j.id).collect();
            if !failed.is_empty() && ui.button(format!("\u{E72C} Fehlgeschlagene wiederholen ({})", failed.len())).clicked() {
                for id in failed {
                    app.dl.retry(id);
                }
            }
        });
    });

    if jobs.is_empty() {
        empty_state(ui, "\u{E896}", "Keine Downloads", "SoundCloud-Tracks, YouTube-Videos, TorBox-Dateien und Drive-Uploads erscheinen hier.");
        if !upload.is_empty() {
            app.upload_paths(upload);
        }
        return;
    }

    let active = jobs.iter().filter(|j| !j.status.is_finished()).count();
    let done = jobs.iter().filter(|j| j.status == JobStatus::Done).count();
    let failed = jobs.iter().filter(|j| matches!(j.status, JobStatus::Failed(_))).count();
    ui.horizontal(|ui| {
        badge(ui, &format!("{active} aktiv"), ACCENT());
        badge(ui, &format!("{done} fertig"), GREEN());
        if failed > 0 {
            badge(ui, &format!("{failed} fehlgeschlagen"), RED());
        }
    });
    ui.add_space(4.0);

    let mut cancel = Vec::new();
    let mut retry = Vec::new();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        // Aktive zuerst, dann neueste
        let mut sorted = jobs.clone();
        sorted.sort_by_key(|j| (j.status.is_finished(), std::cmp::Reverse(j.id)));
        for j in &sorted {
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (icon, color) = match &j.status {
                        JobStatus::Done => ("\u{E73E}", GREEN()),
                        JobStatus::Skipped => ("\u{E7A6}", BLUE()),
                        JobStatus::Failed(_) => ("\u{E7BA}", RED()),
                        JobStatus::Cancelled => ("\u{E711}", MUTED()),
                        JobStatus::Queued => ("\u{E823}", MUTED()),
                        _ => ("\u{E896}", ACCENT()),
                    };
                    ui.label(RichText::new(icon).size(18.0).color(color));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.horizontal(|ui| {
                            let src = match j.kind {
                                JobKind::SoundCloud { .. } => ("SoundCloud", SOUNDCLOUD()),
                                JobKind::TorBox { .. } => ("TorBox", TORBOX()),
                                JobKind::YouTube { .. } => ("YouTube", YOUTUBE()),
                                JobKind::GDrive { .. } => ("Drive \u{E898}", GDRIVE()),
                            };
                            badge(ui, src.0, src.1);
                            ui.add(egui::Label::new(RichText::new(&j.title).strong()).truncate());
                        });
                        let mut meta = vec![j.subtitle.clone()];
                        if !j.quality.is_empty() {
                            meta.push(j.quality.clone());
                        }
                        let status = match &j.status {
                            JobStatus::Queued => "Wartet".to_string(),
                            JobStatus::Preparing => "Vorbereiten …".into(),
                            JobStatus::Downloading => {
                                if j.bytes_total > 0 {
                                    format!("{} / {}", human_size(j.bytes_done), human_size(j.bytes_total))
                                } else {
                                    format!("{} geladen", human_size(j.bytes_done))
                                }
                            }
                            JobStatus::Uploading => {
                                if j.bytes_total > 0 {
                                    format!("Hochladen {} / {}", human_size(j.bytes_done), human_size(j.bytes_total))
                                } else {
                                    "Hochladen …".into()
                                }
                            }
                            JobStatus::Processing => "Tags & Konvertierung …".into(),
                            JobStatus::Done if matches!(j.kind, JobKind::GDrive { .. }) => "In Google Drive gespeichert".into(),
                            JobStatus::Done => "Fertig".into(),
                            JobStatus::Skipped => "Übersprungen".into(),
                            JobStatus::Failed(e) => format!("Fehler: {e}"),
                            JobStatus::Cancelled => "Abgebrochen".into(),
                        };
                        meta.push(status);
                        ui.add(egui::Label::new(RichText::new(meta.join("  ·  ")).size(12.0).color(MUTED())).truncate());
                        if let Some(n) = &j.note {
                            ui.label(RichText::new(n).size(11.5).color(YELLOW()));
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !j.status.is_finished() {
                            if ui.button("\u{E711}").on_hover_text("Abbrechen").clicked() {
                                cancel.push(j.id);
                            }
                        } else if matches!(j.status, JobStatus::Failed(_) | JobStatus::Cancelled) {
                            if ui.button("\u{E72C}").on_hover_text("Erneut versuchen").clicked() {
                                retry.push(j.id);
                            }
                        } else if let Some(p) = &j.path {
                            if drive
                                && j.status == JobStatus::Done
                                && !matches!(j.kind, JobKind::GDrive { .. })
                                && ui.button("\u{E898}").on_hover_text("Zu Google Drive hochladen").clicked()
                            {
                                upload.push(p.clone());
                            }
                            if ui.button("\u{E838}").on_hover_text("Im Ordner zeigen").clicked() {
                                if let Some(dir) = p.parent() {
                                    let _ = open::that(dir);
                                }
                            }
                            if ui.button("\u{E768}").on_hover_text("Abspielen").clicked() {
                                let _ = open::that(p);
                            }
                        }
                    });
                });
                if matches!(j.status, JobStatus::Downloading | JobStatus::Uploading | JobStatus::Processing | JobStatus::Preparing) {
                    let frac = if j.status == JobStatus::Processing { 1.0 } else { j.progress };
                    let c = match j.kind {
                        JobKind::TorBox { .. } => TORBOX(),
                        JobKind::YouTube { .. } => YOUTUBE(),
                        JobKind::GDrive { .. } => GDRIVE(),
                        JobKind::SoundCloud { .. } => SOUNDCLOUD(),
                    };
                    progress(ui, frac, c, Some(format!("{:.0} %", frac * 100.0)));
                }
            });
            ui.add_space(2.0);
        }
    });
    for id in cancel {
        app.dl.cancel(id);
    }
    for id in retry {
        app.dl.retry(id);
    }
    if !upload.is_empty() {
        app.upload_paths(upload);
    }
}
