# Debrid Music

SoundCloud-Downloader + Torrent-Suche mit 1-Klick-Upload zu TorBox. Rust + egui.

## Funktionen

**SoundCloud**
- Suche nach Tracks, Playlists, Alben, Künstlern direkt im Programm – oder Link einfügen (Track / Set / Profil)
- Beste Qualität automatisch: Original-Datei (falls freigegeben) › AAC 256 (Go+-Token) › AAC 160 › Opus › MP3 128
- Ganze Playlists/Alben mit Tracknummern in eigenen Ordner, Mehrfachauswahl
- Tags (Titel, Künstler, Album, Jahr, Genre, Label) + Cover werden eingebettet
- Optional ffmpeg: sauberes M4A/Opus bzw. Umwandlung in MP3 320

**Torrents → TorBox**
- Parallele Suche über: RuTracker (Login oder `bb_session`-Cookie), The Pirate Bay (ohne Account), Jackett, Prowlarr, beliebige Torznab-Feeds
- Sortierbare Tabelle, Filter, Kategorie (Musik / Lossless / MP3 / Alle)
- „⚡ Sofort verfügbar“-Markierung für Torrents, die schon im TorBox-Cache liegen
- Ein Klick auf „📦 TorBox“ schickt Magnet bzw. .torrent an TorBox
- TorBox-Tab: Fortschritt, Geschwindigkeit, ETA, fertige Dateien/Ordner direkt auf den PC laden, Links kopieren, löschen

## Einrichtung

1. `debrid-music.exe` starten
2. Einstellungen → TorBox: API-Key eintragen (torbox.app → Settings → API) → „Verbindung testen“
3. Einstellungen → Tracker: RuTracker-Login eintragen bzw. Jackett/Prowlarr verbinden
4. Optional: ffmpeg installieren (`winget install ffmpeg`) oder `ffmpeg.exe` neben die .exe legen

Konfiguration: `%APPDATA%\debrid-music\Debrid Music\config\config.json` (Zugangsdaten unverschlüsselt).

## Selbst bauen

```
cargo build --release
```

Cross-Compile von Linux: `cargo build --release --target x86_64-pc-windows-gnu` (mingw-w64 nötig).
Tests: `cargo test`. Screenshots mit Beispieldaten: `cargo run --features demo`.

## Hinweise

- DRM-verschlüsselte SoundCloud-Streams werden bewusst nicht geladen.
- Lade nur Inhalte, für die du die Rechte hast bzw. die der Künstler freigibt.
