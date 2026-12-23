//! Tracks: subtitle files (SRT, VTT, ASS/SSA, SUB) and subtitles inside the
//! file, the audio / video tracks of the file, linked external tracks, the
//! output devices, and how subtitles are drawn.

use super::*;
use crate::design::{self as d};

#[derive(Clone, Debug, PartialEq)]
pub enum SubChoice {
    File(PathBuf),
    Embedded(usize),
}

#[derive(Default)]
pub struct TrackState {
    /// where the shown subtitles come from
    pub sub_choice: Option<SubChoice>,
    /// the embedded track whose text was read (or tried)
    pub cues_of: Option<usize>,
    /// a second one shown at the same time
    pub sub2: Option<SubChoice>,
    /// subtitle files found near an item: (item, when, files)
    pub beside: std::cell::RefCell<Option<(PathBuf, std::time::Instant, Vec<PathBuf>)>>,
    /// an embedded subtitle stream being extracted
    pub sub_job: Option<(usize, Arc<Mutex<Option<Option<String>>>>)>,
    /// output devices, read at most every few seconds
    pub devices: Option<(std::time::Instant, Vec<String>)>,
    /// subtitle font: (requested name, loaded file)
    pub font: Option<(String, Option<PathBuf>)>,
}

/// Subtitle files next to `media` that the matching rule accepts.
pub fn subtitle_candidates(media: &std::path::Path, rule: usize) -> Vec<PathBuf> {
    let Some(dir) = media.parent() else { return Vec::new() };
    let stem = media.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| super::dialogs::is_subtitle(p)).collect())
        .unwrap_or_default();
    v.retain(|p| {
        let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        match rule {
            1 => name == stem,
            2 => true,
            _ => name.starts_with(&stem),
        }
    });
    // exact names first, then alphabetical
    v.sort_by_key(|p| (p.file_stem().and_then(|s| s.to_str()).map(|s| s.to_lowercase()) != Some(stem.clone()), p.clone()));
    v
}

/// Subtitle files one folder down ("Subs", "Subtitles", …).
fn subfolder_subtitles(media: &std::path::Path) -> Vec<PathBuf> {
    let list = |d: &std::path::Path| -> Vec<PathBuf> { std::fs::read_dir(d).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default() };
    let Some(dir) = media.parent() else { return Vec::new() };
    let named = |p: &PathBuf| p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("sub"));
    let mut v: Vec<PathBuf> = list(dir).into_iter().filter(|p| named(p) && p.is_dir()).flat_map(|d| list(&d)).filter(|p| super::dialogs::is_subtitle(p)).collect();
    crate::matching::sort_paths(&mut v);
    v
}

/// The subtitle files meant for `media`, by name, episode or likeness.
pub fn matching_subtitles(media: &std::path::Path) -> Vec<PathBuf> {
    let Some(dir) = media.parent() else { return Vec::new() };
    let mut subs = subtitle_candidates(media, 2);
    subs.extend(subfolder_subtitles(media));
    if subs.is_empty() {
        return subs;
    }
    let videos: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| media::kind_of_ext(&p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()).is_some()).collect())
        .unwrap_or_default();
    crate::matching::subtitles_for(media, &videos, &subs)
}

/// Finds a font file for a family name in the system's font folders.
pub fn find_font(name: &str) -> Option<PathBuf> {
    let want: String = name.split(',').next().unwrap_or("").chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    if want.is_empty() || want == "system" {
        return None;
    }
    let mut best: Option<(usize, PathBuf)> = None;
    for p in crate::platform::font_files() {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let stem: String = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
            if stem.starts_with(&want) {
                // shortest name = the plain face ("Arial" before "Arial Bold")
                let score = stem.len() + if ext == "ttc" { 1 } else { 0 };
                if best.as_ref().is_none_or(|(s, _)| score < *s) {
                    best = Some((score, p));
                }
            }
    }
    best.map(|(_, p)| p)
}

impl VelicApp {
    /// Reads a subtitle file with the chosen text encoding.
    pub(super) fn load_subtitle(&mut self, path: &std::path::Path) {
        match std::fs::read(path) {
            Ok(bytes) => {
                let text = crate::subtitles::decode(&bytes, self.ui.settings.index("subs.encoding"));
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("Subtitle").to_string();
                let fps = self.streams.as_ref().map(|s| s.fps).unwrap_or(25.0);
                let track = crate::subtitles::parse_any(&name, &text, fps);
                let n = track.cues.len();
                if n == 0 && self.mpv().is_none() {
                    self.log(format!("{name} has no subtitles this player can read"));
                }
                self.subtitle = Some(track);
                self.ui.trk.sub_choice = Some(SubChoice::File(path.to_path_buf()));
                if n > 0 {
                    self.log(format!("{}: {name}", crate::i18n::tr("Subtitles")));
                }
            }
            Err(e) => self.log(format!("Could not read subtitles: {e}")),
        }
    }

    /// Reads an embedded subtitle stream in the background.
    pub(super) fn load_embedded_subtitle(&mut self, nth: usize) {
        let Some(path) = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.path.clone()) else { return };
        self.ui.trk.sub_choice = Some(SubChoice::Embedded(nth));
        self.subtitle = None;
        self.ui.trk.sub_job = None;
        if self.wants_mpv(&self.play_source()) && !self.wants_cues() {
            return; // libmpv draws it; no need to read the whole file for the text
        }
        self.ui.trk.cues_of = Some(nth);
        let slot = Arc::new(Mutex::new(None));
        let s2 = slot.clone();
        std::thread::spawn(move || {
            let text = media::extract_subtitle(&path, nth);
            if let Ok(mut g) = s2.lock() {
                *g = Some(text);
            }
        });
        self.ui.trk.sub_job = Some((nth, slot));
    }

    /// Whether Velic itself needs the text of the subtitles: for the
    /// timeline, or to stretch how long they stay.
    fn wants_cues(&self) -> bool {
        let st = &self.ui.side.st;
        st.sub_timeline || (st.sub_duration - 1.0).abs() > 0.01
    }

    pub(super) fn tracks_tick(&mut self, ctx: &egui::Context) {
        if let Some(SubChoice::Embedded(n)) = self.ui.trk.sub_choice {
            if self.subtitle.is_none() && self.ui.trk.sub_job.is_none() && self.ui.trk.cues_of != Some(n) && self.wants_cues() && self.mpv().is_some() {
                self.load_embedded_subtitle(n);
            }
        }
        if let Some((nth, slot)) = &self.ui.trk.sub_job {
            let nth = *nth;
            let done = slot.lock().ok().and_then(|mut g| g.take());
            match done {
                Some(Some(text)) => {
                    self.ui.trk.sub_job = None;
                    let name = self.streams.as_ref().and_then(|s| s.subs.get(nth)).map(|t| t.label()).unwrap_or_else(|| format!("Track {}", nth + 1));
                    let track = crate::subtitles::parse_any(&name, &text, 25.0);
                    self.log(format!("{}: {name}", crate::i18n::tr("Subtitles")));
                    self.subtitle = Some(track);
                }
                Some(None) => {
                    self.ui.trk.sub_job = None;
                    if self.mpv().is_none() {
                        self.log("This subtitle track is a picture format this player can't show");
                    }
                }
                None => ctx.request_repaint_after(Duration::from_millis(200)),
            }
        }
        // the subtitle font follows Settings › Subtitles › Font
        let want = self.ui.settings.user_text("subs.font").unwrap_or_default();
        if self.ui.trk.font.as_ref().map(|(n, _)| n.as_str()) != Some(want.as_str()) {
            let file = find_font(&want);
            let bytes = file.as_ref().and_then(|p| std::fs::read(p).ok());
            d::set_subtitle_font(ctx, bytes);
            self.ui.trk.font = Some((want, file));
        }
    }

    /// Picks subtitles for a new item: linked file, a matching file in the
    /// folder, then the embedded default.
    pub(super) fn autoload_subtitle(&mut self, media: &std::path::Path) {
        self.subtitle = None;
        self.ui.trk.sub_choice = None;
        self.ui.trk.sub2 = None;
        self.ui.trk.cues_of = None;
        self.ui.trk.sub_job = None;
        if !self.ui.settings.flag("subs.enable") || self.ui.side.st.sub_default == 0 {
            return;
        }
        if let Some(linked) = self.linked_subtitle(media) {
            self.load_subtitle(&linked);
            return;
        }
        // a file put next to the media was meant for it, more than the media's own
        if self.ui.settings.flag("subs.autoload") && !media::is_url(media) {
            let rule = self.ui.settings.index("subs.matching");
            let found = if rule == 0 { matching_subtitles(media) } else { subtitle_candidates(media, rule) };
            if let Some(first) = found.into_iter().next() {
                self.load_subtitle(&first);
                return;
            }
        }
        if let Some(n) = self.sub_track {
            self.load_embedded_subtitle(n);
        }
    }

    pub(super) fn open_subtitle_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("Subtitles", &super::dialogs::SUB_EXTS).pick_file() {
            self.load_subtitle(&path);
        }
    }

    /// Subtitle choices: (label, choice) — files linked or next to the media,
    /// then the file's own tracks.
    /// The subtitle files near `media`. The menus ask on every frame; the
    /// folder is read again every other second at most.
    fn subtitles_beside(&self, media: &std::path::Path) -> Vec<PathBuf> {
        let mut kept = self.ui.trk.beside.borrow_mut();
        match &*kept {
            Some((p, at, v)) if p == media && at.elapsed().as_secs() < 2 => v.clone(),
            _ => {
                let v: Vec<PathBuf> = subtitle_candidates(media, 2).into_iter().chain(subfolder_subtitles(media)).collect();
                *kept = Some((media.to_path_buf(), std::time::Instant::now(), v.clone()));
                v
            }
        }
    }

    pub(super) fn subtitle_rows(&self) -> Vec<(String, SubChoice)> {
        let mut v = Vec::new();
        let Some(path) = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.path.clone()) else { return v };
        let mut files: Vec<PathBuf> = self.ui.track_links.get(&path).map(|l| l.iter().filter(|p| super::dialogs::is_subtitle(p)).cloned().collect()).unwrap_or_default();
        if !media::is_url(&path) {
            for p in self.subtitles_beside(&path) {
                if !files.contains(&p) {
                    files.push(p);
                }
            }
        }
        if let Some(SubChoice::File(p)) = &self.ui.trk.sub_choice {
            if !files.contains(p) {
                files.push(p.clone());
            }
        }
        for f in files {
            v.push((f.file_name().and_then(|n| n.to_str()).unwrap_or("Subtitles").to_string(), SubChoice::File(f)));
        }
        if let Some(st) = &self.streams {
            for t in &st.subs {
                v.push((format!("{} (in file)", t.label()), SubChoice::Embedded(t.nth)));
            }
        }
        v
    }

    pub(super) fn choose_subtitle(&mut self, c: Option<SubChoice>) {
        match c {
            None => {
                self.subtitle = None;
                self.ui.trk.sub_choice = None;
                self.ui.trk.sub_job = None;
            }
            Some(SubChoice::File(p)) => self.load_subtitle(&p),
            Some(SubChoice::Embedded(n)) => self.load_embedded_subtitle(n),
        }
    }

    /// Audio choices: the file's tracks, then linked audio files.
    pub(super) fn audio_rows(&self) -> Vec<(String, Option<usize>, Option<PathBuf>)> {
        let mut v = Vec::new();
        if let Some(st) = &self.streams {
            for t in &st.audio {
                v.push((t.label(), Some(t.nth), None));
            }
        }
        if let Some(path) = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.path.clone()) {
            if let Some(links) = self.ui.track_links.get(&path) {
                for p in links.iter().filter(|p| !super::dialogs::is_subtitle(p)) {
                    v.push((p.file_name().and_then(|n| n.to_str()).unwrap_or("Audio").to_string(), None, Some(p.clone())));
                }
            }
        }
        v
    }

    pub(super) fn audio_row_selected(&self, rows: &[(String, Option<usize>, Option<PathBuf>)]) -> Option<usize> {
        rows.iter().position(|(_, t, f)| match (&self.ext_audio, f) {
            (Some(a), Some(b)) => a == b,
            (None, None) => *t == self.audio_track,
            _ => false,
        })
    }

    pub(super) fn video_rows(&self) -> Vec<String> {
        self.streams.as_ref().map(|s| s.video.iter().map(|t| format!("{} ({})", t.label(), t.codec)).collect()).unwrap_or_default()
    }

    /// Output devices (cached for 5 s).
    /// The output devices, as last listed. Listing asks CoreAudio, which can
    /// stall for a long time (it froze the first frame, so the window never
    /// appeared), so it runs on a worker thread and the UI never waits for it.
    pub(super) fn output_devices(&mut self) -> Vec<String> {
        use std::sync::atomic::{AtomicBool, Ordering};
        static LISTED: Mutex<Option<Vec<String>>> = Mutex::new(None);
        static BUSY: AtomicBool = AtomicBool::new(false);
        if let Some(v) = LISTED.lock().ok().and_then(|mut g| g.take()) {
            self.ui.trk.devices = Some((std::time::Instant::now(), v));
        }
        let fresh = self.ui.trk.devices.as_ref().is_some_and(|(t, _)| t.elapsed().as_secs() < 5);
        if !fresh && !BUSY.swap(true, Ordering::AcqRel) {
            std::thread::spawn(|| {
                let v = crate::audio::AudioEngine::devices();
                if let Ok(mut g) = LISTED.lock() {
                    *g = Some(v);
                }
                BUSY.store(false, Ordering::Release);
            });
        }
        self.ui.trk.devices.as_ref().map(|(_, v)| v.clone()).unwrap_or_default()
    }

    pub(super) fn current_device(&self) -> String {
        self.engine.as_ref().map(|e| e.device().to_string()).unwrap_or_default()
    }

    /// Switches the output device and remembers it in Settings › Audio.
    pub(super) fn choose_device(&mut self, name: &str) {
        let devs = self.output_devices();
        let idx = if name.is_empty() { 0 } else { devs.iter().position(|d| d == name).map(|i| i + 1).unwrap_or(0) };
        self.ui.settings.set("audio.device", super::settings::Val::I(idx));
        if let Some(e) = &mut self.engine {
            if !e.set_device(name) {
                self.log(format!("Couldn't open {name}"));
            }
        }
        if self.screenshot_path.is_none() {
            self.ui.settings.save();
        }
    }

    // ----------------------------------------------------------- drawing

    /// Subtitles with Settings › Subtitles styling (font, bold, opacity,
    /// outline colour, shadow, background, position) and the sidebar's
    /// size, outline, colour and position.
    pub(super) fn draw_subtitles(&self, ui: &Ui, rect: Rect) {
        if self.subtitle.is_none() || !self.draws_subtitles() {
            return;
        }
        let Some(text) = self.subtitle_text_now() else { return };
        let s = &self.ui.settings;
        let bold = s.flag("subs.bold");
        // Settings › Subtitles › Size values: relative sizes follow the picture height
        let sub_size = if s.index("subs.size_values") == 0 { self.subtitle_size * (ui.ctx().screen_rect().height() / 1080.0).clamp(0.5, 2.2) } else { self.subtitle_size };
        let font = egui::FontId::new(sub_size, egui::FontFamily::Name(if bold { "subs-bold" } else { "subs" }.into()));
        let opacity = (s.number("subs.opacity") / 100.0).clamp(0.0, 1.0);
        // the slider reads what it does: 100 % (the default) is fully opaque
        let alpha = (opacity * 255.0) as u8;
        let col = |c: Color32, a: u8| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a);
        let color_of = |key: &'static str, opts: &[&str]| super::effects::parse_hex(opts.get(s.index(key)).copied().unwrap_or("#000000")).unwrap_or(Color32::BLACK);
        let text_c = col(self.subtitle_color, alpha);
        let outline_c = col(color_of("subs.outline_color", &["#000000", "#404040"]), alpha);
        let shadow = s.flag("subs.shadow").then(|| (col(color_of("subs.shadow_color", &["#000000", "#404040"]), (alpha as f32 * 0.8) as u8), [1.5, 3.0, 5.0][s.index("subs.shadow_dist").min(2)]));
        let bg_mode = s.index("subs.bg");
        let bg_c = col(color_of("subs.bg_color", &["#000000", "#404040"]), (s.number("subs.bg_opacity").clamp(0.0, 100.0) / 100.0 * 255.0) as u8);
        let top = s.index("subs.vpos") == 1;
        let lines: Vec<&str> = text.lines().collect();
        let line_h = sub_size + 4.0;
        let galleys: Vec<_> = lines.iter().map(|l| ui.painter().layout_no_wrap(crate::i18n::trs(l.to_string()), font.clone(), text_c)).collect();
        let block_h = line_h * lines.len() as f32;
        let mut y = if top { rect.top() + 40.0 + self.subtitle_lift(rect) + sub_size * 0.5 } else { rect.bottom() - 40.0 - self.subtitle_lift(rect) - block_h + line_h * 0.5 };
        if bg_mode == 1 {
            let w = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max) + 24.0;
            let r = Rect::from_center_size(pos2(rect.center().x, y - line_h * 0.5 + block_h * 0.5), vec2(w, block_h + 10.0));
            ui.painter().rect_filled(r, CornerRadius::same(4), bg_c);
        }
        let p = ui.painter();
        for g in &galleys {
            let size = g.size();
            let pos = pos2(rect.center().x - size.x / 2.0, y - size.y / 2.0);
            if bg_mode == 2 {
                p.rect_filled(Rect::from_min_size(pos - vec2(8.0, 2.0), size + vec2(16.0, 4.0)), CornerRadius::same(2), bg_c);
            }
            if let Some((sc, dist)) = shadow {
                p.galley_with_override_text_color(pos + vec2(dist, dist), g.clone(), sc);
            }
            let o = self.subtitle_outline as f32;
            if o > 0.0 {
                for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 0.7)] {
                    p.galley_with_override_text_color(pos + vec2(dx * o, dy * o), g.clone(), outline_c);
                }
            }
            p.galley(pos, g.clone(), text_c);
            y += line_h;
        }
    }
}
