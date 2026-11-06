//! The Pirate Bay über die öffentliche apibay-JSON-API (kein Login nötig).

use anyhow::{bail, Result};
use serde::Deserialize;

use super::{Category, SourceId, TorrentLink, TorrentResult};
use crate::config::PirateBayConfig;

const TRACKERS: [&str; 8] = [
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://exodus.desync.com:6969/announce",
    "udp://tracker.openbittorrent.com:6969/announce",
    "udp://open.demonii.com:1337/announce",
    "udp://tracker.tiny-vps.com:6969/announce",
    "http://tracker.opentrackr.org:1337/announce",
];

#[derive(Debug, Deserialize)]
struct Item {
    id: String,
    name: String,
    info_hash: String,
    leechers: String,
    seeders: String,
    size: String,
    added: String,
    category: String,
}

pub fn magnet(hash: &str, name: &str) -> String {
    let mut m = format!("magnet:?xt=urn:btih:{hash}&dn={}", url::form_urlencoded::byte_serialize(name.as_bytes()).collect::<String>());
    for t in TRACKERS {
        m.push_str("&tr=");
        m.push_str(&url::form_urlencoded::byte_serialize(t.as_bytes()).collect::<String>());
    }
    m
}

fn category_name(c: &str) -> &'static str {
    match c {
        "101" => "Musik",
        "102" => "Hörbuch",
        "103" => "Sound-Clips",
        "104" => "FLAC",
        "199" => "Audio (sonstiges)",
        c if c.starts_with('1') => "Audio",
        c if c.starts_with('2') => "Video",
        c if c.starts_with('3') => "Software",
        c if c.starts_with('4') => "Spiele",
        c if c.starts_with('6') => "Sonstiges",
        _ => "?",
    }
}

pub fn parse(json: &str) -> Result<Vec<TorrentResult>> {
    let items: Vec<Item> = serde_json::from_str(json)?;
    Ok(items
        .into_iter()
        .filter(|i| i.id != "0" && i.info_hash.chars().any(|c| c != '0'))
        .map(|i| TorrentResult {
            source: SourceId::PirateBay,
            tracker: "The Pirate Bay".into(),
            category: category_name(&i.category).into(),
            size: i.size.parse().unwrap_or(0),
            seeders: i.seeders.parse().ok(),
            leechers: i.leechers.parse().ok(),
            date: i.added.parse::<i64>().map(crate::util::unix_to_date).unwrap_or_default(),
            details_url: Some(format!("https://thepiratebay.org/description.php?id={}", i.id)),
            link: TorrentLink::Magnet(magnet(&i.info_hash, &i.name)),
            info_hash: Some(i.info_hash.to_ascii_lowercase()),
            title: i.name,
        })
        .collect())
}

pub async fn search(http: &reqwest::Client, cfg: &PirateBayConfig, query: &str, cat: Category) -> Result<Vec<TorrentResult>> {
    let base = cfg.api_url.trim_end_matches('/');
    let cat = match cat {
        Category::Music | Category::Mp3 => "100",
        Category::Lossless => "104",
        Category::All => "0",
    };
    let resp = http.get(format!("{base}/q.php")).query(&[("q", query), ("cat", cat)]).send().await?;
    if !resp.status().is_success() {
        bail!("apibay antwortet mit {}", resp.status());
    }
    parse(&resp.text().await?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse_apibay() {
        let json = r#"[{"id":"123","name":"Daft Punk - Discovery (2001) [FLAC]","info_hash":"0123456789ABCDEF0123456789ABCDEF01234567","leechers":"3","seeders":"45","num_files":"14","size":"471859200","username":"x","added":"1700000000","status":"vip","category":"104","imdb":""}]"#;
        let r = super::parse(json).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].seeders, Some(45));
        assert_eq!(r[0].category, "FLAC");
        assert!(matches!(&r[0].link, super::TorrentLink::Magnet(m) if m.starts_with("magnet:?xt=urn:btih:0123")));
        let none = r#"[{"id":"0","name":"No results returned","info_hash":"0000000000000000000000000000000000000000","leechers":"0","seeders":"0","num_files":"0","size":"0","username":"","added":"0","status":"member","category":"0","imdb":""}]"#;
        assert!(super::parse(none).unwrap().is_empty());
    }
}
