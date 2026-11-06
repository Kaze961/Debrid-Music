//! Download-Warteschlange: SoundCloud-Tracks und TorBox-Dateien lokal speichern.

use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use tokio::io::AsyncWriteExt;

use crate::config::{ConvertTarget, Settings};
use crate::soundcloud::{parse_m3u8, Codec, SoundCloud, StreamSource, Track};
use crate::torbox::TorBox;
use crate::util::sanitize_filename;

#[derive(Clone, Debug, PartialEq)]
pub enum JobStatus {
    Queued,
    Preparing,
    Downloading,
    Processing,
    Done,
    Skipped,
    Failed(String),
    Cancelled,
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
    http: reqwest::Client,
    rt: tokio::runtime::Handle,
    ctx: egui::Context,
}

impl Downloader {
    pub fn new(
        settings: Arc<RwLock<Settings>>,
        sc: Arc<SoundCloud>,
        torbox: TorBox,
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
                Ok(()) => {}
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
        }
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

#[allow(unused_variables)]
fn hide_window(cmd: &mut tokio::process::Command) {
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
