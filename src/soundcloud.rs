//! SoundCloud-API (api-v2): Suche, URL-Auflösung und Auswahl des besten Streams.
//!
//! Qualitätsreihenfolge bei „Beste Qualität":
//!   1. Original-Datei (wenn der Künstler Downloads erlaubt – oft WAV/FLAC/320er MP3)
//!   2. AAC 256 kbps (nur mit Go+-OAuth-Token)
//!   3. AAC 160 kbps (HLS)
//!   4. Opus 64 kbps (HLS)
//!   5. MP3 128 kbps (progressiv/HLS)
//! Verschlüsselte (DRM-)Streams werden bewusst nicht verwendet.

use anyhow::{anyhow, bail, Context, Result};
use regex::Regex;
use serde::Deserialize;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::config::FormatPreference;

const API: &str = "https://api-v2.soundcloud.com";

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct User {
    pub id: u64,
    pub username: String,
    pub permalink_url: String,
    pub avatar_url: Option<String>,
    pub followers_count: Option<u64>,
    pub track_count: Option<u64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TranscodingFormat {
    pub protocol: String,
    pub mime_type: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Transcoding {
    pub url: String,
    pub preset: String,
    pub duration: u64,
    pub snipped: bool,
    pub format: TranscodingFormat,
    pub quality: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Media {
    pub transcodings: Vec<Transcoding>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct PublisherMetadata {
    pub artist: Option<String>,
    pub album_title: Option<String>,
    pub release_title: Option<String>,
    pub isrc: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Track {
    pub id: u64,
    pub title: String,
    pub user: User,
    pub duration: u64,
    pub full_duration: u64,
    pub artwork_url: Option<String>,
    pub permalink_url: String,
    pub genre: Option<String>,
    pub created_at: Option<String>,
    pub release_date: Option<String>,
    pub display_date: Option<String>,
    pub playback_count: Option<u64>,
    pub likes_count: Option<u64>,
    pub downloadable: bool,
    pub has_downloads_left: bool,
    pub policy: Option<String>,
    pub media: Media,
    pub track_authorization: Option<String>,
    pub description: Option<String>,
    pub label_name: Option<String>,
    pub publisher_metadata: Option<PublisherMetadata>,
    pub streamable: Option<bool>,
}

impl Track {
    /// Ist nur ein Teil der Track-Daten vorhanden (z.B. in Playlists)?
    pub fn is_stub(&self) -> bool {
        self.title.is_empty() || self.media.transcodings.is_empty() && self.permalink_url.is_empty()
    }

    pub fn artist(&self) -> String {
        self.publisher_metadata
            .as_ref()
            .and_then(|m| m.artist.clone())
            .filter(|a| !a.trim().is_empty())
            .unwrap_or_else(|| self.user.username.clone())
    }

    pub fn artwork(&self, size: &str) -> Option<String> {
        let url = self.artwork_url.clone().or_else(|| self.user.avatar_url.clone())?;
        Some(url.replace("-large.", &format!("-{size}.")))
    }

    pub fn year(&self) -> Option<u32> {
        let d = self.release_date.as_ref().or(self.display_date.as_ref()).or(self.created_at.as_ref())?;
        d.get(0..4)?.parse().ok()
    }

    /// Nur 30-Sekunden-Vorschau verfügbar (Go+-Track)?
    pub fn preview_only(&self) -> bool {
        let usable: Vec<_> = self.media.transcodings.iter().filter(|t| !is_encrypted(t)).collect();
        !usable.is_empty() && usable.iter().all(|t| t.snipped)
    }

    pub fn original_available(&self) -> bool {
        self.downloadable && self.has_downloads_left
    }

    /// Kurzes Label der besten verfügbaren Qualität für die Anzeige.
    pub fn quality_badge(&self, has_oauth: bool) -> &'static str {
        if self.original_available() {
            return "Original";
        }
        let ts: Vec<_> = self.media.transcodings.iter().filter(|t| !is_encrypted(t) && !t.snipped).collect();
        if ts.is_empty() {
            return if self.preview_only() { "Vorschau" } else { "–" };
        }
        if has_oauth && ts.iter().any(|t| codec_of(t) == Codec::Aac && t.quality == "hq") {
            return "AAC 256";
        }
        if ts.iter().any(|t| codec_of(t) == Codec::Aac) {
            return "AAC 160";
        }
        if ts.iter().any(|t| codec_of(t) == Codec::Opus) {
            return "Opus";
        }
        "MP3 128"
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Playlist {
    pub id: u64,
    pub title: String,
    pub user: User,
    pub tracks: Vec<Track>,
    pub track_count: u64,
    pub artwork_url: Option<String>,
    pub permalink_url: String,
    pub is_album: bool,
    pub set_type: Option<String>,
    pub duration: u64,
    pub release_date: Option<String>,
    pub created_at: Option<String>,
}

impl Playlist {
    pub fn artwork(&self, size: &str) -> Option<String> {
        let url = self
            .artwork_url
            .clone()
            .or_else(|| self.tracks.first().and_then(|t| t.artwork_url.clone()))
            .or_else(|| self.user.avatar_url.clone())?;
        Some(url.replace("-large.", &format!("-{size}.")))
    }
    pub fn kind_label(&self) -> &'static str {
        match self.set_type.as_deref() {
            Some("album") => "Album",
            Some("ep") => "EP",
            Some("single") => "Single",
            Some("compilation") => "Compilation",
            _ if self.is_album => "Album",
            _ => "Playlist",
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Collection<T> {
    pub collection: Vec<T>,
    pub next_href: Option<String>,
    pub total_results: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchKind {
    Tracks,
    Playlists,
    Albums,
    Users,
}

impl SearchKind {
    pub fn label(&self) -> &'static str {
        match self {
            SearchKind::Tracks => "Tracks",
            SearchKind::Playlists => "Playlists",
            SearchKind::Albums => "Alben",
            SearchKind::Users => "Künstler",
        }
    }
    fn endpoint(&self) -> &'static str {
        match self {
            SearchKind::Tracks => "search/tracks",
            SearchKind::Playlists => "search/playlists_without_albums",
            SearchKind::Albums => "search/albums",
            SearchKind::Users => "search/users",
        }
    }
}

/// Ergebnis einer Suche oder URL-Auflösung.
#[derive(Clone, Debug)]
pub enum ScPage {
    Tracks(Vec<Track>, Option<String>),
    Playlists(Vec<Playlist>, Option<String>),
    Users(Vec<User>, Option<String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    Mp3,
    Opus,
    Aac,
    Other,
}

fn codec_of(t: &Transcoding) -> Codec {
    let m = t.format.mime_type.to_ascii_lowercase();
    let p = t.preset.to_ascii_lowercase();
    if m.contains("mpeg") && !m.contains("mpegurl") || p.starts_with("mp3") {
        Codec::Mp3
    } else if m.contains("opus") || p.starts_with("opus") {
        Codec::Opus
    } else if m.contains("mp4") || m.contains("aac") || p.starts_with("aac") {
        Codec::Aac
    } else {
        Codec::Other
    }
}

fn is_encrypted(t: &Transcoding) -> bool {
    let p = t.format.protocol.to_ascii_lowercase();
    p.contains("encrypted") || p.contains("drm") || (p != "progressive" && p != "hls")
}

/// Was tatsächlich heruntergeladen wird.
#[derive(Clone, Debug)]
pub enum StreamSource {
    /// Direkte Datei (Original-Download oder progressives MP3)
    Direct { url: String, ext: String, label: String },
    /// HLS-Playlist (m3u8)
    Hls { url: String, ext: String, codec: Codec, label: String },
}

impl StreamSource {
    pub fn label(&self) -> &str {
        match self {
            StreamSource::Direct { label, .. } | StreamSource::Hls { label, .. } => label,
        }
    }
}

pub struct SoundCloud {
    http: reqwest::Client,
    client_id: Mutex<Option<String>>,
    override_id: Mutex<String>,
    oauth: Mutex<String>,
}

impl SoundCloud {
    pub fn new(http: reqwest::Client) -> Arc<Self> {
        Arc::new(Self {
            http,
            client_id: Mutex::new(None),
            override_id: Mutex::new(String::new()),
            oauth: Mutex::new(String::new()),
        })
    }

    pub async fn configure(&self, client_id_override: &str, oauth: &str) {
        let new = client_id_override.trim().to_string();
        let mut ov = self.override_id.lock().await;
        if *ov != new {
            *ov = new;
            *self.client_id.lock().await = None;
        }
        *self.oauth.lock().await = oauth.trim().trim_start_matches("OAuth ").to_string();
    }

    pub async fn has_oauth(&self) -> bool {
        !self.oauth.lock().await.is_empty()
    }

    /// client_id ermitteln: Override > Cache > von soundcloud.com auslesen.
    pub async fn client_id(&self) -> Result<String> {
        let ov = self.override_id.lock().await.clone();
        if !ov.is_empty() {
            return Ok(ov);
        }
        if let Some(id) = self.client_id.lock().await.clone() {
            return Ok(id);
        }
        let id = self.scrape_client_id().await?;
        *self.client_id.lock().await = Some(id.clone());
        Ok(id)
    }

    pub async fn refresh_client_id(&self) -> Result<String> {
        *self.client_id.lock().await = None;
        self.client_id().await
    }

    async fn scrape_client_id(&self) -> Result<String> {
        let html = self
            .http
            .get("https://soundcloud.com/")
            .send()
            .await
            .context("soundcloud.com nicht erreichbar")?
            .text()
            .await?;

        // Neuere Seiten: Hydration-Daten enthalten die ID direkt
        let hydr = Regex::new(r#""hydratable"\s*:\s*"apiClient"\s*,\s*"data"\s*:\s*\{\s*"id"\s*:\s*"([0-9a-zA-Z]{32})""#).unwrap();
        if let Some(c) = hydr.captures(&html) {
            return Ok(c[1].to_string());
        }

        // Klassisch: in einem der JS-Bundles steht client_id:"..."
        let script_re = Regex::new(r#"<script[^>]+src="([^"]+)""#).unwrap();
        let id_re = Regex::new(r#"client_id\s*[:=]\s*"([0-9a-zA-Z]{32})""#).unwrap();
        let srcs: Vec<String> = script_re.captures_iter(&html).map(|c| c[1].to_string()).collect();
        for src in srcs.iter().rev() {
            let Ok(resp) = self.http.get(src).send().await else { continue };
            let Ok(js) = resp.text().await else { continue };
            if let Some(c) = id_re.captures(&js) {
                return Ok(c[1].to_string());
            }
        }
        bail!("SoundCloud client_id konnte nicht ermittelt werden – bitte in den Einstellungen manuell eintragen")
    }

    async fn get_json<T: for<'de> Deserialize<'de>>(&self, url: &str, query: &[(&str, String)]) -> Result<T> {
        for attempt in 0..2 {
            let cid = self.client_id().await?;
            let mut req = self.http.get(url).query(query).query(&[("client_id", cid.as_str())]);
            let oauth = self.oauth.lock().await.clone();
            if !oauth.is_empty() {
                req = req.header("Authorization", format!("OAuth {oauth}"));
            }
            let resp = req.send().await?;
            let status = resp.status();
            if (status == 401 || status == 403) && attempt == 0 && self.override_id.lock().await.is_empty() {
                // client_id abgelaufen → neu holen
                *self.client_id.lock().await = None;
                continue;
            }
            if !status.is_success() {
                bail!("SoundCloud-API antwortet mit {status}");
            }
            let text = resp.text().await?;
            return crate::util::from_json_lenient(&text).with_context(|| "Unerwartete Antwort der SoundCloud-API");
        }
        Err(anyhow!("SoundCloud: Zugriff verweigert"))
    }

    pub async fn search(&self, query: &str, kind: SearchKind) -> Result<ScPage> {
        let url = format!("{API}/{}", kind.endpoint());
        let q = vec![
            ("q", query.to_string()),
            ("limit", "40".to_string()),
            ("offset", "0".to_string()),
            ("linked_partitioning", "1".to_string()),
        ];
        self.fetch_page(&url, &q, kind).await
    }

    /// Nächste Seite über `next_href`.
    pub async fn next_page(&self, next_href: &str, kind: SearchKind) -> Result<ScPage> {
        // next_href enthält bereits alle Parameter außer client_id
        let mut url = url::Url::parse(next_href)?;
        let pairs: Vec<(String, String)> =
            url.query_pairs().filter(|(k, _)| k != "client_id").map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
        url.set_query(None);
        let q: Vec<(&str, String)> = pairs.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
        self.fetch_page(url.as_str(), &q, kind).await
    }

    async fn fetch_page(&self, url: &str, q: &[(&str, String)], kind: SearchKind) -> Result<ScPage> {
        Ok(match kind {
            SearchKind::Tracks => {
                let c: Collection<Track> = self.get_json(url, q).await?;
                ScPage::Tracks(c.collection, c.next_href)
            }
            SearchKind::Playlists | SearchKind::Albums => {
                let c: Collection<Playlist> = self.get_json(url, q).await?;
                ScPage::Playlists(c.collection, c.next_href)
            }
            SearchKind::Users => {
                let c: Collection<User> = self.get_json(url, q).await?;
                ScPage::Users(c.collection, c.next_href)
            }
        })
    }

    /// Eine soundcloud.com-URL auflösen (Track, Set/Album oder Profil).
    pub async fn resolve(&self, link: &str) -> Result<ScPage> {
        let link = link.trim().replace("m.soundcloud.com", "soundcloud.com");
        let mut v: serde_json::Value = self.get_json(&format!("{API}/resolve"), &[("url", link.clone())]).await?;
        crate::util::strip_nulls(&mut v);
        match v.get("kind").and_then(|k| k.as_str()) {
            Some("track") => Ok(ScPage::Tracks(vec![serde_json::from_value(v)?], None)),
            Some("playlist") | Some("system-playlist") => {
                let mut p: Playlist = serde_json::from_value(v)?;
                self.complete_playlist(&mut p).await?;
                Ok(ScPage::Playlists(vec![p], None))
            }
            Some("user") => {
                let u: User = serde_json::from_value(v)?;
                self.user_tracks(u.id).await
            }
            other => bail!("Nicht unterstützter Link-Typ: {:?}", other),
        }
    }

    pub async fn user_tracks(&self, user_id: u64) -> Result<ScPage> {
        let c: Collection<Track> = self
            .get_json(
                &format!("{API}/users/{user_id}/tracks"),
                &[("limit", "50".into()), ("linked_partitioning", "1".into())],
            )
            .await?;
        Ok(ScPage::Tracks(c.collection, c.next_href))
    }

    /// Playlists enthalten oft nur Track-IDs → vollständige Daten nachladen.
    pub async fn complete_playlist(&self, p: &mut Playlist) -> Result<()> {
        if p.tracks.is_empty() && p.track_count > 0 {
            let full: Playlist = self.get_json(&format!("{API}/playlists/{}", p.id), &[]).await?;
            p.tracks = full.tracks;
        }
        let stub_ids: Vec<u64> = p.tracks.iter().filter(|t| t.is_stub()).map(|t| t.id).collect();
        if stub_ids.is_empty() {
            return Ok(());
        }
        let mut fetched: Vec<Track> = Vec::new();
        for chunk in stub_ids.chunks(50) {
            let ids = chunk.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
            let mut part: Vec<Track> = self.get_json(&format!("{API}/tracks"), &[("ids", ids)]).await?;
            fetched.append(&mut part);
        }
        for t in p.tracks.iter_mut() {
            if t.is_stub() {
                if let Some(f) = fetched.iter().find(|f| f.id == t.id) {
                    *t = f.clone();
                }
            }
        }
        p.tracks.retain(|t| !t.is_stub());
        Ok(())
    }

    /// Bei Bedarf Track-Daten frisch laden (track_authorization läuft ab).
    pub async fn refresh_track(&self, id: u64) -> Result<Track> {
        self.get_json(&format!("{API}/tracks/{id}"), &[]).await
    }

    /// Beste Quelle anhand der Einstellungen wählen.
    pub async fn best_stream(&self, t: &Track, pref: FormatPreference, use_original: bool) -> Result<StreamSource> {
        // 1. Original-Datei
        if use_original && t.original_available() && pref == FormatPreference::Best {
            match self.original_download(t).await {
                Ok(Some(src)) => return Ok(src),
                Ok(None) => {}
                Err(e) => eprintln!("Original-Download nicht möglich: {e:#}"),
            }
        }

        let has_oauth = self.has_oauth().await;
        let mut candidates: Vec<&Transcoding> =
            t.media.transcodings.iter().filter(|x| !is_encrypted(x) && !x.url.is_empty()).collect();
        if candidates.is_empty() {
            bail!("Für diesen Track gibt es keinen frei verfügbaren Stream (evtl. DRM-geschützt oder regional gesperrt)");
        }
        // Vollständige Streams vor Vorschauen
        if candidates.iter().any(|x| !x.snipped) {
            candidates.retain(|x| !x.snipped);
        }

        let score = |x: &Transcoding| -> i32 {
            let codec = codec_of(x);
            let hq = x.quality == "hq";
            let base = match pref {
                FormatPreference::Best => match codec {
                    Codec::Aac if hq => 100,
                    Codec::Aac => 80,
                    Codec::Opus => 60,
                    Codec::Mp3 => 50,
                    Codec::Other => 10,
                },
                FormatPreference::PreferMp3 => match codec {
                    Codec::Mp3 => 100,
                    Codec::Aac => 60,
                    Codec::Opus => 50,
                    Codec::Other => 10,
                },
                FormatPreference::PreferOpus => match codec {
                    Codec::Opus => 100,
                    Codec::Aac => 60,
                    Codec::Mp3 => 50,
                    Codec::Other => 10,
                },
            };
            // HQ ohne OAuth funktioniert nicht
            let hq_penalty = if hq && !has_oauth { -200 } else { 0 };
            // Progressiv ist robuster als HLS
            let prog = if x.format.protocol == "progressive" { 5 } else { 0 };
            base + hq_penalty + prog
        };
        candidates.sort_by_key(|x| -score(x));

        let mut last_err = anyhow!("kein Stream");
        for tc in candidates {
            match self.stream_url(t, tc).await {
                Ok(url) => {
                    let codec = codec_of(tc);
                    let (ext, label) = match codec {
                        Codec::Aac if tc.quality == "hq" => ("m4a", "AAC 256 kbps"),
                        Codec::Aac => ("m4a", "AAC 160 kbps"),
                        Codec::Opus => ("opus", "Opus 64 kbps"),
                        Codec::Mp3 => ("mp3", "MP3 128 kbps"),
                        Codec::Other => ("bin", "Unbekannt"),
                    };
                    let label = if tc.snipped { format!("{label} (nur Vorschau!)") } else { label.to_string() };
                    return Ok(if tc.format.protocol == "progressive" {
                        StreamSource::Direct { url, ext: ext.into(), label }
                    } else {
                        StreamSource::Hls { url, ext: ext.into(), codec, label }
                    });
                }
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }

    async fn stream_url(&self, t: &Track, tc: &Transcoding) -> Result<String> {
        #[derive(Deserialize)]
        struct U {
            url: String,
        }
        let mut q = vec![];
        if let Some(a) = &t.track_authorization {
            q.push(("track_authorization", a.clone()));
        }
        let u: U = self.get_json(&tc.url, &q).await?;
        Ok(u.url)
    }

    async fn original_download(&self, t: &Track) -> Result<Option<StreamSource>> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct D {
            redirect_uri: Option<String>,
        }
        let d: D = self.get_json(&format!("{API}/tracks/{}/download", t.id), &[]).await?;
        let Some(url) = d.redirect_uri else { return Ok(None) };
        // Dateityp über HEAD bestimmen
        let resp = self.http.head(&url).send().await?;
        let mut ext = String::new();
        if let Some(cd) = resp.headers().get("content-disposition").and_then(|v| v.to_str().ok()) {
            if let Some(name) = cd.split("filename=").nth(1) {
                let name = name.trim_matches(|c| c == '"' || c == '\'' || c == ';' || c == ' ');
                if let Some(e) = name.rsplit('.').next() {
                    if e.len() <= 5 && e != name {
                        ext = e.to_ascii_lowercase();
                    }
                }
            }
        }
        if ext.is_empty() {
            let ct = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
            ext = match ct.as_str() {
                c if c.contains("wav") => "wav",
                c if c.contains("flac") => "flac",
                c if c.contains("aiff") => "aiff",
                c if c.contains("ogg") => "ogg",
                c if c.contains("mp4") || c.contains("m4a") || c.contains("aac") => "m4a",
                c if c.contains("zip") => "zip",
                _ => "mp3",
            }
            .into();
        }
        let label = format!("Original ({})", ext.to_uppercase());
        Ok(Some(StreamSource::Direct { url: resp.url().to_string(), ext, label }))
    }
}

/// Einfache m3u8-Auswertung: (Init-Segment, Segmente).
pub fn parse_m3u8(base: &str, text: &str) -> Result<(Option<String>, Vec<String>)> {
    let base = url::Url::parse(base)?;
    let mut init = None;
    let mut segs = Vec::new();
    let map_re = Regex::new(r#"#EXT-X-MAP:.*URI="([^"]+)""#).unwrap();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("#EXT-X-KEY") && !line.contains("METHOD=NONE") {
            bail!("Verschlüsselter Stream – wird nicht unterstützt");
        }
        if let Some(c) = map_re.captures(line) {
            init = Some(base.join(&c[1])?.to_string());
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        segs.push(base.join(line)?.to_string());
    }
    if segs.is_empty() {
        bail!("Leere HLS-Playlist");
    }
    Ok((init, segs))
}

pub fn is_soundcloud_url(s: &str) -> bool {
    let s = s.trim().to_ascii_lowercase();
    s.starts_with("https://soundcloud.com/")
        || s.starts_with("http://soundcloud.com/")
        || s.starts_with("https://m.soundcloud.com/")
        || s.starts_with("https://on.soundcloud.com/")
        || s.starts_with("soundcloud.com/")
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACK_JSON: &str = r#"{
      "id": 123, "kind": "track", "title": "Test Song", "duration": 200000, "full_duration": 200000,
      "artwork_url": "https://i1.sndcdn.com/artworks-abc-large.jpg",
      "permalink_url": "https://soundcloud.com/a/b", "downloadable": false, "has_downloads_left": true,
      "user": {"id": 1, "username": "DJ Test", "permalink_url": "https://soundcloud.com/a", "avatar_url": null},
      "track_authorization": "xyz",
      "publisher_metadata": {"id": 123, "artist": "Real Artist", "album_title": "Album"},
      "media": {"transcodings": [
        {"url": "https://api-v2.soundcloud.com/media/soundcloud:tracks:123/a/stream/hls", "preset": "mp3_1_0", "duration": 200000, "snipped": false,
         "format": {"protocol": "hls", "mime_type": "audio/mpeg"}, "quality": "sq"},
        {"url": "https://api-v2.soundcloud.com/media/soundcloud:tracks:123/b/stream/progressive", "preset": "mp3_1_0", "duration": 200000, "snipped": false,
         "format": {"protocol": "progressive", "mime_type": "audio/mpeg"}, "quality": "sq"},
        {"url": "https://api-v2.soundcloud.com/media/soundcloud:tracks:123/c/stream/hls", "preset": "aac_160k", "duration": 200000, "snipped": false,
         "format": {"protocol": "hls", "mime_type": "audio/mp4; codecs=\"mp4a.40.2\""}, "quality": "sq"},
        {"url": "https://api-v2.soundcloud.com/media/soundcloud:tracks:123/d/stream/hls", "preset": "opus_0_0", "duration": 200000, "snipped": false,
         "format": {"protocol": "hls", "mime_type": "audio/ogg; codecs=\"opus\""}, "quality": "sq"},
        {"url": "https://api-v2.soundcloud.com/media/soundcloud:tracks:123/e/stream/hls", "preset": "abr_sq", "duration": 200000, "snipped": false,
         "format": {"protocol": "ctr-encrypted-hls", "mime_type": "audio/mp4"}, "quality": "sq"}
      ]}
    }"#;

    #[test]
    fn parse_track() {
        let t: Track = serde_json::from_str(TRACK_JSON).unwrap();
        assert_eq!(t.artist(), "Real Artist");
        assert_eq!(t.artwork("t500x500").unwrap(), "https://i1.sndcdn.com/artworks-abc-t500x500.jpg");
        assert_eq!(t.quality_badge(false), "AAC 160");
        assert!(!t.preview_only());
        assert!(is_encrypted(&t.media.transcodings[4]));
        assert_eq!(codec_of(&t.media.transcodings[2]), Codec::Aac);
        assert_eq!(codec_of(&t.media.transcodings[3]), Codec::Opus);
        assert_eq!(codec_of(&t.media.transcodings[0]), Codec::Mp3);
    }

    #[test]
    fn m3u8() {
        let txt = "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:10.0,\nseg1.m4s\n#EXTINF:10.0,\nhttps://cdn.example/seg2.m4s\n#EXT-X-ENDLIST\n";
        let (init, segs) = parse_m3u8("https://cf-hls.example/path/playlist.m3u8?x=1", txt).unwrap();
        assert_eq!(init.unwrap(), "https://cf-hls.example/path/init.mp4");
        assert_eq!(segs, vec!["https://cf-hls.example/path/seg1.m4s", "https://cdn.example/seg2.m4s"]);
        assert!(parse_m3u8("https://x/", "#EXT-X-KEY:METHOD=AES-128,URI=\"k\"\nseg").is_err());
    }

    #[test]
    fn playlist_stubs() {
        let p: Playlist = serde_json::from_str(
            r#"{"id":5,"title":"Set","track_count":2,"tracks":[{"id":1,"kind":"track","monetization_model":"x","policy":"ALLOW"}]}"#,
        )
        .unwrap();
        assert!(p.tracks[0].is_stub());
    }
}
