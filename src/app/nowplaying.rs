//! Media keys, headphone buttons and the system's "Now Playing" card
//! (Control Centre, the Windows volume flyout, MPRIS on Linux).

use super::*;
use souvlaki::{MediaControlEvent as Ev, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig, SeekDirection};
use std::sync::mpsc::{channel, Receiver};

#[derive(Default)]
pub struct NowPlaying {
    controls: Option<(MediaControls, Receiver<Ev>)>,
    /// the system refused: not asked again
    refused: bool,
    /// Windows ties the card to a window
    pub hwnd: Option<isize>,
    told: Option<Told>,
    /// (song, its cover as a file)
    pub cover: Arc<Mutex<Option<(PathBuf, PathBuf)>>>,
}

#[derive(PartialEq, Clone)]
struct Told {
    title: String,
    artist: String,
    album: String,
    secs: Option<u64>,
    cover: Option<PathBuf>,
    playing: bool,
    /// when the clock last read zero, in half seconds: moves only on a seek
    began: i64,
}

/// The window's handle on Windows.
pub fn window_handle(_cc: &eframe::CreationContext) -> Option<isize> {
    #[cfg(target_os = "windows")]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(RawWindowHandle::Win32(h)) = _cc.window_handle().map(|h| h.as_raw()) {
            return Some(h.hwnd.get());
        }
    }
    None
}

/// Keeps a small copy of the cover where the system can read it.
pub fn save_cover(slot: &Mutex<Option<(PathBuf, PathBuf)>>, song: &std::path::Path, pic: &(u32, u32, Vec<u8>)) {
    let Some(dir) = crate::platform::cache_dir().map(|d| d.join("now-playing")) else { return };
    let _ = std::fs::remove_dir_all(&dir);
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    // a name of its own: the systems remember pictures by address
    let out = dir.join(format!("{:016x}.png", super::views::hash_path_pub(song)));
    let saved = image::RgbaImage::from_raw(pic.0, pic.1, pic.2.clone()).is_some_and(|i| i.save(&out).is_ok());
    if let (true, Ok(mut g)) = (saved, slot.lock()) {
        *g = Some((song.to_path_buf(), out));
    }
}

fn file_url(p: &std::path::Path) -> String {
    let p = p.to_string_lossy().replace('\\', "/");
    let mut s = String::from(if p.starts_with('/') { "file://" } else { "file:///" });
    for b in p.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~:".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

impl VelicApp {
    /// Obeys the media keys and tells the system what plays. The keys are
    /// claimed only once something has been played.
    pub(super) fn now_playing_tick(&mut self, ctx: &egui::Context) {
        if !self.ui.settings.flag("controls.mediakeys") {
            self.ui.now.controls = None;
            self.ui.now.told = None;
            return;
        }
        if self.ui.now.controls.is_none() && self.playing && !self.ui.now.refused && self.screenshot_path.is_none() {
            let config = PlatformConfig { display_name: "Velic", dbus_name: "velic", hwnd: self.ui.now.hwnd.map(|h| h as *mut std::ffi::c_void) };
            let (tx, rx) = channel();
            let c = ctx.clone();
            let made = (!cfg!(windows) || config.hwnd.is_some())
                .then(|| MediaControls::new(config).ok())
                .flatten()
                .and_then(|mut m| {
                    m.attach(move |e| {
                        let _ = tx.send(e);
                        c.request_repaint();
                    })
                    .ok()
                    .map(|_| m)
                });
            match made {
                Some(m) => self.ui.now.controls = Some((m, rx)),
                None => {
                    self.ui.now.refused = true;
                    self.log("Media keys aren't available on this system");
                }
            }
        }
        let Some((_, rx)) = &self.ui.now.controls else { return };
        for e in rx.try_iter().collect::<Vec<_>>() {
            self.obey(ctx, e);
        }
        self.tell_system();
    }

    fn obey(&mut self, ctx: &egui::Context, e: Ev) {
        match e {
            Ev::Toggle => self.toggle_play(),
            Ev::Play if !self.playing => self.toggle_play(),
            Ev::Pause if self.playing => self.toggle_play(),
            Ev::Next => self.menubar_action(ctx, "next"),
            Ev::Previous => self.menubar_action(ctx, "prev"),
            Ev::Stop => self.stop_playback(false),
            Ev::Seek(d) => self.seek_rel(if d == SeekDirection::Forward { 10.0 } else { -10.0 }),
            Ev::SeekBy(d, by) => self.seek_rel(if d == SeekDirection::Forward { by.as_secs_f64() } else { -by.as_secs_f64() }),
            Ev::SetPosition(MediaPosition(t)) => self.seek_to(t),
            Ev::SetVolume(v) => self.set_volume(v as f32),
            Ev::Raise => ctx.send_viewport_cmd(egui::ViewportCommand::Focus),
            Ev::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            _ => {}
        }
    }

    fn tell_system(&mut self) {
        let loaded = self.engine.as_ref().is_some_and(|e| e.loaded().is_some());
        let item = self.current.filter(|_| loaded).and_then(|i| self.playlist.get(i));
        let now = item.map(|it| {
            let cover = self.ui.now.cover.lock().ok().and_then(|g| g.clone()).filter(|(p, _)| *p == it.path).map(|c| c.1);
            // the wall clock at which it would have been at 0:00
            let clock = if self.playing { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64() } else { 0.0 };
            Told {
                title: it.title.clone(),
                artist: it.artist.clone(),
                album: it.album.clone(),
                secs: self.duration.map(|d| d.as_secs()),
                cover,
                playing: self.playing,
                began: ((clock - self.position.as_secs_f64() / self.rate.max(0.01) as f64) * 2.0).round() as i64,
            }
        });
        let old = self.ui.now.told.clone();
        // a rounding step isn't a seek
        let same_clock = matches!((&old, &now), (Some(a), Some(b)) if (a.began - b.began).abs() <= 2);
        let same_song = matches!((&old, &now), (Some(a), Some(b)) if a.title == b.title && a.artist == b.artist && a.album == b.album && a.secs == b.secs && a.cover == b.cover);
        let same_state = old.as_ref().map(|t| t.playing) == now.as_ref().map(|t| t.playing);
        if same_song && same_state && same_clock || old.is_none() && now.is_none() {
            return;
        }
        let at = Some(MediaPosition(self.position));
        let duration = self.duration;
        let Some((m, _)) = &mut self.ui.now.controls else { return };
        match &now {
            Some(t) => {
                if !same_song {
                    let some = |s: &'_ str| (!s.is_empty()).then(|| s.to_string());
                    let (artist, album, cover) = (some(&t.artist), some(&t.album), t.cover.as_deref().map(file_url));
                    let _ = m.set_metadata(MediaMetadata { title: Some(&t.title), artist: artist.as_deref(), album: album.as_deref(), cover_url: cover.as_deref(), duration });
                }
                let _ = m.set_playback(if t.playing { MediaPlayback::Playing { progress: at } } else { MediaPlayback::Paused { progress: at } });
            }
            None => {
                let _ = m.set_metadata(MediaMetadata::default());
                let _ = m.set_playback(MediaPlayback::Stopped);
            }
        }
        self.ui.now.told = now;
    }
}
