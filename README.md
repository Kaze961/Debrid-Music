# Debrid Downloader

SoundCloud and YouTube downloader plus torrent search with one-click upload to TorBox and upload to Google Drive. Built with Rust + egui.

> The app's interface is in German. Menu and button names below are given in English with the German label in parentheses.

## Features

**SoundCloud**
- Search tracks, playlists, albums and artists right in the app – or paste a link (track / set / profile)
- Best quality picked automatically: original file (if the uploader allows it) › AAC 256 (Go+ token) › AAC 160 › Opus › MP3 128
- Whole playlists/albums go into their own folder with track numbers; multi-select supported
- Tags (title, artist, album, year, genre, label) and cover art are embedded
- Optional ffmpeg: clean M4A/Opus or conversion to MP3 320

**YouTube** (via yt-dlp)
- Search right in the app – or paste a link (video, playlist, channel, YouTube Music)
- Audio (original quality Opus/M4A or MP3 320) or video (up to 4K, MP4/H.264 or best codecs as MKV)
- Whole playlists go into their own folder with numbering; multi-select supported
- Title, channel, thumbnail and chapters are embedded
- yt-dlp and ffmpeg can be installed from inside the app with one click

**Google Drive**
- Sign in once (in a window inside the app), then upload straight from the app
- Upload finished downloads automatically, or use ⬆ for single files / whole folders
- Choose any target folder; subfolders (playlists, albums) are kept
- Resumable upload in 8 MB chunks; files that already exist are skipped
- `drive.file` scope: the app can only see files it uploaded itself

**Torrents → TorBox**
- Parallel search across RuTracker (login or `bb_session` cookie), The Pirate Bay (no account), Jackett, Prowlarr and any Torznab feed
- Sortable table, filters, categories (music / lossless / MP3 / all)
- "Instantly available" badge for torrents already cached on TorBox
- One click on "TorBox" sends the magnet link or .torrent file to TorBox
- TorBox tab: progress, speed, ETA; download finished files/folders to your PC, copy links, delete

**Appearance**
- Three themes, switchable under Settings → Appearance (Einstellungen → Darstellung): **Debrid** (deep blue/cyan), **Midnight** (Mitternacht – fully dark, pure black, great for OLED) and **Light** (Hell)
- The window/taskbar icon follows the selected theme
- Consistent icons from Segoe Fluent Icons (Windows 11) or Segoe MDL2 Assets (Windows 10)

## Setup

1. Run `debrid-downloader.exe`
2. Settings → TorBox: enter your API key (torbox.app → Settings → API) → "Test connection" („Verbindung testen“)
3. Settings → Trackers (Tracker): enter your RuTracker login and/or connect Jackett/Prowlarr
4. Settings → General (Allgemein): "Install ffmpeg" („ffmpeg installieren“) – needed for YouTube videos and MP3 conversion – or run `winget install ffmpeg`
5. Settings → YouTube: "Install yt-dlp" („yt-dlp installieren“)
6. Settings → Google Drive: enter a client ID + secret from the Google Cloud Console (step-by-step instructions are shown in the app) → "Sign in with Google" („Mit Google anmelden“)

Configuration: `%APPDATA%\debrid-downloader\Debrid Downloader\config\config.json` (credentials are stored unencrypted).
Tools installed by the app (yt-dlp, ffmpeg): `%APPDATA%\debrid-downloader\Debrid Downloader\config\bin\`.

## Building

```
cargo build --release
```

Cross-compiling from Linux: `cargo build --release --target x86_64-pc-windows-gnu` (requires mingw-w64).

Tests: `cargo test`. Network test for YouTube (downloads yt-dlp/ffmpeg if needed): `cargo test -- --ignored youtube_end_to_end`.

Screenshots with sample data: `cargo run --features demo` (environment variables `DEMO_TAB` = soundcloud/youtube/torrents/torbox/downloads/settings and `DEMO_THEME` = debrid/midnight/light).

## Notes

- DRM-encrypted SoundCloud streams are intentionally not downloaded.
- Only download content you have the rights to or that the artist has made available.
