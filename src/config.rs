//! Einstellungen – werden als JSON im Konfigurationsordner gespeichert
//! (Windows: %APPDATA%\debrid-downloader\Debrid Downloader\config\config.json).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormatPreference {
    /// Original-Datei > AAC 256 (Go+) > AAC 160 > Opus > MP3
    Best,
    /// Bevorzugt MP3-Streams (maximale Kompatibilität)
    PreferMp3,
    /// Bevorzugt Opus
    PreferOpus,
}

impl FormatPreference {
    pub fn label(&self) -> &'static str {
        match self {
            FormatPreference::Best => "Beste Qualität (automatisch)",
            FormatPreference::PreferMp3 => "MP3 bevorzugen",
            FormatPreference::PreferOpus => "Opus bevorzugen",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConvertTarget {
    /// Container so belassen wie geliefert (verlustfrei, empfohlen)
    Keep,
    /// Per ffmpeg in MP3 320 kbps umwandeln
    Mp3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeKind {
    /// Tiefblau mit Cyan (Standard)
    Debrid,
    /// Komplett dunkel: reines Schwarz, neutrale Grautöne
    Midnight,
    Light,
}

impl ThemeKind {
    pub const ALL: [ThemeKind; 3] = [ThemeKind::Debrid, ThemeKind::Midnight, ThemeKind::Light];
    pub fn label(&self) -> &'static str {
        match self {
            ThemeKind::Debrid => "Debrid",
            ThemeKind::Midnight => "Mitternacht",
            ThemeKind::Light => "Hell",
        }
    }
    pub fn description(&self) -> &'static str {
        match self {
            ThemeKind::Debrid => "Tiefblau mit Cyan",
            ThemeKind::Midnight => "Komplett dunkel, ideal für OLED",
            ThemeKind::Light => "Hell und klar",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum YtMode {
    Audio,
    Video,
}

impl YtMode {
    pub fn label(&self) -> &'static str {
        match self {
            YtMode::Audio => "\u{E8D6} Audio",
            YtMode::Video => "\u{E714} Video",
        }
    }
}

/// Auswahl für die maximale Videoauflösung (0 = beste verfügbare)
pub const YT_HEIGHTS: [(u32, &str); 7] =
    [(0, "Beste verfügbare"), (2160, "4K (2160p)"), (1440, "1440p"), (1080, "1080p"), (720, "720p"), (480, "480p"), (360, "360p")];

pub fn yt_height_label(h: u32) -> &'static str {
    YT_HEIGHTS.iter().find(|(x, _)| *x == h).map(|(_, l)| *l).unwrap_or("Beste verfügbare")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeedMode {
    Auto,
    Seed,
    NoSeed,
}

impl SeedMode {
    pub fn api_value(&self) -> &'static str {
        match self {
            SeedMode::Auto => "1",
            SeedMode::Seed => "2",
            SeedMode::NoSeed => "3",
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            SeedMode::Auto => "Automatisch (Account-Einstellung)",
            SeedMode::Seed => "Immer seeden",
            SeedMode::NoSeed => "Nicht seeden",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct RuTrackerConfig {
    pub enabled: bool,
    pub base_url: String,
    pub username: String,
    pub password: String,
    /// Alternativ: Cookie aus dem Browser – entweder nur der Wert von
    /// `bb_session` oder die komplette Cookie-Zeile (`bb_session=…; cf_clearance=…`)
    pub session_cookie: String,
    /// User-Agent des Browsers (nötig, damit `cf_clearance` gültig ist)
    pub user_agent: String,
}

impl Default for RuTrackerConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: "https://rutracker.org".into(),
            username: String::new(),
            password: String::new(),
            session_cookie: String::new(),
            user_agent: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PirateBayConfig {
    pub enabled: bool,
    pub api_url: String,
}

impl Default for PirateBayConfig {
    fn default() -> Self {
        Self { enabled: true, api_url: "https://apibay.org".into() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct JackettConfig {
    pub enabled: bool,
    pub url: String,
    pub api_key: String,
    /// "all" oder eine Indexer-ID
    pub indexer: String,
}

impl Default for JackettConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            url: "http://127.0.0.1:9117".into(),
            api_key: String::new(),
            indexer: "all".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ProwlarrConfig {
    pub enabled: bool,
    pub url: String,
    pub api_key: String,
}

impl Default for ProwlarrConfig {
    fn default() -> Self {
        Self { enabled: false, url: "http://127.0.0.1:9696".into(), api_key: String::new() }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TorznabFeed {
    pub enabled: bool,
    pub name: String,
    /// z.B. http://127.0.0.1:9117/api/v2.0/indexers/rutor/results/torznab/
    pub url: String,
    pub api_key: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Darstellung
    pub theme: ThemeKind,

    // Allgemein
    pub download_dir: PathBuf,
    pub parallel_downloads: usize,
    pub ffmpeg_path: String,
    pub filename_template: String,

    // SoundCloud
    pub sc_client_id: String,
    pub sc_oauth_token: String,
    pub sc_format: FormatPreference,
    pub sc_use_original: bool,
    pub sc_embed_cover: bool,
    pub sc_convert: ConvertTarget,
    pub sc_playlist_subfolder: bool,

    // YouTube (yt-dlp)
    pub yt_dlp_path: String,
    pub yt_mode: YtMode,
    pub yt_audio_convert: ConvertTarget,
    pub yt_video_height: u32,
    /// H.264/AAC in MP4 bevorzugen (spielt überall), sonst VP9/AV1 in bester Qualität
    pub yt_video_compat: bool,
    pub yt_embed_meta: bool,
    pub yt_playlist_subfolder: bool,
    /// Unterordner im Download-Ordner, leer = direkt hinein
    pub yt_subfolder: String,

    // Google Drive
    pub gdrive_client_id: String,
    pub gdrive_client_secret: String,
    pub gdrive_refresh_token: String,
    pub gdrive_email: String,
    /// Zielordner in „Meine Ablage“, leer = oberste Ebene
    pub gdrive_folder: String,
    pub gdrive_auto_upload: bool,
    pub gdrive_keep_structure: bool,
    pub gdrive_in_app_login: bool,

    // TorBox
    pub torbox_api_key: String,
    pub torbox_seed: SeedMode,
    pub torbox_allow_zip: bool,

    // Tracker
    pub rutracker: RuTrackerConfig,
    pub piratebay: PirateBayConfig,
    pub jackett: JackettConfig,
    pub prowlarr: ProwlarrConfig,
    pub torznab: Vec<TorznabFeed>,
}

impl Default for Settings {
    fn default() -> Self {
        let download_dir = directories::UserDirs::new()
            .and_then(|u| u.audio_dir().map(|p| p.to_path_buf()).or_else(|| u.download_dir().map(|p| p.to_path_buf())))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Debrid Downloader");
        Self {
            theme: ThemeKind::Debrid,
            download_dir,
            parallel_downloads: 3,
            ffmpeg_path: "ffmpeg".into(),
            filename_template: "{artist} - {title}".into(),
            sc_client_id: String::new(),
            sc_oauth_token: String::new(),
            sc_format: FormatPreference::Best,
            sc_use_original: true,
            sc_embed_cover: true,
            sc_convert: ConvertTarget::Keep,
            sc_playlist_subfolder: true,
            yt_dlp_path: String::new(),
            yt_mode: YtMode::Audio,
            yt_audio_convert: ConvertTarget::Keep,
            yt_video_height: 1080,
            yt_video_compat: true,
            yt_embed_meta: true,
            yt_playlist_subfolder: true,
            yt_subfolder: "YouTube".into(),
            gdrive_client_id: String::new(),
            gdrive_client_secret: String::new(),
            gdrive_refresh_token: String::new(),
            gdrive_email: String::new(),
            gdrive_folder: "Debrid Downloader".into(),
            gdrive_auto_upload: false,
            gdrive_keep_structure: true,
            gdrive_in_app_login: true,
            torbox_api_key: String::new(),
            torbox_seed: SeedMode::Auto,
            torbox_allow_zip: true,
            rutracker: RuTrackerConfig::default(),
            piratebay: PirateBayConfig::default(),
            jackett: JackettConfig::default(),
            prowlarr: ProwlarrConfig::default(),
            torznab: Vec::new(),
        }
    }
}

pub fn config_dir() -> PathBuf {
    directories::ProjectDirs::from("de", "debrid-downloader", "Debrid Downloader")
        .map(|p| p.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Hier landen yt-dlp und ffmpeg, wenn das Programm sie selbst installiert.
pub fn tools_dir() -> PathBuf {
    config_dir().join("bin")
}

/// Einmaliger Umzug von „Debrid Music“: der ganze Ordner (Einstellungen,
/// yt-dlp/ffmpeg, Browser-Profile mit RuTracker-/Google-Anmeldung) wird verschoben.
fn migrate_from_debrid_music() {
    let new_dir = config_dir();
    if new_dir.join("config.json").exists() {
        return;
    }
    let Some(old) = directories::ProjectDirs::from("de", "debrid-music", "Debrid Music") else { return };
    let old_dir = old.config_dir().to_path_buf();
    if !old_dir.join("config.json").exists() || old_dir == new_dir {
        return;
    }
    if let Some(parent) = new_dir.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // Leeren Zielordner (z.B. von einem Fehlstart) vorher entfernen
    if new_dir.exists() && std::fs::read_dir(&new_dir).map(|mut d| d.next().is_none()).unwrap_or(false) {
        let _ = std::fs::remove_dir(&new_dir);
    }
    if std::fs::rename(&old_dir, &new_dir).is_err() {
        // z.B. anderes Laufwerk oder Datei gesperrt: wenigstens die Einstellungen kopieren
        let _ = std::fs::create_dir_all(&new_dir);
        let _ = std::fs::copy(old_dir.join("config.json"), new_dir.join("config.json"));
    }
}

fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

impl Settings {
    pub fn load() -> Self {
        migrate_from_debrid_music();
        // Noch ältere Einstellungen („Marcel Downloader“) übernehmen
        if !config_path().exists() {
            if let Some(old) = directories::ProjectDirs::from("de", "marcel", "Marcel Downloader") {
                let old = old.config_dir().join("config.json");
                if old.exists() {
                    let _ = std::fs::create_dir_all(config_dir());
                    let _ = std::fs::copy(&old, config_path());
                }
            }
        }
        match std::fs::read_to_string(config_path()) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let p = config_path();
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = p.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(tmp, p)?;
        Ok(())
    }
}
