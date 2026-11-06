use egui::{CornerRadius, RichText, Vec2};

use super::theme::*;
use crate::app::{App, ScResults};
use crate::soundcloud::{Playlist, SearchKind, Track};
use crate::util::{human_count, human_duration_ms};

enum Action {
    Download(Track),
    DownloadPlaylist(Playlist),
    TogglePlaylist(Playlist),
    UserTracks(u64),
    Open(String),
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    heading(ui, "SoundCloud", "Tracks, Playlists und Alben suchen – oder einfach einen SoundCloud-Link einfügen.");

    let mut do_search = false;
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 440.0).max(200.0);
        do_search |= search_bar(ui, &mut app.sc_query, "Song, Künstler oder soundcloud.com-Link …", w);
        for k in [SearchKind::Tracks, SearchKind::Playlists, SearchKind::Albums, SearchKind::Users] {
            if ui.selectable_label(app.sc_kind == k, k.label()).clicked() {
                app.sc_kind = k;
                do_search = !app.sc_query.trim().is_empty();
            }
        }
        if accent_button(ui, "Suchen").clicked() {
            do_search = true;
        }
    });
    if do_search {
        app.sc_search();
    }
    ui.add_space(6.0);

    if let Some(e) = &app.sc_error {
        egui::Frame::new().fill(RED().gamma_multiply(0.12)).corner_radius(CornerRadius::same(8)).inner_margin(10).show(ui, |ui| {
            ui.colored_label(RED(), format!("\u{E7BA} {e}"));
        });
    }

    let mut actions = Vec::new();
    let has_oauth = !app.cfg.sc_oauth_token.trim().is_empty();

    // Toolbar für Mehrfachauswahl
    if let ScResults::Tracks(tracks) = &app.sc_results {
        if !tracks.is_empty() {
            ui.horizontal(|ui| {
                ui.label(muted(format!("{} Ergebnisse", tracks.len())));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let n = app.sc_selected.len();
                    if ui.add_enabled(n > 0, egui::Button::new(format!("\u{E896} Ausgewählte laden ({n})"))).clicked() {
                        for t in tracks.iter().filter(|t| app.sc_selected.contains(&t.id)) {
                            actions.push(Action::Download(t.clone()));
                        }
                        app.sc_selected.clear();
                    }
                    if ui.button("Alle auswählen").clicked() {
                        if app.sc_selected.len() == tracks.len() {
                            app.sc_selected.clear();
                        } else {
                            app.sc_selected = tracks.iter().map(|t| t.id).collect();
                        }
                    }
                });
            });
        }
    }

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        match &app.sc_results {
            ScResults::None if !app.sc_loading => {
                empty_state(ui, "\u{E753}", "Bereit", "Suche nach einem Song oder füge einen Link zu einem Track, Set oder Profil ein.");
            }
            ScResults::Tracks(tracks) => {
                if tracks.is_empty() && !app.sc_loading {
                    empty_state(ui, "\u{E721}", "Keine Treffer", "Versuch es mit einem anderen Suchbegriff.");
                }
                for t in tracks {
                    let mut sel = app.sc_selected.contains(&t.id);
                    track_row(ui, t, Some(&mut sel), has_oauth, &mut actions, 56.0);
                    if sel {
                        app.sc_selected.insert(t.id);
                    } else {
                        app.sc_selected.remove(&t.id);
                    }
                }
            }
            ScResults::Playlists(pls) => {
                if pls.is_empty() && !app.sc_loading {
                    empty_state(ui, "\u{E721}", "Keine Treffer", "Versuch es mit einem anderen Suchbegriff.");
                }
                for p in pls {
                    let open = app.sc_open_playlist == Some(p.id);
                    let loading = app.sc_loading_playlists.contains(&p.id);
                    playlist_row(ui, p, open, loading, has_oauth, &mut actions);
                }
            }
            ScResults::Users(users) => {
                for u in users {
                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            cover(ui, u.avatar_url.as_ref().map(|a| a.replace("-large.", "-t300x300.")), 48.0);
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&u.username).strong().size(15.5));
                                ui.label(muted(format!(
                                    "{} Follower · {} Tracks",
                                    human_count(u.followers_count.unwrap_or(0)),
                                    u.track_count.unwrap_or(0)
                                )));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("\u{E71B}").on_hover_text("Im Browser öffnen").clicked() {
                                    actions.push(Action::Open(u.permalink_url.clone()));
                                }
                                if accent_button(ui, "Tracks anzeigen").clicked() {
                                    actions.push(Action::UserTracks(u.id));
                                }
                            });
                        });
                    });
                    ui.add_space(2.0);
                }
            }
            _ => {}
        }

        if app.sc_loading {
            ui.vertical_centered(|ui| {
                ui.add_space(20.0);
                ui.add(egui::Spinner::new().size(28.0).color(ACCENT()));
            });
        } else if app.sc_next.is_some() {
            ui.vertical_centered(|ui| {
                ui.add_space(8.0);
                if ui.button("Mehr laden").clicked() {
                    app.sc_load_more();
                }
            });
        }
        ui.add_space(20.0);
    });

    for a in actions {
        match a {
            Action::Download(t) => app.download_track(&t),
            Action::DownloadPlaylist(p) => app.sc_load_playlist(&p, true),
            Action::TogglePlaylist(p) => {
                if app.sc_open_playlist == Some(p.id) {
                    app.sc_open_playlist = None;
                } else {
                    app.sc_open_playlist = Some(p.id);
                    app.sc_load_playlist(&p, false);
                }
            }
            Action::UserTracks(id) => app.sc_user_tracks(id),
            Action::Open(u) => {
                let _ = open::that(u);
            }
        }
    }
}

fn cover(ui: &mut egui::Ui, url: Option<String>, size: f32) {
    match url {
        Some(u) => {
            ui.add(egui::Image::new(u).fit_to_exact_size(Vec2::splat(size)).corner_radius(CornerRadius::same(6)));
        }
        None => {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(6), ACCENT_DIM());
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "\u{E8D6}", egui::FontId::proportional(size * 0.45), ACCENT());
        }
    }
}

fn quality_color(b: &str) -> egui::Color32 {
    match b {
        "Original" => GREEN(),
        "AAC 256" => TORBOX(),
        "AAC 160" => BLUE(),
        "Opus" => BLUE(),
        "Vorschau" => YELLOW(),
        _ => MUTED(),
    }
}

fn track_row(ui: &mut egui::Ui, t: &Track, selected: Option<&mut bool>, has_oauth: bool, actions: &mut Vec<Action>, img: f32) {
    let resp = card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            if let Some(sel) = selected {
                ui.checkbox(sel, "");
            }
            cover(ui, t.artwork("t300x300"), img);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.add(egui::Label::new(RichText::new(&t.title).strong().size(15.0)).truncate());
                ui.label(muted(t.artist()));
                let mut meta = vec![human_duration_ms(if t.full_duration > 0 { t.full_duration } else { t.duration })];
                if let Some(p) = t.playback_count {
                    meta.push(format!("\u{E768} {}", human_count(p)));
                }
                if let Some(l) = t.likes_count {
                    meta.push(format!("\u{EB51} {}", human_count(l)));
                }
                if let Some(g) = t.genre.as_ref().filter(|g| !g.is_empty()) {
                    meta.push(g.clone());
                }
                if let Some(y) = t.year() {
                    meta.push(y.to_string());
                }
                ui.label(RichText::new(meta.join("  ·  ")).size(12.0).color(MUTED()));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("\u{E71B}").on_hover_text("Auf SoundCloud öffnen").clicked() {
                    actions.push(Action::Open(t.permalink_url.clone()));
                }
                if accent_button(ui, "\u{E896} Download").clicked() {
                    actions.push(Action::Download(t.clone()));
                }
                let b = t.quality_badge(has_oauth);
                badge(ui, b, quality_color(b));
            });
        });
    });
    let _ = resp;
    ui.add_space(2.0);
}

fn playlist_row(ui: &mut egui::Ui, p: &Playlist, open: bool, loading: bool, has_oauth: bool, actions: &mut Vec<Action>) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            cover(ui, p.artwork("t300x300"), 72.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    badge(ui, p.kind_label(), TORBOX());
                    ui.add(egui::Label::new(RichText::new(&p.title).strong().size(16.0)).truncate());
                });
                ui.label(muted(format!("von {}", p.user.username)));
                ui.label(RichText::new(format!("{} Tracks · {}", p.track_count, human_duration_ms(p.duration))).size(12.0).color(MUTED()));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("\u{E71B}").clicked() {
                    actions.push(Action::Open(p.permalink_url.clone()));
                }
                if accent_button(ui, format!("\u{E896} Alle laden ({})", p.track_count)).clicked() {
                    actions.push(Action::DownloadPlaylist(p.clone()));
                }
                if ui.button(if open { "\u{E70E} Tracks" } else { "\u{E70D} Tracks" }).clicked() {
                    actions.push(Action::TogglePlaylist(p.clone()));
                }
                if loading {
                    ui.add(egui::Spinner::new().color(ACCENT()));
                }
            });
        });
        if open {
            ui.add_space(6.0);
            ui.separator();
            for (i, t) in p.tracks.iter().enumerate() {
                if t.is_stub() {
                    continue;
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{:>2}", i + 1)).monospace().color(MUTED()));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add(egui::Label::new(RichText::new(&t.title).strong()).truncate());
                        ui.label(RichText::new(format!("{} · {}", t.artist(), human_duration_ms(t.duration))).size(12.0).color(MUTED()));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("\u{E896}").on_hover_text("Nur diesen Track laden").clicked() {
                            actions.push(Action::Download(t.clone()));
                        }
                        let b = t.quality_badge(has_oauth);
                        badge(ui, b, quality_color(b));
                    });
                });
            }
        }
    });
    ui.add_space(2.0);
}
