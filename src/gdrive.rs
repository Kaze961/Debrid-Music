//! Google Drive: Anmeldung (OAuth 2 mit PKCE, Rückleitung auf 127.0.0.1) und
//! fortsetzbarer Upload in Stücken.
//!
//! Berechtigung `drive.file`: Das Programm sieht nur Dateien und Ordner, die es
//! selbst angelegt hat – nicht den Rest deines Drives.

use anyhow::{bail, Context, Result};
use base64::Engine;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::sync::Mutex;

const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const API: &str = "https://www.googleapis.com/drive/v3";
const UPLOAD_API: &str = "https://www.googleapis.com/upload/drive/v3/files";
const SCOPE: &str = "https://www.googleapis.com/auth/drive.file";
const FOLDER_MIME: &str = "application/vnd.google-apps.folder";
/// Muss ein Vielfaches von 256 KiB sein
const CHUNK: u64 = 8 * 1024 * 1024;

#[derive(Clone, Debug, Default)]
pub struct Creds {
    pub client_id: String,
    pub client_secret: String,
    pub refresh_token: String,
}

impl Creds {
    pub fn from_settings(s: &crate::config::Settings) -> Self {
        Self {
            client_id: s.gdrive_client_id.trim().to_string(),
            client_secret: s.gdrive_client_secret.trim().to_string(),
            refresh_token: s.gdrive_refresh_token.trim().to_string(),
        }
    }
    pub fn is_ready(&self) -> bool {
        !self.client_id.is_empty() && !self.refresh_token.is_empty()
    }
}

pub struct LoginResult {
    pub refresh_token: String,
    pub email: String,
}

pub enum UploadOutcome {
    Uploaded,
    AlreadyThere,
}

pub struct GDrive {
    http: reqwest::Client,
    /// (refresh_token, access_token, gültig bis)
    token: Mutex<Option<(String, String, Instant)>>,
    /// Ordnerpfad → Ordner-ID
    folders: Mutex<HashMap<String, String>>,
}

fn b64url(data: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(data)
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("Zufallszahlen");
    b
}

/// Wert für eine Drive-Suchanfrage in einfachen Anführungszeichen maskieren.
fn q_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\'', "\\'")
}

fn mime_for(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("mp3") => "audio/mpeg",
        Some("m4a") => "audio/mp4",
        Some("opus") | Some("ogg") => "audio/ogg",
        Some("flac") => "audio/flac",
        Some("wav") => "audio/wav",
        Some("mp4") => "video/mp4",
        Some("mkv") => "video/x-matroska",
        Some("webm") => "video/webm",
        Some("zip") => "application/zip",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("png") => "image/png",
        Some("txt") | Some("cue") | Some("log") => "text/plain",
        _ => "application/octet-stream",
    }
}

/// Holt `code` und `state` aus der ersten Zeile einer HTTP-Anfrage
/// (`GET /?code=…&state=… HTTP/1.1`).
fn parse_callback(request_line: &str) -> Option<HashMap<String, String>> {
    let target = request_line.split_whitespace().nth(1)?;
    let url = url::Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
    let q: HashMap<String, String> = url.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
    (q.contains_key("code") || q.contains_key("error")).then_some(q)
}

const DONE_PAGE: &str = "<!doctype html><meta charset=utf-8><title>Debrid Downloader</title>\
<body style=\"font-family:Segoe UI,sans-serif;background:#0e1015;color:#e8eaf0;display:flex;align-items:center;justify-content:center;height:100vh;margin:0\">\
<div style=\"text-align:center\"><div style=\"font-size:48px;color:#34d399\">✔</div><h2>Mit Google Drive verbunden</h2>\
<p style=\"color:#8d95a8\">Dieses Fenster schließt sich gleich von selbst.</p></div>";

impl GDrive {
    pub fn new(http: reqwest::Client) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self { http, token: Mutex::new(None), folders: Mutex::new(HashMap::new()) })
    }

    /// Anmeldung. `in_app`: eigenes Fenster (WebView2) statt Standard-Browser.
    pub async fn login(&self, client_id: &str, client_secret: &str, in_app: bool) -> Result<LoginResult> {
        if client_id.trim().is_empty() || client_secret.trim().is_empty() {
            bail!("Bitte zuerst Client-ID und Client-Secret eintragen");
        }
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.context("Lokaler Port nicht verfügbar")?;
        let port = listener.local_addr()?.port();
        let redirect = format!("http://127.0.0.1:{port}");
        let verifier = b64url(&random_bytes::<32>());
        let challenge = {
            use sha2::Digest;
            b64url(&sha2::Sha256::digest(verifier.as_bytes()))
        };
        let state = b64url(&random_bytes::<16>());
        let mut url = url::Url::parse(AUTH_URL)?;
        url.query_pairs_mut()
            .append_pair("client_id", client_id.trim())
            .append_pair("redirect_uri", &redirect)
            .append_pair("response_type", "code")
            .append_pair("scope", SCOPE)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &state)
            .append_pair("access_type", "offline")
            .append_pair("prompt", "consent");

        let mut window = if in_app {
            let exe = std::env::current_exe()?;
            let mut cmd = tokio::process::Command::new(exe);
            cmd.arg("--web-window").arg(url.as_str()).arg("Google Drive – Anmeldung · Debrid Downloader");
            cmd.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).kill_on_drop(true);
            Some(cmd.spawn().context("Anmeldefenster konnte nicht geöffnet werden")?)
        } else {
            open::that(url.as_str()).context("Browser konnte nicht geöffnet werden")?;
            None
        };

        let wait = async {
            loop {
                let (mut sock, _) = listener.accept().await?;
                let mut reader = tokio::io::BufReader::new(&mut sock);
                let mut first = String::new();
                reader.read_line(&mut first).await?;
                // Restliche Header verwerfen
                loop {
                    let mut l = String::new();
                    if reader.read_line(&mut l).await? == 0 || l == "\r\n" || l == "\n" {
                        break;
                    }
                }
                let Some(q) = parse_callback(&first) else {
                    let _ = sock.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                    continue;
                };
                let body = DONE_PAGE.as_bytes();
                let head = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = sock.write_all(head.as_bytes()).await;
                let _ = sock.write_all(body).await;
                let _ = sock.flush().await;
                return Ok::<_, anyhow::Error>(q);
            }
        };
        let closed = async {
            match window.as_mut() {
                Some(c) => {
                    let _ = c.wait().await;
                }
                None => std::future::pending::<()>().await,
            }
        };
        let q = tokio::select! {
            r = tokio::time::timeout(Duration::from_secs(600), wait) => r.context("Zeitüberschreitung bei der Anmeldung")??,
            _ = closed => bail!("Anmeldung abgebrochen – Fenster wurde geschlossen"),
        };
        // Fenster kurz die Erfolgsseite zeigen lassen, dann schließen
        if let Some(mut c) = window.take() {
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(1500)).await;
                let _ = c.kill().await;
            });
        }
        if let Some(e) = q.get("error") {
            bail!("Google hat die Anmeldung abgelehnt: {e}");
        }
        if q.get("state") != Some(&state) {
            bail!("Ungültige Antwort bei der Anmeldung (state)");
        }
        let code = q.get("code").context("Kein Code erhalten")?;

        let resp = self
            .http
            .post(TOKEN_URL)
            .form(&[
                ("client_id", client_id.trim()),
                ("client_secret", client_secret.trim()),
                ("code", code.as_str()),
                ("code_verifier", verifier.as_str()),
                ("grant_type", "authorization_code"),
                ("redirect_uri", redirect.as_str()),
            ])
            .send()
            .await?;
        let v: serde_json::Value = token_response(resp).await?;
        let refresh = v["refresh_token"].as_str().context("Google hat kein Refresh-Token geliefert")?.to_string();
        let access = v["access_token"].as_str().context("Kein Access-Token")?.to_string();
        let ttl = v["expires_in"].as_u64().unwrap_or(3600);
        *self.token.lock().await = Some((refresh.clone(), access.clone(), Instant::now() + Duration::from_secs(ttl.saturating_sub(60))));
        self.folders.lock().await.clear();
        let email = self.about_with(&access).await.unwrap_or_default();
        Ok(LoginResult { refresh_token: refresh, email })
    }

    pub async fn logout(&self) {
        *self.token.lock().await = None;
        self.folders.lock().await.clear();
    }

    async fn access_token(&self, c: &Creds) -> Result<String> {
        if !c.is_ready() {
            bail!("Nicht mit Google Drive verbunden – Einstellungen → Google Drive → Anmelden");
        }
        let mut guard = self.token.lock().await;
        if let Some((rt, at, until)) = guard.as_ref() {
            if rt == &c.refresh_token && Instant::now() < *until {
                return Ok(at.clone());
            }
        }
        let resp = self
            .http
            .post(TOKEN_URL)
            .form(&[
                ("client_id", c.client_id.as_str()),
                ("client_secret", c.client_secret.as_str()),
                ("refresh_token", c.refresh_token.as_str()),
                ("grant_type", "refresh_token"),
            ])
            .send()
            .await
            .context("Google nicht erreichbar")?;
        let v = token_response(resp).await?;
        let at = v["access_token"].as_str().context("Kein Access-Token")?.to_string();
        let ttl = v["expires_in"].as_u64().unwrap_or(3600);
        *guard = Some((c.refresh_token.clone(), at.clone(), Instant::now() + Duration::from_secs(ttl.saturating_sub(60))));
        Ok(at)
    }

    async fn about_with(&self, token: &str) -> Result<String> {
        let v: serde_json::Value = self
            .http
            .get(format!("{API}/about"))
            .query(&[("fields", "user(emailAddress,displayName)")])
            .bearer_auth(token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(v["user"]["emailAddress"].as_str().or(v["user"]["displayName"].as_str()).unwrap_or("Google-Konto").to_string())
    }

    /// E-Mail-Adresse des verbundenen Kontos (prüft gleichzeitig die Anmeldung).
    pub async fn about(&self, c: &Creds) -> Result<String> {
        let t = self.access_token(c).await?;
        self.about_with(&t).await
    }

    async fn find(&self, token: &str, parent: &str, name: &str, folder: bool) -> Result<Option<String>> {
        let mut q = format!("name = '{}' and '{}' in parents and trashed = false", q_escape(name), q_escape(parent));
        if folder {
            q.push_str(&format!(" and mimeType = '{FOLDER_MIME}'"));
        } else {
            q.push_str(&format!(" and mimeType != '{FOLDER_MIME}'"));
        }
        let v: serde_json::Value = self
            .http
            .get(format!("{API}/files"))
            .query(&[("q", q.as_str()), ("fields", "files(id)"), ("pageSize", "1"), ("spaces", "drive")])
            .bearer_auth(token)
            .send()
            .await?
            .error_for_status()
            .context("Drive-Suche fehlgeschlagen")?
            .json()
            .await?;
        Ok(v["files"][0]["id"].as_str().map(|s| s.to_string()))
    }

    /// Legt die Ordnerkette an (bzw. findet sie) und gibt die ID des letzten zurück.
    pub async fn ensure_path(&self, c: &Creds, parts: &[String]) -> Result<String> {
        let token = self.access_token(c).await?;
        let mut parent = "root".to_string();
        let mut key = String::new();
        for name in parts.iter().filter(|p| !p.trim().is_empty()) {
            key.push('/');
            key.push_str(name);
            // Sperre über die ganze Prüfung, damit parallele Uploads keine doppelten Ordner anlegen
            let mut cache = self.folders.lock().await;
            if let Some(id) = cache.get(&key) {
                parent = id.clone();
                continue;
            }
            let id = match self.find(&token, &parent, name, true).await? {
                Some(id) => id,
                None => {
                    let v: serde_json::Value = self
                        .http
                        .post(format!("{API}/files"))
                        .query(&[("fields", "id")])
                        .bearer_auth(&token)
                        .json(&serde_json::json!({"name": name, "mimeType": FOLDER_MIME, "parents": [parent]}))
                        .send()
                        .await?
                        .error_for_status()
                        .context("Drive-Ordner konnte nicht angelegt werden")?
                        .json()
                        .await?;
                    v["id"].as_str().context("Keine Ordner-ID")?.to_string()
                }
            };
            cache.insert(key.clone(), id.clone());
            parent = id;
        }
        Ok(parent)
    }

    /// Lädt eine Datei hoch. `progress(gesendet, gesamt)`.
    pub async fn upload(
        &self,
        c: &Creds,
        file: &Path,
        parent: &str,
        cancel: &AtomicBool,
        progress: impl Fn(u64, u64),
    ) -> Result<UploadOutcome> {
        let name = file.file_name().and_then(|n| n.to_str()).context("Ungültiger Dateiname")?.to_string();
        let total = tokio::fs::metadata(file).await.with_context(|| format!("{} nicht lesbar", file.display()))?.len();
        let token = self.access_token(c).await?;
        if self.find(&token, parent, &name, false).await?.is_some() {
            return Ok(UploadOutcome::AlreadyThere);
        }
        let mime = mime_for(file);
        let resp = self
            .http
            .post(UPLOAD_API)
            .query(&[("uploadType", "resumable"), ("fields", "id")])
            .bearer_auth(&token)
            .header("X-Upload-Content-Type", mime)
            .header("X-Upload-Content-Length", total)
            .json(&serde_json::json!({"name": name, "parents": [parent]}))
            .send()
            .await?;
        if !resp.status().is_success() {
            let st = resp.status();
            bail!("Upload konnte nicht gestartet werden: HTTP {st} {}", resp.text().await.unwrap_or_default());
        }
        let session = resp.headers().get("location").and_then(|v| v.to_str().ok()).context("Keine Upload-Adresse")?.to_string();

        let mut f = tokio::fs::File::open(file).await?;
        let mut offset: u64 = 0;
        let mut fails = 0;
        loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = self.http.delete(&session).send().await;
                bail!("Abgebrochen");
            }
            if total > 0 && offset >= total {
                offset = self.query_offset(&session, total).await?;
                if offset >= total {
                    bail!("Upload unvollständig – Google meldet keinen Abschluss");
                }
            }
            let len = CHUNK.min(total - offset);
            let mut buf = vec![0u8; len as usize];
            f.seek(std::io::SeekFrom::Start(offset)).await?;
            f.read_exact(&mut buf).await?;
            let range = if total == 0 { "bytes */0".to_string() } else { format!("bytes {}-{}/{}", offset, offset + len - 1, total) };
            let token = self.access_token(c).await?;
            let res = self
                .http
                .put(&session)
                .bearer_auth(&token)
                .header("Content-Range", range)
                .header("Content-Length", len)
                .body(buf)
                .send()
                .await;
            let resp = match res {
                Ok(r) => r,
                Err(e) => {
                    fails += 1;
                    if fails > 5 {
                        return Err(e).context("Verbindung zu Google Drive verloren");
                    }
                    tokio::time::sleep(Duration::from_secs(2 * fails)).await;
                    offset = self.query_offset(&session, total).await.unwrap_or(offset);
                    continue;
                }
            };
            let st = resp.status().as_u16();
            match st {
                200 | 201 => {
                    progress(total, total);
                    return Ok(UploadOutcome::Uploaded);
                }
                308 => {
                    fails = 0;
                    offset = resp
                        .headers()
                        .get("range")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|r| r.rsplit('-').next())
                        .and_then(|n| n.parse::<u64>().ok())
                        .map(|n| n + 1)
                        .unwrap_or(offset + len);
                    progress(offset, total);
                }
                500..=599 => {
                    fails += 1;
                    if fails > 5 {
                        bail!("Google Drive meldet wiederholt Fehler (HTTP {st})");
                    }
                    tokio::time::sleep(Duration::from_secs(2 * fails)).await;
                    offset = self.query_offset(&session, total).await.unwrap_or(offset);
                }
                _ => bail!("Upload fehlgeschlagen: HTTP {st} {}", resp.text().await.unwrap_or_default()),
            }
        }
    }

    /// Fragt nach einem Abbruch, wie viele Bytes Google schon hat.
    async fn query_offset(&self, session: &str, total: u64) -> Result<u64> {
        let resp = self.http.put(session).header("Content-Range", format!("bytes */{total}")).header("Content-Length", 0).send().await?;
        Ok(resp
            .headers()
            .get("range")
            .and_then(|v| v.to_str().ok())
            .and_then(|r| r.rsplit('-').next())
            .and_then(|n| n.parse::<u64>().ok())
            .map(|n| n + 1)
            .unwrap_or(0))
    }
}

async fn token_response(resp: reqwest::Response) -> Result<serde_json::Value> {
    let ok = resp.status().is_success();
    let v: serde_json::Value = resp.json().await.context("Antwort von Google nicht lesbar")?;
    if !ok {
        let err = v["error"].as_str().unwrap_or("unbekannt");
        let desc = v["error_description"].as_str().unwrap_or("");
        if err == "invalid_grant" {
            bail!("Google-Anmeldung abgelaufen oder widerrufen – bitte neu anmelden");
        }
        if err == "invalid_client" {
            bail!("Client-ID oder Client-Secret ist falsch");
        }
        bail!("Google: {err} {desc}");
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callback() {
        let q = parse_callback("GET /?state=abc&code=4%2F0Ab&scope=x HTTP/1.1\r\n").unwrap();
        assert_eq!(q["code"], "4/0Ab");
        assert_eq!(q["state"], "abc");
        assert!(parse_callback("GET /favicon.ico HTTP/1.1").is_none());
        assert!(parse_callback("GET /?error=access_denied HTTP/1.1").is_some());
    }

    #[test]
    fn escape() {
        assert_eq!(q_escape("Rock'n'Roll"), "Rock\\'n\\'Roll");
    }

    #[test]
    fn mime() {
        assert_eq!(mime_for(Path::new("a/b.MP3")), "audio/mpeg");
        assert_eq!(mime_for(Path::new("x.bin")), "application/octet-stream");
    }
}
