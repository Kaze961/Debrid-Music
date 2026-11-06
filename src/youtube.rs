//! YouTube über yt-dlp: Suche, Links/Playlists auflösen, yt-dlp finden und installieren.
//! Der eigentliche Download läuft in `downloader.rs` (Job-Warteschlange).

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

use crate::downloader::hide_window;

const YTDLP_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";

#[derive(Clone, Debug, Default)]
pub struct YtEntry {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub duration: Option<f64>,
    pub views: Option<u64>,
    pub url: String,
}

impl YtEntry {
    pub fn thumbnail(&self) -> String {
        format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", self.id)
    }
}

#[derive(Clone, Debug, Default)]
pub struct YtListing {
    /// Gesetzt, wenn ein Playlist-/Kanal-Link aufgelöst wurde
    pub playlist: Option<String>,
    pub entries: Vec<YtEntry>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawEntry {
    #[serde(rename = "_type")]
    kind: Option<String>,
    id: String,
    title: Option<String>,
    channel: Option<String>,
    uploader: Option<String>,
    playlist_uploader: Option<String>,
    duration: Option<f64>,
    view_count: Option<u64>,
    url: Option<String>,
    webpage_url: Option<String>,
    entries: Option<Vec<RawEntry>>,
}

impl RawEntry {
    fn into_entry(self) -> Option<YtEntry> {
        if self.id.is_empty() {
            return None;
        }
        // Verschachtelte Playlists (z.B. Kanal-Tabs) überspringen
        if matches!(self.kind.as_deref(), Some("playlist")) {
            return None;
        }
        let url = self
            .webpage_url
            .or(self.url.filter(|u| u.starts_with("http")))
            .unwrap_or_else(|| format!("https://www.youtube.com/watch?v={}", self.id));
        Some(YtEntry {
            title: self.title.unwrap_or_else(|| self.id.clone()),
            channel: self.channel.or(self.uploader).or(self.playlist_uploader).unwrap_or_default(),
            duration: self.duration,
            views: self.view_count,
            url,
            id: self.id,
        })
    }
}

pub fn is_url(q: &str) -> bool {
    let q = q.trim().to_ascii_lowercase();
    q.starts_with("http://") || q.starts_with("https://") || q.starts_with("www.") || q.starts_with("youtu.be/") || q.starts_with("youtube.com/") || q.starts_with("music.youtube.com/")
}

fn bin_dir() -> PathBuf {
    crate::config::tools_dir()
}

pub fn exe_name() -> &'static str {
    if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" }
}

pub async fn find_ytdlp(configured: &str) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if !configured.trim().is_empty() {
        candidates.push(PathBuf::from(configured.trim()));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(exe_name()));
        }
    }
    candidates.push(bin_dir().join(exe_name()));
    candidates.push(PathBuf::from("yt-dlp"));
    for c in candidates {
        let mut cmd = tokio::process::Command::new(&c);
        cmd.arg("--version").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        hide_window(&mut cmd);
        if let Ok(st) = cmd.status().await {
            if st.success() {
                return Some(c);
            }
        }
    }
    None
}

/// Lädt die offizielle yt-dlp.exe von GitHub in den Konfigurationsordner.
pub async fn install_ytdlp(http: &reqwest::Client) -> Result<PathBuf> {
    if !cfg!(windows) {
        bail!("Automatische Installation nur unter Windows – bitte yt-dlp über den Paketmanager installieren");
    }
    let dir = bin_dir();
    tokio::fs::create_dir_all(&dir).await?;
    let dest = dir.join(exe_name());
    let tmp = dir.join("yt-dlp.exe.part");
    let resp = http.get(YTDLP_URL).send().await.context("GitHub nicht erreichbar")?;
    if !resp.status().is_success() {
        bail!("yt-dlp-Download fehlgeschlagen: HTTP {}", resp.status());
    }
    let bytes = resp.bytes().await?;
    if bytes.len() < 1_000_000 || !bytes.starts_with(b"MZ") {
        bail!("Unerwartete Antwort beim yt-dlp-Download");
    }
    tokio::fs::write(&tmp, &bytes).await?;
    tokio::fs::rename(&tmp, &dest).await?;
    Ok(dest)
}

/// `yt-dlp -U` – aktualisiert die installierte Version.
pub async fn update_ytdlp(exe: &Path) -> Result<String> {
    let mut cmd = tokio::process::Command::new(exe);
    cmd.arg("-U").stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    hide_window(&mut cmd);
    let out = cmd.output().await.context("yt-dlp konnte nicht gestartet werden")?;
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    let last = text.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("").to_string();
    if !out.status.success() {
        bail!("Update fehlgeschlagen: {last}");
    }
    Ok(last)
}

async fn run_json(exe: &Path, target: &str) -> Result<serde_json::Value> {
    let mut cmd = tokio::process::Command::new(exe);
    cmd.args(["-J", "--flat-playlist", "--no-warnings", "--encoding", "utf-8", "--", target]);
    cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
    hide_window(&mut cmd);
    let out = tokio::time::timeout(std::time::Duration::from_secs(90), cmd.output())
        .await
        .context("yt-dlp antwortet nicht")?
        .context("yt-dlp konnte nicht gestartet werden")?;
    if !out.status.success() {
        bail!("{}", last_error(&String::from_utf8_lossy(&out.stderr)));
    }
    serde_json::from_slice(&out.stdout).context("Antwort von yt-dlp nicht lesbar")
}

/// Letzte aussagekräftige Fehlerzeile aus der yt-dlp-Ausgabe.
pub fn last_error(stderr: &str) -> String {
    stderr
        .lines()
        .rev()
        .find(|l| l.contains("ERROR"))
        .or_else(|| stderr.lines().rev().find(|l| !l.trim().is_empty()))
        .map(|l| l.trim().trim_start_matches("ERROR:").trim().to_string())
        .unwrap_or_else(|| "yt-dlp-Fehler".into())
}

fn parse_listing(v: serde_json::Value, is_search: bool) -> Result<YtListing> {
    let raw: RawEntry = serde_json::from_value(crate::util::strip_nulls_owned(v))?;
    if let Some(entries) = raw.entries {
        let entries: Vec<YtEntry> = entries.into_iter().filter_map(|e| e.into_entry()).collect();
        let playlist = if is_search { None } else { raw.title.filter(|t| !t.is_empty()) };
        return Ok(YtListing { playlist, entries });
    }
    Ok(YtListing { playlist: None, entries: raw.into_entry().into_iter().collect() })
}

pub async fn search(exe: &Path, query: &str, count: u32) -> Result<YtListing> {
    let v = run_json(exe, &format!("ytsearch{count}:{query}")).await?;
    parse_listing(v, true)
}

pub async fn resolve(exe: &Path, url: &str) -> Result<YtListing> {
    let url = if url.starts_with("http") { url.to_string() } else { format!("https://{url}") };
    let v = run_json(exe, &url).await?;
    parse_listing(v, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_search() {
        let v = serde_json::json!({
            "_type": "playlist", "title": "suche", "entries": [
                {"_type": "url", "id": "abc123", "title": "Song", "channel": "Band", "duration": 201.0, "url": "https://www.youtube.com/watch?v=abc123", "view_count": null},
                {"_type": "url", "id": "", "title": "kaputt"}
            ]
        });
        let l = parse_listing(v, true).unwrap();
        assert!(l.playlist.is_none());
        assert_eq!(l.entries.len(), 1);
        assert_eq!(l.entries[0].channel, "Band");
        assert_eq!(l.entries[0].url, "https://www.youtube.com/watch?v=abc123");
    }

    #[test]
    fn parse_single() {
        let v = serde_json::json!({"id": "xyz", "title": "Video", "uploader": "Kanal", "webpage_url": "https://www.youtube.com/watch?v=xyz"});
        let l = parse_listing(v, false).unwrap();
        assert_eq!(l.entries.len(), 1);
        assert_eq!(l.entries[0].channel, "Kanal");
    }

    #[test]
    fn urls() {
        assert!(is_url("https://youtu.be/abc"));
        assert!(is_url("youtube.com/watch?v=1"));
        assert!(!is_url("daft punk"));
    }

    #[test]
    fn errors() {
        assert_eq!(last_error("[youtube] x\nERROR: [youtube] x: Video unavailable\n"), "[youtube] x: Video unavailable");
    }
}
