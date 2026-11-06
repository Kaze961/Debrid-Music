//! Kleine Hilfsfunktionen.

use std::time::Duration;

pub const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

/// User-Agent eines normalen Edge-Browsers (für das eingebaute Anmeldefenster).
pub const EDGE_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36 Edg/141.0.0.0";

/// Gemeinsamer HTTP-Client.
pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60 * 30))
        .build()
        .expect("HTTP-Client")
}

/// Client, der Redirects auf `magnet:` nicht verfolgt (Jackett/Prowlarr leiten
/// Download-Links manchmal auf Magnet-URIs um).
pub fn http_client_no_magnet_redirect() -> reqwest::Client {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.url().scheme() != "http" && attempt.url().scheme() != "https" {
            attempt.stop()
        } else if attempt.previous().len() > 10 {
            attempt.error("zu viele Weiterleitungen")
        } else {
            attempt.follow()
        }
    });
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .redirect(policy)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .build()
        .expect("HTTP-Client")
}

/// Entfernt Zeichen, die unter Windows in Dateinamen verboten sind.
pub fn sanitize_filename(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    // Mehrfache Leerzeichen zusammenfassen
    while out.contains("  ") {
        out = out.replace("  ", " ");
    }
    let mut out = out.trim().trim_end_matches(['.', ' ']).to_string();
    const RESERVED: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(&out)) {
        out.push('_');
    }
    if out.is_empty() {
        out = "unbenannt".into();
    }
    // Windows MAX_PATH-freundlich halten
    if out.chars().count() > 180 {
        out = out.chars().take(180).collect();
    }
    out
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

pub fn human_duration_ms(ms: u64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn human_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1} Mio.", n as f64 / 1_000_000.0)
    } else if n >= 10_000 {
        format!("{} Tsd.", n / 1000)
    } else {
        n.to_string()
    }
}

/// Text in Windows-1251 kodieren und für URLs/Formulare prozentkodieren (RuTracker).
pub fn cp1251_urlencode(s: &str) -> String {
    let (bytes, _, _) = encoding_rs::WINDOWS_1251.encode(s);
    url::form_urlencoded::byte_serialize(&bytes).collect()
}

/// Erste 10 Zeichen eines ISO-Datums (YYYY-MM-DD).
pub fn short_date(s: &str) -> String {
    s.chars().take(10).collect()
}

pub fn unix_to_date(ts: i64) -> String {
    // Einfache Umrechnung ohne chrono (Gregorianischer Kalender, UTC)
    let days = ts.div_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Info-Hash aus einem Magnet-Link ziehen.
pub fn magnet_hash(magnet: &str) -> Option<String> {
    let lower = magnet.to_ascii_lowercase();
    let idx = lower.find("urn:btih:")?;
    let rest = &magnet[idx + 9..];
    let hash: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
    if hash.len() == 40 || hash.len() == 32 {
        Some(hash.to_ascii_lowercase())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize() {
        assert_eq!(sanitize_filename("AC/DC: Back in Black?"), "AC_DC_ Back in Black_");
        assert_eq!(sanitize_filename("con"), "con_");
        assert_eq!(sanitize_filename("test. "), "test");
    }

    #[test]
    fn dates() {
        assert_eq!(unix_to_date(0), "1970-01-01");
        assert_eq!(unix_to_date(1_700_000_000), "2023-11-14");
    }

    #[test]
    fn cp1251() {
        assert_eq!(cp1251_urlencode("вход"), "%E2%F5%EE%E4");
        assert_eq!(cp1251_urlencode("a b"), "a+b");
    }

    #[test]
    fn magnet() {
        assert_eq!(
            magnet_hash("magnet:?xt=urn:btih:ABCDEF0123456789ABCDEF0123456789ABCDEF01&dn=x").as_deref(),
            Some("abcdef0123456789abcdef0123456789abcdef01")
        );
    }
}

/// Entfernt alle `null`-Werte aus JSON-Objekten, damit `#[serde(default)]`
/// greift (APIs liefern oft `null` statt eines leeren Strings).
pub fn strip_nulls(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(map) => {
            map.retain(|_, x| !x.is_null());
            for x in map.values_mut() {
                strip_nulls(x);
            }
        }
        serde_json::Value::Array(a) => {
            for x in a.iter_mut() {
                strip_nulls(x);
            }
        }
        _ => {}
    }
}

pub fn from_json_lenient<T: for<'de> serde::Deserialize<'de>>(text: &str) -> serde_json::Result<T> {
    let mut v: serde_json::Value = serde_json::from_str(text)?;
    strip_nulls(&mut v);
    serde_json::from_value(v)
}

pub fn strip_nulls_owned(mut v: serde_json::Value) -> serde_json::Value {
    strip_nulls(&mut v);
    v
}
