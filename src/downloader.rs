//! Download-Warteschlange: SoundCloud-Tracks, YouTube und TorBox-Dateien lokal
//! speichern – und fertige Dateien zu Google Drive hochladen.

use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use tokio::io::AsyncWriteExt;

use crate::config::{ConvertTarget, Settings, YtMode};
use crate::gdrive::{Creds, GDrive, UploadOutcome};
use crate::soundcloud::{parse_m3u8, Codec, SoundCloud, StreamSource, Track};
use crate::torbox::TorBox;
use crate::util::sanitize_filename;

#[derive(Clone, Debug, PartialEq)]
pub enum JobStatus {
    Queued,
    Preparing,
    Downloading,
    Uploading,
    Processing,
    Done,
    Skipped,
    Failed(String),
    Cancelled,
}

impl Job {
    #[cfg(test)]
    fn kind_name(&self) -> &'static str {
        match self.kind {
            JobKind::SoundCloud { .. } => "SoundCloud",
            JobKind::TorBox { .. } => "TorBox",
            JobKind::YouTube { .. } => "YouTube",
            JobKind::GDrive { .. } => "GDrive",
        }
    }
}

impl JobStatus {
    pub fn is_finished(&self) -> bool {
        matches!(self, JobStatus::Done | JobStatus::Skipped | JobStatus::Failed(_) | JobStatus::Cancelled)
    }
}

#[derive(Clone, Debug)]
pub struct PlaylistCtx {
    pub title: String,
    pub artist: String,
    pub index: u32,
    pub total: u32,
}

#[derive(Clone, Debug)]
pub enum JobKind {
    SoundCloud { track: Box<Track>, playlist: Option<PlaylistCtx> },
    TorBox { torrent_id: u64, file_id: Option<u64>, rel_path: String },
    YouTube { url: String, mode: YtMode, playlist: Option<PlaylistCtx> },
    /// Lokale Datei → Google Drive (`folders` = Ordnerkette im Drive)
    GDrive { path: PathBuf, folders: Vec<String> },
}

#[derive(Clone, Debug)]
pub struct Job {
    pub id: u64,
    pub title: String,
    pub subtitle: String,
    pub kind: JobKind,
    pub status: JobStatus,
    pub progress: f32,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub quality: String,
    pub path: Option<PathBuf>,
    pub note: Option<String>,
    pub cancel: Arc<AtomicBool>,
}

pub struct Downloader {
    pub jobs: Arc<Mutex<Vec<Job>>>,
    next_id: AtomicU64,
    running: Arc<AtomicUsize>,
    settings: Arc<RwLock<Settings>>,
    sc: Arc<SoundCloud>,
    torbox: TorBox,
    gdrive: Arc<GDrive>,
    http: reqwest::Client,
    rt: tokio::runtime::Handle,
    ctx: egui::Context,
}

impl Downloader {
    pub fn new(
        settings: Arc<RwLock<Settings>>,
        sc: Arc<SoundCloud>,
        torbox: TorBox,
        gdrive: Arc<GDrive>,
        http: reqwest::Client,
        rt: tokio::runtime::Handle,
        ctx: egui::Context,
    ) -> Arc<Self> {
        Arc::new(Self {
            jobs: Arc::new(Mutex::new(Vec::new())),
            next_id: AtomicU64::new(1),
            running: Arc::new(AtomicUsize::new(0)),
            settings,
            sc,
            torbox,
            gdrive,
            http,
            rt,
            ctx,
        })
    }

    pub fn enqueue_track(self: &Arc<Self>, track: Track, playlist: Option<PlaylistCtx>) {
        let title = track.title.clone();
        let subtitle = match &playlist {
            Some(p) => format!("{} · {} ({}/{})", track.artist(), p.title, p.index, p.total),
            None => track.artist(),
        };
        self.enqueue(title, subtitle, JobKind::SoundCloud { track: Box::new(track), playlist });
    }

    pub fn enqueue_torbox(self: &Arc<Self>, torrent_id: u64, file_id: Option<u64>, rel_path: String, size: u64) {
        let title = rel_path.rsplit('/').next().unwrap_or(&rel_path).to_string();
        let id = self.enqueue(title, "TorBox".into(), JobKind::TorBox { torrent_id, file_id, rel_path });
        self.update(id, |j| j.bytes_total = size);
    }

    pub fn enqueue_youtube(self: &Arc<Self>, title: String, channel: String, url: String, mode: YtMode, playlist: Option<PlaylistCtx>) {
        let subtitle = match &playlist {
            Some(p) => format!("{channel} · {} ({}/{})", p.title, p.index, p.total),
            None => channel,
        };
        self.enqueue(title, subtitle, JobKind::YouTube { url, mode, playlist });
    }

    /// Datei zu Google Drive hochladen. Liegt sie im Download-Ordner, wird die
    /// Ordnerstruktur (falls eingestellt) im Drive nachgebaut.
    pub fn enqueue_upload(self: &Arc<Self>, path: PathBuf) {
        let s = self.settings.read().unwrap().clone();
        let mut folders: Vec<String> = Vec::new();
        if !s.gdrive_folder.trim().is_empty() {
            folders.push(s.gdrive_folder.trim().to_string());
        }
        if s.gdrive_keep_structure {
            if let Some(rel) = path.parent().and_then(|p| p.strip_prefix(&s.download_dir).ok()) {
                folders.extend(rel.components().filter_map(|c| c.as_os_str().to_str()).map(|c| c.to_string()));
            }
        }
        let title = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let target = if folders.is_empty() { "Meine Ablage".to_string() } else { folders.join(" / ") };
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let id = self.enqueue(title, format!("→ Google Drive: {target}"), JobKind::GDrive { path, folders });
        self.update(id, |j| j.bytes_total = size);
    }

    fn enqueue(self: &Arc<Self>, title: String, subtitle: String, kind: JobKind) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.jobs.lock().unwrap().push(Job {
            id,
            title,
            subtitle,
            kind,
            status: JobStatus::Queued,
            progress: 0.0,
            bytes_done: 0,
            bytes_total: 0,
            quality: String::new(),
            path: None,
            note: None,
            cancel: cancel.clone(),
        });
        let me = self.clone();
        self.rt.spawn(async move {
            // Warten, bis ein Slot frei ist (Anzahl dynamisch aus den Einstellungen)
            loop {
                if cancel.load(Ordering::Relaxed) {
                    me.update(id, |j| j.status = JobStatus::Cancelled);
                    return;
                }
                let max = me.settings.read().unwrap().parallel_downloads.clamp(1, 10);
                let cur = me.running.load(Ordering::SeqCst);
                if cur < max && me.running.compare_exchange(cur, cur + 1, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
            let result = me.run(id).await;
            me.running.fetch_sub(1, Ordering::SeqCst);
            match result {
                Ok(()) => me.maybe_auto_upload(id),
                Err(e) => {
                    let cancelled = cancel.load(Ordering::Relaxed);
                    me.update(id, |j| {
                        j.status = if cancelled { JobStatus::Cancelled } else { JobStatus::Failed(format!("{e:#}")) }
                    });
                }
            }
        });
        self.ctx.request_repaint();
        id
    }

    /// Nach einem fertigen Download: automatisch zu Drive, falls eingestellt.
    fn maybe_auto_upload(self: &Arc<Self>, id: u64) {
        let Some(j) = self.job(id) else { return };
        if j.status != JobStatus::Done || matches!(j.kind, JobKind::GDrive { .. }) {
            return;
        }
        let Some(path) = j.path else { return };
        let auto = {
            let s = self.settings.read().unwrap();
            s.gdrive_auto_upload && Creds::from_settings(&s).is_ready()
        };
        if auto && path.is_file() {
            self.enqueue_upload(path);
        }
    }

    fn update(&self, id: u64, f: impl FnOnce(&mut Job)) {
        if let Some(j) = self.jobs.lock().unwrap().iter_mut().find(|j| j.id == id) {
            f(j);
        }
        self.ctx.request_repaint();
    }

    fn job(&self, id: u64) -> Option<Job> {
        self.jobs.lock().unwrap().iter().find(|j| j.id == id).cloned()
    }

    pub fn cancel(&self, id: u64) {
        if let Some(j) = self.jobs.lock().unwrap().iter().find(|j| j.id == id) {
            j.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn retry(self: &Arc<Self>, id: u64) {
        let job = self.job(id);
        if let Some(j) = job {
            self.jobs.lock().unwrap().retain(|x| x.id != id);
            self.enqueue(j.title, j.subtitle, j.kind);
        }
    }

    pub fn clear_finished(&self) {
        self.jobs.lock().unwrap().retain(|j| !j.status.is_finished());
    }

    async fn run(&self, id: u64) -> Result<()> {
        let job = self.job(id).context("Job verschwunden")?;
        self.update(id, |j| j.status = JobStatus::Preparing);
        match job.kind {
            JobKind::SoundCloud { track, playlist } => self.run_soundcloud(id, *track, playlist, job.cancel).await,
            JobKind::TorBox { torrent_id, file_id, rel_path } => self.run_torbox(id, torrent_id, file_id, &rel_path, job.cancel).await,
            JobKind::YouTube { url, mode, playlist } => self.run_youtube(id, &url, mode, playlist, job.cancel).await,
            JobKind::GDrive { path, folders } => self.run_gdrive(id, &path, &folders, job.cancel).await,
        }
    }

    async fn run_gdrive(&self, id: u64, path: &Path, folders: &[String], cancel: Arc<AtomicBool>) -> Result<()> {
        let creds = Creds::from_settings(&self.settings.read().unwrap());
        if !path.is_file() {
            bail!("Datei nicht gefunden: {}", path.display());
        }
        let parent = self.gdrive.ensure_path(&creds, folders).await?;
        self.update(id, |j| j.status = JobStatus::Uploading);
        let outcome = self
            .gdrive
            .upload(&creds, path, &parent, &cancel, |done, total| {
                self.update(id, |j| {
                    j.bytes_done = done;
                    j.bytes_total = total;
                    j.progress = if total > 0 { done as f32 / total as f32 } else { 1.0 };
                })
            })
            .await?;
        self.update(id, |j| {
            j.progress = 1.0;
            j.path = Some(path.to_path_buf());
            match outcome {
                UploadOutcome::Uploaded => j.status = JobStatus::Done,
                UploadOutcome::AlreadyThere => {
                    j.status = JobStatus::Skipped;
                    j.note = Some("Liegt schon im Drive-Ordner".into());
                }
            }
        });
        Ok(())
    }

    async fn run_youtube(&self, id: u64, url: &str, mode: YtMode, playlist: Option<PlaylistCtx>, cancel: Arc<AtomicBool>) -> Result<()> {
        use tokio::io::AsyncBufReadExt;

        let s = self.settings.read().unwrap().clone();
        let exe = crate::youtube::find_ytdlp(&s.yt_dlp_path)
            .await
            .context("yt-dlp nicht gefunden – Einstellungen → YouTube → „yt-dlp installieren“")?;
        let ffmpeg = find_ffmpeg(&s.ffmpeg_path).await;

        let mut dir = s.download_dir.clone();
        if !s.yt_subfolder.trim().is_empty() {
            dir.push(sanitize_filename(s.yt_subfolder.trim()));
        }
        if let (Some(p), true) = (&playlist, s.yt_playlist_subfolder) {
            dir.push(sanitize_filename(&p.title));
        }
        tokio::fs::create_dir_all(&dir).await.with_context(|| format!("Ordner {} nicht anlegbar", dir.display()))?;

        let prefix = match &playlist {
            Some(p) => format!("{:02} - ", p.index),
            None => String::new(),
        };
        let template = format!("{prefix}%(title)s.%(ext)s");

        let mut args: Vec<String> = [
            "--newline",
            "--no-colors",
            "--no-playlist",
            "--no-warnings",
            "--encoding",
            "utf-8",
            "--progress",
            "--no-simulate",
            "--progress-template",
            "download:DMP|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s",
            "--print",
            "after_move:DMF|%(filepath)s",
        ]
        .iter()
        .map(|a| a.to_string())
        .collect();
        args.extend(["-P".to_string(), dir.to_string_lossy().into_owned(), "-o".to_string(), template]);
        if let Some(ff) = &ffmpeg {
            if ff.components().count() > 1 {
                args.push("--ffmpeg-location".into());
                args.push(ff.to_string_lossy().into_owned());
            }
        }
        let mut notes: Vec<String> = Vec::new();
        let quality;
        match mode {
            YtMode::Audio => {
                if ffmpeg.is_some() {
                    args.extend(["-f".into(), "bestaudio/best".into(), "-x".into()]);
                    if s.yt_audio_convert == ConvertTarget::Mp3 {
                        args.extend(["--audio-format".into(), "mp3".into(), "--audio-quality".into(), "320K".into()]);
                        quality = "Audio · MP3 320".to_string();
                    } else {
                        args.extend(["--audio-format".into(), "best".into()]);
                        quality = "Audio · Original".to_string();
                    }
                } else {
                    args.extend(["-f".into(), "bestaudio[ext=m4a]/bestaudio".into()]);
                    quality = "Audio · Original".to_string();
                    if s.yt_audio_convert == ConvertTarget::Mp3 {
                        notes.push("MP3-Umwandlung braucht ffmpeg".into());
                    }
                }
            }
            YtMode::Video => {
                let h = s.yt_video_height;
                let hf = if h > 0 { format!("[height<={h}]") } else { String::new() };
                if ffmpeg.is_none() {
                    // YouTube liefert Bild und Ton getrennt – ohne ffmpeg nicht zusammenfügbar
                    bail!("Video-Download braucht ffmpeg – Einstellungen → Allgemein → „ffmpeg installieren“");
                }
                {
                    args.extend(["-f".into(), format!("bv*{hf}+ba/b{hf}/b")]);
                    let mut sort = Vec::new();
                    if h > 0 {
                        sort.push(format!("res:{h}"));
                    }
                    if s.yt_video_compat {
                        sort.extend(["vcodec:h264".to_string(), "acodec:m4a".to_string()]);
                        args.extend(["--merge-output-format".into(), "mp4".into()]);
                    } else {
                        args.extend(["--merge-output-format".into(), "mkv".into()]);
                    }
                    if !sort.is_empty() {
                        args.extend(["-S".into(), sort.join(",")]);
                    }
                }
                quality = format!("Video · {}", crate::config::yt_height_label(h));
            }
        }
        if s.yt_embed_meta && ffmpeg.is_some() {
            args.extend(["--embed-metadata".into(), "--embed-thumbnail".into()]);
            if mode == YtMode::Video {
                args.push("--embed-chapters".into());
            }
        }
        args.push("--".into());
        args.push(url.to_string());
        self.update(id, |j| j.quality = quality.clone());

        let mut cmd = tokio::process::Command::new(&exe);
        cmd.args(&args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);
        hide_window(&mut cmd);
        let mut child = cmd.spawn().context("yt-dlp konnte nicht gestartet werden")?;
        let stdout = child.stdout.take().context("stdout")?;
        let stderr = child.stderr.take().context("stderr")?;
        let err_task = tokio::spawn(async move {
            let mut buf = String::new();
            let mut lines = tokio::io::BufReader::new(stderr).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                buf.push_str(&l);
                buf.push('\n');
            }
            buf
        });

        self.update(id, |j| j.status = JobStatus::Downloading);
        let mut lines = tokio::io::BufReader::new(stdout).lines();
        let mut final_path: Option<PathBuf> = None;
        let mut downloaded_any = false;
        // yt-dlp lädt Video und Audio getrennt – Bytes über beide Teile summieren
        let mut part_base: u64 = 0;
        let mut last_total: u64 = 0;
        let mut last_done: u64 = 0;
        let mut tick = tokio::time::interval(std::time::Duration::from_millis(300));
        loop {
            tokio::select! {
                line = lines.next_line() => {
                    let Ok(Some(line)) = line else { break };
                    if let Some(rest) = line.strip_prefix("DMP|") {
                        downloaded_any = true;
                        let (done, total) = parse_progress(rest);
                        if done < last_done && last_total > 0 {
                            part_base += last_total;
                        }
                        last_done = done;
                        last_total = total;
                        self.update(id, |j| {
                            j.status = JobStatus::Downloading;
                            j.bytes_done = part_base + done;
                            j.bytes_total = part_base + total;
                            j.progress = if total > 0 { done as f32 / total as f32 } else { 0.0 };
                        });
                    } else if let Some(p) = line.strip_prefix("DMF|") {
                        final_path = Some(PathBuf::from(p.trim()));
                    } else if line.contains("has already been downloaded") {
                        notes.push("Bereits vorhanden".into());
                    } else if ["[ExtractAudio]", "[Merger]", "[EmbedThumbnail]", "[Metadata]", "[VideoConvertor]"].iter().any(|k| line.contains(k)) {
                        self.update(id, |j| j.status = JobStatus::Processing);
                    }
                }
                _ = tick.tick() => {
                    if cancel.load(Ordering::Relaxed) {
                        let _ = child.kill().await;
                        bail!("Abgebrochen");
                    }
                }
            }
        }
        let status = child.wait().await?;
        let stderr = err_task.await.unwrap_or_default();
        if cancel.load(Ordering::Relaxed) {
            bail!("Abgebrochen");
        }
        if !status.success() {
            bail!("{}", crate::youtube::last_error(&stderr));
        }
        let skipped = !downloaded_any && final_path.as_ref().is_some_and(|p| p.exists());
        self.update(id, |j| {
            j.status = if skipped { JobStatus::Skipped } else { JobStatus::Done };
            j.progress = 1.0;
            j.path = final_path.clone();
            j.note = (!notes.is_empty()).then(|| notes.join(" · "));
        });
        Ok(())
    }


    async fn run_torbox(&self, id: u64, torrent_id: u64, file_id: Option<u64>, rel_path: &str, cancel: Arc<AtomicBool>) -> Result<()> {
        let (key, dir) = {
            let s = self.settings.read().unwrap();
            (s.torbox_api_key.clone(), s.download_dir.clone())
        };
        let link = self.torbox.request_link(&key, torrent_id, file_id).await?;
        let mut path = dir;
        for part in rel_path.split('/') {
            if !part.is_empty() {
                path.push(sanitize_filename(part));
            }
        }
        if file_id.is_none() {
            path.set_extension("zip");
        }
        if path.exists() {
            self.update(id, |j| {
                j.status = JobStatus::Skipped;
                j.note = Some("Datei existiert bereits".into());
                j.path = Some(path.clone());
                j.progress = 1.0;
            });
            return Ok(());
        }
        if let Some(p) = path.parent() {
            tokio::fs::create_dir_all(p).await?;
        }
        let part = part_path(&path);
        self.update(id, |j| j.status = JobStatus::Downloading);
        self.download_direct(id, &link, &part, &cancel).await?;
        tokio::fs::rename(&part, &path).await?;
        self.update(id, |j| {
            j.status = JobStatus::Done;
            j.progress = 1.0;
            j.path = Some(path.clone());
        });
        Ok(())
    }

    async fn run_soundcloud(&self, id: u64, track: Track, playlist: Option<PlaylistCtx>, cancel: Arc<AtomicBool>) -> Result<()> {
        let s = self.settings.read().unwrap().clone();

        // Frische Track-Daten (track_authorization läuft nach einiger Zeit ab)
        let track = match self.sc.refresh_track(track.id).await {
            Ok(t) if !t.media.transcodings.is_empty() || t.original_available() => t,
            _ => track,
        };
        let src = self.sc.best_stream(&track, s.sc_format, s.sc_use_original).await?;
        let quality = src.label().to_string();
        self.update(id, |j| j.quality = quality.clone());

        // Zielpfad
        let mut dir = s.download_dir.clone();
        if let (Some(p), true) = (&playlist, s.sc_playlist_subfolder) {
            dir.push(sanitize_filename(&format!("{} - {}", p.artist, p.title)));
        }
        tokio::fs::create_dir_all(&dir).await.with_context(|| format!("Ordner {} nicht anlegbar", dir.display()))?;
        let base_name = render_template(&s.filename_template, &track, playlist.as_ref());
        let raw_ext = match &src {
            StreamSource::Direct { ext, .. } => ext.clone(),
            StreamSource::Hls { ext, .. } => ext.clone(),
        };
        let ffmpeg = find_ffmpeg(&s.ffmpeg_path).await;
        let final_ext = match (s.sc_convert, &ffmpeg) {
            (ConvertTarget::Mp3, Some(_)) if raw_ext != "mp3" => "mp3".to_string(),
            _ => raw_ext.clone(),
        };
        let final_path = dir.join(format!("{base_name}.{final_ext}"));
        if final_path.exists() {
            self.update(id, |j| {
                j.status = JobStatus::Skipped;
                j.note = Some("Bereits vorhanden".into());
                j.path = Some(final_path.clone());
                j.progress = 1.0;
            });
            return Ok(());
        }
        let raw_path = dir.join(format!("{base_name}.download.{raw_ext}"));

        // Download
        self.update(id, |j| j.status = JobStatus::Downloading);
        let mut notes: Vec<String> = Vec::new();
        let mut hls_codec = None;
        match &src {
            StreamSource::Direct { url, .. } => self.download_direct(id, url, &raw_path, &cancel).await?,
            StreamSource::Hls { url, codec, .. } => {
                hls_codec = Some(*codec);
                self.download_hls(id, url, &raw_path, &cancel).await?
            }
        }

        // Nachbearbeitung
        self.update(id, |j| j.status = JobStatus::Processing);
        let mut current = raw_path.clone();
        if let Some(ff) = &ffmpeg {
            let needs_remux = matches!(hls_codec, Some(Codec::Aac) | Some(Codec::Opus));
            if final_ext == "mp3" && raw_ext != "mp3" {
                let out = dir.join(format!("{base_name}.conv.mp3"));
                run_ffmpeg(ff, &current, &out, &["-vn", "-c:a", "libmp3lame", "-b:a", "320k"]).await?;
                let _ = tokio::fs::remove_file(&current).await;
                current = out;
            } else if needs_remux {
                let out = dir.join(format!("{base_name}.remux.{raw_ext}"));
                let mut args = vec!["-vn", "-c", "copy"];
                if raw_ext == "m4a" {
                    args.extend(["-movflags", "+faststart"]);
                }
                match run_ffmpeg(ff, &current, &out, &args).await {
                    Ok(()) => {
                        let _ = tokio::fs::remove_file(&current).await;
                        current = out;
                    }
                    Err(e) => notes.push(format!("Remux fehlgeschlagen: {e}")),
                }
            }
        } else if matches!(hls_codec, Some(Codec::Aac)) {
            notes.push("ffmpeg nicht gefunden – M4A ist fragmentiert (spielt meist trotzdem)".into());
        }
        if s.sc_convert == ConvertTarget::Mp3 && ffmpeg.is_none() && raw_ext != "mp3" {
            notes.push("MP3-Umwandlung braucht ffmpeg".into());
        }

        tokio::fs::rename(&current, &final_path).await?;

        // Tags + Cover
        let cover = if s.sc_embed_cover {
            match track.artwork("t500x500") {
                Some(url) => self.http.get(url).send().await.ok().and_then(|r| r.status().is_success().then_some(r)),
                None => None,
            }
        } else {
            None
        };
        let cover = match cover {
            Some(r) => r.bytes().await.ok().map(|b| b.to_vec()),
            None => None,
        };
        let path2 = final_path.clone();
        let track2 = track.clone();
        let pl2 = playlist.clone();
        let tag_res = tokio::task::spawn_blocking(move || write_tags(&path2, &track2, pl2.as_ref(), cover)).await?;
        if let Err(e) = tag_res {
            notes.push(format!("Tags nicht geschrieben: {e}"));
        }

        self.update(id, |j| {
            j.status = JobStatus::Done;
            j.progress = 1.0;
            j.path = Some(final_path.clone());
            j.note = (!notes.is_empty()).then(|| notes.join(" · "));
        });
        Ok(())
    }

    async fn download_direct(&self, id: u64, url: &str, dest: &Path, cancel: &AtomicBool) -> Result<()> {
        let resp = self.http.get(url).send().await?;
        if !resp.status().is_success() {
            bail!("Download fehlgeschlagen: HTTP {}", resp.status());
        }
        let total = resp.content_length().unwrap_or(0);
        self.update(id, |j| j.bytes_total = total);
        let mut file = tokio::fs::File::create(dest).await?;
        let mut stream = resp.bytes_stream();
        let mut done: u64 = 0;
        let mut last = std::time::Instant::now();
        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::Relaxed) {
                drop(file);
                let _ = tokio::fs::remove_file(dest).await;
                bail!("Abgebrochen");
            }
            let chunk = chunk?;
            file.write_all(&chunk).await?;
            done += chunk.len() as u64;
            if last.elapsed().as_millis() > 150 {
                last = std::time::Instant::now();
                self.update(id, |j| {
                    j.bytes_done = done;
                    j.progress = if total > 0 { done as f32 / total as f32 } else { 0.0 };
                });
            }
        }
        file.flush().await?;
        self.update(id, |j| {
            j.bytes_done = done;
            j.progress = 1.0;
        });
        Ok(())
    }

    async fn download_hls(&self, id: u64, url: &str, dest: &Path, cancel: &AtomicBool) -> Result<()> {
        let text = self.http.get(url).send().await?.error_for_status()?.text().await?;
        let (init, segs) = parse_m3u8(url, &text)?;
        let total = segs.len();
        let mut file = tokio::fs::File::create(dest).await?;
        if let Some(i) = init {
            let b = self.http.get(&i).send().await?.error_for_status()?.bytes().await?;
            file.write_all(&b).await?;
        }
        let http = self.http.clone();
        // Bis zu 6 Segmente parallel, Reihenfolge bleibt erhalten
        let mut stream = futures_util::stream::iter(segs.into_iter().map(|u| {
            let http = http.clone();
            async move {
                let mut last_err = None;
                for _ in 0..3 {
                    match http.get(&u).send().await.and_then(|r| r.error_for_status()) {
                        Ok(r) => match r.bytes().await {
                            Ok(b) => return Ok(b),
                            Err(e) => last_err = Some(e),
                        },
                        Err(e) => last_err = Some(e),
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
                Err(last_err.unwrap())
            }
        }))
        .buffered(6);
        let mut n = 0usize;
        let mut bytes = 0u64;
        while let Some(seg) = stream.next().await {
            if cancel.load(Ordering::Relaxed) {
                drop(file);
                let _ = tokio::fs::remove_file(dest).await;
                bail!("Abgebrochen");
            }
            let seg = seg.context("HLS-Segment fehlgeschlagen")?;
            file.write_all(&seg).await?;
            n += 1;
            bytes += seg.len() as u64;
            self.update(id, |j| {
                j.progress = n as f32 / total as f32;
                j.bytes_done = bytes;
            });
        }
        file.flush().await?;
        Ok(())
    }
}

/// Fortschrittszeile von yt-dlp: `geladen|gesamt|geschätzt` (Werte können „NA“ sein).
fn parse_progress(rest: &str) -> (u64, u64) {
    let v: Vec<Option<f64>> = rest.split('|').map(|x| x.trim().parse::<f64>().ok()).collect();
    let done = v.first().copied().flatten().unwrap_or(0.0) as u64;
    let total = v.get(1).copied().flatten().or_else(|| v.get(2).copied().flatten()).unwrap_or(0.0) as u64;
    (done, total)
}

fn part_path(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

pub fn render_template(tpl: &str, t: &Track, pl: Option<&PlaylistCtx>) -> String {
    let tpl = if tpl.trim().is_empty() { "{artist} - {title}" } else { tpl };
    let mut s = tpl
        .replace("{artist}", &t.artist())
        .replace("{title}", &t.title)
        .replace("{user}", &t.user.username)
        .replace("{id}", &t.id.to_string())
        .replace("{year}", &t.year().map(|y| y.to_string()).unwrap_or_default());
    if let Some(p) = pl {
        s = s.replace("{playlist}", &p.title);
        // In Playlists Tracknummer voranstellen, wenn nicht explizit im Template
        if !tpl.contains("{nr}") {
            s = format!("{:02} - {s}", p.index);
        } else {
            s = s.replace("{nr}", &format!("{:02}", p.index));
        }
    } else {
        s = s.replace("{playlist}", "").replace("{nr}", "");
    }
    // Wenn der Titel schon „Artist - Titel" ist, Doppelung vermeiden
    let artist = t.artist();
    let dup = format!("{artist} - {artist} - ");
    if s.contains(&dup) {
        s = s.replace(&dup, &format!("{artist} - "));
    }
    sanitize_filename(&s)
}

fn write_tags(path: &Path, t: &Track, pl: Option<&PlaylistCtx>, cover: Option<Vec<u8>>) -> Result<()> {
    use lofty::config::WriteOptions;
    use lofty::picture::{MimeType, Picture, PictureType};
    use lofty::prelude::*;
    use lofty::tag::Tag;

    let mut tagged = lofty::probe::Probe::open(path)?.guess_file_type()?.read()?;
    let tag_type = tagged.primary_tag_type();
    if tagged.primary_tag().is_none() {
        tagged.insert_tag(Tag::new(tag_type));
    }
    let tag = tagged.primary_tag_mut().context("Kein Tag möglich")?;
    tag.set_title(t.title.clone());
    tag.set_artist(t.artist());
    let album = pl
        .map(|p| p.title.clone())
        .or_else(|| t.publisher_metadata.as_ref().and_then(|m| m.album_title.clone()))
        .filter(|a| !a.is_empty());
    if let Some(a) = album {
        tag.set_album(a);
    }
    if let Some(p) = pl {
        tag.set_track(p.index);
        tag.set_track_total(p.total);
        tag.insert_text(ItemKey::AlbumArtist, p.artist.clone());
    }
    if let Some(g) = t.genre.clone().filter(|g| !g.is_empty()) {
        tag.set_genre(g);
    }
    if let Some(y) = t.year() {
        tag.insert_text(ItemKey::Year, y.to_string());
        tag.insert_text(ItemKey::RecordingDate, y.to_string());
    }
    if let Some(l) = t.label_name.clone().filter(|l| !l.is_empty()) {
        tag.insert_text(ItemKey::Label, l);
    }
    tag.set_comment(t.permalink_url.clone());
    if let Some(data) = cover {
        let mime = if data.starts_with(&[0x89, b'P', b'N', b'G']) { MimeType::Png } else { MimeType::Jpeg };
        let pic = Picture::unchecked(data).pic_type(PictureType::CoverFront).mime_type(mime).build();
        tag.push_picture(pic);
    }
    tag.save_to_path(path, WriteOptions::default())?;
    Ok(())
}

pub async fn find_ffmpeg(configured: &str) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if !configured.trim().is_empty() {
        candidates.push(PathBuf::from(configured.trim()));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" }));
        }
    }
    candidates.push(crate::config::tools_dir().join(if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" }));
    candidates.push(PathBuf::from("ffmpeg"));
    for c in candidates {
        let mut cmd = tokio::process::Command::new(&c);
        cmd.arg("-version").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        hide_window(&mut cmd);
        if let Ok(st) = cmd.status().await {
            if st.success() {
                return Some(c);
            }
        }
    }
    None
}

const FFMPEG_URL: &str = "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip";

/// Lädt ffmpeg + ffprobe (Builds des yt-dlp-Projekts) in den Programmordner.
/// `progress(geladen, gesamt)`.
pub async fn install_ffmpeg(http: &reqwest::Client, progress: impl Fn(u64, u64)) -> Result<PathBuf> {
    if !cfg!(windows) {
        bail!("Automatische Installation nur unter Windows – bitte ffmpeg über den Paketmanager installieren");
    }
    let dir = crate::config::tools_dir();
    tokio::fs::create_dir_all(&dir).await?;
    let zip_path = dir.join("ffmpeg-download.zip.part");
    let resp = http.get(FFMPEG_URL).send().await.context("GitHub nicht erreichbar")?;
    if !resp.status().is_success() {
        bail!("ffmpeg-Download fehlgeschlagen: HTTP {}", resp.status());
    }
    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&zip_path).await?;
    let mut stream = resp.bytes_stream();
    let mut done = 0u64;
    let mut last = std::time::Instant::now();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.context("ffmpeg-Download abgebrochen")?;
        file.write_all(&chunk).await?;
        done += chunk.len() as u64;
        if last.elapsed().as_millis() > 200 {
            last = std::time::Instant::now();
            progress(done, total);
        }
    }
    file.flush().await?;
    drop(file);
    progress(done, total);

    let dir2 = dir.clone();
    let zp = zip_path.clone();
    let res = tokio::task::spawn_blocking(move || -> Result<()> {
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&zp)?).context("ffmpeg-Archiv beschädigt")?;
        let mut found = 0;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let name = entry.name()?.replace('\\', "/");
            let Some(file_name) = name.rsplit('/').next() else { continue };
            if name.contains("/bin/") && (file_name == "ffmpeg.exe" || file_name == "ffprobe.exe") {
                let tmp = dir2.join(format!("{file_name}.part"));
                let mut out = std::fs::File::create(&tmp)?;
                std::io::copy(&mut entry, &mut out)?;
                drop(out);
                std::fs::rename(&tmp, dir2.join(file_name))?;
                found += 1;
            }
        }
        if found < 2 {
            bail!("ffmpeg.exe/ffprobe.exe nicht im Archiv gefunden");
        }
        Ok(())
    })
    .await?;
    let _ = tokio::fs::remove_file(&zip_path).await;
    res?;
    Ok(dir.join("ffmpeg.exe"))
}

#[allow(unused_variables)]
pub(crate) fn hide_window(cmd: &mut tokio::process::Command) {
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

async fn run_ffmpeg(ff: &Path, input: &Path, output: &Path, args: &[&str]) -> Result<()> {
    let mut cmd = tokio::process::Command::new(ff);
    cmd.arg("-y").arg("-hide_banner").arg("-loglevel").arg("error").arg("-i").arg(input);
    cmd.args(args).arg(output);
    cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    hide_window(&mut cmd);
    let out = cmd.output().await.context("ffmpeg konnte nicht gestartet werden")?;
    if !out.status.success() {
        let _ = tokio::fs::remove_file(output).await;
        bail!("{}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("ffmpeg-Fehler"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Netzwerktest: `cargo test -- --ignored youtube_end_to_end`
    #[test]
    #[ignore]
    fn youtube_end_to_end() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let tmp = std::env::temp_dir().join(format!("dm-yt-test-{}", std::process::id()));
        let mut s = Settings::default();
        s.download_dir = tmp.clone();
        let http = crate::util::http_client();
        let exe = rt.block_on(async {
            match crate::youtube::find_ytdlp("").await {
                Some(p) => p,
                None => crate::youtube::install_ytdlp(&http).await.expect("Installation"),
            }
        });
        let ff = rt.block_on(async {
            match find_ffmpeg("").await {
                Some(p) => p,
                None => install_ffmpeg(&http, |_, _| {}).await.expect("ffmpeg-Installation"),
            }
        });
        s.ffmpeg_path = ff.to_string_lossy().into_owned();
        let found = rt.block_on(crate::youtube::search(&exe, "me at the zoo", 3)).expect("Suche");
        assert!(!found.entries.is_empty(), "keine Suchtreffer");
        let one = rt.block_on(crate::youtube::resolve(&exe, "https://www.youtube.com/watch?v=jNQXAC9IVRw")).expect("Link");
        assert_eq!(one.entries[0].id, "jNQXAC9IVRw");

        let settings = Arc::new(RwLock::new(s));
        let dl = Downloader::new(
            settings,
            SoundCloud::new(http.clone()),
            TorBox::new(http.clone()),
            GDrive::new(http.clone()),
            http,
            rt.handle().clone(),
            egui::Context::default(),
        );
        let url = "https://www.youtube.com/watch?v=jNQXAC9IVRw".to_string();
        dl.enqueue_youtube("Me at the zoo".into(), "jawed".into(), url.clone(), YtMode::Audio, None);
        dl.enqueue_youtube("Me at the zoo".into(), "jawed".into(), url, YtMode::Video, None);
        let start = std::time::Instant::now();
        loop {
            let jobs = dl.jobs.lock().unwrap().clone();
            if jobs.iter().all(|j| j.status.is_finished()) {
                for j in &jobs {
                    eprintln!("{:?} {:?} {} {:?} {:?}", j.status, j.kind_name(), j.quality, j.path, j.note);
                    assert_eq!(j.status, JobStatus::Done);
                    let p = j.path.as_ref().expect("Pfad");
                    assert!(p.exists() && std::fs::metadata(p).unwrap().len() > 10_000, "Datei fehlt: {p:?}");
                }
                break;
            }
            assert!(start.elapsed().as_secs() < 300, "Zeitüberschreitung");
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        let _ = std::fs::remove_dir_all(tmp);
    }

    #[test]
    fn ytdlp_progress() {
        assert_eq!(parse_progress("1024|4096|NA"), (1024, 4096));
        assert_eq!(parse_progress("1024|NA|8000.5"), (1024, 8000));
        assert_eq!(parse_progress("NA|NA|NA"), (0, 0));
    }

    #[test]
    fn template() {
        let mut t = Track::default();
        t.title = "Song".into();
        t.user.username = "Dj".into();
        assert_eq!(render_template("{artist} - {title}", &t, None), "Dj - Song");
        let p = PlaylistCtx { title: "Set".into(), artist: "Dj".into(), index: 3, total: 10 };
        assert_eq!(render_template("{artist} - {title}", &t, Some(&p)), "03 - Dj - Song");
    }
}
