use egui::RichText;

use super::theme::*;
use crate::app::App;
use crate::downloader::{Job, JobKind, JobStatus};
use crate::util::human_size;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let jobs: Vec<Job> = app.dl.jobs.lock().unwrap().clone();
    ui.horizontal(|ui| {
        ui.vertical(|ui| heading(ui, "Downloads", &format!("Gespeichert in: {}", app.cfg.download_dir.display())));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("🧹 Fertige entfernen").clicked() {
                app.dl.clear_finished();
            }
            if ui.button("📂 Ordner öffnen").clicked() {
                let _ = std::fs::create_dir_all(&app.cfg.download_dir);
                let _ = open::that(&app.cfg.download_dir);
            }
            let failed: Vec<u64> = jobs.iter().filter(|j| matches!(j.status, JobStatus::Failed(_))).map(|j| j.id).collect();
            if !failed.is_empty() && ui.button(format!("⟳ Fehlgeschlagene wiederholen ({})", failed.len())).clicked() {
                for id in failed {
                    app.dl.retry(id);
                }
            }
        });
    });

    if jobs.is_empty() {
        empty_state(ui, "⬇", "Keine Downloads", "SoundCloud-Tracks und TorBox-Dateien erscheinen hier.");
        return;
    }

    let active = jobs.iter().filter(|j| !j.status.is_finished()).count();
    let done = jobs.iter().filter(|j| j.status == JobStatus::Done).count();
    let failed = jobs.iter().filter(|j| matches!(j.status, JobStatus::Failed(_))).count();
    ui.horizontal(|ui| {
        badge(ui, &format!("{active} aktiv"), ACCENT);
        badge(ui, &format!("{done} fertig"), GREEN);
        if failed > 0 {
            badge(ui, &format!("{failed} fehlgeschlagen"), RED);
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
                        JobStatus::Done => ("✔", GREEN),
                        JobStatus::Skipped => ("↷", BLUE),
                        JobStatus::Failed(_) => ("⚠", RED),
                        JobStatus::Cancelled => ("✖", MUTED),
                        JobStatus::Queued => ("⏳", MUTED),
                        _ => ("⬇", ACCENT),
                    };
                    ui.label(RichText::new(icon).size(18.0).color(color));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.horizontal(|ui| {
                            let src = match j.kind {
                                JobKind::SoundCloud { .. } => ("SoundCloud", ACCENT),
                                JobKind::TorBox { .. } => ("TorBox", TORBOX),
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
                            JobStatus::Processing => "Tags & Konvertierung …".into(),
                            JobStatus::Done => "Fertig".into(),
                            JobStatus::Skipped => "Übersprungen".into(),
                            JobStatus::Failed(e) => format!("Fehler: {e}"),
                            JobStatus::Cancelled => "Abgebrochen".into(),
                        };
                        meta.push(status);
                        ui.add(egui::Label::new(RichText::new(meta.join("  ·  ")).size(12.0).color(MUTED)).truncate());
                        if let Some(n) = &j.note {
                            ui.label(RichText::new(n).size(11.5).color(YELLOW));
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !j.status.is_finished() {
                            if ui.button("✖").on_hover_text("Abbrechen").clicked() {
                                cancel.push(j.id);
                            }
                        } else if matches!(j.status, JobStatus::Failed(_) | JobStatus::Cancelled) {
                            if ui.button("⟳").on_hover_text("Erneut versuchen").clicked() {
                                retry.push(j.id);
                            }
                        } else if let Some(p) = &j.path {
                            if ui.button("📂").on_hover_text("Im Ordner zeigen").clicked() {
                                if let Some(dir) = p.parent() {
                                    let _ = open::that(dir);
                                }
                            }
                            if ui.button("▶").on_hover_text("Abspielen").clicked() {
                                let _ = open::that(p);
                            }
                        }
                    });
                });
                if matches!(j.status, JobStatus::Downloading | JobStatus::Processing | JobStatus::Preparing) {
                    let frac = if j.status == JobStatus::Processing { 1.0 } else { j.progress };
                    let c = if matches!(j.kind, JobKind::TorBox { .. }) { TORBOX } else { ACCENT };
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
}
