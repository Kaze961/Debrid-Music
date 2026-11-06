//! TorBox-API (https://api.torbox.app/v1/api) – Torrents hinzufügen, Status, Download-Links.

use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;
use std::collections::HashSet;

const API: &str = "https://api.torbox.app/v1/api";

#[derive(Debug, Deserialize)]
struct Envelope<T> {
    success: Option<bool>,
    error: Option<serde_json::Value>,
    detail: Option<String>,
    data: Option<T>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TbFile {
    pub id: u64,
    pub name: String,
    pub short_name: String,
    pub size: u64,
    pub mimetype: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TbTorrent {
    pub id: u64,
    pub hash: String,
    pub name: String,
    pub size: u64,
    pub active: bool,
    pub created_at: Option<String>,
    pub download_state: String,
    pub seeds: u64,
    pub peers: u64,
    pub progress: f64,
    pub download_speed: u64,
    pub upload_speed: u64,
    pub eta: u64,
    pub download_finished: bool,
    pub download_present: bool,
    pub files: Vec<TbFile>,
}

impl TbTorrent {
    pub fn is_ready(&self) -> bool {
        self.download_present || self.download_finished && self.download_state != "downloading"
    }
    pub fn state_label(&self) -> String {
        match self.download_state.as_str() {
            "downloading" => "Lädt herunter".into(),
            "uploading" => "Fertig (seedet)".into(),
            "completed" => "Fertig".into(),
            "cached" => "Fertig (Cache)".into(),
            "paused" => "Pausiert".into(),
            "metaDL" => "Lade Metadaten…".into(),
            "checkingResumeData" | "checking" => "Prüfe…".into(),
            "stalled (no seeds)" | "stalledDL" => "Hängt (keine Seeds)".into(),
            "queued" | "queuedDL" => "In Warteschlange".into(),
            other if other.is_empty() => "Unbekannt".into(),
            other => other.to_string(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TbUser {
    pub email: String,
    pub plan: i64,
    pub premium_expires_at: Option<String>,
}

impl TbUser {
    pub fn plan_name(&self) -> &'static str {
        match self.plan {
            0 => "Free",
            1 => "Essential",
            2 => "Pro",
            3 => "Standard",
            _ => "Unbekannt",
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct CreateResult {
    pub torrent_id: Option<u64>,
    pub name: Option<String>,
    pub hash: Option<String>,
}

/// Was an TorBox geschickt wird.
pub enum TorrentPayload {
    Magnet(String),
    File { name: String, bytes: Vec<u8> },
}

#[derive(Clone)]
pub struct TorBox {
    http: reqwest::Client,
}

impl TorBox {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    async fn parse<T: for<'de> Deserialize<'de>>(resp: reqwest::Response) -> Result<(T, Option<String>)> {
        let status = resp.status();
        let text = resp.text().await?;
        let env: Envelope<T> = crate::util::from_json_lenient(&text).with_context(|| {
            format!("Unerwartete TorBox-Antwort ({status}): {}", text.chars().take(200).collect::<String>())
        })?;
        if env.success == Some(false) || !status.is_success() {
            let msg = env.detail.clone().unwrap_or_else(|| format!("{:?}", env.error));
            bail!("TorBox: {msg}");
        }
        let data = env.data.ok_or_else(|| anyhow!("TorBox: keine Daten ({})", env.detail.clone().unwrap_or_default()))?;
        Ok((data, env.detail))
    }

    fn check_key(key: &str) -> Result<()> {
        if key.trim().is_empty() {
            bail!("Kein TorBox-API-Key gesetzt (Einstellungen → TorBox)");
        }
        Ok(())
    }

    pub async fn me(&self, key: &str) -> Result<TbUser> {
        Self::check_key(key)?;
        let resp = self.http.get(format!("{API}/user/me")).bearer_auth(key.trim()).send().await?;
        Ok(Self::parse(resp).await?.0)
    }

    /// Torrent hinzufügen. Gibt (Ergebnis, Hinweistext) zurück.
    pub async fn add(&self, key: &str, payload: TorrentPayload, seed: &str, allow_zip: bool) -> Result<(CreateResult, String)> {
        Self::check_key(key)?;
        let mut form = reqwest::multipart::Form::new()
            .text("seed", seed.to_string())
            .text("allow_zip", if allow_zip { "true" } else { "false" }.to_string());
        form = match payload {
            TorrentPayload::Magnet(m) => form.text("magnet", m),
            TorrentPayload::File { name, bytes } => {
                let part = reqwest::multipart::Part::bytes(bytes)
                    .file_name(name)
                    .mime_str("application/x-bittorrent")?;
                form.part("file", part)
            }
        };
        let resp = self
            .http
            .post(format!("{API}/torrents/createtorrent"))
            .bearer_auth(key.trim())
            .multipart(form)
            .send()
            .await?;
        let (data, detail) = Self::parse::<CreateResult>(resp).await?;
        Ok((data, detail.unwrap_or_default()))
    }

    pub async fn list(&self, key: &str) -> Result<Vec<TbTorrent>> {
        Self::check_key(key)?;
        let resp = self
            .http
            .get(format!("{API}/torrents/mylist"))
            .query(&[("bypass_cache", "true")])
            .bearer_auth(key.trim())
            .send()
            .await?;
        let (mut list, _) = Self::parse::<Vec<TbTorrent>>(resp).await?;
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(list)
    }

    /// Download-Link für eine Datei (oder das ganze Torrent als ZIP, wenn file_id None).
    pub async fn request_link(&self, key: &str, torrent_id: u64, file_id: Option<u64>) -> Result<String> {
        Self::check_key(key)?;
        let mut q = vec![
            ("token", key.trim().to_string()),
            ("torrent_id", torrent_id.to_string()),
            ("redirect", "false".to_string()),
        ];
        match file_id {
            Some(f) => q.push(("file_id", f.to_string())),
            None => q.push(("zip_link", "true".to_string())),
        }
        let resp = self.http.get(format!("{API}/torrents/requestdl")).query(&q).bearer_auth(key.trim()).send().await?;
        Ok(Self::parse::<String>(resp).await?.0)
    }

    pub async fn control(&self, key: &str, torrent_id: u64, operation: &str) -> Result<()> {
        Self::check_key(key)?;
        let resp = self
            .http
            .post(format!("{API}/torrents/controltorrent"))
            .bearer_auth(key.trim())
            .json(&serde_json::json!({ "torrent_id": torrent_id, "operation": operation }))
            .send()
            .await?;
        let status = resp.status();
        let v: serde_json::Value = resp.json().await.unwrap_or_default();
        if !status.is_success() || v.get("success") == Some(&serde_json::Value::Bool(false)) {
            bail!("TorBox: {}", v.get("detail").and_then(|d| d.as_str()).unwrap_or("Aktion fehlgeschlagen"));
        }
        Ok(())
    }

    /// Welche Hashes liegen schon im TorBox-Cache (= sofort verfügbar)?
    pub async fn check_cached(&self, key: &str, hashes: &[String]) -> Result<HashSet<String>> {
        Self::check_key(key)?;
        let mut out = HashSet::new();
        for chunk in hashes.chunks(100) {
            let resp = self
                .http
                .get(format!("{API}/torrents/checkcached"))
                .query(&[("hash", chunk.join(",")), ("format", "list".into()), ("list_files", "false".into())])
                .bearer_auth(key.trim())
                .send()
                .await?;
            let v: serde_json::Value = resp.json().await?;
            collect_hashes(v.get("data").unwrap_or(&serde_json::Value::Null), &mut out);
        }
        Ok(out)
    }
}

fn collect_hashes(v: &serde_json::Value, out: &mut HashSet<String>) {
    match v {
        serde_json::Value::Array(a) => {
            for item in a {
                if let Some(h) = item.get("hash").and_then(|h| h.as_str()) {
                    out.insert(h.to_ascii_lowercase());
                }
            }
        }
        serde_json::Value::Object(o) => {
            for (k, item) in o {
                let h = item.get("hash").and_then(|h| h.as_str()).unwrap_or(k);
                out.insert(h.to_ascii_lowercase());
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_list() {
        let json = r#"{"success":true,"error":null,"detail":"Torrent list retrieved successfully.","data":[
          {"id":42,"hash":"abc","name":"Album FLAC","size":524288000,"active":true,"created_at":"2026-11-01T10:00:00Z",
           "download_state":"downloading","seeds":12,"peers":3,"progress":0.42,"download_speed":5242880,"upload_speed":0,"eta":120,
           "download_finished":false,"download_present":false,"files":[{"id":0,"name":"Album FLAC/01.flac","short_name":"01.flac","size":30000000,"mimetype":"audio/flac"}],
           "torrent_file":true,"availability":1.0, "server": 5}]}"#;
        let env: Envelope<Vec<TbTorrent>> = crate::util::from_json_lenient(json).unwrap();
        let list = env.data.unwrap();
        assert_eq!(list[0].files[0].short_name, "01.flac");
        assert_eq!(list[0].state_label(), "Lädt herunter");
    }

    #[test]
    fn cached_formats() {
        let mut s = HashSet::new();
        collect_hashes(&serde_json::json!([{"name":"x","size":1,"hash":"ABC"}]), &mut s);
        collect_hashes(&serde_json::json!({"def": {"name":"y","size":2,"hash":"def"}}), &mut s);
        assert!(s.contains("abc") && s.contains("def"));
    }
}
