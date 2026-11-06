//! Jackett (JSON-API) – bündelt hunderte öffentliche und private Tracker.

use anyhow::{bail, Result};
use serde::Deserialize;

use super::{Category, SourceId, TorrentLink, TorrentResult};
use crate::config::JackettConfig;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Item {
    tracker: String,
    category_desc: String,
    title: String,
    link: String,
    details: String,
    publish_date: String,
    size: u64,
    seeders: Option<u32>,
    peers: Option<u32>,
    info_hash: String,
    magnet_uri: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Resp {
    results: Vec<Item>,
}

pub fn parse(json: &str) -> Result<Vec<TorrentResult>> {
    let r: Resp = crate::util::from_json_lenient(json)?;
    Ok(r.results
        .into_iter()
        .filter_map(|i| {
            let link = if !i.magnet_uri.is_empty() {
                TorrentLink::Magnet(i.magnet_uri.clone())
            } else if !i.link.is_empty() {
                TorrentLink::Url(i.link.clone())
            } else {
                return None;
            };
            let hash = if !i.info_hash.is_empty() { Some(i.info_hash.to_ascii_lowercase()) } else { crate::util::magnet_hash(&i.magnet_uri) };
            Some(TorrentResult {
                source: SourceId::Jackett,
                tracker: format!("Jackett · {}", i.tracker),
                title: i.title,
                category: i.category_desc,
                size: i.size,
                seeders: i.seeders,
                leechers: match (i.peers, i.seeders) {
                    (Some(p), Some(s)) => Some(p.saturating_sub(s)),
                    (p, _) => p,
                },
                date: crate::util::short_date(&i.publish_date),
                details_url: (!i.details.is_empty()).then_some(i.details),
                link,
                info_hash: hash,
            })
        })
        .collect())
}

pub async fn search(http: &reqwest::Client, cfg: &JackettConfig, query: &str, cat: Category) -> Result<Vec<TorrentResult>> {
    if cfg.api_key.trim().is_empty() {
        bail!("Jackett: kein API-Key gesetzt");
    }
    let base = cfg.url.trim_end_matches('/');
    let indexer = if cfg.indexer.trim().is_empty() { "all" } else { cfg.indexer.trim() };
    let mut q = vec![("apikey", cfg.api_key.trim().to_string()), ("Query", query.to_string())];
    if let Some(c) = cat.torznab() {
        q.push(("Category[]", c.to_string()));
    }
    let resp = http
        .get(format!("{base}/api/v2.0/indexers/{indexer}/results"))
        .query(&q)
        .timeout(std::time::Duration::from_secs(90))
        .send()
        .await?;
    if !resp.status().is_success() {
        bail!("Jackett antwortet mit {}", resp.status());
    }
    parse(&resp.text().await?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse_jackett() {
        let json = r#"{"Results":[{"FirstSeen":"0001-01-01T00:00:00","Tracker":"Rutor","TrackerId":"rutor","CategoryDesc":"Audio","Title":"Artist - Album","Guid":"g","Link":"http://127.0.0.1:9117/dl/rutor/?jackett_apikey=x&path=y","Details":"http://rutor.info/torrent/1","PublishDate":"2026-10-01T12:00:00+02:00","Category":[3000],"Size":123456,"Seeders":10,"Peers":15,"InfoHash":null,"MagnetUri":null}],"Indexers":[]}"#;
        let r = super::parse(json).unwrap();
        assert_eq!(r[0].leechers, Some(5));
        assert_eq!(r[0].date, "2026-10-01");
        assert!(matches!(r[0].link, super::TorrentLink::Url(_)));
    }
}
