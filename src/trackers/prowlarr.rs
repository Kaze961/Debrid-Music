//! Prowlarr (API v1) – Indexer-Manager mit vielen Trackern.

use anyhow::{bail, Result};
use serde::Deserialize;

use super::{Category, SourceId, TorrentLink, TorrentResult};
use crate::config::ProwlarrConfig;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Cat {
    name: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Item {
    indexer: String,
    title: String,
    size: u64,
    seeders: Option<u32>,
    leechers: Option<u32>,
    publish_date: String,
    download_url: String,
    magnet_url: String,
    info_url: String,
    info_hash: String,
    protocol: String,
    categories: Vec<Cat>,
}

pub fn parse(json: &str) -> Result<Vec<TorrentResult>> {
    let items: Vec<Item> = crate::util::from_json_lenient(json)?;
    Ok(items
        .into_iter()
        .filter(|i| i.protocol.is_empty() || i.protocol == "torrent")
        .filter_map(|i| {
            let link = if !i.magnet_url.is_empty() {
                TorrentLink::Url(i.magnet_url.clone())
            } else if !i.download_url.is_empty() {
                TorrentLink::Url(i.download_url.clone())
            } else {
                return None;
            };
            Some(TorrentResult {
                source: SourceId::Prowlarr,
                tracker: format!("Prowlarr · {}", i.indexer),
                title: i.title,
                category: i.categories.first().map(|c| c.name.clone()).unwrap_or_default(),
                size: i.size,
                seeders: i.seeders,
                leechers: i.leechers,
                date: crate::util::short_date(&i.publish_date),
                details_url: (!i.info_url.is_empty()).then_some(i.info_url),
                link,
                info_hash: (!i.info_hash.is_empty()).then(|| i.info_hash.to_ascii_lowercase()),
            })
        })
        .collect())
}

pub async fn search(http: &reqwest::Client, cfg: &ProwlarrConfig, query: &str, cat: Category) -> Result<Vec<TorrentResult>> {
    if cfg.api_key.trim().is_empty() {
        bail!("Prowlarr: kein API-Key gesetzt");
    }
    let base = cfg.url.trim_end_matches('/');
    let mut q = vec![("query", query.to_string()), ("type", "search".to_string()), ("limit", "100".to_string())];
    if let Some(c) = cat.torznab() {
        q.push(("categories", c.to_string()));
    }
    let resp = http
        .get(format!("{base}/api/v1/search"))
        .query(&q)
        .header("X-Api-Key", cfg.api_key.trim())
        .timeout(std::time::Duration::from_secs(90))
        .send()
        .await?;
    if !resp.status().is_success() {
        bail!("Prowlarr antwortet mit {}", resp.status());
    }
    parse(&resp.text().await?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse_prowlarr() {
        let json = r#"[{"guid":"x","size":1000,"indexerId":1,"indexer":"1337x","title":"Album","publishDate":"2026-01-02T00:00:00Z","downloadUrl":"http://p/dl","infoUrl":"http://p/i","seeders":5,"leechers":1,"protocol":"torrent","categories":[{"id":3000,"name":"Audio"}],"magnetUrl":null,"infoHash":"ABC"}, {"protocol":"usenet","title":"x"}]"#;
        let r = super::parse(json).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].category, "Audio");
        assert_eq!(r[0].info_hash.as_deref(), Some("abc"));
    }
}
