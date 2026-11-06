use egui::RichText;

use super::theme::*;
use crate::app::{App, Msg, ToastKind};
use crate::config::{ConvertTarget, FormatPreference, SeedMode, TorznabFeed};

fn row(ui: &mut egui::Ui, label: &str, hint: &str, add: impl FnOnce(&mut egui::Ui) -> bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(210.0, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(210.0);
            ui.label(RichText::new(label).strong());
        });
        ui.vertical(|ui| {
            changed = add(ui);
            if !hint.is_empty() {
                ui.label(RichText::new(hint).size(11.5).color(MUTED));
            }
        });
    });
    ui.add_space(4.0);
    changed
}

fn text(ui: &mut egui::Ui, v: &mut String, hint: &str, password: bool) -> bool {
    ui.add(egui::TextEdit::singleline(v).hint_text(hint).password(password).desired_width(420.0)).changed()
}

fn section(ui: &mut egui::Ui, title: &str, icon: &str, add: impl FnOnce(&mut egui::Ui)) {
    section_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(format!("{icon}  {title}")).size(17.0).strong());
        ui.add_space(8.0);
        add(ui);
    });
    ui.add_space(12.0);
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    heading(ui, "Einstellungen", "Änderungen werden automatisch gespeichert.");
    let mut changed = false;
    let mut actions: Vec<&'static str> = Vec::new();

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let c = &mut app.cfg;

        section(ui, "Allgemein", "⚙", |ui| {
            changed |= row(ui, "Download-Ordner", "", |ui| {
                let mut ch = false;
                ui.horizontal(|ui| {
                    let mut s = c.download_dir.to_string_lossy().into_owned();
                    if ui.add(egui::TextEdit::singleline(&mut s).desired_width(330.0)).changed() {
                        c.download_dir = s.into();
                        ch = true;
                    }
                    if ui.button("Durchsuchen …").clicked() {
                        if let Some(p) = rfd::FileDialog::new().set_directory(&c.download_dir).pick_folder() {
                            c.download_dir = p;
                            ch = true;
                        }
                    }
                });
                ch
            });
            changed |= row(ui, "Parallele Downloads", "", |ui| ui.add(egui::Slider::new(&mut c.parallel_downloads, 1..=8)).changed());
            changed |= row(ui, "Dateiname", "Platzhalter: {artist} {title} {user} {year} {playlist} {nr} {id}", |ui| {
                text(ui, &mut c.filename_template, "{artist} - {title}", false)
            });
            changed |= row(ui, "ffmpeg", "Optional – für sauberes M4A/Opus und MP3-Umwandlung. Pfad zur ffmpeg.exe oder „ffmpeg“, wenn im PATH (winget install ffmpeg).", |ui| {
                let mut ch = false;
                ui.horizontal(|ui| {
                    ch = ui.add(egui::TextEdit::singleline(&mut c.ffmpeg_path).desired_width(330.0)).changed();
                    if ui.button("Prüfen").clicked() {
                        actions.push("ffmpeg");
                    }
                });
                ch
            });
            match &app.ffmpeg {
                Some(Some(p)) => {
                    ui.label(RichText::new(format!("✔ ffmpeg gefunden: {}", p.display())).color(GREEN));
                }
                Some(None) => {
                    ui.label(RichText::new("⚠ ffmpeg nicht gefunden – Downloads funktionieren trotzdem").color(YELLOW));
                }
                None => {}
            }
        });

        section(ui, "SoundCloud", "☁", |ui| {
            changed |= row(ui, "Qualität", "„Beste“ = Original-Datei (falls freigegeben) › AAC 256 (Go+) › AAC 160 › Opus › MP3 128", |ui| {
                let mut ch = false;
                egui::ComboBox::from_id_salt("fmt").selected_text(c.sc_format.label()).width(260.0).show_ui(ui, |ui| {
                    for f in [FormatPreference::Best, FormatPreference::PreferMp3, FormatPreference::PreferOpus] {
                        ch |= ui.selectable_value(&mut c.sc_format, f, f.label()).changed();
                    }
                });
                ch
            });
            changed |= row(ui, "Original-Dateien", "", |ui| ui.checkbox(&mut c.sc_use_original, "Original-Upload laden, wenn der Künstler Downloads erlaubt (WAV/FLAC/MP3 320)").changed());
            changed |= row(ui, "Umwandeln", "", |ui| {
                let mut ch = false;
                ch |= ui.radio_value(&mut c.sc_convert, ConvertTarget::Keep, "Format beibehalten (verlustfrei, empfohlen)").changed();
                ch |= ui.radio_value(&mut c.sc_convert, ConvertTarget::Mp3, "Immer in MP3 320 kbps umwandeln (braucht ffmpeg)").changed();
                ch
            });
            changed |= row(ui, "Metadaten", "", |ui| {
                let a = ui.checkbox(&mut c.sc_embed_cover, "Cover-Bild einbetten").changed();
                let b = ui.checkbox(&mut c.sc_playlist_subfolder, "Playlists/Alben in eigenen Unterordner").changed();
                a || b
            });
            changed |= row(ui, "Client-ID", "Leer lassen = automatisch von soundcloud.com ermitteln", |ui| {
                let mut ch = false;
                ui.horizontal(|ui| {
                    ch = ui.add(egui::TextEdit::singleline(&mut c.sc_client_id).hint_text("automatisch").desired_width(330.0)).changed();
                    if ui.button("Testen").clicked() {
                        actions.push("client_id");
                    }
                });
                ch
            });
            match &app.sc_client_id_status {
                Some(Ok(id)) => {
                    ui.label(RichText::new(format!("✔ Verbunden (client_id {}…)", &id[..8.min(id.len())])).color(GREEN));
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(format!("⚠ {e}")).color(RED));
                }
                None => {}
            }
            changed |= row(ui, "OAuth-Token (Go+)", "Optional: für 256-kbps-AAC mit Go+-Abo. Im Browser auf soundcloud.com eingeloggt → Cookie „oauth_token“.", |ui| {
                text(ui, &mut c.sc_oauth_token, "2-123456-…", true)
            });
        });

        section(ui, "TorBox", "📦", |ui| {
            changed |= row(ui, "API-Key", "torbox.app → Settings → API Key", |ui| {
                let mut ch = false;
                ui.horizontal(|ui| {
                    ch = text(ui, &mut c.torbox_api_key, "xxxxxxxx-xxxx-…", true);
                    if ui.button("Verbindung testen").clicked() {
                        actions.push("torbox");
                    }
                });
                ch
            });
            match &app.tb_user {
                Some(Ok(u)) => {
                    ui.label(RichText::new(format!("✔ Verbunden als {} ({})", u.email, u.plan_name())).color(GREEN));
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(format!("⚠ {e}")).color(RED));
                }
                None => {}
            }
            changed |= row(ui, "Seeden", "", |ui| {
                let mut ch = false;
                egui::ComboBox::from_id_salt("seed").selected_text(c.torbox_seed.label()).width(260.0).show_ui(ui, |ui| {
                    for m in [SeedMode::Auto, SeedMode::Seed, SeedMode::NoSeed] {
                        ch |= ui.selectable_value(&mut c.torbox_seed, m, m.label()).changed();
                    }
                });
                ch
            });
            changed |= row(ui, "ZIP", "", |ui| ui.checkbox(&mut c.torbox_allow_zip, "TorBox darf große Torrents als ZIP bereitstellen").changed());
        });

        section(ui, "Tracker", "🔍", |ui| {
            ui.label(RichText::new("RuTracker").size(15.0).strong());
            changed |= row(ui, "Aktiv", "", |ui| ui.checkbox(&mut c.rutracker.enabled, "RuTracker durchsuchen (kostenloser Account nötig)").changed());
            if c.rutracker.enabled {
                changed |= row(ui, "Adresse", "Bei Sperren Mirror nutzen: https://rutracker.net oder https://rutracker.nl", |ui| text(ui, &mut c.rutracker.base_url, "https://rutracker.org", false));
                ui.horizontal(|ui| {
                    ui.add_space(218.0);
                    if accent_button(ui, "🌐 RuTracker-Fenster öffnen").clicked() {
                        actions.push("rutracker_window");
                    }
                    if ui.button("Login testen").clicked() {
                        actions.push("rutracker");
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(218.0);
                    ui.label(RichText::new("Im Fenster einmal die Sicherheitsprüfung bestehen und einloggen – die Anmeldung bleibt gespeichert. Danach suchst du ganz normal im Tab „Torrent-Suche“. Das Fenster kannst du einfach schließen.").size(12.0).color(MUTED));
                });
                ui.add_space(4.0);
                egui::CollapsingHeader::new(RichText::new("Erweitert: Cookies manuell eintragen (statt Fenster)").color(MUTED)).show(ui, |ui| {
                    changed |= row(ui, "Browser-Cookies", "Komplette Cookie-Zeile aus dem Browser. Leer lassen = eingebautes Fenster nutzen.", |ui| {
                        text(ui, &mut c.rutracker.session_cookie, "bb_session=…; cf_clearance=…", true)
                    });
                    changed |= row(ui, "Browser-User-Agent", "Muss exakt zum Browser passen, aus dem die Cookies stammen.", |ui| {
                        text(ui, &mut c.rutracker.user_agent, "Mozilla/5.0 (Windows NT 10.0; Win64; x64) …", false)
                    });
                });
            }
            ui.separator();
            ui.label(RichText::new("The Pirate Bay").size(15.0).strong());
            changed |= row(ui, "Aktiv", "", |ui| ui.checkbox(&mut c.piratebay.enabled, "The Pirate Bay durchsuchen (kein Account nötig)").changed());
            if c.piratebay.enabled {
                changed |= row(ui, "API-Adresse", "", |ui| text(ui, &mut c.piratebay.api_url, "https://apibay.org", false));
            }
            ui.separator();
            ui.label(RichText::new("Jackett").size(15.0).strong());
            ui.label(muted("Jackett verbindet hunderte Tracker (z.B. Rutor, 1337x, Nyaa, private Tracker). Läuft lokal auf deinem PC."));
            changed |= row(ui, "Aktiv", "", |ui| ui.checkbox(&mut c.jackett.enabled, "Über Jackett suchen").changed());
            if c.jackett.enabled {
                changed |= row(ui, "URL", "", |ui| text(ui, &mut c.jackett.url, "http://127.0.0.1:9117", false));
                changed |= row(ui, "API-Key", "Steht oben rechts im Jackett-Dashboard", |ui| text(ui, &mut c.jackett.api_key, "", true));
                changed |= row(ui, "Indexer", "„all“ = alle konfigurierten Tracker, sonst die Indexer-ID", |ui| text(ui, &mut c.jackett.indexer, "all", false));
            }
            ui.separator();
            ui.label(RichText::new("Prowlarr").size(15.0).strong());
            changed |= row(ui, "Aktiv", "", |ui| ui.checkbox(&mut c.prowlarr.enabled, "Über Prowlarr suchen").changed());
            if c.prowlarr.enabled {
                changed |= row(ui, "URL", "", |ui| text(ui, &mut c.prowlarr.url, "http://127.0.0.1:9696", false));
                changed |= row(ui, "API-Key", "Prowlarr → Settings → General → API Key", |ui| text(ui, &mut c.prowlarr.api_key, "", true));
            }
            ui.separator();
            ui.label(RichText::new("Eigene Torznab-Feeds").size(15.0).strong());
            ui.label(muted("Beliebige Torznab-kompatible Quellen (einzelne Jackett/Prowlarr-Indexer, bitmagnet, …)."));
            let mut remove = None;
            for (i, f) in c.torznab.iter_mut().enumerate() {
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        changed |= ui.checkbox(&mut f.enabled, "").changed();
                        changed |= ui.add(egui::TextEdit::singleline(&mut f.name).hint_text("Name").desired_width(120.0)).changed();
                        changed |= ui.add(egui::TextEdit::singleline(&mut f.url).hint_text("http://…/api").desired_width(300.0)).changed();
                        changed |= ui.add(egui::TextEdit::singleline(&mut f.api_key).hint_text("API-Key").password(true).desired_width(140.0)).changed();
                        if ui.button("🗑").clicked() {
                            remove = Some(i);
                        }
                    });
                });
            }
            if let Some(i) = remove {
                c.torznab.remove(i);
                changed = true;
            }
            if ui.button("＋ Torznab-Feed hinzufügen").clicked() {
                c.torznab.push(TorznabFeed { enabled: true, ..Default::default() });
                changed = true;
            }
        });

        ui.label(muted(format!(
            "Konfiguration: {}  ·  Zugangsdaten werden unverschlüsselt lokal gespeichert.",
            crate::config::config_dir().join("config.json").display()
        )));
        ui.add_space(20.0);
    });

    if changed {
        app.mark_cfg_dirty();
    }
    for a in actions {
        app.save_now();
        match a {
            "ffmpeg" => {
                app.ffmpeg = None;
                app.check_ffmpeg();
            }
            "client_id" => app.refresh_client_id(),
            "torbox" => {
                app.tb_user = None;
                app.torbox_refresh_user();
            }
            "rutracker" => {
                let tr = app.trackers.clone();
                let cfg = app.cfg.rutracker.clone();
                app.spawn(async move {
                    match tr.rutracker.test(&cfg).await {
                        Ok(_) => Msg::Toast("RuTracker: eingeloggt ✔".into(), ToastKind::Success),
                        Err(e) => Msg::Toast(format!("{e:#}"), ToastKind::Error),
                    }
                });
            }
            "rutracker_window" => {
                let tr = app.trackers.clone();
                let cfg = app.cfg.rutracker.clone();
                app.spawn(async move {
                    match tr.rutracker.show_window(&cfg).await {
                        Ok(()) => Msg::Toast("RuTracker-Fenster geöffnet – Prüfung bestehen & einloggen".into(), ToastKind::Info),
                        Err(e) => Msg::Toast(format!("{e:#}"), ToastKind::Error),
                    }
                });
            }
            _ => {}
        }
    }
}
