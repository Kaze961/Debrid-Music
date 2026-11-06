//! RuTracker.org – Suche (tracker.php) und .torrent-Download (dl.php).
//! Die Seite ist Windows-1251-kodiert und steckt hinter Cloudflare.
//!
//! Zwei Wege:
//!  * Standard: eingebautes Browserfenster (WebView2). Du bestehst dort selbst die
//!    Cloudflare-Prüfung und loggst dich ein; die Anfragen laufen über dieses Fenster.
//!  * Erweitert: Cookies + User-Agent aus deinem Browser in den Einstellungen.

use anyhow::{anyhow, bail, Context, Result};
use scraper::{ElementRef, Html, Selector};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use tokio::sync::{oneshot, Mutex};

use super::{parse_u32, SourceId, TorrentLink, TorrentResult};
use crate::config::RuTrackerConfig;
use crate::util::{cp1251_urlencode, USER_AGENT};

fn base(cfg: &RuTrackerConfig) -> String {
    let b = cfg.base_url.trim().trim_end_matches('/');
    let b = b.trim_end_matches("/forum");
    if b.is_empty() { "https://rutracker.org".into() } else { b.to_string() }
}

fn decode(bytes: &[u8]) -> String {
    let (s, _, _) = encoding_rs::WINDOWS_1251.decode(bytes);
    s.into_owned()
}

const CF_WINDOW: &str = "RuTracker: Bitte im geöffneten RuTracker-Fenster die Sicherheitsprüfung bestehen, dann erneut suchen.";
const LOGIN_WINDOW: &str = "RuTracker: Bitte im geöffneten RuTracker-Fenster einloggen, dann erneut suchen.";
const CF_COOKIE: &str = "RuTracker: Cloudflare blockt die Cookie-Methode. Lösch die Cookies in den Einstellungen, dann nutzt das Programm das eingebaute RuTracker-Fenster.";

fn is_cloudflare(status: u16, html: &str) -> bool {
    (status == 403 || status == 503 || status == 429)
        && (html.contains("Just a moment") || html.contains("challenges.cloudflare.com") || html.contains("cf-chl") || html.to_lowercase().contains("cloudflare") || html.contains("error code: 10"))
}

fn ua(cfg: &RuTrackerConfig) -> String {
    let u = cfg.user_agent.trim();
    if u.is_empty() { USER_AGENT.to_string() } else { u.to_string() }
}

/// Akzeptiert „Wert“, „bb_session=Wert“ oder eine komplette Cookie-Zeile
/// (auch mit vorangestelltem „Cookie:“).
pub fn cookie_header(input: &str) -> String {
    let c = input.trim();
    let c = c.strip_prefix("Cookie:").or_else(|| c.strip_prefix("cookie:")).unwrap_or(c).trim();
    if c.contains('=') {
        c.split(';').map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("; ")
    } else {
        format!("bb_session={c}")
    }
}

fn is_logged_in(html: &str) -> bool {
    html.contains("logged-in-username") || html.contains("log-out-icon") || html.contains("login.php?logout")
}

// ---------- Brücke zum Browserfenster ----------

struct Bridge {
    stdin: Mutex<tokio::process::ChildStdin>,
    pending: Arc<std::sync::Mutex<HashMap<u64, oneshot::Sender<(u16, Vec<u8>, String)>>>>,
    next: AtomicU64,
    alive: Arc<AtomicBool>,
    _child: tokio::process::Child,
}

impl Bridge {
    async fn start(base: &str) -> Result<Self> {
        if !cfg!(windows) {
            bail!("Das eingebaute RuTracker-Fenster gibt es nur unter Windows");
        }
        let exe = std::env::current_exe()?;
        let mut child = tokio::process::Command::new(exe)
            .arg("--rutracker-window")
            .arg(base)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .context("RuTracker-Fenster konnte nicht gestartet werden")?;
        let stdin = child.stdin.take().context("stdin")?;
        let stdout = child.stdout.take().context("stdout")?;
        let pending: Arc<std::sync::Mutex<HashMap<u64, oneshot::Sender<(u16, Vec<u8>, String)>>>> = Default::default();
        let alive = Arc::new(AtomicBool::new(true));
        let (p2, a2) = (pending.clone(), alive.clone());
        tokio::spawn(async move {
            use base64::Engine;
            let mut lines = tokio::io::BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                let id = v["id"].as_u64().unwrap_or(0);
                let status = v["status"].as_u64().unwrap_or(0) as u16;
                let body = v["body"].as_str().and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok()).unwrap_or_default();
                let err = v["error"].as_str().unwrap_or("").to_string();
                if let Some(tx) = p2.lock().unwrap().remove(&id) {
                    let _ = tx.send((status, body, err));
                }
            }
            a2.store(false, Ordering::SeqCst);
            p2.lock().unwrap().clear();
        });
        Ok(Self { stdin: Mutex::new(stdin), pending, next: AtomicU64::new(1), alive, _child: child })
    }

    fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    async fn send(&self, v: serde_json::Value) -> Result<()> {
        let mut s = self.stdin.lock().await;
        s.write_all(format!("{v}\n").as_bytes()).await?;
        s.flush().await?;
        Ok(())
    }

    async fn fetch(&self, url: &str) -> Result<(u16, Vec<u8>)> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, tx);
        self.send(serde_json::json!({"cmd": "fetch", "id": id, "url": url})).await?;
        // Großzügig: beim ersten Mal wartet die Anfrage, bis die Seite geladen ist
        match tokio::time::timeout(std::time::Duration::from_secs(120), rx).await {
            Ok(Ok((status, body, err))) => {
                if status == 0 {
                    bail!("RuTracker-Fenster: {err}");
                }
                Ok((status, body))
            }
            Ok(Err(_)) => bail!("RuTracker-Fenster wurde beendet"),
            Err(_) => {
                self.pending.lock().unwrap().remove(&id);
                bail!("{CF_WINDOW}")
            }
        }
    }
}

pub struct RuTracker {
    http: reqwest::Client,
    bridge: Mutex<Option<Arc<Bridge>>>,
}

impl RuTracker {
    pub fn new(_shared: reqwest::Client) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(std::time::Duration::from_secs(15))
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .expect("HTTP-Client");
        Self { http, bridge: Mutex::new(None) }
    }

    fn use_cookies(cfg: &RuTrackerConfig) -> bool {
        !cfg.session_cookie.trim().is_empty()
    }

    async fn bridge(&self, cfg: &RuTrackerConfig) -> Result<Arc<Bridge>> {
        let mut b = self.bridge.lock().await;
        if let Some(br) = b.as_ref() {
            if br.is_alive() {
                return Ok(br.clone());
            }
        }
        let br = Arc::new(Bridge::start(&base(cfg)).await?);
        *b = Some(br.clone());
        Ok(br)
    }

    /// RuTracker-Fenster öffnen (zum Einloggen / für die Prüfung).
    pub async fn show_window(&self, cfg: &RuTrackerConfig) -> Result<()> {
        let br = self.bridge(cfg).await?;
        br.send(serde_json::json!({"cmd": "show"})).await
    }

    async fn hide_window(&self) {
        if let Some(br) = self.bridge.lock().await.as_ref() {
            let _ = br.send(serde_json::json!({"cmd": "hide"})).await;
        }
    }

    async fn fetch(&self, cfg: &RuTrackerConfig, url: &str) -> Result<(u16, Vec<u8>)> {
        if Self::use_cookies(cfg) {
            let resp = self
                .http
                .get(url)
                .header("User-Agent", ua(cfg))
                .header("Cookie", cookie_header(&cfg.session_cookie))
                .send()
                .await
                .context("RuTracker nicht erreichbar")?;
            let status = resp.status().as_u16();
            return Ok((status, resp.bytes().await?.to_vec()));
        }
        self.bridge(cfg).await?.fetch(url).await
    }

    /// Prüft eine Antwort; öffnet bei Bedarf das Fenster.
    async fn check_page(&self, cfg: &RuTrackerConfig, status: u16, html: &str) -> Result<()> {
        if is_cloudflare(status, html) {
            if Self::use_cookies(cfg) {
                bail!("{CF_COOKIE}");
            }
            let _ = self.show_window(cfg).await;
            bail!("{CF_WINDOW}");
        }
        if !is_logged_in(html) {
            if Self::use_cookies(cfg) {
                bail!("RuTracker: nicht eingeloggt – Cookies abgelaufen, bitte neu kopieren");
            }
            let _ = self.show_window(cfg).await;
            bail!("{LOGIN_WINDOW}");
        }
        Ok(())
    }

    pub async fn search(&self, cfg: &RuTrackerConfig, query: &str) -> Result<Vec<TorrentResult>> {
        let url = format!("{}/forum/tracker.php?nm={}&o=10&s=2", base(cfg), cp1251_urlencode(query));
        let (status, bytes) = self.fetch(cfg, &url).await?;
        let html = decode(&bytes);
        self.check_page(cfg, status, &html).await?;
        Ok(parse_search(&html, &base(cfg)))
    }

    /// Login prüfen (Button in den Einstellungen). Blendet das Fenster bei Erfolg aus.
    pub async fn test(&self, cfg: &RuTrackerConfig) -> Result<()> {
        let (status, bytes) = self.fetch(cfg, &format!("{}/forum/index.php", base(cfg))).await?;
        self.check_page(cfg, status, &decode(&bytes)).await?;
        self.hide_window().await;
        Ok(())
    }

    pub async fn download_torrent(&self, cfg: &RuTrackerConfig, topic: u64) -> Result<Vec<u8>> {
        let url = format!("{}/forum/dl.php?t={topic}", base(cfg));
        let (status, bytes) = self.fetch(cfg, &url).await?;
        if (200..300).contains(&status) && bytes.first() == Some(&b'd') {
            return Ok(bytes);
        }
        self.check_page(cfg, status, &decode(&bytes)).await?;
        Err(anyhow!("RuTracker: .torrent konnte nicht geladen werden (HTTP {status})"))
    }
}

fn sel(s: &str) -> Selector {
    Selector::parse(s).expect("Selector")
}

fn text_of(e: ElementRef) -> String {
    e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn parse_search(html: &str, base: &str) -> Vec<TorrentResult> {
    let doc = Html::parse_document(html);
    let row_sel = sel("#tor-tbl tbody tr");
    let title_sel = sel("a.tLink");
    let cat_sel = sel("td.f-name-col a, .f-name a");
    let size_sel = sel("td.tor-size");
    let seed_sel = sel("b.seedmed");
    let leech_sel = sel("td.leechmed");
    let td_sel = sel("td");
    let mut out = Vec::new();

    for row in doc.select(&row_sel) {
        let Some(a) = row.select(&title_sel).next() else { continue };
        let href = a.value().attr("href").unwrap_or("");
        let topic: Option<u64> = a
            .value()
            .attr("data-topic_id")
            .and_then(|t| t.parse().ok())
            .or_else(|| href.split("t=").nth(1).and_then(|t| t.split('&').next()).and_then(|t| t.parse().ok()));
        let Some(topic) = topic else { continue };
        let tds: Vec<ElementRef> = row.select(&td_sel).collect();

        let size = row
            .select(&size_sel)
            .next()
            .and_then(|td| td.value().attr("data-ts_text"))
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        let seeders = row
            .select(&seed_sel)
            .next()
            .map(text_of)
            .and_then(|s| parse_u32(&s))
            .or_else(|| tds.get(6).map(|t| text_of(*t)).filter(|t| !t.contains("дн")).and_then(|t| parse_u32(&t)));
        let leechers = row.select(&leech_sel).next().map(text_of).and_then(|s| parse_u32(&s)).or_else(|| tds.get(7).and_then(|t| parse_u32(&text_of(*t))));
        let date = tds
            .iter()
            .rev()
            .find_map(|td| td.value().attr("data-ts_text").and_then(|t| t.parse::<i64>().ok()).filter(|t| *t > 1_000_000_000))
            .map(crate::util::unix_to_date)
            .unwrap_or_default();

        out.push(TorrentResult {
            source: SourceId::RuTracker,
            tracker: "RuTracker".into(),
            title: text_of(a),
            category: row.select(&cat_sel).next().map(text_of).unwrap_or_default(),
            size,
            seeders,
            leechers,
            date,
            details_url: Some(format!("{base}/forum/viewtopic.php?t={topic}")),
            link: TorrentLink::RuTrackerTopic(topic),
            info_hash: None,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn cookies() {
        assert_eq!(super::cookie_header("abc"), "bb_session=abc");
        assert_eq!(super::cookie_header("Cookie: bb_session=abc;cf_clearance=x; "), "bb_session=abc; cf_clearance=x");
    }

    #[test]
    fn parse_rutracker_row() {
        let html = r##"<html><body><a id="logged-in-username" href="#">me</a>
<table id="tor-tbl"><thead><tr><th>x</th></tr></thead><tbody>
<tr class="tCenter hl-tr" data-topic_id="6543210">
  <td class="row1 t-ico"><span class="tor-icon">√</span></td>
  <td class="row1 t-ico">√</td>
  <td class="row1 f-name-col"><div class="f-name"><a class="gen f ts-text" href="tracker.php?f=1215">Rock (lossless)</a></div></td>
  <td class="row4 med tLeft t-title-col tt"><div class="wbr t-title"><a data-topic_id="6543210" class="med tLink tt-text ts-text hl-tags bold" href="viewtopic.php?t=6543210">Metallica - Master of Puppets - 1986, FLAC (tracks+.cue), lossless</a></div><div class="t-tags"><span class="tg">FLAC</span></div></td>
  <td class="row1 u-name-col"><div class="wbr u-name"><a class="med ts-text" href="tracker.php?pid=1">uploader</a></div></td>
  <td class="row4 small nowrap tor-size" data-ts_text="471859200"><a class="small tr-dl dl-stub" href="dl.php?t=6543210">450&nbsp;MB ↓</a></td>
  <td class="row4 nowrap" data-ts_text="57"><b class="seedmed">57</b></td>
  <td class="row4 leechmed bold" title="Личи">2</td>
  <td class="row4 small number-format">1234</td>
  <td class="row4 small nowrap" style="padding: 1px 3px 2px;" data-ts_text="1700000000"><p>14-Ноя-23</p></td>
</tr></tbody></table></body></html>"##;
        assert!(super::is_logged_in(html));
        let r = super::parse_search(html, "https://rutracker.org");
        assert_eq!(r.len(), 1);
        let t = &r[0];
        assert!(t.title.starts_with("Metallica - Master of Puppets"));
        assert_eq!(t.category, "Rock (lossless)");
        assert_eq!(t.size, 471859200);
        assert_eq!(t.seeders, Some(57));
        assert_eq!(t.leechers, Some(2));
        assert_eq!(t.date, "2023-11-14");
        assert!(matches!(t.link, super::TorrentLink::RuTrackerTopic(6543210)));
    }
}
