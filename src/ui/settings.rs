use egui::RichText;

use super::theme::*;
use crate::app::{App, Msg, ToastKind};
use crate::config::{ThemeKind, yt_height_label, ConvertTarget, FormatPreference, SeedMode, TorznabFeed, YtMode, YT_HEIGHTS};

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
                ui.label(RichText::new(hint).size(11.5).color(MUTED()));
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

/// Knopf bzw. Fortschritt für die ffmpeg-Installation.
pub fn ffmpeg_install_button(state: Option<(u64, u64)>, ui: &mut egui::Ui, actions: &mut Vec<&'static str>) {
    match state {
        Some((d, t)) => {
            ui.add(egui::Spinner::new().color(ACCENT()));
            let txt = if t > 0 {
                format!("ffmpeg wird geladen … {} / {}", crate::util::human_size(d), crate::util::human_size(t))
            } else {
                "ffmpeg wird geladen …".to_string()
            };
            ui.label(muted(txt));
        }
        None => {
            if accent_button(ui, "ffmpeg installieren").on_hover_text("Lädt ffmpeg + ffprobe von GitHub (ca. 200 MB, entpackt ~250 MB)").clicked() {
                actions.push("ffmpeg_install");
            }
        }
    }
}

/// Auswahlkarte mit Farbvorschau für ein Theme. Gibt true bei Klick zurück.
fn theme_card(ui: &mut egui::Ui, kind: ThemeKind, selected: bool) -> bool {
    let p = palette_for(kind);
    let size = egui::vec2(210.0, 132.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter();
    let outline = if selected { ACCENT() } else if resp.hovered() { BORDER().gamma_multiply(2.0) } else { BORDER() };
    painter.rect(rect, egui::CornerRadius::same(12), CARD(), egui::Stroke::new(if selected { 2.0 } else { 1.0 }, outline), egui::StrokeKind::Inside);

    // Mini-Vorschau des Fensters
    let prev = egui::Rect::from_min_size(rect.min + egui::vec2(10.0, 10.0), egui::vec2(size.x - 20.0, 70.0));
    painter.rect(prev, egui::CornerRadius::same(8), p.bg, egui::Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
    let side = egui::Rect::from_min_size(prev.min, egui::vec2(48.0, prev.height()));
    painter.rect_filled(side, egui::CornerRadius { nw: 8, sw: 8, ne: 0, se: 0 }, p.panel);
    painter.rect_filled(egui::Rect::from_min_size(side.min + egui::vec2(8.0, 8.0), egui::vec2(12.0, 12.0)), egui::CornerRadius::same(3), p.accent);
    for i in 0..3 {
        let y = side.min.y + 28.0 + i as f32 * 12.0;
        let c = if i == 0 { p.accent.gamma_multiply(0.35) } else { p.muted.gamma_multiply(0.5) };
        painter.rect_filled(egui::Rect::from_min_size(egui::pos2(side.min.x + 8.0, y), egui::vec2(32.0, 6.0)), egui::CornerRadius::same(3), c);
    }
    for i in 0..2 {
        let r = egui::Rect::from_min_size(egui::pos2(side.max.x + 8.0, prev.min.y + 10.0 + i as f32 * 28.0), egui::vec2(prev.max.x - side.max.x - 16.0, 22.0));
        painter.rect(r, egui::CornerRadius::same(5), p.card, egui::Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
        painter.rect_filled(egui::Rect::from_min_size(r.min + egui::vec2(6.0, 6.0), egui::vec2(50.0, 4.0)), egui::CornerRadius::same(2), p.text.gamma_multiply(0.8));
        painter.rect_filled(egui::Rect::from_min_size(r.min + egui::vec2(6.0, 13.0), egui::vec2(34.0, 3.0)), egui::CornerRadius::same(2), p.muted);
        painter.rect_filled(egui::Rect::from_min_size(egui::pos2(r.max.x - 30.0, r.min.y + 6.0), egui::vec2(24.0, 10.0)), egui::CornerRadius::same(4), p.accent);
    }

    let y = prev.max.y + 12.0;
    let check = if selected { format!("{}  ", icon::CHECK) } else { String::new() };
    painter.text(egui::pos2(rect.min.x + 12.0, y), egui::Align2::LEFT_TOP, format!("{check}{}", kind.label()), strong_font(14.5), if selected { ACCENT() } else { STRONG() });
    painter.text(egui::pos2(rect.min.x + 12.0, y + 20.0), egui::Align2::LEFT_TOP, kind.description(), egui::FontId::proportional(12.0), MUTED());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ui.add_space(4.0);
    resp.clicked()
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    heading(ui, "Einstellungen", "Änderungen werden automatisch gespeichert.");
    let mut changed = false;
    let mut actions: Vec<&'static str> = Vec::new();

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let app_ffmpeg_install = app.ffmpeg_install;
        let c = &mut app.cfg;

        section(ui, "Darstellung", icon::PALETTE, |ui| {
            ui.horizontal_wrapped(|ui| {
                for kind in ThemeKind::ALL {
                    if theme_card(ui, kind, c.theme == kind) && c.theme != kind {
                        c.theme = kind;
                        changed = true;
                        actions.push("theme");
                    }
                }
            });
        });

        section(ui, "Allgemein", "\u{E713}", |ui| {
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
                    ui.label(RichText::new(format!("\u{E73E} ffmpeg gefunden: {}", p.display())).color(GREEN()));
                }
                Some(None) => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("\u{E7BA} ffmpeg nicht gefunden – nötig für YouTube-Videos und MP3-Umwandlung").color(YELLOW()));
                        ffmpeg_install_button(app_ffmpeg_install, ui, &mut actions);
                    });
                }
                None => {}
            }
        });

        section(ui, "SoundCloud", "\u{E753}", |ui| {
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
                    ui.label(RichText::new(format!("\u{E73E} Verbunden (client_id {}…)", &id[..8.min(id.len())])).color(GREEN()));
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(format!("\u{E7BA} {e}")).color(RED()));
                }
                None => {}
            }
            changed |= row(ui, "OAuth-Token (Go+)", "Optional: für 256-kbps-AAC mit Go+-Abo. Im Browser auf soundcloud.com eingeloggt → Cookie „oauth_token“.", |ui| {
                text(ui, &mut c.sc_oauth_token, "2-123456-…", true)
            });
        });

        section(ui, "YouTube", "\u{E768}", |ui| {
            changed |= row(ui, "yt-dlp", "Lädt die Videos. Leer lassen = automatisch suchen (neben der .exe, im Programmordner oder im PATH).", |ui| {
                let mut ch = false;
                ui.horizontal(|ui| {
                    ch = ui.add(egui::TextEdit::singleline(&mut c.yt_dlp_path).hint_text("automatisch").desired_width(330.0)).changed();
                    if ui.button("Prüfen").clicked() {
                        actions.push("ytdlp_check");
                    }
                });
                ch
            });
            ui.horizontal(|ui| {
                ui.add_space(218.0);
                match &app.ytdlp {
                    Some(Some(p)) => {
                        ui.label(RichText::new(format!("\u{E73E} yt-dlp gefunden: {}", p.display())).color(GREEN()));
                        if ui.button("Aktualisieren").on_hover_text("YouTube ändert öfter etwas – bei Fehlern zuerst aktualisieren").clicked() {
                            actions.push("ytdlp_update");
                        }
                    }
                    Some(None) => {
                        ui.label(RichText::new("\u{E7BA} yt-dlp nicht gefunden").color(YELLOW()));
                        if app.ytdlp_busy {
                            ui.add(egui::Spinner::new().color(ACCENT()));
                        } else if accent_button(ui, "yt-dlp installieren").on_hover_text("Lädt die offizielle yt-dlp.exe von GitHub (ca. 18 MB)").clicked() {
                            actions.push("ytdlp_install");
                        }
                    }
                    None => {
                        ui.label(muted("wird geprüft …"));
                    }
                }
            });
            ui.add_space(4.0);
            changed |= row(ui, "Standard", "Kann auch direkt im YouTube-Tab umgeschaltet werden", |ui| {
                let mut ch = false;
                ui.horizontal(|ui| {
                    for m in [YtMode::Audio, YtMode::Video] {
                        ch |= ui.radio_value(&mut c.yt_mode, m, m.label()).changed();
                    }
                });
                ch
            });
            changed |= row(ui, "Audio", "", |ui| {
                let mut ch = false;
                ch |= ui.radio_value(&mut c.yt_audio_convert, ConvertTarget::Keep, "Originalqualität behalten (Opus/M4A, empfohlen)").changed();
                ch |= ui.radio_value(&mut c.yt_audio_convert, ConvertTarget::Mp3, "In MP3 320 kbps umwandeln").changed();
                ch
            });
            changed |= row(ui, "Video-Auflösung", "Höchstens diese Auflösung; ist sie nicht verfügbar, die nächstkleinere", |ui| {
                let mut ch = false;
                egui::ComboBox::from_id_salt("yt_h").selected_text(yt_height_label(c.yt_video_height)).width(260.0).show_ui(ui, |ui| {
                    for (h, l) in YT_HEIGHTS {
                        ch |= ui.selectable_value(&mut c.yt_video_height, h, l).changed();
                    }
                });
                ch
            });
            changed |= row(ui, "Video-Format", "", |ui| {
                let mut ch = false;
                ch |= ui.radio_value(&mut c.yt_video_compat, true, "MP4 mit H.264 – spielt auf jedem Gerät (empfohlen)").changed();
                ch |= ui.radio_value(&mut c.yt_video_compat, false, "Beste Qualität (VP9/AV1, MKV) – nötig für 4K").changed();
                ch
            });
            changed |= row(ui, "Extras", "Video+Audio zusammenfügen, MP3-Umwandlung und Metadaten brauchen ffmpeg (siehe „Allgemein“).", |ui| {
                let a = ui.checkbox(&mut c.yt_embed_meta, "Titel, Kanal, Thumbnail und Kapitel einbetten").changed();
                let b = ui.checkbox(&mut c.yt_playlist_subfolder, "Playlists in eigenen Unterordner").changed();
                a || b
            });
            changed |= row(ui, "Unterordner", "Ordner im Download-Ordner für YouTube; leer = direkt hinein", |ui| text(ui, &mut c.yt_subfolder, "YouTube", false));
        });

        section(ui, "Google Drive", "\u{E898}", |ui| {
            let ready = !c.gdrive_refresh_token.is_empty();
            if ready {
                ui.horizontal(|ui| {
                    match &app.gd_user {
                        Some(Ok(email)) => {
                            ui.label(RichText::new(format!("\u{E73E} Verbunden als {email}")).color(GREEN()));
                        }
                        Some(Err(e)) => {
                            ui.label(RichText::new(format!("\u{E7BA} {e}")).color(RED()));
                        }
                        None => {
                            ui.label(muted(format!("Verbunden als {} – wird geprüft …", c.gdrive_email)));
                        }
                    }
                    if ui.button("Verbindung testen").clicked() {
                        actions.push("gd_check");
                    }
                    if ui.button("Abmelden").clicked() {
                        actions.push("gd_logout");
                    }
                });
                ui.add_space(6.0);
                changed |= row(ui, "Zielordner", "Ordner in „Meine Ablage“ – wird automatisch angelegt. Leer = oberste Ebene.", |ui| text(ui, &mut c.gdrive_folder, "Debrid Downloader", false));
                changed |= row(ui, "Automatisch", "", |ui| ui.checkbox(&mut c.gdrive_auto_upload, "Fertige Downloads automatisch zu Google Drive hochladen").changed());
                changed |= row(ui, "Ordnerstruktur", "", |ui| {
                    ui.checkbox(&mut c.gdrive_keep_structure, "Unterordner aus dem Download-Ordner übernehmen (z.B. Playlists, Alben)").changed()
                });
                ui.horizontal(|ui| {
                    ui.add_space(218.0);
                    ui.label(RichText::new("Manuell hochladen: im Tab „Downloads“ über \u{E898} bei einem fertigen Download oder „Dateien zu Drive …“.").size(12.0).color(MUTED()));
                });
            } else {
                ui.label(muted("Einmal anmelden, danach lädt das Programm Dateien direkt in dein Google Drive. Es sieht nur die Dateien, die es selbst hochlädt."));
                ui.add_space(6.0);
                egui::CollapsingHeader::new(RichText::new("So bekommst du Client-ID und Secret (einmalig, ca. 5 Minuten)").strong())
                    .default_open(c.gdrive_client_id.is_empty())
                    .show(ui, |ui| {
                        for (i, step) in [
                            "console.cloud.google.com öffnen → oben „Projekt auswählen“ → „Neues Projekt“ (Name egal, z.B. Debrid Downloader).",
                            "Menü → „APIs & Dienste“ → „Bibliothek“ → „Google Drive API“ suchen → „Aktivieren“.",
                            "„APIs & Dienste“ → „OAuth-Zustimmungsbildschirm“ (bzw. „Google Auth Platform“) → Erste Schritte: App-Name, deine E-Mail, Zielgruppe „Extern“.",
                            "Unter „Zielgruppe“ auf „App veröffentlichen“ klicken – sonst läuft die Anmeldung nach 7 Tagen ab. Eine Prüfung durch Google ist dafür nicht nötig.",
                            "„Clients“ (bzw. „Anmeldedaten“) → „Client erstellen“ → Anwendungstyp „Desktop-App“ → Erstellen.",
                            "Client-ID und Clientschlüssel (Secret) unten einfügen und „Anmelden“ klicken.",
                        ]
                        .iter()
                        .enumerate()
                        {
                            ui.label(RichText::new(format!("{}. {step}", i + 1)).size(12.5));
                        }
                        if ui.link("→ console.cloud.google.com öffnen").clicked() {
                            let _ = open::that("https://console.cloud.google.com/apis/credentials");
                        }
                    });
                ui.add_space(6.0);
                changed |= row(ui, "Client-ID", "", |ui| text(ui, &mut c.gdrive_client_id, "1234567890-abc….apps.googleusercontent.com", false));
                changed |= row(ui, "Client-Secret", "", |ui| text(ui, &mut c.gdrive_client_secret, "GOCSPX-…", true));
                let can = !c.gdrive_client_id.trim().is_empty() && !c.gdrive_client_secret.trim().is_empty();
                ui.horizontal(|ui| {
                    ui.add_space(218.0);
                    if app.gd_login_pending {
                        ui.add(egui::Spinner::new().color(GDRIVE()));
                        ui.label(muted("Warte auf die Anmeldung im Fenster …"));
                    } else {
                        if ui.add_enabled(can, egui::Button::new(RichText::new("\u{E8D7} Mit Google anmelden").color(egui::Color32::WHITE).strong()).fill(GDRIVE())).clicked() {
                            actions.push("gd_login");
                        }
                        if ui.add_enabled(can, egui::Button::new("Im Standard-Browser anmelden")).on_hover_text("Falls Google das eingebaute Fenster ablehnt („Browser nicht sicher“)").clicked() {
                            actions.push("gd_login_browser");
                        }
                    }
                });
            }
        });

        section(ui, "TorBox", "\u{E7B8}", |ui| {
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
                    ui.label(RichText::new(format!("\u{E73E} Verbunden als {} ({})", u.email, u.plan_name())).color(GREEN()));
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(format!("\u{E7BA} {e}")).color(RED()));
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

        section(ui, "Tracker", "\u{E721}", |ui| {
            ui.label(RichText::new("RuTracker").size(15.0).strong());
            changed |= row(ui, "Aktiv", "", |ui| ui.checkbox(&mut c.rutracker.enabled, "RuTracker durchsuchen (kostenloser Account nötig)").changed());
            if c.rutracker.enabled {
                changed |= row(ui, "Adresse", "Bei Sperren Mirror nutzen: https://rutracker.net oder https://rutracker.nl", |ui| text(ui, &mut c.rutracker.base_url, "https://rutracker.org", false));
                ui.horizontal(|ui| {
                    ui.add_space(218.0);
                    if accent_button(ui, "\u{E774} RuTracker-Fenster öffnen").clicked() {
                        actions.push("rutracker_window");
                    }
                    if ui.button("Login testen").clicked() {
                        actions.push("rutracker");
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(218.0);
                    ui.label(RichText::new("Im Fenster einmal die Sicherheitsprüfung bestehen und einloggen – die Anmeldung bleibt gespeichert. Danach suchst du ganz normal im Tab „Torrent-Suche“. Das Fenster kannst du einfach schließen.").size(12.0).color(MUTED()));
                });
                ui.add_space(4.0);
                egui::CollapsingHeader::new(RichText::new("Erweitert: Cookies manuell eintragen (statt Fenster)").color(MUTED())).show(ui, |ui| {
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
                        if ui.button("\u{E74D}").clicked() {
                            remove = Some(i);
                        }
                    });
                });
            }
            if let Some(i) = remove {
                c.torznab.remove(i);
                changed = true;
            }
            if ui.button("\u{E710} Torznab-Feed hinzufügen").clicked() {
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
            "ytdlp_check" => {
                app.ytdlp = None;
                app.check_ytdlp();
            }
            "ytdlp_install" => app.install_ytdlp(),
            "theme" => crate::ui::theme::apply(ui.ctx(), app.cfg.theme),
            "ffmpeg_install" => app.install_ffmpeg(),
            "ytdlp_update" => app.update_ytdlp(),
            "gd_login" => app.gdrive_login(true),
            "gd_login_browser" => app.gdrive_login(false),
            "gd_logout" => app.gdrive_logout(),
            "gd_check" => app.gdrive_check(),
            "torbox" => {
                app.tb_user = None;
                app.torbox_refresh_user();
            }
            "rutracker" => {
                let tr = app.trackers.clone();
                let cfg = app.cfg.rutracker.clone();
                app.spawn(async move {
                    match tr.rutracker.test(&cfg).await {
                        Ok(_) => Msg::Toast("RuTracker: eingeloggt \u{E73E}".into(), ToastKind::Success),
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
