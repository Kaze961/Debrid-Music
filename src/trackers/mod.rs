//! Torrent-Tracker: gemeinsames Ergebnisformat + parallele Suche über alle aktiven Quellen.

pub mod jackett;
pub mod piratebay;
pub mod prowlarr;
pub mod rutracker;
pub mod torznab;

use anyhow::{bail, Result};
use std::sync::Arc;

use crate::config::Settings;
use crate::torbox::TorrentPayload;

/// Woher ein Ergebnis kommt (für Download-Auflösung).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SourceId {
    RuTracker,
    PirateBay,
    Jackett,
    Prowlarr,
    Torznab(usize),
}

#[derive(Clone, Debug)]
pub enum TorrentLink {
    Magnet(String),
    /// .torrent-URL (kann auch auf einen Magnet umleiten)
    Url(String),
    /// RuTracker-Topic (Download über dl.php mit Login)
    RuTrackerTopic(u64),
}

#[derive(Clone, Debug)]
pub struct TorrentResult {
    #[allow(dead_code)]
    pub source: SourceId,
    /// Anzeigename, z.B. "RuTracker" oder "Jackett · Rutor"
    pub tracker: String,
    pub title: String,
    pub category: String,
    pub size: u64,
    pub seeders: Option<u32>,
    pub leechers: Option<u32>,
    pub date: String,
    pub details_url: Option<String>,
    pub link: TorrentLink,
    pub info_hash: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Music,
    Lossless,
    Mp3,
    All,
}

impl Category {
    pub fn label(&self) -> &'static str {
        match self {
            Category::Music => "Musik (alle)",
            Category::Lossless => "Lossless / FLAC",
            Category::Mp3 => "MP3",
            Category::All => "Alle Kategorien",
        }
    }
    /// Newznab/Torznab-Kategorien
    pub fn torznab(&self) -> Option<&'static str> {
        match self {
            Category::Music => Some("3000"),
            Category::Lossless => Some("3040"),
            Category::Mp3 => Some("3010"),
            Category::All => None,
        }
    }
}

/// Eine aktivierte Suchquelle.
#[derive(Clone, Debug)]
pub struct SourceInfo {
    pub id: SourceId,
    pub name: String,
}

pub fn enabled_sources(s: &Settings) -> Vec<SourceInfo> {
    let mut v = Vec::new();
    if s.rutracker.enabled {
        v.push(SourceInfo { id: SourceId::RuTracker, name: "RuTracker".into() });
    }
    if s.piratebay.enabled {
        v.push(SourceInfo { id: SourceId::PirateBay, name: "The Pirate Bay".into() });
    }
    if s.jackett.enabled {
        v.push(SourceInfo { id: SourceId::Jackett, name: "Jackett".into() });
    }
    if s.prowlarr.enabled {
        v.push(SourceInfo { id: SourceId::Prowlarr, name: "Prowlarr".into() });
    }
    for (i, f) in s.torznab.iter().enumerate() {
        if f.enabled && !f.url.trim().is_empty() {
            let name = if f.name.trim().is_empty() { format!("Torznab {}", i + 1) } else { f.name.clone() };
            v.push(SourceInfo { id: SourceId::Torznab(i), name });
        }
    }
    v
}

pub struct Trackers {
    pub http: reqwest::Client,
    pub http_nomagnet: reqwest::Client,
    pub rutracker: rutracker::RuTracker,
}

impl Trackers {
    pub fn new(http: reqwest::Client, http_nomagnet: reqwest::Client) -> Arc<Self> {
        Arc::new(Self { rutracker: rutracker::RuTracker::new(http_nomagnet.clone()), http, http_nomagnet })
    }

    pub async fn search(&self, s: &Settings, src: &SourceId, query: &str, cat: Category) -> Result<Vec<TorrentResult>> {
        match src {
            SourceId::RuTracker => self.rutracker.search(&s.rutracker, query).await,
            SourceId::PirateBay => piratebay::search(&self.http, &s.piratebay, query, cat).await,
            SourceId::Jackett => jackett::search(&self.http, &s.jackett, query, cat).await,
            SourceId::Prowlarr => prowlarr::search(&self.http, &s.prowlarr, query, cat).await,
            SourceId::Torznab(i) => {
                let Some(feed) = s.torznab.get(*i) else { bail!("Torznab-Feed existiert nicht mehr") };
                torznab::search(&self.http, feed, *i, query, cat).await
            }
        }
    }

    /// Magnet oder .torrent-Datei für ein Ergebnis besorgen.
    pub async fn payload(&self, s: &Settings, r: &TorrentResult) -> Result<TorrentPayload> {
        match &r.link {
            TorrentLink::Magnet(m) => Ok(TorrentPayload::Magnet(m.clone())),
            TorrentLink::RuTrackerTopic(id) => {
                let bytes = self.rutracker.download_torrent(&s.rutracker, *id).await?;
                Ok(TorrentPayload::File { name: format!("rutracker-{id}.torrent"), bytes })
            }
            TorrentLink::Url(url) => {
                if url.starts_with("magnet:") {
                    return Ok(TorrentPayload::Magnet(url.clone()));
                }
                let resp = self.http_nomagnet.get(url).send().await?;
                if resp.status().is_redirection() {
                    if let Some(loc) = resp.headers().get("location").and_then(|l| l.to_str().ok()) {
                        if loc.starts_with("magnet:") {
                            return Ok(TorrentPayload::Magnet(loc.to_string()));
                        }
                    }
                    bail!("Unerwartete Weiterleitung beim Torrent-Download");
                }
                if !resp.status().is_success() {
                    bail!("Torrent-Download fehlgeschlagen: {}", resp.status());
                }
                let bytes = resp.bytes().await?.to_vec();
                if bytes.first() != Some(&b'd') {
                    // Kein Bencode → evtl. Magnet als Text
                    let text = String::from_utf8_lossy(&bytes);
                    if let Some(pos) = text.find("magnet:?") {
                        let m: String = text[pos..].chars().take_while(|c| !c.is_whitespace() && *c != '"' && *c != '<').collect();
                        return Ok(TorrentPayload::Magnet(m));
                    }
                    bail!("Antwort ist keine .torrent-Datei");
                }
                let name = format!("{}.torrent", crate::util::sanitize_filename(&r.title));
                Ok(TorrentPayload::File { name, bytes })
            }
        }
    }
}

pub fn parse_u32(s: &str) -> Option<u32> {
    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}
