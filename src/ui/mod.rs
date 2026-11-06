pub mod downloads;
pub mod settings;
pub mod soundcloud;
pub mod theme;
pub mod torbox;
pub mod torrents;
pub mod youtube;

use egui::{Align2, Color32, CornerRadius, Margin, RichText, Sense, Stroke, Vec2};

use crate::app::{App, Tab, ToastKind};
use crate::downloader::JobStatus;
use theme::*;

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    egui::Panel::left("nav")
        .resizable(false)
        .exact_size(220.0)
        .frame(egui::Frame::new().fill(PANEL).inner_margin(Margin::same(14)).stroke(Stroke::new(1.0, BORDER)))
        .show(ui, |ui| nav(app, ui));

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: 24, right: 24, top: 18, bottom: 12 }))
        .show(ui, |ui| match app.tab {
            Tab::SoundCloud => soundcloud::show(app, ui),
            Tab::YouTube => youtube::show(app, ui),
            Tab::Torrents => torrents::show(app, ui),
            Tab::TorBox => torbox::show(app, ui),
            Tab::Downloads => downloads::show(app, ui),
            Tab::Settings => settings::show(app, ui),
        });

    toasts(app, ui.ctx());
}

fn nav(app: &mut App, ui: &mut egui::Ui) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(9), ACCENT);
        let bars = [0.35f32, 0.7, 1.0, 0.6, 0.85];
        for (i, h) in bars.iter().enumerate() {
            let x = rect.left() + 7.0 + i as f32 * 4.6;
            let hh = 20.0 * h;
            p.rect_filled(
                egui::Rect::from_center_size(egui::pos2(x + 1.3, rect.center().y), Vec2::new(2.6, hh)),
                CornerRadius::same(1),
                Color32::WHITE,
            );
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new("Debrid").size(17.0).strong());
            ui.label(RichText::new("Music").size(12.5).color(MUTED));
        });
    });
    ui.add_space(18.0);

    let active_dl = app.dl.jobs.lock().unwrap().iter().filter(|j| !j.status.is_finished()).count();
    let tb_active = app.tb_list.iter().filter(|t| !t.is_ready()).count();

    let items: [(Tab, &str, &str, Option<usize>); 6] = [
        (Tab::SoundCloud, "☁", "SoundCloud", None),
        (Tab::YouTube, "▶", "YouTube", None),
        (Tab::Torrents, "🔍", "Torrent-Suche", None),
        (Tab::TorBox, "📦", "TorBox", (tb_active > 0).then_some(tb_active)),
        (Tab::Downloads, "⬇", "Downloads", (active_dl > 0).then_some(active_dl)),
        (Tab::Settings, "⚙", "Einstellungen", None),
    ];
    for (tab, icon, label, count) in items {
        let selected = app.tab == tab;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
        let hovered = resp.hovered();
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, CornerRadius::same(8), ACCENT.gamma_multiply(0.16));
            p.rect_filled(
                egui::Rect::from_min_size(rect.left_top() + Vec2::new(0.0, 8.0), Vec2::new(3.0, rect.height() - 16.0)),
                CornerRadius::same(2),
                ACCENT,
            );
        } else if hovered {
            p.rect_filled(rect, CornerRadius::same(8), CARD_HOVER);
        }
        let color = if selected { Color32::WHITE } else if hovered { TEXT } else { MUTED };
        p.text(rect.left_center() + Vec2::new(14.0, 0.0), Align2::LEFT_CENTER, icon, egui::FontId::proportional(16.0), if selected { ACCENT } else { color });
        p.text(rect.left_center() + Vec2::new(42.0, 0.0), Align2::LEFT_CENTER, label, egui::FontId::proportional(14.5), color);
        if let Some(n) = count {
            let c = egui::pos2(rect.right() - 18.0, rect.center().y);
            p.circle_filled(c, 10.0, if tab == Tab::TorBox { TORBOX } else { ACCENT });
            p.text(c, Align2::CENTER_CENTER, n.to_string(), egui::FontId::proportional(11.5), Color32::WHITE);
        }
        if resp.clicked() {
            app.tab = tab;
            if tab == Tab::TorBox {
                app.tb_last = None;
            }
        }
        ui.add_space(2.0);
    }

    ui.add_space((ui.available_height() - 176.0).max(8.0));
    {
        // Status-Kärtchen
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(RichText::new("STATUS").size(10.5).color(MUTED).strong());
            match &app.tb_user {
                Some(Ok(u)) => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("●").color(GREEN));
                        ui.label(RichText::new(format!("TorBox {}", u.plan_name())).size(12.5));
                    });
                }
                Some(Err(_)) => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("●").color(RED));
                        ui.label(RichText::new("TorBox: Fehler").size(12.5));
                    });
                }
                None => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("●").color(MUTED));
                        ui.label(RichText::new("TorBox: nicht verbunden").size(12.5));
                    });
                }
            }
            let ff = match &app.ffmpeg {
                Some(Some(_)) => ("●", GREEN, "ffmpeg gefunden"),
                Some(None) => ("●", YELLOW, "ffmpeg fehlt (optional)"),
                None => ("●", MUTED, "ffmpeg wird geprüft…"),
            };
            ui.horizontal(|ui| {
                ui.label(RichText::new(ff.0).color(ff.1));
                ui.label(RichText::new(ff.2).size(12.5));
            });
            let yt = match &app.ytdlp {
                Some(Some(_)) => ("●", GREEN, "yt-dlp bereit"),
                Some(None) => ("●", YELLOW, "yt-dlp fehlt"),
                None => ("●", MUTED, "yt-dlp wird geprüft…"),
            };
            ui.horizontal(|ui| {
                ui.label(RichText::new(yt.0).color(yt.1));
                ui.label(RichText::new(yt.2).size(12.5));
            });
            let gd = match (&app.gd_user, app.gdrive_ready()) {
                (Some(Ok(_)), _) => ("●", GREEN, "Google Drive verbunden"),
                (Some(Err(_)), _) => ("●", RED, "Google Drive: Fehler"),
                (None, true) => ("●", MUTED, "Google Drive wird geprüft…"),
                (None, false) => ("●", MUTED, "Google Drive: nicht verbunden"),
            };
            ui.horizontal(|ui| {
                ui.label(RichText::new(gd.0).color(gd.1));
                ui.label(RichText::new(gd.2).size(12.5));
            });
            let jobs = app.dl.jobs.lock().unwrap();
            let done = jobs.iter().filter(|j| j.status == JobStatus::Done).count();
            ui.horizontal(|ui| {
                ui.label(RichText::new("●").color(BLUE));
                ui.label(RichText::new(format!("{done} Downloads fertig")).size(12.5));
            });
            }
        });
    }
}

fn toasts(app: &App, ctx: &egui::Context) {
    if app.toasts.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::unique("toasts"))
        .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-18.0, -18.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_max_width(380.0);
            for t in &app.toasts {
                let color = match t.kind {
                    ToastKind::Info => BLUE,
                    ToastKind::Success => GREEN,
                    ToastKind::Error => RED,
                };
                egui::Frame::new()
                    .fill(Color32::from_rgb(0x1e, 0x23, 0x30))
                    .stroke(Stroke::new(1.0, color.gamma_multiply(0.7)))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(14, 10))
                    .shadow(egui::epaint::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(120) })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let icon = match t.kind {
                                ToastKind::Info => "ℹ",
                                ToastKind::Success => "✔",
                                ToastKind::Error => "⚠",
                            };
                            ui.label(RichText::new(icon).color(color).size(16.0));
                            ui.add(egui::Label::new(RichText::new(&t.text).size(13.5)).wrap());
                        });
                    });
                ui.add_space(6.0);
            }
        });
}
