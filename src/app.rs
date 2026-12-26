//! The main window: title bar, menus, playlist sidebar, video area and
//! transport controls, plus the dialogs behind them.

use crate::audio::AudioEngine;
use crate::media::{self, MediaItem, MediaKind};
use crate::subtitles::SubtitleTrack;
use crate::theme;

mod customize;
mod keys;
mod weblinks;
mod nowplaying;
mod player;
mod dialogs;
mod floating;
mod effects;
mod engine;
mod stream;
mod library;
mod system;

/// Other parts of a split .mkv in the same folder ("Film part1.mkv" →
/// "Film part2.mkv"), for Settings › Playback › Load matching .mkv files.
fn mkv_siblings(path: &std::path::Path) -> Vec<PathBuf> {
    let is_mkv = |p: &std::path::Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mkv"));
    if !is_mkv(path) {
        return Vec::new();
    }
    let key = |p: &std::path::Path| -> String {
        let stem = p.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut k = stem.trim_end_matches(|c: char| c.is_ascii_digit()).to_string();
        k.truncate(k.trim_end_matches([' ', '.', '-', '_']).len());
        // episodes are numbered too, but only parts say so
        let part = ["part", "pt", "cd", "disc", "segment"].iter().find_map(|s| k.strip_suffix(s));
        part.unwrap_or("").trim_end_matches([' ', '.', '-', '_']).to_string()
    };
    let me = key(path);
    if me.is_empty() {
        return Vec::new(); // not a part
    }
    let Some(dir) = path.parent() else { return Vec::new() };
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p != path && is_mkv(p) && key(p) == me).collect())
        .unwrap_or_default();
    crate::matching::sort_paths(&mut v);
    v
}

/// Settings › Library › Only allow one Velic window: gives `files` to the copy
/// that is already running. True when it took them (this copy should quit).
pub fn send_to_running_instance(files: &[String]) -> bool {
    system::one_window_wanted(files) && system::send_to_running(files)
}
mod visual;
mod tracks;
mod services;
mod extras;
mod side;
mod menus;
/// Dialog backdrops sit one layer under the dialogs themselves, so a card
/// can never end up under its own backdrop (egui raises the layer clicked last).
const SCRIM_ORDER: egui::Order = egui::Order::Middle;
fn raise_scrim(ctx: &egui::Context, id: egui::Id) {
    ctx.move_to_top(egui::LayerId::new(SCRIM_ORDER, id));
}
mod cards;
mod updates;
mod menubar;
mod onboarding;
mod online;
mod settings;
mod views;
use eframe::egui;
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, Ui,
    Vec2,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

// Volume is kept in 256ths (256 units = 100 %) and moves 12.5 units at a time.
const VOLUME_UNIT: f32 = 1.0 / 256.0;
const VOLUME_STEP: f32 = 12.5 * VOLUME_UNIT; // 12.5 units = 4.8828125 %
const DEFAULT_MAX_VOLUME: f32 = 2.0;
// Faster / slower multiply by 1.1 or 0.9 and snap to this ladder.
const RATE_LADDER: [f32; 17] = [
    1.0 / 64.0,
    1.0 / 32.0,
    1.0 / 16.0,
    1.0 / 8.0,
    1.0 / 4.0,
    1.0 / 3.0,
    1.0 / 2.0,
    2.0 / 3.0,
    1.0,
    1.5,
    2.0,
    3.0,
    4.0,
    8.0,
    16.0,
    32.0,
    64.0,
];
// Jump sizes in seconds.
const EXTRA_SHORT_JUMP: f64 = 3.0;
const SHORT_JUMP: f64 = 10.0;
const MEDIUM_JUMP: f64 = 60.0;
const LONG_JUMP: f64 = 300.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum RepeatMode {
    Off,
    All,
    One,
}

pub struct VelicApp {
    // layout / window state
    fullscreen: bool,
    maximized: bool,
    /// window position and size before Maximize, put back on the second click
    restore_rect: Option<(egui::Pos2, egui::Vec2)>,
    /// times to take keyboard focus back after a fullscreen switch
    refocus_at: Vec<std::time::Instant>,
    always_on_top: bool,
    sidebar_visible: bool,

    // playlist
    playlist: Vec<MediaItem>,
    selected: Option<usize>,
    current: Option<usize>,
    repeat: RepeatMode,
    shuffle: bool,
    recent: Vec<PathBuf>,

    // playback
    engine: Option<AudioEngine>,
    duration: Option<Duration>,
    position: Duration,
    playing: bool,
    volume: f32,
    max_volume: f32,
    muted: bool,
    last_volume: f32,
    rate: f32,
    quit_after: bool,

    // subtitles
    subtitle: Option<SubtitleTrack>,
    subtitle_size: f32,
    subtitle_color: Color32,
    subtitle_outline: u8,

    // video
    preview: Option<player::Picture>,
    /// size of the picture on screen (pixels of the last decoded frame)
    frame_size: Option<[usize; 2]>,
    video: Option<crate::video::VideoDecoder>,
    streams: Option<media::Streams>,
    audio_track: Option<usize>,
    video_track: Option<usize>,
    sub_track: Option<usize>,
    ext_audio: Option<PathBuf>,

    // dialogs
    show_about: bool,
    show_prefs: bool,
    show_media_info: bool,
    show_jump: bool,
    jump_text: String,
    show_messages: bool,
    show_help: bool,
    show_license: bool,
    messages: Vec<String>,
    status: String,
    status_until: Option<std::time::Instant>,

    // settings
    resume_playback: bool,
    start_fullscreen: bool,
    replay_gain: usize,

    // screenshot mode
    screenshot_path: Option<PathBuf>,
    frames: u64,
    screenshot_requested: bool,


    // Figma redesign state
    ui: views::Redesign,
}

impl VelicApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        screenshot: Option<PathBuf>,
        files: Vec<String>,
    ) -> Self {
        theme::install(&cc.egui_ctx);
        crate::design::install_fonts(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let mut app = Self {
            fullscreen: false,
            maximized: false,
            restore_rect: None,
            refocus_at: Vec::new(),
            always_on_top: false,
            sidebar_visible: true,
            playlist: Vec::new(),
            selected: None,
            current: None,
            repeat: RepeatMode::Off,
            shuffle: false,
            recent: Vec::new(),
            engine: Some(AudioEngine::new(crate::mpv::Mpv::start(cc).map(std::rc::Rc::new))),
            duration: None,
            position: Duration::ZERO,
            playing: false,
            volume: 1.0,
            max_volume: DEFAULT_MAX_VOLUME,
            muted: false,
            last_volume: 1.0,
            rate: 1.0,
            quit_after: false,
            subtitle: None,
            subtitle_size: 20.0,
            subtitle_color: Color32::WHITE,
            subtitle_outline: 2,
            preview: None,
            frame_size: None,
            video: None,
            streams: None,
            audio_track: None,
            video_track: None,
            sub_track: None,
            ext_audio: None,
            show_about: false,
            show_prefs: false,
            show_media_info: false,
            show_jump: false,
            jump_text: String::new(),
            show_messages: false,
            show_help: false,
            show_license: false,
            messages: Vec::new(),
            status: String::new(),
            status_until: None,
            resume_playback: true,
            start_fullscreen: false,
            replay_gain: 0,
            screenshot_path: screenshot,
            frames: 0,
            screenshot_requested: false,
            ui: views::Redesign::default(),
        };
        // started on the first frame, after the saved settings and library load
        app.ui.now.hwnd = nowplaying::window_handle(cc);
        app.ui.launch_files = files.into_iter().map(PathBuf::from).collect();
        app
    }

    // ------------------------------------------------------------------ helpers

    fn log(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        self.status = msg.clone();
        self.status_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(4));
        self.after_log(&msg);
        self.messages.push(msg);
        if self.messages.len() > 200 {
            self.messages.remove(0);
        }
    }

    fn effective_volume(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            self.volume
        }
    }

    fn has_media(&self) -> bool {
        self.current.is_some()
    }

    fn next_index(&self, wrap: bool) -> Option<usize> {
        let cur = self.current?;
        let order = self.play_order();
        let len = order.len();
        let first = *order.first()?;
        let at = order.iter().position(|&i| i == cur);
        if self.shuffle {
            if len == 1 {
                return (wrap || first != cur).then_some(first);
            }
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as usize)
                .unwrap_or(0);
            let mut pick = seed % len;
            if Some(pick) == at {
                pick = (pick + 1) % len;
            }
            return Some(order[pick]);
        }
        match at {
            Some(a) if a + 1 < len => Some(order[a + 1]),
            Some(_) if wrap => Some(first),
            Some(_) => None,
            None => Some(first),
        }
    }

    /// Previous: past the first 3 seconds it restarts the current track (no
    /// "continue where you left off"); otherwise it goes to the item before,
    /// wrapping round only when Repeat is on.
    fn go_previous(&mut self) {
        let Some(cur) = self.current else { return };
        if self.position.as_secs_f32() > 3.0 {
            self.seek_to(Duration::ZERO);
            return;
        }
        let order = self.play_order();
        let at = order.iter().position(|&i| i == cur).unwrap_or(0);
        let target = if at > 0 {
            Some(order[at - 1])
        } else if self.repeat != RepeatMode::Off && order.len() > 1 {
            order.last().copied()
        } else {
            None
        };
        match target {
            Some(p) => self.play_index(p),
            None => self.seek_to(Duration::ZERO),
        }
    }

    // ------------------------------------------------------------- media loading

    /// Adds files, folders, playlists and addresses to the library, once each.
    /// Returns the places of all of them; `autoplay` queues them and plays the first.
    fn add_paths(&mut self, paths: Vec<PathBuf>, autoplay: bool) -> Vec<usize> {
        let mut added = Vec::new();
        for path in paths {
            if media::is_playlist(&path) && !media::is_url(&path) {
                if let Ok(text) = std::fs::read_to_string(&path) {
                    let base = path.parent().unwrap_or(std::path::Path::new("."));
                    for p in media::parse_m3u(&text, base) {
                        if p.is_file() || media::is_url(&p) {
                            added.push(MediaItem::probe(p));
                        }
                    }
                }
                continue;
            }
            if path.is_dir() {
                for p in self.collect_dir(&path) {
                    added.push(MediaItem::probe(p));
                }
                continue;
            }
            if path.is_file() || media::is_url(&path) {
                let path = media::unwrap_link(path);
                if path.as_os_str().is_empty() {
                    self.log("Velic can't open that link");
                    continue;
                }
                let siblings = if self.ui.settings.flag("playback.mkv") && !self.ui.settings.flag("library.siblings") { mkv_siblings(&path) } else { Vec::new() };
                added.push(MediaItem::probe(path));
                for p in siblings {
                    if !added.iter().any(|a| a.path == p) && !self.playlist.iter().any(|a| a.path == p) {
                        added.push(MediaItem::probe(p));
                    }
                }
            }
        }
        if added.is_empty() {
            return Vec::new();
        }
        for item in &added {
            if !self.recent.iter().any(|p| p == &item.path) && self.may_remember(&item.path) {
                self.recent.insert(0, item.path.clone());
            }
        }
        self.recent.truncate(12);
        let mut places = Vec::with_capacity(added.len());
        let mut known: std::collections::HashMap<PathBuf, usize> = self.playlist.iter().enumerate().map(|(i, it)| (it.path.clone(), i)).collect();
        for item in added {
            let at = *known.entry(item.path.clone()).or_insert(self.playlist.len());
            if at == self.playlist.len() {
                self.playlist.push(item);
            } else {
                self.playlist[at].guest = false;
            }
            if !places.contains(&at) {
                places.push(at);
            }
        }
        if autoplay {
            if places.len() == 1 && self.queue_folder(places[0]) {
                // the rest of its folder plays on after it
            } else if places.len() > 1 {
                self.ui.lib.queue = places.iter().map(|&i| self.playlist[i].path.clone()).collect();
            } else {
                self.queue_like(places[0]);
            }
            self.play_index(places[0]);
        }
        places
    }

    /// Plays new files now, or adds them to the end of the queue when
    /// something is playing and `keep` is set.
    fn play_or_enqueue(&mut self, paths: Vec<PathBuf>, keep: bool) {
        if keep && self.current.is_some() {
            let mut queue: Vec<PathBuf> = self.play_order().into_iter().map(|i| self.playlist[i].path.clone()).collect();
            for i in self.add_paths(paths, false) {
                let p = self.playlist[i].path.clone();
                queue.retain(|q| *q != p);
                queue.push(p);
            }
            self.ui.lib.queue = queue;
        } else {
            self.add_paths(paths, true);
        }
    }

    fn open_dialog(&mut self) {
        let files = rfd::FileDialog::new()
            .add_filter(
                "Media files",
                &[media::VIDEO_EXTS, media::AUDIO_EXTS, media::PLAYLIST_EXTS].concat(),
            )
            .add_filter("Playlists", &["m3u", "m3u8", "xspf", "pls"])
            .add_filter("All files", &["*"])
            .pick_files();
        if let Some(files) = files {
            self.add_paths(files, true);
        }
    }

    fn save_playlist_dialog(&mut self) {
        if self.playlist.is_empty() {
            return;
        }
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("playlist.m3u")
            .add_filter("M3U playlist", &["m3u"])
            .save_file()
        {
            match media::save_m3u(&self.play_order().into_iter().map(|i| self.playlist[i].clone()).collect::<Vec<_>>(), &path) {
                Ok(()) => self.log(format!("Playlist saved to {}", path.display())),
                Err(e) => self.log(format!("Could not save playlist: {e}")),
            }
        }
    }

    fn play_index(&mut self, idx: usize) {
        if idx >= self.playlist.len() {
            return;
        }
        self.ui.rt.reversing = false;
        self.ui.rt.mpv_failed = None;
        self.ui.rt.up_next = None;
        self.ui.mb.ab = (None, None);
        self.stop_playback(false);
        let item = self.playlist[idx].clone();
        self.current = Some(idx);
        self.selected = Some(idx);
        self.playlist[idx].guest = false;
        self.position = Duration::ZERO;
        self.duration = item.duration;
        self.preview = None;
        self.frame_size = None;
        self.audio_track = None;
        self.video_track = None;
        self.sub_track = None;
        self.ext_audio = None;
        self.ui.rt.hls_variant = None;
        self.ui.rt.web = None;
        self.ui.rt.web_offer = None;
        self.streams = None;
        if media::is_url(&item.path) && self.ui.rt.ts_source.is_none() {
            self.open_address(idx, &item.path);
            return;
        }
        let src = self.play_source();
        self.play_streams(idx, media::capture_streams(&src).or_else(|| media::probe_streams(&src)));
    }

    /// The second half of `play_index`, once the file's streams are known.
    fn play_streams(&mut self, idx: usize, streams: Option<media::Streams>) {
        let item = self.playlist[idx].clone();
        let src = self.play_source();
        self.streams = streams;
        if let Some(st) = &self.streams {
            if self.duration.is_none() {
                self.duration = st.duration.map(Duration::from_secs_f64);
            }
        }
        // ffprobe reads everything ffmpeg can play: nothing found, nothing to play
        let empty = self.streams.as_ref().is_none_or(|s| s.audio.is_empty() && s.video.is_empty());
        if empty && media::ffprobe().is_some() && media::capture_parts(&item.path).is_none() {
            self.playing = false;
            self.log(format!("Couldn't open \u{201c}{}\u{201d}", item.title));
            return;
        }
        self.pick_default_tracks();
        self.autoload_subtitle(&item.path);
        let has_audio = self.ui.settings.flag("audio.enable")
            && match &self.streams {
                Some(st) => !st.audio.is_empty(),
                None => item.kind == MediaKind::Audio,
            };
        let pipe = self.audio_pipeline();
        let dur = self.duration.map(|d| d.as_secs_f64());
        let on_mpv = self.wants_mpv(&src);
        let adopting = self.ui.rt.adopting && on_mpv;
        if adopting {
            if let Some(e) = &mut self.engine {
                e.adopt(&src);
            }
            self.mpv_sync();
        } else if on_mpv {
            self.load_on_mpv(&src, 0.0);
        }
        let loaded = on_mpv || match &mut self.engine {
            Some(engine) => match engine.load(&src, pipe, has_audio, dur, 0.0) {
                Ok(d) => {
                    if self.duration.is_none() {
                        self.duration = d;
                    }
                    true
                }
                Err(e) => {
                    self.log(format!("{}: {e}", item.title));
                    false
                }
            },
            None => {
                self.log("No audio output device is available");
                false
            }
        };
        if !loaded {
            self.playing = false;
            return;
        }
        self.start_video(0.0);
        let vol = self.effective_volume();
        let rate = self.rate;
        let autostart = self.ui.settings.flag("playback.autostart");
        if let Some(engine) = &mut self.engine {
            engine.set_volume(vol);
            engine.set_speed(rate);
            if autostart || adopting {
                engine.play();
            }
        }
        self.playing = autostart || adopting;
        self.on_media_started();
        if !adopting {
            self.offer_resume(idx);
        }
    }

    fn stop_playback(&mut self, clear_current: bool) {
        self.timeshift_end();
        self.ui.rt.opening = None;
        if let Some(engine) = self.engine.as_mut().filter(|_| !self.ui.rt.adopting) {
            engine.stop();
        }
        self.playing = false;
        self.position = Duration::ZERO;
        self.video = None;
        // a stopped player shows no picture (it comes back with Play)
        self.preview = None;
        if clear_current {
            self.current = None;
            self.duration = None;
            self.preview = None;
            self.frame_size = None;
            self.streams = None;
            self.subtitle = None;
        }
    }

    fn toggle_play(&mut self) {
        if self.current.is_none() {
            let idx = self.selected.or(if self.playlist.is_empty() {
                None
            } else {
                Some(0)
            });
            if let Some(i) = idx {
                self.play_index(i);
            }
            return;
        }
        // after Stop nothing is loaded: Play starts the current item again
        if self.engine.as_ref().is_some_and(|e| e.loaded().is_none()) {
            if let Some(i) = self.current {
                self.play_index(i);
                return;
            }
        }
        let resuming = self.engine.as_ref().is_some_and(|e| e.is_paused());
        if resuming && self.timeshift_resume() {
            return;
        }
        let Some(engine) = &mut self.engine else { return };
        if engine.is_paused() {
            engine.play();
            self.playing = true;
        } else {
            engine.pause();
            self.playing = false;
            self.timeshift_pause();
        }
    }

    /// To a chosen point (chapter, bookmark, typed time, skip): exactly there.
    fn seek_to(&mut self, pos: Duration) {
        self.seek_with(pos, true);
    }

    /// `exact` off lands on the nearest full frame before it, which is
    /// instant (dragging the seek bar).
    fn seek_with(&mut self, pos: Duration, exact: bool) {
        let max = self.duration.unwrap_or(Duration::MAX);
        let pos = pos.min(max);
        if let Some(m) = self.mpv() {
            // libmpv drops a seek that a newer one overtakes
            m.seek(pos.as_secs_f64(), exact || self.ui.settings.flag("playback.precise"));
            self.position = pos;
            return;
        }
        let pos = if self.ui.settings.flag("playback.precise") { pos } else { Duration::from_secs_f64((pos.as_secs_f64() * 4.0).round() / 4.0) };
        // while the seek bar is dragged, restart decoding at most ~8× a second
        if self.ui.rt.last_seek.is_some_and(|t| t.elapsed() < Duration::from_millis(120)) {
            self.ui.rt.pending_seek = Some(pos);
            self.position = pos;
            return;
        }
        self.ui.rt.last_seek = Some(std::time::Instant::now());
        self.ui.rt.pending_seek = None;
        // seeking a stopped item starts it again at that point
        if self.engine.as_ref().is_some_and(|e| e.loaded().is_none()) {
            if let Some(i) = self.current {
                self.play_index(i);
                self.ui.lib.resume_offer = None;
                self.ui.rt.pending_seek = None;
            }
        }
        if let Some(engine) = &mut self.engine {
            if engine.seek(pos) {
                self.position = pos;
                self.start_video(pos.as_secs_f64());
            }
        }
    }

    fn seek_rel(&mut self, secs: f64) {
        let base = self.position.as_secs_f64();
        let target = (base + secs).max(0.0);
        self.seek_to(Duration::from_secs_f64(target));
    }

    fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, self.max_volume);
        self.muted = false;
        if let Some(engine) = &mut self.engine {
            engine.set_volume(self.volume);
        }
    }

    fn toggle_mute(&mut self) {
        if self.muted {
            self.muted = false;
            self.volume = self.last_volume;
        } else {
            self.last_volume = self.volume;
            self.muted = true;
        }
        let vol = self.effective_volume();
        if let Some(engine) = &mut self.engine {
            engine.set_volume(vol);
        }
    }

    /// Maximize / restore. The window has no standard title bar, so macOS
    /// can't tell it is zoomed; the old frame is kept here and put back.
    fn toggle_maximized(&mut self, ctx: &egui::Context) {
        let (outer, inner, zoomed) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().inner_rect, i.viewport().maximized));
        if self.maximized || zoomed == Some(true) {
            self.maximized = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
            // started maximized: fall back to the default size, centred
            let fallback = || {
                let size = egui::vec2(1280.0, 760.0);
                let screen = ctx.input(|i| i.viewport().monitor_size).unwrap_or(egui::vec2(1470.0, 956.0));
                (egui::pos2(((screen.x - size.x) / 2.0).max(0.0), ((screen.y - size.y) / 2.0).max(33.0)), size)
            };
            let (pos, size) = self.restore_rect.take().unwrap_or_else(fallback);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
        } else {
            if let (Some(o), Some(i)) = (outer, inner) {
                self.restore_rect = Some((o.min, i.size()));
            }
            self.maximized = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
    }

    fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.fullscreen = !self.fullscreen;
        // Settings › Interface › Open fullscreen on the primary screen
        if self.fullscreen && self.ui.settings.index("interface.fs_screen") == 1 {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(0.0, 0.0)));
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
        // macOS moves the window to (or from) its own Space and, for a window
        // without a standard title bar, leaves another app active: Esc and the
        // shortcuts would go there. Take focus back once the animation is done.
        let now = std::time::Instant::now();
        self.refocus_at = vec![now + Duration::from_millis(800), now + Duration::from_millis(1500)];
        ctx.request_repaint_after(Duration::from_millis(800));
    }

    fn refocus_tick(&mut self, ctx: &egui::Context) {
        if self.refocus_at.is_empty() {
            return;
        }
        let now = std::time::Instant::now();
        let due = self.refocus_at.iter().any(|t| *t <= now);
        self.refocus_at.retain(|t| *t > now);
        if due && !ctx.input(|i| i.focused) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if let Some(next) = self.refocus_at.first() {
            ctx.request_repaint_after(next.saturating_duration_since(now));
        }
    }

    fn set_rate(&mut self, rate: f32) {
        // sub_1f84c clamps playback rate to the canonical ladder (1/64 .. 64).
        self.rate = rate.clamp(RATE_LADDER[0], RATE_LADDER[RATE_LADDER.len() - 1]);
        if let Some(engine) = &mut self.engine {
            engine.set_speed(self.rate);
        }
    }

    /// Fine rate step from sub_1f84c (0x1f84c): *1.1 when faster, *0.9 when
    /// slower, then clamped to 1/64 .. 64.
    fn step_rate(&mut self, faster: bool) {
        let factor = if faster { 1.1 } else { 0.9 };
        self.set_rate(self.rate * factor);
    }

    fn track_finished(&mut self) {
        if self.engine.as_ref().is_some_and(|e| e.reverse()) {
            // backwards to the very start: wait there, facing forward again
            self.set_reverse(false);
            self.seek_to(Duration::ZERO);
            if let Some(e) = &mut self.engine {
                e.pause();
            }
            self.playing = false;
            return;
        }
        self.scrobble_done();
        if self.repeat == RepeatMode::One {
            if let Some(cur) = self.current {
                if self.mpv().is_some() {
                    self.seek_to(Duration::ZERO);
                    return;
                }
                self.play_index(cur);
            }
            return;
        }
        if self.ui.settings.flag("playback.stop_each") || self.sleep_after_item() {
            self.stop_playback(false);
            self.playing = false;
            return;
        }
        let wrap = self.repeat == RepeatMode::All;
        match self.next_index(wrap) {
            Some(next) => self.play_index(next),
            None => {
                self.stop_playback(false);
                self.playing = false;
                if self.quit_after {
                    self.status = "Playback finished".into();
                }
            }
        }
    }

    fn tick(&mut self, ctx: &egui::Context) {
        if let Some(p) = self.ui.rt.pending_seek {
            if self.ui.rt.last_seek.is_none_or(|t| t.elapsed() >= Duration::from_millis(120)) {
                self.seek_to(p);
            } else {
                ctx.request_repaint_after(Duration::from_millis(40));
                self.position = p;
                return;
            }
        }
        let Some(engine) = &self.engine else { return };
        if self.current.is_some() {
            if engine.mpv().is_some() {
                self.position = engine.position();
                self.mpv_tick();
                let Some(engine) = &self.engine else { return };
                if !engine.is_paused() {
                    if engine.is_finished() {
                        self.track_finished();
                    } else {
                        // the picture asks for its own frames; this is for the clock
                        ctx.request_repaint_after(Duration::from_millis(100));
                    }
                }
                return;
            }
            self.position = engine.position();
            let finished = !engine.is_paused() && engine.is_finished();
            if std::env::var("VELIC_DEBUG").is_ok() {
                eprintln!("pos={:.2} paused={} fin={} playing={} video={} pts={:?} decoded={:?}", self.position.as_secs_f64(), engine.is_paused(), engine.is_finished(), self.playing, self.video.is_some(), self.video.as_ref().and_then(|v| v.next_pts()), self.video.as_ref().map(|v| v.decoded.load(std::sync::atomic::Ordering::Relaxed)));
            }
            let running = !engine.is_paused();
            self.video_tick(ctx);
            if finished {
                self.track_finished();
            } else if running {
                ctx.request_repaint_after(Duration::from_millis(30));
            }
        }
    }

    fn handle_dropped(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() && !self.dialogs_take_drop(&dropped) {
            self.play_or_enqueue(dropped, true);
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        if ctx.wants_keyboard_input() {
            return;
        }
        if self.dialogs_take_keys(ctx) {
            return;
        }
        let mut actions: Vec<Action> = Vec::new();
        let jumps = [
            self.skip_secs("controls.vshort", EXTRA_SHORT_JUMP),
            self.skip_secs("controls.short", SHORT_JUMP),
            self.skip_secs("controls.medium", MEDIUM_JUMP),
            self.skip_secs("controls.long", LONG_JUMP),
        ];
        ctx.input_mut(|i| {
            if crate::platform::pressed(i, Modifiers::COMMAND, Key::ArrowLeft) {
                actions.push(Action::Prev);
            }
            if crate::platform::pressed(i, Modifiers::COMMAND, Key::ArrowRight) {
                actions.push(Action::Next);
            }
            if crate::platform::pressed(i, Modifiers::COMMAND, Key::ArrowUp) {
                actions.push(Action::VolUp);
            }
            if crate::platform::pressed(i, Modifiers::COMMAND, Key::ArrowDown) {
                actions.push(Action::VolDown);
            }
            if crate::platform::pressed(i, Modifiers::COMMAND | Modifiers::ALT, Key::ArrowDown) {
                actions.push(Action::Mute);
            }
            // Ctrl+F opens a folder on Windows and Linux, where F alone is fullscreen
            if crate::platform::MAC && crate::platform::pressed(i, Modifiers::COMMAND, Key::F) {
                actions.push(Action::Fullscreen);
            }
            if crate::platform::pressed(i, Modifiers::COMMAND, Key::Period) {
                actions.push(Action::Stop);
            }
            if crate::platform::pressed(i, Modifiers::COMMAND, Key::O) {
                actions.push(Action::Open);
            }
            if crate::platform::pressed(i, Modifiers::COMMAND, Key::Q) {
                actions.push(Action::Quit);
            }
            if crate::platform::pressed(i, Modifiers::COMMAND, Key::Equals) {
                actions.push(Action::RateFaster);
            }
            if crate::platform::pressed(i, Modifiers::COMMAND, Key::Minus) {
                actions.push(Action::RateSlower);
            }
            let jump_mods = [
                (if crate::platform::MAC { Modifiers::COMMAND | Modifiers::CTRL } else { Modifiers::SHIFT }, jumps[0]),
                (Modifiers::COMMAND | Modifiers::ALT, jumps[1]),
                (Modifiers::COMMAND | Modifiers::SHIFT, jumps[2]),
                (Modifiers::COMMAND | Modifiers::SHIFT | Modifiers::ALT, jumps[3]),
            ];
            for (mods, secs) in jump_mods {
                if crate::platform::pressed(i, mods, Key::ArrowLeft) {
                    actions.push(Action::Seek(-secs));
                }
                if crate::platform::pressed(i, mods, Key::ArrowRight) {
                    actions.push(Action::Seek(secs));
                }
            }
        });
        self.iina_presses(ctx);
        for id in self.hotkey_presses(ctx) {
            self.run_hotkey(ctx, id);
            self.hotkey_osd(id);
        }
        let (esc, comma) = ctx.input_mut(|i| {
            (
                crate::platform::pressed(i, Modifiers::NONE, Key::Escape),
                crate::platform::pressed(i, Modifiers::COMMAND, Key::Comma),
            )
        });
        if comma {
            self.show_prefs = !self.show_prefs;
        }
        // Esc with a menu open only closes the menu
        let menu_open = ctx.memory(|m| m.any_popup_open()) || self.ui.open_popup.is_some();
        if esc && menu_open {
            ctx.memory_mut(|m| m.close_popup());
            self.ui.open_popup = None;
        } else if esc {
            if self.any_card_open() {
                self.close_cards();
            } else if self.show_prefs {
                self.show_prefs = false;
            } else if self.fullscreen {
                self.toggle_fullscreen(ctx);
            } else if self.ui.in_player {
                self.ui.in_player = false;
            }
        }
        for action in actions {
            match action {
                Action::Prev => {
                    self.go_previous();
                }
                Action::Next => {
                    if let Some(n) = self.next_index(self.repeat != RepeatMode::Off) {
                        self.play_index(n);
                    }
                }
                Action::VolUp => self.set_volume(self.volume + self.volume_step()),
                Action::VolDown => self.set_volume(self.volume - self.volume_step()),
                Action::Mute => self.toggle_mute(),
                Action::Fullscreen => self.toggle_fullscreen(ctx),
                Action::Stop => self.stop_playback(false),
                Action::Open => self.open_dialog(),
                Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Action::Seek(secs) => self.seek_rel(secs),
                Action::RateFaster => self.step_rate(true),
                Action::RateSlower => self.step_rate(false),
            }
        }
    }

    // ------------------------------------------------------------------- drawing

    // ------------------------------------------------------------------ dialogs

    fn draw_dialogs(&mut self, ctx: &egui::Context) {
        self.draw_cards(ctx);
    }

    // ------------------------------------------------------------ screenshot mode

    fn screenshot_tick(&mut self, ctx: &egui::Context) {
        self.frames += 1;
        ctx.request_repaint();
        // wait for library thumbnails so the shot shows real frames
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        let waited = START.get_or_init(std::time::Instant::now).elapsed().as_secs_f32();
        // VELIC_SHOT_AFTER=<seconds> waits that long (to catch playback in motion)
        let after: f32 = std::env::var("VELIC_SHOT_AFTER").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        // a computer without a graphics card may draw one frame a second
        let settled = self.frames >= 120 || (self.frames >= 8 && waited > 15.0);
        if settled && waited >= after && !self.screenshot_requested && (!(self.thumbs_busy() || (self.has_video() && self.preview.is_none())) || waited > 40.0) {
            self.screenshot_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let shot = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(shot) = shot {
            if let Some(path) = &self.screenshot_path {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let [w, h] = shot.size;
                let mut rgba = Vec::with_capacity(w * h * 4);
                for px in &shot.pixels {
                    rgba.extend_from_slice(&px.to_array());
                }
                if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, rgba) {
                    match buf.save(path) {
                        Ok(()) => eprintln!("screenshot saved to {}", path.display()),
                        Err(e) => eprintln!("could not save screenshot: {e}"),
                    }
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if waited > 90.0 + after {
            eprintln!("screenshot timed out");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

enum Action {
    Prev,
    Next,
    VolUp,
    VolDown,
    Mute,
    Fullscreen,
    Stop,
    Open,
    Quit,
    Seek(f64),
    RateFaster,
    RateSlower,
}

impl Drop for VelicApp {
    fn drop(&mut self) {
        // finish a recording / stream cleanly so the file is playable
        self.ui.st.finish_all();
        self.timeshift_end();
        self.save_library();
        self.system_exit();
    }
}

impl eframe::App for VelicApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let c = theme::BG;
        [
            c.r() as f32 / 255.0,
            c.g() as f32 / 255.0,
            c.b() as f32 / 255.0,
            1.0,
        ]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(m) = self.engine.as_ref().and_then(|e| e.any_mpv()) {
            m.shut_down();
        }
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if let Some(m) = self.engine.as_ref().and_then(|e| e.any_mpv()) {
            m.begin(frame);
            // looked up now and then: the window may have moved to another display
            if ctx.cumulative_pass_nr() % 120 == 1 {
                m.set_icc(crate::platform::display_profile());
            }
        }
        self.ui.screen_px = ctx.screen_rect().width() * ctx.pixels_per_point();
        self.ui.ppp = ctx.pixels_per_point();
        self.tick(ctx);
        self.refocus_tick(ctx);
        self.menubar_tick(ctx);
        self.engine_tick(ctx);
        self.now_playing_tick(ctx);
        self.snapshot_tick(ctx);
        self.tracks_tick(ctx);
        if self.screenshot_path.is_none() && std::env::var_os("VELIC_TEST").is_some() {
            self.frames += 1;
        }
        self.test_hooks(ctx);
        self.stream_tick(ctx);
        self.library_tick(ctx);
        self.system_tick(ctx);
        self.handle_dropped(ctx);
        self.handle_shortcuts(ctx);
        self.extras_tick(ctx);
        self.side_tick(ctx);
        self.thumb_tick(ctx);
        self.auto_views(ctx);
        self.note_pointer(ctx);
        self.track_progress();
        if self.ui.in_player && self.current.is_none() && self.playlist.is_empty() {
            // nothing to show in the player: stay in the library
        }
        crate::platform::resize_edges(ctx, !self.fullscreen && !self.maximized);
        let hidden = self.chrome_hidden();
        // Settings › Interface › Show window decorations: off hides the title bar in the player
        let no_deco = self.ui.in_player && !self.ui.settings.flag("interface.decorations");
        if self.floating() {
            // the picture first, at its full size, then everything else on top
            self.draw_stage(ctx);
            self.draw_floating(ctx, hidden, no_deco);
        } else if !hidden {
            if !no_deco {
                self.draw_topbar(ctx);
            }
            if self.ui.in_player {
                self.draw_controls_bar(ctx);
            }
        }
        if self.floating() {
        } else if self.ui.in_player {
            if self.ui.player_panel && !hidden {
                self.draw_player_panel(ctx);
            }
            if self.ui.side.open && !hidden {
                self.draw_side(ctx);
            }
            self.draw_stage(ctx);
        } else {
            self.draw_library_sidebar(ctx);
            self.draw_library(ctx);
            self.draw_mini_player(ctx);
        }
        self.draw_settings(ctx);
        self.draw_onboarding(ctx);
        self.draw_customize(ctx);
        self.draw_overlay_dialogs(ctx);
        self.draw_dialogs(ctx);
        self.draw_update(ctx);
        self.draw_add_to_playlist(ctx);
        self.draw_resume_offer(ctx);
        self.draw_web_offer(ctx);
        self.draw_video_menu(ctx);
        self.draw_stream_dialog(ctx);
        self.draw_video_window(ctx);
        self.opening_tick(ctx);
        if let Some(m) = self.engine.as_ref().and_then(|e| e.any_mpv()) {
            m.end();
        }

        if std::mem::take(&mut self.ui.rt.pending_fullscreen) && !self.fullscreen {
            self.toggle_fullscreen(ctx);
        }

        if !self.status.is_empty() {
            match self.status_until {
                Some(until) if std::time::Instant::now() >= until => {
                    self.status.clear();
                }
                Some(until) => {
                    ctx.request_repaint_after(until - std::time::Instant::now());
                }
                None => {}
            }
        }
        if !self.status.is_empty() {
            egui::Area::new(egui::Id::new("status-toast"))
                // above dialogs too: a result from Settings (Rescan, the web
                // remote's address) used to appear behind the Settings window
                .order(egui::Order::Tooltip)
                .interactable(false)
                .anchor(Align2::LEFT_BOTTOM, vec2(12.0, -self.bar_clearance().max(60.0)))
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style())
                        .fill(Color32::from_black_alpha(200))
                        .show(ui, |ui| {
                            // one line, home folder shown as ~ (long paths used to wrap into a narrow column)
                            let mut text = crate::i18n::trs(&self.status);
                            if let Some(home) = crate::platform::home().to_str() {
                                text = text.replace(home, "~");
                            }
                            ui.add(egui::Label::new(RichText::new(text).size(11.0).color(theme::TEXT)).extend());
                        });
                });
        }

        if self.screenshot_path.is_some() {
            self.screenshot_tick(ctx);
        }
    }
}

// ------------------------------------------------------------------ free helpers


pub fn fit_rect_pub(inner: Rect, size: Vec2) -> Rect {
    fit_rect(inner, size)
}

fn fit_rect(inner: Rect, size: Vec2) -> Rect {
    if size.x <= 0.0 || size.y <= 0.0 {
        return inner;
    }
    let scale = (inner.width() / size.x).min(inner.height() / size.y);
    Rect::from_center_size(inner.center(), size * scale)
}

fn reveal_in_finder(path: &std::path::Path) {
    crate::platform::reveal(path);
}

fn format_bytes(n: u64) -> String {
    let units = ["B", "KB", "MB", "GB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    format!("{v:.1} {}", units[i])
}

fn format_epoch(secs: u64) -> String {
    crate::platform::format_epoch(secs)
}

fn parse_time_text(text: &str) -> Option<f64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    match parts.len() {
        1 => parts[0].parse::<f64>().ok(),
        2 => Some(parts[0].parse::<f64>().ok()? * 60.0 + parts[1].parse::<f64>().ok()?),
        3 => Some(
            parts[0].parse::<f64>().ok()? * 3600.0
                + parts[1].parse::<f64>().ok()? * 60.0
                + parts[2].parse::<f64>().ok()?,
        ),
        _ => None,
    }
}
