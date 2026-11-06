use egui::{RichText, Vec2};
use egui_extras::{Column, TableBuilder};

use super::theme::*;
use crate::app::{App, SortCol, Tab};
use crate::trackers::{enabled_sources, Category, TorrentLink, TorrentResult};
use crate::util::human_size;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    heading(ui, "Torrent-Suche", "Alben & Musik auf allen verbundenen Trackern suchen und mit einem Klick an TorBox schicken.");

    let sources = enabled_sources(&app.cfg);
    let mut do_search = false;
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 290.0).max(200.0);
        do_search |= search_bar(ui, &mut app.t_query, "Künstler, Album, Song …", w);
        egui::ComboBox::from_id_salt("cat")
            .selected_text(app.t_category.label())
            .width(150.0)
            .show_ui(ui, |ui| {
                for c in [Category::Music, Category::Lossless, Category::Mp3, Category::All] {
                    ui.selectable_value(&mut app.t_category, c, c.label());
                }
            });
        if accent_button(ui, "Suchen").clicked() {
            do_search = true;
        }
    });

    // Tracker-Chips
    ui.horizontal_wrapped(|ui| {
        ui.label(muted("Tracker:"));
        if sources.is_empty() {
            ui.label(RichText::new("keine aktiv").color(YELLOW()));
            if ui.link("→ Einstellungen").clicked() {
                app.tab = Tab::Settings;
            }
        }
        for s in &sources {
            let mut on = !app.t_disabled.contains(&s.id);
            if ui.toggle_value(&mut on, &s.name).changed() {
                if on {
                    app.t_disabled.remove(&s.id);
                } else {
                    app.t_disabled.insert(s.id.clone());
                }
            }
        }
        ui.separator();
        ui.add(egui::TextEdit::singleline(&mut app.t_filter).hint_text("Ergebnisse filtern (z.B. FLAC)").desired_width(200.0));
    });
    if do_search {
        app.torrent_search();
    }

    for e in &app.t_errors {
        ui.colored_label(RED(), format!("\u{E7BA} {e}"));
    }
    if app.t_pending > 0 {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().color(ACCENT()));
            ui.label(muted(format!("Suche läuft … ({} Tracker ausstehend)", app.t_pending)));
        });
    }

    let filter = app.t_filter.to_lowercase();
    let words: Vec<&str> = filter.split_whitespace().collect();
    let rows: Vec<TorrentResult> = app
        .t_results
        .iter()
        .filter(|r| {
            let hay = format!("{} {} {}", r.title, r.category, r.tracker).to_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .cloned()
        .collect();

    if rows.is_empty() {
        if app.t_pending == 0 {
            if app.t_searched {
                empty_state(ui, "\u{E721}", "Keine Treffer", "Anderen Suchbegriff oder Kategorie „Alle“ probieren.");
            } else {
                empty_state(ui, "\u{E71B}", "Torrent-Suche", "Ergebnisse von RuTracker, The Pirate Bay, Jackett, Prowlarr & Torznab erscheinen hier.");
            }
        }
        magnet_box(app, ui);
        return;
    }

    ui.add_space(4.0);
    ui.label(muted(format!("{} Ergebnisse", rows.len())));

    let mut sort_click: Option<SortCol> = None;
    let mut send: Option<TorrentResult> = None;
    let avail = ui.available_height() - 60.0;

    section_frame().inner_margin(6).show(ui, |ui| {
        let header = |ui: &mut egui::Ui, label: &str, col: SortCol, cur: SortCol, desc: bool, out: &mut Option<SortCol>| {
            let arrow = if col == cur { if desc { " \u{E96E}" } else { " \u{E96D}" } } else { "" };
            if ui.add(egui::Button::new(RichText::new(format!("{label}{arrow}")).strong()).frame(false)).clicked() {
                *out = Some(col);
            }
        };
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .min_scrolled_height(200.0)
            .max_scroll_height(avail.max(200.0))
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::remainder().at_least(260.0).clip(true))
            .column(Column::initial(150.0).at_least(80.0).clip(true))
            .column(Column::initial(80.0))
            .column(Column::initial(56.0))
            .column(Column::initial(48.0))
            .column(Column::initial(92.0))
            .column(Column::initial(150.0))
            .header(30.0, |mut h| {
                let (cur, desc) = (app.t_sort, app.t_sort_desc);
                h.col(|ui| header(ui, "Titel", SortCol::Title, cur, desc, &mut sort_click));
                h.col(|ui| header(ui, "Tracker", SortCol::Tracker, cur, desc, &mut sort_click));
                h.col(|ui| header(ui, "Größe", SortCol::Size, cur, desc, &mut sort_click));
                h.col(|ui| header(ui, "Seeds", SortCol::Seeders, cur, desc, &mut sort_click));
                h.col(|ui| {
                    ui.label(RichText::new("Leech").strong());
                });
                h.col(|ui| header(ui, "Datum", SortCol::Date, cur, desc, &mut sort_click));
                h.col(|ui| {
                    ui.label(RichText::new("Aktion").strong());
                });
            })
            .body(|body| {
                body.rows(44.0, rows.len(), |mut row| {
                    let r = &rows[row.index()];
                    let key = App::result_key(r);
                    let cached = r.info_hash.as_ref().is_some_and(|h| app.t_cached.contains(h));
                    row.col(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            let l = ui.add(egui::Label::new(RichText::new(&r.title).strong()).truncate().sense(egui::Sense::click()));
                            if l.clicked() {
                                if let Some(u) = &r.details_url {
                                    let _ = open::that(u);
                                }
                            }
                            l.on_hover_text(format!("{}\n\nKlicken öffnet die Detailseite", r.title));
                            ui.horizontal(|ui| {
                                if cached {
                                    badge(ui, "\u{E945} Sofort verfügbar", GREEN());
                                }
                                if !r.category.is_empty() {
                                    ui.add(egui::Label::new(RichText::new(&r.category).size(11.5).color(MUTED())).truncate());
                                }
                            });
                        });
                    });
                    row.col(|ui| {
                        ui.add(egui::Label::new(RichText::new(&r.tracker).size(13.0).color(MUTED())).truncate());
                    });
                    row.col(|ui| {
                        ui.label(human_size(r.size));
                    });
                    row.col(|ui| {
                        let s = r.seeders.unwrap_or(0);
                        let c = if s >= 10 { GREEN() } else if s > 0 { YELLOW() } else { RED() };
                        ui.label(RichText::new(r.seeders.map(|s| s.to_string()).unwrap_or("–".into())).color(c).strong());
                    });
                    row.col(|ui| {
                        ui.label(muted(r.leechers.map(|s| s.to_string()).unwrap_or("–".into())));
                    });
                    row.col(|ui| {
                        ui.label(muted(&r.date));
                    });
                    row.col(|ui| {
                        if app.t_adding.contains(&key) {
                            ui.add(egui::Spinner::new().color(TORBOX()));
                            ui.label(muted("Sende …"));
                        } else if app.t_added.contains(&key) {
                            ui.label(RichText::new("\u{E73E} In TorBox").color(GREEN()));
                        } else if colored_button(ui, "\u{E7B8} TorBox", TORBOX()).on_hover_text("Mit einem Klick an TorBox senden").clicked() {
                            send = Some(r.clone());
                        }
                        if let TorrentLink::Magnet(m) = &r.link {
                            if ui.small_button("Magnet").on_hover_text("Magnet-Link kopieren").clicked() {
                                ui.ctx().copy_text(m.clone());
                            }
                        }
                    });
                });
            });
    });

    magnet_box(app, ui);

    if let Some(c) = sort_click {
        if app.t_sort == c {
            app.t_sort_desc = !app.t_sort_desc;
        } else {
            app.t_sort = c;
            app.t_sort_desc = !matches!(c, SortCol::Title | SortCol::Tracker);
        }
        app.sort_torrents();
    }
    if let Some(r) = send {
        app.send_to_torbox(&r);
    }
}

/// Manuelles Einfügen eines Magnet-Links.
fn magnet_box(app: &mut App, ui: &mut egui::Ui) {
    let id = egui::Id::unique("manual_magnet");
    let mut text: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(muted("Magnet-Link direkt:"));
        ui.add(egui::TextEdit::singleline(&mut text).hint_text("magnet:?xt=urn:btih:…").desired_width((ui.available_width() - 150.0).max(150.0)));
        let ok = text.trim().starts_with("magnet:?");
        if ui.add_enabled(ok, egui::Button::new("\u{E7B8} An TorBox").min_size(Vec2::new(120.0, 0.0))).clicked() {
            if app.cfg.torbox_api_key.trim().is_empty() {
                app.toast("Bitte zuerst den TorBox-API-Key eintragen", crate::app::ToastKind::Error);
            } else {
                app.add_magnet(text.trim().to_string());
                text.clear();
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, text));
}
