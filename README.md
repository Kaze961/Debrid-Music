# Debrid Downloader

SoundCloud- und YouTube-Downloader + Torrent-Suche mit 1-Klick-Upload zu TorBox und Upload zu Google Drive. Rust + egui.

## Funktionen

**SoundCloud**
- Suche nach Tracks, Playlists, Alben, Künstlern direkt im Programm – oder Link einfügen (Track / Set / Profil)
- Beste Qualität automatisch: Original-Datei (falls freigegeben) › AAC 256 (Go+-Token) › AAC 160 › Opus › MP3 128
- Ganze Playlists/Alben mit Tracknummern in eigenen Ordner, Mehrfachauswahl
- Tags (Titel, Künstler, Album, Jahr, Genre, Label) + Cover werden eingebettet
- Optional ffmpeg: sauberes M4A/Opus bzw. Umwandlung in MP3 320

**YouTube** (über yt-dlp)
- Suche direkt im Programm – oder Link einfügen (Video, Playlist, Kanal, YouTube Music)
- Audio (Originalqualität Opus/M4A oder MP3 320) oder Video (bis 4K, MP4/H.264 oder beste Codecs als MKV)
- Ganze Playlists mit Nummerierung in eigenen Ordner, Mehrfachauswahl
- Titel, Kanal, Thumbnail und Kapitel werden eingebettet
- yt-dlp und ffmpeg lassen sich mit einem Klick im Programm installieren

**Google Drive**
- Einmal anmelden (eigenes Fenster im Programm), danach Uploads direkt aus der App
- Fertige Downloads automatisch hochladen oder per ⬆ einzeln / ganze Ordner
- Zielordner frei wählbar, Unterordner (Playlists, Alben) werden übernommen
- Fortsetzbarer Upload in 8-MB-Stücken, bereits vorhandene Dateien werden übersprungen
- Berechtigung `drive.file`: Das Programm sieht nur Dateien, die es selbst hochgeladen hat

**Torrents → TorBox**
- Parallele Suche über: RuTracker (Login oder `bb_session`-Cookie), The Pirate Bay (ohne Account), Jackett, Prowlarr, beliebige Torznab-Feeds
- Sortierbare Tabelle, Filter, Kategorie (Musik / Lossless / MP3 / Alle)
- „⚡ Sofort verfügbar“-Markierung für Torrents, die schon im TorBox-Cache liegen
- Ein Klick auf „📦 TorBox“ schickt Magnet bzw. .torrent an TorBox
- TorBox-Tab: Fortschritt, Geschwindigkeit, ETA, fertige Dateien/Ordner direkt auf den PC laden, Links kopieren, löschen

**Darstellung**
- Drei Themes, umschaltbar unter Einstellungen → Darstellung: **Debrid** (Tiefblau/Cyan), **Mitternacht** (komplett dunkel, reines Schwarz – ideal für OLED) und **Hell**
- Einheitliche Icons aus Segoe Fluent Icons (Windows 11) bzw. Segoe MDL2 Assets (Windows 10)

## Einrichtung

1. `debrid-downloader.exe` starten
2. Einstellungen → TorBox: API-Key eintragen (torbox.app → Settings → API) → „Verbindung testen“
3. Einstellungen → Tracker: RuTracker-Login eintragen bzw. Jackett/Prowlarr verbinden
4. Einstellungen → Allgemein: „ffmpeg installieren“ (nötig für YouTube-Videos und MP3-Umwandlung) – oder `winget install ffmpeg`
5. Einstellungen → YouTube: „yt-dlp installieren“
6. Einstellungen → Google Drive: Client-ID + Secret aus der Google Cloud Console eintragen (Anleitung steht direkt im Programm) → „Mit Google anmelden“

Konfiguration: `%APPDATA%\debrid-downloader\Debrid Downloader\config\config.json` (Zugangsdaten unverschlüsselt).
Selbst installierte Werkzeuge (yt-dlp, ffmpeg): `%APPDATA%\debrid-downloader\Debrid Downloader\config\bin\`.

## Selbst bauen

```
cargo build --release
```

Cross-Compile von Linux: `cargo build --release --target x86_64-pc-windows-gnu` (mingw-w64 nötig).
Tests: `cargo test`. Netzwerktest für YouTube (lädt yt-dlp/ffmpeg bei Bedarf): `cargo test -- --ignored youtube_end_to_end`. Screenshots mit Beispieldaten: `cargo run --features demo` (Umgebungsvariablen `DEMO_TAB` = soundcloud/youtube/torrents/torbox/downloads/settings und `DEMO_THEME` = debrid/midnight/light).

## Hinweise

- DRM-verschlüsselte SoundCloud-Streams werden bewusst nicht geladen.
- Lade nur Inhalte, für die du die Rechte hast bzw. die der Künstler freigibt.
