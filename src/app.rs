//! Zentraler App-Zustand und Kommunikation mit den Hintergrund-Tasks.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use crate::config::Settings;
use crate::downloader::{Downloader, PlaylistCtx};
use crate::gdrive::{Creds, GDrive, LoginResult};
use crate::youtube::{YtEntry, YtListing};
use crate::soundcloud::{Playlist, ScPage, SearchKind, SoundCloud, Track, User};
use crate::torbox::{TbTorrent, TbUser, TorBox};
use crate::trackers::{enabled_sources, Category, SourceId, TorrentResult, Trackers};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    SoundCloud,
    YouTube,
    Torrents,
    TorBox,
    Downloads,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub until: Instant,
}

pub enum Msg {
    ScPage { gen: u64, append: bool, result: anyhow::Result<ScPage> },
    ScPlaylistTracks { playlist_id: u64, download: bool, result: anyhow::Result<Playlist> },
    TorrentResults { gen: u64, source: String, result: anyhow::Result<Vec<TorrentResult>> },
    Cached { gen: u64, hashes: HashSet<String> },
    TorBoxAdded { key: String, result: anyhow::Result<String> },
    TorBoxList(anyhow::Result<Vec<TbTorrent>>),
    TorBoxUser(anyhow::Result<TbUser>),
    Toast(String, ToastKind),
    ClientId(anyhow::Result<String>),
    Ffmpeg(Option<PathBuf>),
    YtResults { gen: u64, result: anyhow::Result<YtListing> },
    YtDlp(Option<PathBuf>),
    FfmpegInstalled(anyhow::Result<PathBuf>),
    FfmpegProgress(u64, u64),
    YtDlpInstalled(anyhow::Result<PathBuf>),
    GDriveLogin(anyhow::Result<LoginResult>),
    GDriveUser(anyhow::Result<String>),
}

#[derive(Default)]
pub enum ScResults {
    #[default]
    None,
    Tracks(Vec<Track>),
    Playlists(Vec<Playlist>),
    Users(Vec<User>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortCol {
    Title,
    Tracker,
    Size,
    Seeders,
    Date,
}

pub struct App {
    pub rt: tokio::runtime::Runtime,
    pub tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pub ctx: egui::Context,

    pub cfg: Settings,
    pub shared_cfg: Arc<RwLock<Settings>>,
    cfg_dirty_since: Option<Instant>,
    /// Demo: Theme verzögert umschalten (testet den Live-Wechsel inkl. Taskleisten-Icon)
    #[cfg(feature = "demo")]
    pub demo_theme_at: Option<Instant>,

    pub sc: Arc<SoundCloud>,
    pub torbox: TorBox,
    pub trackers: Arc<Trackers>,
    pub dl: Arc<Downloader>,
    pub gdrive: Arc<GDrive>,

    pub tab: Tab,
    pub toasts: Vec<Toast>,

    // SoundCloud
    pub sc_query: String,
    pub sc_kind: SearchKind,
    pub sc_results: ScResults,
    pub sc_next: Option<String>,
    pub sc_loading: bool,
    pub sc_error: Option<String>,
    pub sc_gen: u64,
    pub sc_selected: HashSet<u64>,
    pub sc_open_playlist: Option<u64>,
    pub sc_loading_playlists: HashSet<u64>,
    pub sc_client_id_status: Option<Result<String, String>>,
    pub ffmpeg: Option<Option<PathBuf>>,

    // YouTube
    pub yt_query: String,
    pub yt_results: Vec<YtEntry>,
    pub yt_playlist: Option<String>,
    pub yt_loading: bool,
    pub yt_error: Option<String>,
    pub yt_gen: u64,
    pub yt_selected: HashSet<String>,
    pub ytdlp: Option<Option<PathBuf>>,
    pub ytdlp_busy: bool,
    /// Fortschritt der ffmpeg-Installation (geladen, gesamt)
    pub ffmpeg_install: Option<(u64, u64)>,

    // Google Drive
    pub gd_user: Option<Result<String, String>>,
    pub gd_login_pending: bool,

    // Torrents
    pub t_query: String,
    pub t_category: Category,
    pub t_disabled: HashSet<SourceId>,
    pub t_results: Vec<TorrentResult>,
    pub t_pending: usize,
    pub t_errors: Vec<String>,
    pub t_gen: u64,
    pub t_filter: String,
    pub t_sort: SortCol,
    pub t_sort_desc: bool,
    pub t_cached: HashSet<String>,
    pub t_adding: HashSet<String>,
    pub t_added: HashSet<String>,
    pub t_searched: bool,

    // TorBox
    pub tb_list: Vec<TbTorrent>,
    pub tb_user: Option<Result<TbUser, String>>,
    pub tb_error: Option<String>,
    pub tb_loading: bool,
    pub tb_last: Option<Instant>,
    pub tb_auto: bool,
    pub tb_open: HashSet<u64>,
    pub tb_filter: String,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);

        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().worker_threads(4).build().expect("Tokio-Runtime");
        let (tx, rx) = std::sync::mpsc::channel();
        let cfg = Settings::load();
        #[cfg(windows)]
        crate::ui::theme::taskbar::set_window(cc);
        crate::ui::theme::apply(&cc.egui_ctx, cfg.theme);
        let shared_cfg = Arc::new(RwLock::new(cfg.clone()));
        let http = crate::util::http_client();
        let sc = SoundCloud::new(http.clone());
        let torbox = TorBox::new(http.clone());
        let trackers = Trackers::new(http.clone(), crate::util::http_client_no_magnet_redirect());
        let gdrive = GDrive::new(http.clone());
        let dl = Downloader::new(shared_cfg.clone(), sc.clone(), torbox.clone(), gdrive.clone(), http, rt.handle().clone(), cc.egui_ctx.clone());

        let app = Self {
            rt,
            tx,
            rx,
            ctx: cc.egui_ctx.clone(),
            cfg,
            shared_cfg,
            cfg_dirty_since: None,
            #[cfg(feature = "demo")]
            demo_theme_at: None,
            sc,
            torbox,
            trackers,
            dl,
            gdrive,
            tab: Tab::SoundCloud,
            toasts: Vec::new(),
            sc_query: String::new(),
            sc_kind: SearchKind::Tracks,
            sc_results: ScResults::None,
            sc_next: None,
            sc_loading: false,
            sc_error: None,
            sc_gen: 0,
            sc_selected: HashSet::new(),
            sc_open_playlist: None,
            sc_loading_playlists: HashSet::new(),
            sc_client_id_status: None,
            ffmpeg: None,
            yt_query: String::new(),
            yt_results: Vec::new(),
            yt_playlist: None,
            yt_loading: false,
            yt_error: None,
            yt_gen: 0,
            yt_selected: HashSet::new(),
            ytdlp: None,
            ytdlp_busy: false,
            ffmpeg_install: None,
            gd_user: None,
            gd_login_pending: false,
            t_query: String::new(),
            t_category: Category::Music,
            t_disabled: HashSet::new(),
            t_results: Vec::new(),
            t_pending: 0,
            t_errors: Vec::new(),
            t_gen: 0,
            t_filter: String::new(),
            t_sort: SortCol::Seeders,
            t_sort_desc: true,
            t_cached: HashSet::new(),
            t_adding: HashSet::new(),
            t_added: HashSet::new(),
            t_searched: false,
            tb_list: Vec::new(),
            tb_user: None,
            tb_error: None,
            tb_loading: false,
            tb_last: None,
            tb_auto: true,
            tb_open: HashSet::new(),
            tb_filter: String::new(),
        };
        #[cfg(feature = "demo")]
        let app = { let mut app = app; crate::demo::fill(&mut app); app };
        app.apply_service_config();
        if !cfg!(feature = "demo") {
            app.check_ffmpeg();
            app.check_ytdlp();
            if Creds::from_settings(&app.cfg).is_ready() {
                app.spawn_gdrive_about();
            }
        }
        if !app.cfg.torbox_api_key.is_empty() && !cfg!(feature = "demo") {
            app.torbox_refresh_user();
        }
        app
    }

    // ---------- Infrastruktur ----------

    pub fn spawn<F>(&self, fut: F)
    where
        F: std::future::Future<Output = Msg> + Send + 'static,
    {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.rt.spawn(async move {
            let msg = fut.await;
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub fn toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        let secs = if kind == ToastKind::Error { 7 } else { 4 };
        self.toasts.push(Toast { text: text.into(), kind, until: Instant::now() + Duration::from_secs(secs) });
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    pub fn mark_cfg_dirty(&mut self) {
        *self.shared_cfg.write().unwrap() = self.cfg.clone();
        self.cfg_dirty_since = Some(Instant::now());
    }

    fn apply_service_config(&self) {
        let sc = self.sc.clone();
        let id = self.cfg.sc_client_id.clone();
        let oauth = self.cfg.sc_oauth_token.clone();
        self.rt.spawn(async move { sc.configure(&id, &oauth).await });
    }

    pub fn save_now(&mut self) {
        self.cfg_dirty_since = None;
        *self.shared_cfg.write().unwrap() = self.cfg.clone();
        self.apply_service_config();
        // Demo-Modus nie in die echte Konfiguration schreiben
        if cfg!(feature = "demo") {
            return;
        }
        if let Err(e) = self.cfg.save() {
            self.toast(format!("Einstellungen konnten nicht gespeichert werden: {e}"), ToastKind::Error);
        }
    }

    pub fn check_ffmpeg(&self) {
        let p = self.cfg.ffmpeg_path.clone();
        self.spawn(async move { Msg::Ffmpeg(crate::downloader::find_ffmpeg(&p).await) });
    }

    pub fn process_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            self.handle(msg);
        }
        if let Some(t) = self.cfg_dirty_since {
            if t.elapsed() > Duration::from_millis(800) {
                self.save_now();
            }
        }
        self.toasts.retain(|t| t.until > Instant::now());
        if !self.toasts.is_empty() {
            self.ctx.request_repaint_after(Duration::from_millis(500));
        }
        // TorBox automatisch aktualisieren
        if self.tb_auto && !self.cfg.torbox_api_key.is_empty() && !self.tb_loading {
            let interval = if self.tab == Tab::TorBox { 5 } else { 30 };
            let due = self.tb_last.is_none_or(|t| t.elapsed() > Duration::from_secs(interval));
            if due && (self.tab == Tab::TorBox || self.tb_list.iter().any(|t| !t.is_ready())) {
                self.torbox_refresh();
            }
            self.ctx.request_repaint_after(Duration::from_secs(interval));
        }
    }

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::ScPage { gen, append, result } => {
                if gen != self.sc_gen {
                    return;
                }
                self.sc_loading = false;
                match result {
                    Ok(page) => {
                        self.sc_error = None;
                        match page {
                            ScPage::Tracks(t, next) => {
                                self.sc_next = next;
                                match (&mut self.sc_results, append) {
                                    (ScResults::Tracks(v), true) => v.extend(t),
                                    _ => self.sc_results = ScResults::Tracks(t),
                                }
                            }
                            ScPage::Playlists(p, next) => {
                                self.sc_next = next;
                                if p.len() == 1 && !append {
                                    self.sc_open_playlist = Some(p[0].id);
                                }
                                match (&mut self.sc_results, append) {
                                    (ScResults::Playlists(v), true) => v.extend(p),
                                    _ => self.sc_results = ScResults::Playlists(p),
                                }
                            }
                            ScPage::Users(u, next) => {
                                self.sc_next = next;
                                match (&mut self.sc_results, append) {
                                    (ScResults::Users(v), true) => v.extend(u),
                                    _ => self.sc_results = ScResults::Users(u),
                                }
                            }
                        }
                    }
                    Err(e) => self.sc_error = Some(format!("{e:#}")),
                }
            }
            Msg::ScPlaylistTracks { playlist_id, download, result } => {
                self.sc_loading_playlists.remove(&playlist_id);
                match result {
                    Ok(p) => {
                        if download {
                            self.download_playlist(&p);
                        }
                        if let ScResults::Playlists(v) = &mut self.sc_results {
                            if let Some(x) = v.iter_mut().find(|x| x.id == playlist_id) {
                                *x = p;
                            }
                        }
                    }
                    Err(e) => self.toast(format!("Playlist konnte nicht geladen werden: {e:#}"), ToastKind::Error),
                }
            }
            Msg::TorrentResults { gen, source, result } => {
                if gen != self.t_gen {
                    return;
                }
                self.t_pending = self.t_pending.saturating_sub(1);
                match result {
                    Ok(mut r) => self.t_results.append(&mut r),
                    Err(e) => self.t_errors.push(format!("{source}: {e:#}")),
                }
                self.sort_torrents();
                if self.t_pending == 0 {
                    self.check_cached();
                }
            }
            Msg::Cached { gen, hashes } => {
                if gen == self.t_gen {
                    self.t_cached = hashes;
                }
            }
            Msg::TorBoxAdded { key, result } => {
                self.t_adding.remove(&key);
                match result {
                    Ok(detail) => {
                        self.t_added.insert(key);
                        self.toast(format!("Zu TorBox hinzugefügt. {detail}"), ToastKind::Success);
                        self.tb_last = None; // Liste bald neu laden
                    }
                    Err(e) => self.toast(format!("{e:#}"), ToastKind::Error),
                }
            }
            Msg::TorBoxList(r) => {
                self.tb_loading = false;
                self.tb_last = Some(Instant::now());
                match r {
                    Ok(l) => {
                        self.tb_list = l;
                        self.tb_error = None;
                    }
                    Err(e) => self.tb_error = Some(format!("{e:#}")),
                }
            }
            Msg::TorBoxUser(r) => self.tb_user = Some(r.map_err(|e| format!("{e:#}"))),
            Msg::Toast(t, k) => self.toast(t, k),
            Msg::ClientId(r) => self.sc_client_id_status = Some(r.map_err(|e| format!("{e:#}"))),
            Msg::Ffmpeg(p) => self.ffmpeg = Some(p),
            Msg::YtResults { gen, result } => {
                if gen != self.yt_gen {
                    return;
                }
                self.yt_loading = false;
                match result {
                    Ok(l) => {
                        self.yt_error = None;
                        self.yt_playlist = l.playlist;
                        self.yt_results = l.entries;
                    }
                    Err(e) => self.yt_error = Some(format!("{e:#}")),
                }
            }
            Msg::YtDlp(p) => self.ytdlp = Some(p),
            Msg::FfmpegProgress(d, t) => {
                if self.ffmpeg_install.is_some() {
                    self.ffmpeg_install = Some((d, t));
                }
            }
            Msg::FfmpegInstalled(r) => {
                self.ffmpeg_install = None;
                match r {
                    Ok(p) => {
                        self.toast("ffmpeg installiert \u{E73E}", ToastKind::Success);
                        self.ffmpeg = Some(Some(p));
                    }
                    Err(e) => self.toast(format!("{e:#}"), ToastKind::Error),
                }
            }
            Msg::YtDlpInstalled(r) => {
                self.ytdlp_busy = false;
                match r {
                    Ok(p) => {
                        self.toast("yt-dlp installiert \u{E73E}", ToastKind::Success);
                        self.ytdlp = Some(Some(p));
                    }
                    Err(e) => self.toast(format!("{e:#}"), ToastKind::Error),
                }
            }
            Msg::GDriveLogin(r) => {
                self.gd_login_pending = false;
                match r {
                    Ok(l) => {
                        self.cfg.gdrive_refresh_token = l.refresh_token;
                        self.cfg.gdrive_email = l.email.clone();
                        self.save_now();
                        self.toast(format!("Mit Google Drive verbunden: {}", l.email), ToastKind::Success);
                        self.gd_user = Some(Ok(l.email));
                    }
                    Err(e) => self.toast(format!("{e:#}"), ToastKind::Error),
                }
            }
            Msg::GDriveUser(r) => {
                if let Ok(email) = &r {
                    if &self.cfg.gdrive_email != email {
                        self.cfg.gdrive_email = email.clone();
                        self.mark_cfg_dirty();
                    }
                }
                self.gd_user = Some(r.map_err(|e| format!("{e:#}")));
            }
        }
    }

    pub fn install_ffmpeg(&mut self) {
        if self.ffmpeg_install.is_some() {
            return;
        }
        self.ffmpeg_install = Some((0, 0));
        let http = crate::util::http_client();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.spawn(async move {
            let r = crate::downloader::install_ffmpeg(&http, |d, t| {
                let _ = tx.send(Msg::FfmpegProgress(d, t));
                ctx.request_repaint();
            })
            .await;
            Msg::FfmpegInstalled(r)
        });
    }

    // ---------- YouTube-Aktionen ----------

    pub fn check_ytdlp(&self) {
        let p = self.cfg.yt_dlp_path.clone();
        self.spawn(async move { Msg::YtDlp(crate::youtube::find_ytdlp(&p).await) });
    }

    pub fn install_ytdlp(&mut self) {
        if self.ytdlp_busy {
            return;
        }
        self.ytdlp_busy = true;
        let http = crate::util::http_client();
        self.spawn(async move { Msg::YtDlpInstalled(crate::youtube::install_ytdlp(&http).await) });
    }

    pub fn update_ytdlp(&mut self) {
        let Some(Some(exe)) = self.ytdlp.clone() else { return };
        self.toast("yt-dlp wird aktualisiert …", ToastKind::Info);
        self.spawn(async move {
            match crate::youtube::update_ytdlp(&exe).await {
                Ok(msg) => Msg::Toast(format!("yt-dlp: {msg}"), ToastKind::Success),
                Err(e) => Msg::Toast(format!("{e:#}"), ToastKind::Error),
            }
        });
    }

    fn ytdlp_or_complain(&mut self) -> Option<PathBuf> {
        match &self.ytdlp {
            Some(Some(p)) => Some(p.clone()),
            Some(None) => {
                self.toast("yt-dlp fehlt – bitte unter Einstellungen → YouTube installieren", ToastKind::Error);
                None
            }
            None => {
                self.toast("yt-dlp wird noch gesucht …", ToastKind::Info);
                None
            }
        }
    }

    pub fn yt_search(&mut self) {
        let q = self.yt_query.trim().to_string();
        if q.is_empty() {
            return;
        }
        let Some(exe) = self.ytdlp_or_complain() else { return };
        self.yt_gen += 1;
        self.yt_loading = true;
        self.yt_error = None;
        self.yt_selected.clear();
        let gen = self.yt_gen;
        self.spawn(async move {
            let result = if crate::youtube::is_url(&q) { crate::youtube::resolve(&exe, &q).await } else { crate::youtube::search(&exe, &q, 30).await };
            Msg::YtResults { gen, result }
        });
    }

    pub fn yt_download(&mut self, e: &YtEntry) {
        if self.ytdlp_or_complain().is_none() {
            return;
        }
        self.dl.enqueue_youtube(e.title.clone(), e.channel.clone(), e.url.clone(), self.cfg.yt_mode, None);
        self.toast(format!("„{}“ zur Warteschlange hinzugefügt", e.title), ToastKind::Info);
    }

    /// Mehrere Einträge laden; bei aufgelösten Playlists mit Nummerierung/Unterordner.
    pub fn yt_download_many(&mut self, entries: Vec<YtEntry>) {
        if entries.is_empty() || self.ytdlp_or_complain().is_none() {
            return;
        }
        let total = entries.len() as u32;
        let pl = self.yt_playlist.clone();
        for (i, e) in entries.into_iter().enumerate() {
            let ctx = pl.as_ref().map(|t| PlaylistCtx { title: t.clone(), artist: e.channel.clone(), index: i as u32 + 1, total });
            self.dl.enqueue_youtube(e.title, e.channel, e.url, self.cfg.yt_mode, ctx);
        }
        self.toast(format!("{total} Videos in die Warteschlange gelegt"), ToastKind::Info);
    }

    // ---------- Google-Drive-Aktionen ----------

    pub fn gdrive_ready(&self) -> bool {
        Creds::from_settings(&self.cfg).is_ready()
    }

    pub fn gdrive_login(&mut self, in_app: bool) {
        if self.gd_login_pending {
            return;
        }
        self.gd_login_pending = true;
        self.save_now();
        let gd = self.gdrive.clone();
        let (id, secret) = (self.cfg.gdrive_client_id.clone(), self.cfg.gdrive_client_secret.clone());
        self.spawn(async move { Msg::GDriveLogin(gd.login(&id, &secret, in_app).await) });
    }

    pub fn gdrive_logout(&mut self) {
        self.cfg.gdrive_refresh_token.clear();
        self.cfg.gdrive_email.clear();
        self.gd_user = None;
        self.save_now();
        let gd = self.gdrive.clone();
        self.rt.spawn(async move { gd.logout().await });
        self.toast("Von Google Drive abgemeldet", ToastKind::Info);
    }

    pub fn gdrive_check(&mut self) {
        self.gd_user = None;
        self.spawn_gdrive_about();
    }

    fn spawn_gdrive_about(&self) {
        let gd = self.gdrive.clone();
        let creds = Creds::from_settings(&self.cfg);
        self.spawn(async move { Msg::GDriveUser(gd.about(&creds).await) });
    }

    /// Dateien bzw. ganze Ordner (rekursiv) zu Drive hochladen.
    pub fn upload_paths(&mut self, paths: Vec<PathBuf>) {
        if !self.gdrive_ready() {
            self.toast("Bitte zuerst unter Einstellungen → Google Drive anmelden", ToastKind::Error);
            self.tab = Tab::Settings;
            return;
        }
        let mut files = Vec::new();
        let mut stack = paths;
        while let Some(p) = stack.pop() {
            if p.is_dir() {
                if let Ok(rd) = std::fs::read_dir(&p) {
                    stack.extend(rd.flatten().map(|e| e.path()));
                }
            } else if p.is_file() && !p.to_string_lossy().ends_with(".part") {
                files.push(p);
            }
        }
        files.sort();
        let n = files.len();
        for f in files {
            self.dl.enqueue_upload(f);
        }
        if n > 0 {
            self.toast(format!("{n} Datei(en) werden zu Google Drive hochgeladen"), ToastKind::Info);
        }
    }

    // ---------- SoundCloud-Aktionen ----------

    pub fn sc_search(&mut self) {
        let q = self.sc_query.trim().to_string();
        if q.is_empty() {
            return;
        }
        self.sc_gen += 1;
        self.sc_loading = true;
        self.sc_error = None;
        self.sc_next = None;
        self.sc_selected.clear();
        self.sc_open_playlist = None;
        let gen = self.sc_gen;
        let sc = self.sc.clone();
        let kind = self.sc_kind;
        self.spawn(async move {
            let result = if crate::soundcloud::is_soundcloud_url(&q) {
                let url = if q.starts_with("http") { q } else { format!("https://{q}") };
                sc.resolve(&url).await
            } else {
                sc.search(&q, kind).await
            };
            Msg::ScPage { gen, append: false, result }
        });
    }

    pub fn sc_load_more(&mut self) {
        let Some(next) = self.sc_next.take() else { return };
        self.sc_loading = true;
        let gen = self.sc_gen;
        let sc = self.sc.clone();
        let kind = match &self.sc_results {
            ScResults::Tracks(_) => SearchKind::Tracks,
            ScResults::Playlists(_) => SearchKind::Playlists,
            ScResults::Users(_) => SearchKind::Users,
            ScResults::None => self.sc_kind,
        };
        self.spawn(async move { Msg::ScPage { gen, append: true, result: sc.next_page(&next, kind).await } });
    }

    pub fn sc_user_tracks(&mut self, user_id: u64) {
        self.sc_gen += 1;
        self.sc_loading = true;
        let gen = self.sc_gen;
        let sc = self.sc.clone();
        self.spawn(async move { Msg::ScPage { gen, append: false, result: sc.user_tracks(user_id).await } });
    }

    pub fn sc_load_playlist(&mut self, p: &Playlist, download: bool) {
        let complete = !p.tracks.is_empty() && p.tracks.iter().all(|t| !t.is_stub()) && p.tracks.len() as u64 >= p.track_count;
        if complete {
            if download {
                self.download_playlist(&p.clone());
            }
            return;
        }
        self.sc_loading_playlists.insert(p.id);
        let sc = self.sc.clone();
        let mut p = p.clone();
        let id = p.id;
        self.spawn(async move {
            let result = sc.complete_playlist(&mut p).await.map(|_| p);
            Msg::ScPlaylistTracks { playlist_id: id, download, result }
        });
    }

    pub fn download_track(&mut self, t: &Track) {
        self.dl.enqueue_track(t.clone(), None);
        self.toast(format!("„{}“ zur Warteschlange hinzugefügt", t.title), ToastKind::Info);
    }

    pub fn download_playlist(&mut self, p: &Playlist) {
        let total = p.tracks.len() as u32;
        let artist = p.user.username.clone();
        for (i, t) in p.tracks.iter().enumerate() {
            self.dl.enqueue_track(
                t.clone(),
                Some(PlaylistCtx { title: p.title.clone(), artist: artist.clone(), index: i as u32 + 1, total }),
            );
        }
        self.toast(format!("{total} Tracks aus „{}“ in die Warteschlange gelegt", p.title), ToastKind::Info);
    }

    pub fn refresh_client_id(&mut self) {
        self.sc_client_id_status = None;
        let sc = self.sc.clone();
        self.spawn(async move { Msg::ClientId(sc.refresh_client_id().await) });
    }

    // ---------- Torrent-Aktionen ----------

    pub fn torrent_search(&mut self) {
        let q = self.t_query.trim().to_string();
        if q.is_empty() {
            return;
        }
        let sources: Vec<_> = enabled_sources(&self.cfg).into_iter().filter(|s| !self.t_disabled.contains(&s.id)).collect();
        if sources.is_empty() {
            self.toast("Keine Tracker aktiv – bitte in den Einstellungen einrichten", ToastKind::Error);
            return;
        }
        self.t_gen += 1;
        self.t_results.clear();
        self.t_errors.clear();
        self.t_cached.clear();
        self.t_searched = true;
        self.t_pending = sources.len();
        let gen = self.t_gen;
        let cat = self.t_category;
        for s in sources {
            let trackers = self.trackers.clone();
            let cfg = self.cfg.clone();
            let q = q.clone();
            self.spawn(async move {
                let result = trackers.search(&cfg, &s.id, &q, cat).await;
                Msg::TorrentResults { gen, source: s.name, result }
            });
        }
    }

    fn check_cached(&mut self) {
        if self.cfg.torbox_api_key.is_empty() {
            return;
        }
        let hashes: Vec<String> = self.t_results.iter().filter_map(|r| r.info_hash.clone()).filter(|h| h.len() == 40).collect();
        if hashes.is_empty() {
            return;
        }
        let tb = self.torbox.clone();
        let key = self.cfg.torbox_api_key.clone();
        let gen = self.t_gen;
        self.spawn(async move { Msg::Cached { gen, hashes: tb.check_cached(&key, &hashes).await.unwrap_or_default() } });
    }

    pub fn sort_torrents(&mut self) {
        let desc = self.t_sort_desc;
        let col = self.t_sort;
        self.t_results.sort_by(|a, b| {
            let o = match col {
                SortCol::Title => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
                SortCol::Tracker => a.tracker.cmp(&b.tracker),
                SortCol::Size => a.size.cmp(&b.size),
                SortCol::Seeders => a.seeders.unwrap_or(0).cmp(&b.seeders.unwrap_or(0)),
                SortCol::Date => a.date.cmp(&b.date),
            };
            if desc { o.reverse() } else { o }
        });
    }

    pub fn result_key(r: &TorrentResult) -> String {
        format!("{}|{}", r.tracker, r.title)
    }

    pub fn send_to_torbox(&mut self, r: &TorrentResult) {
        if self.cfg.torbox_api_key.trim().is_empty() {
            self.toast("Bitte zuerst den TorBox-API-Key in den Einstellungen eintragen", ToastKind::Error);
            self.tab = Tab::Settings;
            return;
        }
        let key = Self::result_key(r);
        if !self.t_adding.insert(key.clone()) {
            return;
        }
        let trackers = self.trackers.clone();
        let tb = self.torbox.clone();
        let cfg = self.cfg.clone();
        let r = r.clone();
        self.spawn(async move {
            let result = async {
                let payload = trackers.payload(&cfg, &r).await?;
                let (_, detail) = tb.add(&cfg.torbox_api_key, payload, cfg.torbox_seed.api_value(), cfg.torbox_allow_zip).await?;
                Ok::<_, anyhow::Error>(detail)
            }
            .await;
            Msg::TorBoxAdded { key, result }
        });
    }

    pub fn add_magnet(&mut self, magnet: String) {
        let tb = self.torbox.clone();
        let cfg = self.cfg.clone();
        let key = format!("manual|{magnet}");
        self.t_adding.insert(key.clone());
        self.spawn(async move {
            let result = tb
                .add(&cfg.torbox_api_key, crate::torbox::TorrentPayload::Magnet(magnet), cfg.torbox_seed.api_value(), cfg.torbox_allow_zip)
                .await
                .map(|(_, d)| d);
            Msg::TorBoxAdded { key, result }
        });
    }

    // ---------- TorBox-Aktionen ----------

    pub fn torbox_refresh(&mut self) {
        self.tb_loading = true;
        let tb = self.torbox.clone();
        let key = self.cfg.torbox_api_key.clone();
        self.spawn(async move { Msg::TorBoxList(tb.list(&key).await) });
    }

    pub fn torbox_refresh_user(&self) {
        let tb = self.torbox.clone();
        let key = self.cfg.torbox_api_key.clone();
        self.spawn(async move { Msg::TorBoxUser(tb.me(&key).await) });
    }

    pub fn torbox_control(&mut self, id: u64, op: &'static str) {
        let tb = self.torbox.clone();
        let key = self.cfg.torbox_api_key.clone();
        self.tb_last = None;
        self.spawn(async move {
            match tb.control(&key, id, op).await {
                Ok(()) => Msg::Toast(
                    match op {
                        "delete" => "Torrent gelöscht".into(),
                        "reannounce" => "Reannounce gesendet".into(),
                        _ => "Erledigt".into(),
                    },
                    ToastKind::Success,
                ),
                Err(e) => Msg::Toast(format!("{e:#}"), ToastKind::Error),
            }
        });
    }

    pub fn torbox_download_all(&mut self, t: &TbTorrent) {
        let root = crate::util::sanitize_filename(&t.name);
        if t.files.is_empty() {
            self.dl.enqueue_torbox(t.id, None, root, t.size);
        } else {
            for f in &t.files {
                // name enthält i.d.R. "Torrentname/Unterordner/Datei"
                let rel = if f.name.contains('/') { f.name.clone() } else { format!("{root}/{}", f.short_name) };
                self.dl.enqueue_torbox(t.id, Some(f.id), rel, f.size);
            }
        }
        self.toast(format!("„{}“ wird auf den PC geladen", t.name), ToastKind::Info);
    }

    pub fn torbox_copy_link(&mut self, torrent_id: u64, file_id: Option<u64>) {
        let tb = self.torbox.clone();
        let key = self.cfg.torbox_api_key.clone();
        let ctx = self.ctx.clone();
        self.spawn(async move {
            match tb.request_link(&key, torrent_id, file_id).await {
                Ok(link) => {
                    ctx.copy_text(link);
                    Msg::Toast("Download-Link kopiert".into(), ToastKind::Success)
                }
                Err(e) => Msg::Toast(format!("{e:#}"), ToastKind::Error),
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.process_messages();
        #[cfg(feature = "demo")]
        if self.demo_theme_at.is_some_and(|t| t <= Instant::now()) {
            self.demo_theme_at = None;
            crate::ui::theme::apply(ui.ctx(), self.cfg.theme);
        } else if self.demo_theme_at.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        crate::ui::draw(self, ui);
    }

    fn on_exit(&mut self) {
        self.save_now();
    }
}
