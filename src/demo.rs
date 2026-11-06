//! Beispieldaten für Screenshots (nur mit `--features demo`).
use crate::app::{App, ScResults, Tab};
use crate::soundcloud::Track;
use crate::trackers::{SourceId, TorrentLink, TorrentResult};

pub fn fill(app: &mut App) {
    let tab = std::env::var("DEMO_TAB").unwrap_or_default();
    app.tab = match tab.as_str() {
        "torrents" => Tab::Torrents,
        "torbox" => Tab::TorBox,
        "downloads" => Tab::Downloads,
        "settings" => Tab::Settings,
        "youtube" => Tab::YouTube,
        _ => Tab::SoundCloud,
    };
    app.cfg.theme = match std::env::var("DEMO_THEME").unwrap_or_default().as_str() {
        "midnight" => crate::config::ThemeKind::Midnight,
        "light" => crate::config::ThemeKind::Light,
        _ => crate::config::ThemeKind::Debrid,
    };
    // erst nach dem Start umschalten – wie ein Klick in den Einstellungen
    app.demo_theme_at = Some(std::time::Instant::now() + std::time::Duration::from_millis(1500));
    app.ytdlp = Some(Some("yt-dlp".into()));
    app.yt_gen = 1;
    app.yt_query = "lofi hip hop".into();
    app.yt_results = [
        ("lofi hip hop radio – beats to relax/study to", "Lofi Girl", 10_800.0, 98_000_000),
        ("Chill Synthwave Mix 2026", "Nightdrive", 3_720.0, 2_400_000),
        ("Tiny Desk Concert", "NPR Music", 1_260.0, 5_100_000),
        ("Piano for Rainy Days", "Lena Klavier", 2_940.0, 410_000),
    ]
    .iter()
    .enumerate()
    .map(|(i, (t, c, d, v))| crate::youtube::YtEntry {
        id: format!("demo{i}"),
        title: t.to_string(),
        channel: c.to_string(),
        duration: Some(*d),
        views: Some(*v),
        url: String::new(),
    })
    .collect();
    let songs = [
        ("Midnight City (Extended Mix)", "Nightdrive", 412_000, 1_250_000, "Synthwave", true, "aac"),
        ("Ocean Eyes – Piano Cover", "Lena Klavier", 201_000, 84_000, "Piano", false, "mp3"),
        ("Hardstyle Sunrise 2026", "DJ Kinetic", 255_000, 3_400_000, "Hardstyle", false, "aac"),
        ("Lo-Fi Beats to Study To", "chillhop kai", 3_600_000, 912_000, "Lo-Fi", false, "opus"),
        ("Ostfriesland Techno Set", "Deichbass", 5_400_000, 12_500, "Techno", true, "aac"),
    ];
    let mut tracks = Vec::new();
    for (i, (t, a, d, p, g, dl, codec)) in songs.iter().enumerate() {
        let mime = match *codec { "aac" => "audio/mp4; codecs=\"mp4a.40.2\"", "opus" => "audio/ogg; codecs=\"opus\"", _ => "audio/mpeg" };
        let json = serde_json::json!({
            "id": i as u64 + 1, "title": t, "duration": d, "full_duration": d, "playback_count": p, "likes_count": p / 20,
            "genre": g, "downloadable": dl, "has_downloads_left": dl, "permalink_url": "https://soundcloud.com/x",
            "release_date": "2026-03-01", "user": {"id": 9, "username": a, "permalink_url": "https://soundcloud.com/x"},
            "media": {"transcodings": [{"url": "x", "preset": "p", "format": {"protocol": "hls", "mime_type": mime}, "quality": "sq"}]}
        });
        let tr: Track = serde_json::from_value(json).unwrap();
        tracks.push(tr);
    }
    app.sc_query = "night drive synthwave".into();
    app.sc_selected.insert(1);
    app.sc_selected.insert(3);
    app.sc_results = ScResults::Tracks(tracks.clone());

    app.t_query = "Daft Punk Discovery".into();
    app.t_searched = true;
    let rows = [
        ("Daft Punk - Discovery (2001) [FLAC 24bit/96kHz]", "RuTracker", "Electronic (lossless)", 1_480_000_000u64, 214, 7, "2024-05-12"),
        ("Daft Punk - Discovery (2001) FLAC", "The Pirate Bay", "FLAC", 471_859_200, 88, 4, "2019-02-03"),
        ("Daft Punk – Discovery 2001 MP3 320kbps", "Jackett · 1337x", "Audio/MP3", 145_000_000, 61, 12, "2021-08-30"),
        ("Daft Punk - Discovery (Japan Edition) [CD-Rip, FLAC+cue]", "RuTracker", "House, Electro (lossless)", 520_000_000, 23, 1, "2016-11-11"),
        ("Daft Punk - Discography 1994-2013 [FLAC]", "Prowlarr · Rutor", "Audio/Lossless", 9_800_000_000, 9, 3, "2023-01-15"),
    ];
    for (i, (t, tr, c, s, se, le, d)) in rows.iter().enumerate() {
        let hash = format!("{:040x}", i + 1);
        app.t_results.push(TorrentResult {
            source: SourceId::PirateBay, tracker: tr.to_string(), title: t.to_string(), category: c.to_string(), size: *s,
            seeders: Some(*se), leechers: Some(*le), date: d.to_string(), details_url: None,
            link: TorrentLink::Magnet(format!("magnet:?xt=urn:btih:{hash}")), info_hash: Some(hash.clone()),
        });
        if i == 1 || i == 0 { app.t_cached.insert(hash); }
    }
    app.t_added.insert(App::result_key(&app.t_results[4]));

    app.cfg.torbox_api_key = "demo".into();
    let tb: Vec<crate::torbox::TbTorrent> = serde_json::from_value(serde_json::json!([
        {"id": 1, "name": "Daft Punk - Discovery (2001) [FLAC 24bit]", "size": 1480000000u64, "download_state": "downloading", "progress": 0.63, "download_speed": 18500000, "seeds": 41, "eta": 95, "files": [{"id":0,"name":"a/01.flac","short_name":"01 - One More Time.flac","size":80000000}]},
        {"id": 2, "name": "Nightdrive - Neon Album (2025) FLAC", "size": 420000000, "download_state": "cached", "progress": 1.0, "download_finished": true, "download_present": true,
         "files": [{"id":0,"name":"Neon/01 - Intro.flac","short_name":"01 - Intro.flac","size":30000000},{"id":1,"name":"Neon/02 - Midnight City.flac","short_name":"02 - Midnight City.flac","size":52000000}]},
        {"id": 3, "name": "Kraftwerk - Discography [MP3 320]", "size": 2100000000u64, "download_state": "uploading", "progress": 1.0, "download_finished": true, "download_present": true, "files": []}
    ])).unwrap();
    app.tb_list = tb;
    app.tb_open.insert(2);
    app.tb_auto = false;
    app.tb_user = Some(Ok(crate::torbox::TbUser { email: "kai@example.de".into(), plan: 2, premium_expires_at: None }));
    app.ffmpeg = Some(Some("ffmpeg".into()));

    use crate::downloader::{Job, JobKind, JobStatus};
    let states = [JobStatus::Downloading, JobStatus::Done, JobStatus::Processing, JobStatus::Queued, JobStatus::Failed("SoundCloud-API antwortet mit 404".into())];
    let mut jobs = app.dl.jobs.lock().unwrap();
    for (i, (t, st)) in tracks.iter().zip(states).enumerate() {
        jobs.push(Job { id: 100 + i as u64, title: t.title.clone(), subtitle: t.artist(), kind: JobKind::SoundCloud { track: Box::new(t.clone()), playlist: None },
            status: st, progress: 0.42, bytes_done: 3_400_000, bytes_total: 8_100_000, quality: "AAC 160 kbps".into(),
            path: Some("x".into()), note: if i == 1 { Some("Original (WAV) geladen".into()) } else { None }, cancel: Default::default() });
    }
}
