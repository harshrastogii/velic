//! Velic on libmpv: turns the settings and the sidebar into libmpv
//! properties (only what changed is sent, and nothing restarts), and shows
//! the picture it draws.

use super::*;
use super::tracks::SubChoice;
use std::time::Instant;

/// The picture on screen: a decoded frame (ffmpeg pipeline), or the texture
/// libmpv draws into, which always has the size it is shown at.
#[derive(Clone)]
pub enum Picture {
    Frame(egui::TextureHandle),
    Mpv,
}

/// A picture on screen: its texture, where it is, and which part of it.
pub type Drawn = (egui::TextureId, Rect, Rect);

/// What libmpv was last told about tracks of the loaded file.
#[derive(Default)]
pub struct Sent {
    sub: Option<Option<SubChoice>>,
    sub2: Option<Option<SubChoice>>,
    ext: Option<PathBuf>,
    /// start of the current second, and the frames dropped by then
    second: Option<(Instant, f64)>,
    /// seconds in a row that dropped frames
    late: u8,
    /// the graphics card can't keep up: plain scaling until the next file
    light: bool,
}

/// Dropped frames in a second that somebody would notice.
const LATE: f64 = 4.0;

impl Sent {
    /// Counts dropped frames second by second; three bad ones in a row and
    /// the picture is scaled the light way.
    fn count_drops(&mut self, dropped: f64, now: Instant) {
        let Some((t, before)) = self.second else {
            self.second = Some((now, dropped));
            return;
        };
        let secs = now.duration_since(t).as_secs_f64();
        if secs < 1.0 {
            return;
        }
        self.second = Some((now, dropped));
        // a longer gap: the window was hidden and nothing was drawn
        self.late = if secs < 1.5 && dropped - before >= LATE { self.late + 1 } else { 0 };
        self.light |= self.late >= 3;
    }
}

fn yes(b: bool) -> &'static str {
    if b {
        "yes"
    } else {
        "no"
    }
}

fn hex(c: Color32, alpha: f32) -> String {
    format!("#{:02X}{:02X}{:02X}{:02X}", (alpha.clamp(0.0, 1.0) * 255.0) as u8, c.r(), c.g(), c.b())
}

impl VelicApp {
    /// The libmpv player while the current item plays on it.
    pub(super) fn mpv(&self) -> Option<std::rc::Rc<crate::mpv::Mpv>> {
        self.engine.as_ref().and_then(|e| e.mpv().cloned())
    }

    /// Whether `src` can play on libmpv. Capture devices, the time-shift
    /// buffer and playing backwards stay with the ffmpeg pipelines.
    pub(super) fn wants_mpv(&self, src: &std::path::Path) -> bool {
        self.engine.as_ref().is_some_and(|e| e.has_mpv())
            && self.ui.rt.ts_source.is_none()
            && !self.ui.rt.reversing
            && self.ui.rt.mpv_failed.as_deref() != Some(src)
            && media::capture_parts(src).is_none()
    }

    /// A picture is playing or about to (on either engine).
    pub(super) fn has_video(&self) -> bool {
        self.video.is_some() || (self.mpv().is_some() && self.video_track.is_some() && self.ui.settings.flag("video.enable"))
    }

    /// Opens the current item on libmpv at `at` seconds, paused.
    pub(super) fn load_on_mpv(&mut self, src: &std::path::Path, at: f64) {
        self.ui.rt.mpv_sent = Sent::default();
        if let Some(e) = &mut self.engine {
            e.begin_mpv(src);
        }
        self.mpv_sync();
        let mut opts: Vec<(&str, String)> = vec![("start", format!("{at:.4}"))];
        opts.extend(self.network_opts(src));
        if let Some(m) = self.mpv() {
            m.load(src, &opts, at);
        }
        // outside subtitles and sound can only be added to the open file
        self.ui.rt.mpv_sent = Sent::default();
    }

    /// Per-file options for addresses: proxy, certificates, buffering.
    fn network_opts(&self, path: &std::path::Path) -> Vec<(&'static str, String)> {
        let s = &self.ui.settings;
        let mut v: Vec<(&'static str, String)> = Vec::new();
        if !media::is_url(path) {
            return v;
        }
        if let Some(proxy) = s.user_text("network.proxy").filter(|p| !p.eq_ignore_ascii_case("System proxy")) {
            v.push(("http-proxy", match s.user_text("network.proxy_pw") {
                Some(pw) if !proxy.contains('@') => proxy.replacen("://", &format!("://:{pw}@"), 1),
                _ => proxy,
            }));
        }
        v.push(("tls-verify", yes(s.flag("network.verify")).into()));
        if s.flag("network.verify") {
            if let Some(ca) = super::engine::CA_FILES.iter().find(|f| std::path::Path::new(f).is_file()) {
                v.push(("tls-ca-file", ca.to_string()));
            }
        }
        if let Some(w) = &self.ui.rt.web {
            for (k, x) in [("user-agent", &w.agent), ("referrer", &w.referer)] {
                if !x.is_empty() {
                    v.push((k, x.clone()));
                }
            }
            if let Some(a) = &w.audio {
                v.push(("audio-file", a.to_string_lossy().into()));
            }
        }
        v.push(("network-timeout", "15".into()));
        v.push(("rtsp-transport", "tcp".into()));
        // Settings › Network › Buffering
        let ms = match s.index("network.buffering") {
            0 => 0.0,
            1 => 150.0,
            3 => 3000.0,
            4 => 6000.0,
            5 => s.user_number("network.streams").unwrap_or(1000.0).max(0.0),
            _ => 1000.0,
        };
        if ms <= 0.0 {
            v.push(("cache-pause", "no".into()));
            v.push(("demuxer-lavf-o", "fflags=+nobuffer".into()));
        } else {
            v.push(("cache-pause-wait", format!("{:.2}", ms / 1000.0)));
        }
        if self.duration.is_none() {
            // a live stream: what is kept of it can be paused and rewound
            let mb = [256, 1024, 4096][s.index("playback.timeshift_size").min(2)];
            v.push(("cache", "yes".into()));
            v.push(("cache-on-disk", "yes".into()));
            v.push(("demuxer-max-bytes", format!("{}MiB", mb / 2)));
            v.push(("demuxer-max-back-bytes", format!("{}MiB", mb / 2)));
            if let Some(dir) = s.user_text("playback.timeshift_dir") {
                v.push(("demuxer-cache-dir", dir));
            }
        }
        v
    }

    /// Tells libmpv everything the settings and the sidebar say. Runs every
    /// frame; a value that hasn't changed costs one comparison.
    pub(super) fn mpv_sync(&mut self) {
        let Some(m) = self.mpv() else { return };
        let s = &self.ui.settings;
        let st = &self.ui.side.st;

        // ---- tracks
        if !s.flag("video.enable") || (self.video_track.is_none() && self.streams.is_some()) {
            m.set("vid", "no");
        } else {
            m.set("vid", self.video_track.map_or("auto".into(), |t| (t + 1).to_string()));
        }
        if !s.flag("audio.enable") {
            m.set("aid", "no");
            self.ui.rt.mpv_sent.ext = None;
        } else if let Some(x) = &self.ext_audio {
            if self.ui.rt.mpv_sent.ext.as_ref() != Some(x) {
                m.when_loaded(&["audio-add", &x.to_string_lossy(), "cached"]);
                m.forget("aid");
                self.ui.rt.mpv_sent.ext = Some(x.clone());
            }
        } else {
            self.ui.rt.mpv_sent.ext = None;
            m.set("aid", self.audio_track.map_or("auto".into(), |t| (t + 1).to_string()));
        }

        // ---- decoding
        m.set("hwdec", if s.index("perf.hw") == 2 { "no" } else { "auto-safe" });
        m.set("vd-lavc-threads", s.user_number("perf.threads").map_or(0, |t| t.max(0.0) as u32));
        m.set("vd-lavc-skiploopfilter", ["default", "nonref", "all"][s.index("perf.loopfilter").min(2)]);
        m.set("framedrop", if s.flag("perf.drop") { "vo" } else { "no" });
        // sharp scaling, except where nobody could tell and it costs a lot:
        // the colour half of a picture larger than Full HD
        let light = self.ui.rt.mpv_sent.light;
        let large = self.streams.as_ref().is_some_and(|x| x.width as u64 * x.height as u64 > 1920 * 1200);
        m.set("cscale", if light || large { "bilinear" } else { "lanczos" });
        m.set("scale", if light { "bilinear" } else { "lanczos" });
        m.set("dscale", if light { "bilinear" } else { "hermite" });

        // ---- sound
        m.set("af", crate::mpv::lavfi(&self.audio_filters(false)));
        m.set("replaygain", ["no", "track", "album"][s.index("audio.replay_gain").min(2)]);
        m.set("replaygain-preamp", s.user_number("audio.preamp").unwrap_or(0.0).clamp(-150.0, 150.0));
        m.set("audio-channels", ["auto-safe", "stereo", "5.1", "7.1"][s.index("audio.speakers").min(3)]);
        m.set("audio-delay", st.audio_delay + s.user_number("audio.delay").unwrap_or(0.0));

        // ---- picture, on the graphics hardware
        let n = |k: &'static str| s.number(k);
        let pct = |v: f32| format!("{:.2}", v.clamp(-100.0, 100.0));
        m.set("brightness", pct((n("video.brightness") - 1.0) * 100.0));
        m.set("contrast", pct((n("video.contrast") - 1.0) * 100.0));
        let sat = n("video.saturation");
        m.set("saturation", pct(if sat > 2.0 { 0.0 } else { (sat - 1.0) * 100.0 }));
        m.set("gamma", pct(100.0 * n("video.gamma").max(0.01).ln() / 8f32.ln()));
        m.set("hue", pct(n("video.hue") / 180.0 * 100.0));
        m.set("tone-mapping", ["auto", "clip", "hable", "mobius", "reinhard", "hable"][st.hdr.min(5)]);
        m.set("video-rotate", [0, 90, 180, 270][st.rotate.min(3)]);
        m.set("video-crop", self.crop_box());
        let ar = self.wanted_aspect();
        m.set("video-aspect-override", if ar > 0.0 { format!("{ar:.5}") } else { "no".into() });
        let par = s.user_text("video.monitor_par").and_then(|t| super::engine::parse_ratios(&t).first().and_then(|r| r.1)).filter(|p| *p > 0.0);
        m.set("monitorpixelaspect", par.unwrap_or(1.0));
        let fixed = [0.0, 0.25, 0.5, 1.0, 2.0][s.index("video.zoom").min(4)];
        m.set("video-unscaled", yes(fixed > 0.0 || !s.flag("video.scale")));
        m.set("video-zoom", format!("{:.4}", (if fixed > 0.0 { fixed as f32 } else { 1.0 } * st.zoom.max(1.0)).log2()));
        m.set("video-align-y", ["0", "-1", "1"][s.index("video.position").min(2)]);
        // the plain deinterlacer works with any decoder; a chosen method is a filter
        let method = s.index("video.deint_method");
        let filter = (1..=3).contains(&method);
        let interlaced = self.streams.as_ref().is_some_and(|x| x.interlaced);
        let deint = match s.index("video.deint") {
            0 => interlaced,
            1 => true,
            _ => false,
        };
        m.set("deinterlace", yes(deint && !filter));
        let mut vf: Vec<String> = Vec::new();
        if deint && filter {
            vf.push(["", "w3fdif", "yadif=mode=1", "bwdif"][method].into());
        }
        vf.extend(self.post_filter());
        if sat > 2.0 {
            vf.push(format!("eq=saturation={sat:.3}"));
        }
        vf.extend(self.picture_effects());
        vf.extend(st.flip_h.then(|| "hflip".to_string()));
        vf.extend(st.flip_v.then(|| "vflip".to_string()));
        m.set("vf", crate::mpv::lavfi(&vf.join(",")));

        self.sync_subtitles(&m);

        // the A→B loop: libmpv turns round exactly at B
        let point = |p: Option<f64>| p.map_or("no".to_string(), |t| format!("{t:.4}"));
        let (a, b) = self.ui.mb.ab;
        m.set("ab-loop-a", point(a.filter(|_| b.is_some())));
        m.set("ab-loop-b", point(b));

        // Settings › General › Additional command line options: "--name=value"
        if let Some(extra) = self.ui.settings.user_text("general.cmdline") {
            for t in extra.split_whitespace().filter_map(|t| t.strip_prefix("--")) {
                let (k, v) = t.split_once('=').unwrap_or((t, "yes"));
                m.set(k, v);
            }
        }
    }

    fn sync_subtitles(&mut self, m: &crate::mpv::Mpv) {
        let s = &self.ui.settings;
        let st = &self.ui.side.st;
        m.set("sub-codepage", crate::subtitles::ENCODINGS[s.index("subs.encoding").min(crate::subtitles::ENCODINGS.len() - 1)]);
        m.set("sub-delay", format!("{:.3}", st.sub_delay + s.number("subs.delay")));
        m.set("sub-speed", format!("{:.4}", 1.0 / st.sub_speed.max(0.01)));
        // Relative sizes follow the picture height, as in a 720-line picture
        let size = if s.index("subs.size_values") == 0 { self.subtitle_size * 1.9 } else { self.subtitle_size * self.ui.ppp * 720.0 / self.ui.rt.well_px.max(100.0) };
        m.set("sub-font-size", format!("{size:.1}"));
        let font = s.user_text("subs.font").and_then(|f| f.split(',').next().map(|f| f.trim().to_string())).filter(|f| !f.is_empty() && !f.eq_ignore_ascii_case("system"));
        m.set("sub-font", font.unwrap_or_else(|| "sans-serif".into()));
        m.set("sub-bold", yes(s.flag("subs.bold")));
        let opacity = s.number("subs.opacity") / 100.0;
        let color_of = |key: &'static str| if s.index(key) == 0 { Color32::BLACK } else { Color32::from_rgb(0x40, 0x40, 0x40) };
        m.set("sub-color", hex(self.subtitle_color, opacity));
        m.set("sub-outline-color", hex(color_of("subs.outline_color"), opacity));
        m.set("sub-outline-size", format!("{:.2}", self.subtitle_outline as f32 * 0.825));
        let bg = s.index("subs.bg");
        m.set("sub-border-style", ["outline-and-shadow", "background-box", "opaque-box"][bg.min(2)]);
        if bg > 0 {
            m.set("sub-back-color", hex(color_of("subs.bg_color"), s.number("subs.bg_opacity") / 100.0));
            m.set("sub-shadow-offset", 4);
        } else {
            m.set("sub-back-color", hex(color_of("subs.shadow_color"), opacity * 0.8));
            m.set("sub-shadow-offset", if s.flag("subs.shadow") { [0.8, 1.6, 2.6][s.index("subs.shadow_dist").min(2)] } else { 0.0 });
        }
        let top = s.index("subs.vpos") == 1;
        m.set("sub-align-y", if top { "top" } else { "bottom" });
        // 4 % is where subtitles normally sit; styled ones move along with a change
        // above the full-screen Controls bar while it is there
        let lift = st.sub_position.max(if top { 0.0 } else { self.ui.rt.bar_cover * 100.0 + 1.0 }) - 4.0;
        m.set("sub-pos", format!("{:.1}", if top { 100.0 + lift } else { 100.0 - lift }.clamp(0.0, 150.0)));

        m.set("sub-visibility", yes(!self.ui.rt.subs_hidden));
        m.set("secondary-sub-visibility", yes(!self.ui.rt.sub2_hidden));

        // a duration factor is something only Velic's own drawing can do
        let own = self.draws_subtitles();
        let want = if own { None } else { self.ui.trk.sub_choice.clone() };
        if self.ui.rt.mpv_sent.sub.as_ref() != Some(&want) {
            match &want {
                None => m.set("sid", "no"),
                Some(SubChoice::Embedded(n)) => m.set("sid", n + 1),
                Some(SubChoice::File(p)) => {
                    m.when_loaded(&["sub-add", &p.to_string_lossy(), "cached"]);
                    m.forget("sid");
                }
            }
            self.ui.rt.mpv_sent.sub = Some(want);
        }
        let want = self.ui.trk.sub2.clone();
        if self.ui.rt.mpv_sent.sub2.as_ref() != Some(&want) {
            match &want {
                None => m.set("secondary-sid", "no"),
                Some(SubChoice::Embedded(n)) => m.set("secondary-sid", n + 1),
                Some(SubChoice::File(p)) => {
                    m.second_subtitle(p);
                    m.forget("secondary-sid");
                }
            }
            self.ui.rt.mpv_sent.sub2 = Some(want);
        }
    }

    /// Velic draws the subtitles itself: always on the ffmpeg pipeline, on
    /// libmpv only with a duration factor.
    pub(super) fn draws_subtitles(&self) -> bool {
        self.mpv().is_none() || (self.subtitle.is_some() && (self.ui.side.st.sub_duration - 1.0).abs() > 0.01)
    }

    /// Settings › Video › Crop and the Crop effect as "WxH+X+Y" in pixels of
    /// the file ("" = whole picture).
    fn crop_box(&self) -> String {
        let Some(st) = self.streams.as_ref().filter(|s| s.width > 0 && s.height > 0) else { return String::new() };
        let (w, h) = (st.width as f32, st.height as f32);
        let (mut x, mut y, mut cw, mut ch) = (0.0, 0.0, w, h);
        if let Some(r) = self.crop_choices().get(self.ui.settings.index("video.crop")).and_then(|c| c.1) {
            let r = r / st.par.max(0.01);
            cw = w.min(h * r);
            ch = h.min(w / r);
            x = (w - cw) / 2.0;
            y = (h - ch) / 2.0;
        }
        let px: Vec<f32> = self.ui.fx.crop.iter().map(|t| t.parse().unwrap_or(0.0)).collect();
        if let [t, b, l, r] = px[..] {
            x += l;
            y += t;
            cw -= l + r;
            ch -= t + b;
        }
        if (cw - w).abs() < 1.0 && (ch - h).abs() < 1.0 || cw < 16.0 || ch < 16.0 {
            return String::new();
        }
        format!("{}x{}+{}+{}", cw as u32 / 2 * 2, ch as u32 / 2 * 2, x as u32 / 2 * 2, y as u32 / 2 * 2)
    }

    /// Follows libmpv once per frame: size, duration, failures.
    pub(super) fn mpv_tick(&mut self) {
        let Some(m) = self.mpv() else { return };
        let (failed, size, has, duration, log, advanced) = {
            let mut s = m.state();
            (s.failed.take(), s.size, s.has_picture, s.duration, std::mem::take(&mut s.log), std::mem::take(&mut s.advanced))
        };
        if advanced {
            self.adopt_next();
            return;
        }
        for l in log {
            self.messages.push(l);
        }
        if let Some(why) = failed {
            // whatever libmpv can't open gets a second chance on ffmpeg
            let src = self.play_source();
            self.messages.push(format!("libmpv: {why}"));
            self.ui.rt.mpv_failed = Some(src);
            if let Some(i) = self.current {
                let st = self.streams.clone();
                self.play_streams(i, st);
            }
            return;
        }
        if let Some(d) = duration {
            self.duration = Some(Duration::from_secs_f64(d));
        }
        self.frame_size = size;
        self.preview = size.filter(|_| has).map(|_| Picture::Mpv);
        let dropped = m.state().dropped;
        self.ui.rt.stats_dropped = dropped as u64;
        if !self.ui.rt.mpv_sent.light && self.rate <= 1.0 {
            self.ui.rt.mpv_sent.count_drops(dropped, Instant::now());
        }
        self.mpv_sync();
        self.line_up_next(&m);
    }

    /// Hands libmpv the next song shortly before this one ends, so albums
    /// that run on do so without a gap.
    fn line_up_next(&mut self, m: &crate::mpv::Mpv) {
        let left = self.duration.map_or(f64::MAX, |d| d.as_secs_f64() - self.position.as_secs_f64());
        let runs_on = self.current_is_audio()
            && self.video_track.is_none()
            && left < 15.0
            && self.repeat != RepeatMode::One
            && self.ui.mb.ab.1.is_none()
            && self.ext_audio.is_none()
            && !self.ui.settings.flag("playback.stop_each")
            && !self.sleeps_after_item();
        let mut next = self.ui.rt.up_next.clone().filter(|_| runs_on && self.shuffle);
        if runs_on && next.is_none() {
            next = self
                .next_index(self.repeat == RepeatMode::All)
                .filter(|i| Some(*i) != self.current)
                .and_then(|i| self.playlist.get(i))
                .filter(|it| it.kind == MediaKind::Audio && it.path.is_file())
                .map(|it| it.path.clone());
        }
        if next != self.ui.rt.up_next {
            if self.ui.rt.up_next.is_some() {
                m.clear_next();
            }
            if let Some(p) = &next {
                m.queue_next(p, &[]);
            }
            self.ui.rt.up_next = next;
        }
    }

    /// libmpv has moved on to the song it was handed: everything else follows.
    fn adopt_next(&mut self) {
        let Some(p) = self.ui.rt.up_next.take() else { return };
        self.scrobble_done();
        if let Some(i) = self.playlist.iter().position(|it| it.path == p) {
            self.ui.rt.adopting = true;
            self.play_index(i);
            self.ui.rt.adopting = false;
        }
    }

    /// The picture on screen at full size, with everything done to it
    /// (effects, colours, subtitles): (width, height, RGBA).
    pub(super) fn grab_picture(&self) -> Option<(u32, u32, Vec<u8>)> {
        let m = self.mpv()?;
        let [mut w, mut h] = m.state().size?;
        if self.ui.side.st.rotate % 2 == 1 {
            std::mem::swap(&mut w, &mut h);
        }
        if self.ui.settings.index("video.snap_size") == 1 {
            // as large as it is on screen
            let k = self.ui.rt.well_px / h.max(1) as f32;
            w = (w as f32 * k).round() as usize;
            h = (h as f32 * k).round() as usize;
        }
        let (w, h) = (w.max(16), h.max(16));
        m.grab([w, h]).map(|px| (w as u32, h as u32, px))
    }

    /// Draws the picture into `well`. libmpv makes it at exactly that size,
    /// with the subtitles over the black bars when there are any.
    pub(super) fn paint_video(&self, ui: &Ui, well: Rect, radius: CornerRadius) -> Option<Drawn> {
        match self.preview.as_ref()? {
            Picture::Frame(tex) => {
                let (target, uv) = self.video_geometry(well, tex.size_vec2());
                ui.painter().with_clip_rect(well).image(tex.id(), target, uv, Color32::WHITE);
                Some((tex.id(), target, uv))
            }
            Picture::Mpv => {
                let ppp = ui.ctx().pixels_per_point();
                let px = well.size() * ppp;
                let id = self.mpv()?.draw([px.x.round() as usize, px.y.round() as usize])?;
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                ui.painter().add(egui::Shape::Rect(egui::epaint::RectShape::filled(well, radius, Color32::WHITE).with_texture(id, uv)));
                Some((id, well, uv))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_scaling_only_after_lasting_drops() {
        let t = Instant::now();
        let run = |steps: &[(f64, f64)]| {
            let mut s = Sent::default();
            for (at, dropped) in steps {
                s.count_drops(*dropped, t + Duration::from_secs_f64(*at));
            }
            s.light
        };
        assert!(run(&[(0.0, 0.0), (1.0, 9.0), (2.0, 18.0), (3.0, 27.0)]));
        // one hiccup
        assert!(!run(&[(0.0, 0.0), (1.0, 40.0), (2.0, 41.0), (3.0, 41.0), (4.0, 60.0)]));
        // the window was hidden
        assert!(!run(&[(0.0, 0.0), (9.0, 500.0), (18.0, 900.0), (27.0, 1500.0), (36.0, 2100.0)]));
    }
}
