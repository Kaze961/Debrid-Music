//! Generischer Torznab-Feed (Jackett-/Prowlarr-Einzelindexer, bitmagnet, …).

use anyhow::{bail, Result};

use super::{Category, SourceId, TorrentLink, TorrentResult};
use crate::config::TorznabFeed;

pub fn parse(xml: &str, idx: usize, feed_name: &str) -> Result<Vec<TorrentResult>> {
    let doc = roxmltree::Document::parse(xml)?;
    if let Some(err) = doc.descendants().find(|n| n.has_tag_name("error")) {
        bail!("Torznab-Fehler: {}", err.attribute("description").unwrap_or("unbekannt"));
    }
    let mut out = Vec::new();
    for item in doc.descendants().filter(|n| n.has_tag_name("item")) {
        let child = |name: &str| item.children().find(|c| c.tag_name().name() == name && c.tag_name().namespace().is_none_or(|ns| !ns.contains("torznab")));
        let text = |name: &str| child(name).and_then(|c| c.text()).unwrap_or("").trim().to_string();
        let attr = |name: &str| {
            item.children()
                .find(|c| c.tag_name().name() == "attr" && c.attribute("name") == Some(name))
                .and_then(|c| c.attribute("value"))
                .map(|s| s.to_string())
        };
        let title = text("title");
        if title.is_empty() {
            continue;
        }
        let enclosure = child("enclosure").and_then(|e| e.attribute("url")).map(|s| s.to_string());
        let magnet = attr("magneturl");
        let link_url = text("link");
        let link = if let Some(m) = magnet.clone().filter(|m| !m.is_empty()) {
            TorrentLink::Magnet(m)
        } else if let Some(e) = enclosure.filter(|e| !e.is_empty()) {
            TorrentLink::Url(e)
        } else if !link_url.is_empty() {
            TorrentLink::Url(link_url)
        } else {
            continue;
        };
        let size = attr("size")
            .and_then(|s| s.parse().ok())
            .or_else(|| text("size").parse().ok())
            .or_else(|| child("enclosure").and_then(|e| e.attribute("length")).and_then(|l| l.parse().ok()))
            .unwrap_or(0);
        let seeders = attr("seeders").and_then(|s| s.parse().ok());
        let peers: Option<u32> = attr("peers").and_then(|s| s.parse().ok());
        let leechers = attr("leechers").and_then(|s| s.parse().ok()).or(match (peers, seeders) {
            (Some(p), Some(s)) => Some(p.saturating_sub(s)),
            _ => None,
        });
        let hash = attr("infohash").map(|h| h.to_ascii_lowercase()).or_else(|| magnet.as_deref().and_then(crate::util::magnet_hash));
        let comments = text("comments");
        out.push(TorrentResult {
            source: SourceId::Torznab(idx),
            tracker: feed_name.to_string(),
            title,
            category: text("category"),
            size,
            seeders,
            leechers,
            date: text("pubDate").split_whitespace().skip(1).take(3).collect::<Vec<_>>().join(" "),
            details_url: (!comments.is_empty()).then_some(comments),
            link,
            info_hash: hash,
        });
    }
    Ok(out)
}

pub async fn search(http: &reqwest::Client, feed: &TorznabFeed, idx: usize, query: &str, cat: Category) -> Result<Vec<TorrentResult>> {
    let url = feed.url.trim();
    let url = if url.contains("/api") { url.to_string() } else { format!("{}/api", url.trim_end_matches('/')) };
    let mut q = vec![("t", "search".to_string()), ("q", query.to_string())];
    if !feed.api_key.trim().is_empty() {
        q.push(("apikey", feed.api_key.trim().to_string()));
    }
    if let Some(c) = cat.torznab() {
        q.push(("cat", c.to_string()));
    }
    let resp = http.get(url).query(&q).timeout(std::time::Duration::from_secs(90)).send().await?;
    if !resp.status().is_success() {
        bail!("{} antwortet mit {}", feed.name, resp.status());
    }
    let name = if feed.name.trim().is_empty() { "Torznab".to_string() } else { feed.name.clone() };
    parse(&resp.text().await?, idx, &name)
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse_torznab() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom" xmlns:torznab="http://torznab.com/schemas/2015/feed">
<channel><title>x</title>
<item>
  <title>Artist - Album (2020) FLAC</title>
  <guid>1</guid>
  <link>http://jackett/dl/1</link>
  <comments>http://tracker/details/1</comments>
  <pubDate>Mon, 02 Nov 2026 10:00:00 +0100</pubDate>
  <size>524288000</size>
  <category>3040</category>
  <enclosure url="http://jackett/dl/1" length="524288000" type="application/x-bittorrent" />
  <torznab:attr name="seeders" value="20" />
  <torznab:attr name="peers" value="25" />
  <torznab:attr name="infohash" value="ABCDEF" />
</item>
</channel></rss>"#;
        let r = super::parse(xml, 0, "Test").unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].seeders, Some(20));
        assert_eq!(r[0].leechers, Some(5));
        assert_eq!(r[0].size, 524288000);
        assert_eq!(r[0].date, "02 Nov 2026");
        assert_eq!(r[0].info_hash.as_deref(), Some("abcdef"));
    }
}
