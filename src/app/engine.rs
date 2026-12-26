//! Glue between the player state and the ffmpeg pipelines: the audio filter
//! chain built from the equalizer, effects and settings, the video filter
//! chain, default track choice, and showing decoded frames on time.

use super::*;
use crate::audio::Pipeline;
use crate::video::{VideoDecoder, VideoOpts};

/// Runtime bits that don't belong to the settings.
#[derive(Default)]
pub struct Runtime {
    /// time-shift: the buffer being written while a live source is paused
    pub timeshift: Option<(std::process::Child, PathBuf)>,
    /// …and, once resumed, the buffer file played in place of the source
    pub ts_source: Option<PathBuf>,
    /// an HLS master list and the quality variant chosen from it
    pub hls_variant: Option<(PathBuf, PathBuf)>,
    /// clock averaging (Settings › Performance › Clock reference averaging)
    pub clock_ref: Option<std::time::Instant>,
    pub clock_offs: std::collections::VecDeque<f64>,
    /// a test run changed settings: don't write them to disk
    pub test_settings: bool,
    /// keeps the display awake during video playback
    pub caffeinate: Option<crate::platform::KeepAwake>,
    /// a window size to apply (resize to the video)
    pub pending_resize: Option<Vec2>,
    /// a window size in points to apply once the window is up (compact mode)
    pub pending_resize_pts: Option<Vec2>,
    /// seek-bar waveform: (file, peaks)
    pub waveform: Option<(PathBuf, Vec<f32>)>,
    pub waveform_job: Option<(PathBuf, Arc<Mutex<Option<Vec<f32>>>>)>,
    /// clock the video follows when "Clock synchronisation" is off
    pub video_wall: Option<(std::time::Instant, f64)>,
    /// a notification to post once the window state is known
    pub pending_popup: Option<String>,
    pub test_done: bool,
    pub last_seek: Option<std::time::Instant>,
    pub pending_seek: Option<Duration>,
    /// playing backwards, which libmpv doesn't do well: ffmpeg's job
    pub reversing: bool,
    /// libmpv couldn't open this one; ffmpeg gets it
    pub mpv_failed: Option<PathBuf>,
    pub mpv_sent: super::player::Sent,
    /// height in pixels of the area the picture is shown in
    pub well_px: f32,
    /// how much of the picture's height the full-screen Controls bar covers now
    pub bar_cover: f32,
    /// the picture as last drawn (texture, where, which part), for the blur
    /// behind the full-screen bar
    pub glass_src: Option<super::player::Drawn>,
    /// the seek bar is held at this second
    pub scrub: Option<f32>,
    /// two fingers slide over the picture: (last moved, sideways)
    pub slide: Option<(std::time::Instant, bool)>,
    pub subs_hidden: bool,
    pub sub2_hidden: bool,
    /// the next song, already queued in libmpv
    pub up_next: Option<PathBuf>,
    /// `play_index` is catching up with a song libmpv already plays
    pub adopting: bool,
    /// a network address being looked at: (item, address, answer)
    pub opening: Option<(usize, PathBuf, std::sync::mpsc::Receiver<super::weblinks::Opened>)>,
    /// what plays was found behind a web page
    pub web: Option<super::weblinks::Found>,
    pub web_offer: Option<super::weblinks::Offer>,
    /// enter fullscreen on the next frame ("Start videos in fullscreen")
    pub pending_fullscreen: bool,
    pub stats_frames: u64,
    pub stats_dropped: u64,
    /// a snapshot being written: Ok((file, preview w, h, rgba)) or an error
    pub snap_job: Option<Arc<Mutex<Option<Result<(PathBuf, u32, u32, Vec<u8>), String>>>>>,
    /// the snapshot preview card and when it goes away
    pub snap_preview: Option<(egui::TextureHandle, PathBuf, std::time::Instant)>,
}

/// Writes a snapshot; gives a small copy back for the preview card.
fn save_picture(out: PathBuf, w: u32, h: u32, px: Vec<u8>, preview: bool) -> Result<(PathBuf, u32, u32, Vec<u8>), String> {
    let rgba = image::RgbaImage::from_raw(w, h, px).ok_or("The snapshot couldn't be written")?;
    let rgb = image::DynamicImage::ImageRgba8(rgba).to_rgb8();
    let written = if out.extension().is_some_and(|e| e == "jpg") {
        std::fs::File::create(&out).map_err(|e| e.to_string()).and_then(|f| {
            image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(f), 95).encode_image(&rgb).map_err(|e| e.to_string())
        })
    } else {
        rgb.save(&out).map_err(|e| e.to_string())
    };
    written.map_err(|e| format!("The snapshot couldn't be written: {e}"))?;
    if !preview {
        return Ok((out, 0, 0, Vec::new()));
    }
    let small = image::imageops::thumbnail(&image::DynamicImage::ImageRgb8(rgb).to_rgba8(), 320, (320 * h / w.max(1)).max(1));
    Ok((out, small.width(), small.height(), small.into_raw()))
}

/// Where systems keep the certificates they trust.
pub const CA_FILES: [&str; 4] = ["/etc/ssl/cert.pem", "/etc/ssl/certs/ca-certificates.crt", "/etc/pki/tls/certs/ca-bundle.crt", "/opt/homebrew/etc/ca-certificates/cert.pem"];

const EQ_FREQS: [(&str, f32); 10] = [
    ("eq.60", 60.0),
    ("eq.170", 170.0),
    ("eq.310", 310.0),
    ("eq.600", 600.0),
    ("eq.1k", 1000.0),
    ("eq.3k", 3000.0),
    ("eq.6k", 6000.0),
    ("eq.12k", 12000.0),
    ("eq.14k", 14000.0),
    ("eq.16k", 16000.0),
];

fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Three-letter language codes a preference matches.
fn lang_codes(pref: &str) -> &'static [&'static str] {
    match pref {
        "English" => &["eng", "en"],
        "Spanish" => &["spa", "es"],
        "French" => &["fre", "fra", "fr"],
        "German" => &["ger", "deu", "de"],
        "Japanese" => &["jpn", "ja"],
        "Hindi" => &["hin", "hi"],
        "Arabic" => &["ara", "ar"],
        _ => &[],
    }
}

/// The system's first preferred language as a preference name.
pub fn system_language() -> &'static str {
    let first = crate::platform::locale().to_lowercase();
    match &first[..2.min(first.len())] {
        "es" => "Spanish",
        "fr" => "French",
        "de" => "German",
        "ja" => "Japanese",
        "hi" => "Hindi",
        "ar" => "Arabic",
        _ => "English",
    }
}

fn pick_by_lang(tracks: &[media::Track], pref: &str) -> Option<usize> {
    let codes = lang_codes(pref);
    tracks.iter().position(|t| codes.iter().any(|c| t.lang.eq_ignore_ascii_case(c)))
}

impl VelicApp {
    /// Chooses the audio and subtitle tracks from the sidebar defaults,
    /// the Playback settings and the preferred languages.
    pub(super) fn pick_default_tracks(&mut self) {
        let Some(st) = self.streams.clone() else { return };
        // audio
        let side_pref = super::side::SUB_LANGS[self.ui.side.st.audio_default.min(super::side::SUB_LANGS.len() - 1)];
        let mut a = None;
        if let Some(n) = self.ui.settings.user_number("playback.audio_track") {
            if n >= 1.0 && (n as usize) <= st.audio.len() {
                a = Some(n as usize - 1);
            }
        }
        if a.is_none() && !matches!(side_pref, "None" | "First track") {
            a = pick_by_lang(&st.audio, side_pref);
        }
        if a.is_none() {
            let pref = match self.ui.settings.index("audio.lang") {
                0 => system_language(),
                1 => "English",
                _ => "",
            };
            a = pick_by_lang(&st.audio, pref);
        }
        if a.is_none() {
            // Settings › Playback › Preferred menu language as the last choice
            let menu = if self.ui.settings.index("playback.menu_lang") == 1 { system_language() } else { "English" };
            a = pick_by_lang(&st.audio, menu);
        }
        self.audio_track = a.or(if st.audio.is_empty() { None } else { Some(0) });
        // embedded subtitles
        let sub_pref = super::side::SUB_LANGS[self.ui.side.st.sub_default.min(super::side::SUB_LANGS.len() - 1)];
        self.sub_track = None;
        if !st.subs.is_empty() && self.ui.settings.flag("subs.enable") && sub_pref != "None" {
            let mut s = None;
            if let Some(n) = self.ui.settings.user_number("playback.sub_track") {
                if n >= 1.0 && (n as usize) <= st.subs.len() {
                    s = Some(n as usize - 1);
                }
            }
            if s.is_none() && sub_pref != "First track" {
                s = pick_by_lang(&st.subs, sub_pref);
            }
            if s.is_none() {
                let pref = if self.ui.settings.index("subs.lang") == 0 { system_language() } else { "English" };
                s = pick_by_lang(&st.subs, pref);
            }
            if s.is_none() && sub_pref == "First track" {
                s = Some(0);
            }
            self.sub_track = s;
        }
        self.video_track = if st.video.is_empty() { None } else { Some(0) };
    }

    /// Options passed before `-i` (network, repair, user extras).
    pub(super) fn input_args(&self, path: &std::path::Path) -> Vec<String> {
        let s = &self.ui.settings;
        let mut v: Vec<String> = Vec::new();
        if self.ui.rt.ts_source.as_deref() == Some(path) {
            // the time-shift buffer is still being written: keep reading at its end
            return vec!["-follow".into(), "1".into()];
        }
        if media::is_url(path) && media::capture_parts(path).is_none() {
            if let Some(proxy) = s.user_text("network.proxy").filter(|p| !p.eq_ignore_ascii_case("System proxy")) {
                let with_pw = match s.user_text("network.proxy_pw") {
                    Some(pw) if !proxy.contains('@') => proxy.replacen("://", &format!("://:{pw}@"), 1),
                    _ => proxy,
                };
                v.extend(["-http_proxy".into(), with_pw]);
            }
            let scheme = path.to_string_lossy().split("://").next().unwrap_or("").to_lowercase();
            if scheme == "https" || scheme == "tls" {
                v.extend(["-tls_verify".into(), if s.flag("network.verify") { "1" } else { "0" }.into()]);
                if s.flag("network.verify") {
                    for ca in CA_FILES {
                        if std::path::Path::new(ca).is_file() {
                            v.extend(["-ca_file".into(), ca.into()]);
                            break;
                        }
                    }
                }
            }
            if scheme.starts_with("http") {
                v.extend(["-reconnect".into(), "1".into(), "-reconnect_streamed".into(), "1".into()]);
            }
            v.extend(["-rw_timeout".into(), "15000000".into()]);
        }
        // Settings › Network › Buffering: how much is read before playing
        let live = media::capture_parts(path).is_some();
        let remote = media::is_url(path) && !live;
        let custom = |key: &'static str, def: f32| s.user_number(key).unwrap_or(def).max(0.0);
        let ms = match s.index("network.buffering") {
            0 => 0.0,
            1 => 150.0,
            3 => 3000.0,
            4 => 6000.0,
            5 => {
                if live {
                    custom("network.live", 300.0)
                } else if remote {
                    custom("network.streams", 1000.0)
                } else if crate::platform::on_drive(path) {
                    custom("network.discs", 300.0)
                } else {
                    custom("network.local", 300.0)
                }
            }
            _ => 1000.0,
        };
        if ms <= 0.0 && (remote || live) {
            v.extend(["-fflags".into(), "nobuffer".into(), "-flags".into(), "low_delay".into(), "-probesize".into(), "32768".into(), "-analyzeduration".into(), "0".into()]);
        } else if remote || live {
            v.extend(["-analyzeduration".into(), format!("{}", (ms * 1000.0) as u64)]);
            if live {
                v.extend(["-rtbufsize".into(), format!("{}", ((ms / 1000.0).max(0.1) * 30_000_000.0) as u64)]);
            }
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if ext == "avi" && s.index("playback.avi") != 2 {
            v.extend(["-fflags".into(), "+genpts+igndts".into(), "-err_detect".into(), "ignore_err".into()]);
        }
        let dec = codec_at(false, s.index("perf.decoder"));
        if !dec.is_empty() {
            v.extend(["-c:v".into(), dec]);
        }
        if let Some(extra) = s.user_text("general.cmdline") {
            v.extend(extra.split_whitespace().map(|t| t.to_string()));
        }
        v
    }

    /// The audio filter chain for the current settings.
    /// Replay gain is left out for libmpv, which reads the tags itself.
    pub(super) fn audio_filters(&self, replay_gain: bool) -> String {
        let s = &self.ui.settings;
        let fx = |k: &'static str, def: f32| self.ui.fx.vals.get(k).copied().unwrap_or(def);
        let mut f: Vec<String> = Vec::new();
        // replay gain first (it reads the file's tags)
        match s.index("audio.replay_gain") {
            1 | 2 if replay_gain => {
                let pre = s.user_number("audio.preamp").unwrap_or(0.0);
                f.push(format!("volume=replaygain={}:replaygain_preamp={pre:.2}", if s.index("audio.replay_gain") == 1 { "track" } else { "album" }));
            }
            _ => {}
        }
        // karaoke: cancel what's in the centre (the voice)
        if s.flag("audio.karaoke") {
            f.push("pan=stereo|c0=c0-c1|c1=c1-c0".into());
        }
        // equalizer: on with the switch or a chosen preset
        if s.flag("audio.eq") || s.index("audio.eq_preset") > 0 {
            let passes = if s.flag("audio.two_pass") { 2 } else { 1 };
            let pre = fx("eq.preamp", 12.0) - 12.0;
            if pre.abs() > 0.05 {
                f.push(format!("volume={pre:.2}dB"));
            }
            for _ in 0..passes {
                for (k, hz) in EQ_FREQS {
                    let g = fx(k, 0.0);
                    if g.abs() > 0.05 {
                        f.push(format!("equalizer=f={hz}:t=o:w=1:g={g:.2}"));
                    }
                }
            }
        }
        // pitch, in semitones (keeps the speed)
        if let Some(semi) = s.user_number("audio.pitch").filter(|p| p.abs() > 0.01 && p.abs() <= 12.0) {
            let r = 2f32.powf(semi / 12.0);
            f.push(format!("aresample=48000,asetrate={:.0},aresample=48000,{}", 48000.0 * r, crate::audio::tempo_chain(1.0 / r)));
        }
        if s.flag("audio.compressor") {
            let rms = fx("comp.rms", 0.2) > 0.5;
            f.push(format!(
                "acompressor=threshold={:.5}:ratio={:.2}:attack={:.2}:release={:.2}:knee={:.2}:makeup={:.3}:detection={}",
                db_to_lin(fx("comp.threshold", -11.0)).clamp(0.000977, 1.0),
                fx("comp.ratio", 4.0).clamp(1.0, 20.0),
                fx("comp.attack", 25.0).clamp(0.01, 2000.0),
                fx("comp.release", 100.0).clamp(0.01, 9000.0),
                fx("comp.knee", 5.0).clamp(1.0, 8.0),
                db_to_lin(fx("comp.makeup", 7.0)).clamp(1.0, 64.0),
                if rms { "rms" } else { "peak" }
            ));
        }
        if s.flag("audio.night") {
            f.push("acompressor=threshold=0.06:ratio=6:attack=10:release=250:makeup=3".into());
        }
        if s.flag("audio.spatial") {
            // room: echoes sized by "Size", mixed by wet/dry, darkened by damp
            let size = fx("spat.size", 8.0);
            let wet = fx("spat.wet", 4.0) / 10.0;
            let dry = fx("spat.dry", 5.0) / 10.0;
            let damp = fx("spat.damp", 5.0) / 10.0;
            let d1 = 15.0 + size * 6.0;
            let decay = (wet * (1.0 - damp * 0.6)).clamp(0.01, 0.9);
            f.push(format!("aecho={:.2}:{:.2}:{:.0}|{:.0}:{:.3}|{:.3}", dry.clamp(0.05, 1.0), (dry + wet).clamp(0.05, 1.0), d1, d1 * 1.7, decay, decay * 0.6));
            let width = fx("spat.width", 10.0) / 10.0;
            if s.index("audio.spatial_mode") == 0 {
                f.push(format!("crossfeed=strength={:.2}", (0.2 + 0.6 * (1.0 - width)).clamp(0.0, 1.0)));
            } else {
                f.push(format!("extrastereo=m={:.2}", 1.0 + width * 1.5));
            }
        }
        if s.flag("audio.stereo") {
            f.push(format!(
                "stereowiden=delay={:.1}:feedback={:.2}:crossfeed={:.2}:drymix={:.2}",
                fx("stereo.delay", 20.0).clamp(1.0, 100.0),
                fx("stereo.feedback", 0.2).clamp(0.0, 0.9),
                fx("stereo.crossfeed", 0.3).clamp(0.0, 0.8),
                fx("stereo.dry", 0.8).clamp(0.0, 1.0)
            ));
        }
        if s.flag("audio.chorus") {
            f.push("chorus=0.6:0.9:50|60|40:0.4|0.32|0.3:0.25|0.4|0.3:2|2.3|1.3".into());
        }
        if s.flag("audio.normalize") {
            match s.user_number("audio.target").filter(|t| (-70.0..=-5.0).contains(t)) {
                Some(t) => f.push(format!("loudnorm=I={t:.1}")),
                None => f.push("dynaudnorm=f=250:g=15".into()),
            }
        }
        match s.index("audio.speakers") {
            2 => f.push("surround=chl_out=5.1".into()),
            3 => f.push("surround=chl_out=7.1".into()),
            _ => {}
        }
        f.join(",")
    }

    pub(super) fn audio_pipeline(&self) -> Pipeline {
        let path = self.play_source();
        Pipeline {
            af: self.audio_filters(true),
            track: self.audio_track,
            input_args: self.input_args(&path),
            external: self.ext_audio.clone().or_else(|| self.ui.rt.web.as_ref().and_then(|w| w.audio.clone())),
            channels: match self.ui.settings.index("audio.speakers") {
                2 => 6,
                3 => 8,
                _ => 2,
            },
        }
    }

    /// Rebuilds the audio chain after an effect, track or setting changed.
    pub(crate) fn refresh_audio(&mut self) {
        let pipe = self.audio_pipeline();
        if let Some(engine) = &mut self.engine {
            if engine.loaded().is_some() {
                engine.set_pipeline(pipe);
            }
        }
    }

    /// Deinterlace, crop, HDR, post-processing and the picture filters.
    pub(super) fn video_chain(&self) -> String {
        let s = &self.ui.settings;
        let st = self.streams.clone().unwrap_or_default();
        let mut f: Vec<String> = Vec::new();
        let deint = match s.index("video.deint") {
            0 => st.interlaced,
            1 => true,
            _ => false,
        };
        if deint {
            f.push(
                match s.index("video.deint_method") {
                    1 => "w3fdif",
                    2 => "yadif=mode=1",
                    3 => "bwdif",
                    _ => "yadif",
                }
                .into(),
            );
        }
        // HDR → SDR for this display
        let hdr = self.ui.side.st.hdr;
        let tonemap = match hdr {
            0 => st.hdr.then_some("hable"),
            1 => None,
            2 => Some("hable"),
            3 => Some("mobius"),
            4 => Some("reinhard"),
            _ => Some("hable"),
        };
        if let Some(alg) = tonemap {
            f.push(format!("format=gbrpf32le,tonemap={alg}:desat=0.5,format=yuv420p"));
        }
        // crop: ratio from Settings › Video (or a custom ratio), then pixels from the effect
        let crops = self.crop_choices();
        if let Some(r) = crops.get(s.index("video.crop")).and_then(|c| c.1) {
            f.push(format!("crop='min(iw,ih*{r:.5})':'min(ih,iw/{r:.5})'"));
        }
        let px: Vec<u32> = self.ui.fx.crop.iter().map(|t| t.parse().unwrap_or(0)).collect();
        if px.iter().any(|v| *v > 0) {
            let (t, b, l, r) = (px[0], px[1], px[2], px[3]);
            f.push(format!("crop=iw-{}:ih-{}:{l}:{t}", l + r, t + b));
        }
        f.extend(self.post_filter());
        let pic = self.video_filter();
        if !pic.is_empty() {
            f.push(pic);
        }
        f.join(",")
    }

    /// Settings › Performance › Video post-processing
    pub(super) fn post_filter(&self) -> Option<String> {
        ["", "hqdn3d=2:1.5:3:2.25", "hqdn3d=4:3:6:4.5", "hqdn3d=8:6:12:9,unsharp=5:5:0.4"].get(self.ui.settings.index("perf.post")).filter(|f| !f.is_empty()).map(|f| f.to_string())
    }

    /// Crop choices: Settings rows plus the user's custom ratios ("2.39:1, 5:4").
    pub(super) fn crop_choices(&self) -> Vec<(String, Option<f32>)> {
        let mut v: Vec<(String, Option<f32>)> = vec![("None".into(), None), ("16:9".into(), Some(16.0 / 9.0)), ("4:3".into(), Some(4.0 / 3.0)), ("1:1".into(), Some(1.0))];
        if let Some(t) = self.ui.settings.user_text("video.custom_crops") {
            v.extend(parse_ratios(&t));
        }
        v
    }

    pub(super) fn video_opts_for(&self, path: &std::path::Path, ctx_width: f32) -> VideoOpts {
        let s = &self.ui.settings;
        let path = path.to_path_buf();
        let fps = self.streams.as_ref().map(|st| st.fps).unwrap_or(25.0);
        VideoOpts {
            vf: self.video_chain(),
            track: self.video_track,
            input_args: self.input_args(&path),
            // Settings › Playback › Preferred video quality caps the decoded size
            max_w: (ctx_width as u32).clamp(640, match s.index("playback.quality") {
                1 => 1920,
                2 => 1280,
                3 => 854,
                _ => 3840,
            }).min(if s.index("playback.quality") == 0 { 1920 } else { 3840 }),
            fps,
            hwaccel: s.index("perf.hw") != 2,
            threads: s.user_number("perf.threads").map(|t| t.max(0.0) as u32).unwrap_or(0),
            skip_loop_filter: match s.index("perf.loopfilter") {
                1 => "noref".into(), // ffmpeg's AVDiscard name ("nonref" stopped every video)
                2 => "all".into(),
                _ => String::new(),
            },
        }
    }

    /// (Re)starts the picture at `at` seconds (no-op for sound-only media).
    /// What actually gets opened for the current item: the time-shift buffer,
    /// the chosen HLS quality variant, or the item itself.
    pub(super) fn play_source(&self) -> PathBuf {
        if let Some(t) = &self.ui.rt.ts_source {
            return t.clone();
        }
        let p = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.path.clone()).unwrap_or_default();
        self.variant_of(&p)
    }

    pub(super) fn variant_of(&self, p: &std::path::Path) -> PathBuf {
        match &self.ui.rt.hls_variant {
            Some((master, v)) if master == p => v.clone(),
            _ => p.to_path_buf(),
        }
    }

    /// Looks at a network address in the background, so a slow or dead one
    /// never holds up the window; `opening_tick` carries on from there.
    pub(super) fn open_address(&mut self, idx: usize, p: &std::path::Path) {
        let limit = match self.ui.settings.index("playback.quality") {
            1 => 1080,
            2 => 720,
            3 => 480,
            _ => u32::MAX,
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let path = p.to_path_buf();
        std::thread::spawn(move || {
            let _ = tx.send(super::weblinks::look(&path, limit));
        });
        self.ui.rt.opening = Some((idx, p.to_path_buf(), rx));
    }

    pub(super) fn opening_tick(&mut self, ctx: &egui::Context) {
        let Some((idx, path, rx)) = &self.ui.rt.opening else { return };
        let (idx, path) = (*idx, path.clone());
        match rx.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(60)),
            Err(_) => self.ui.rt.opening = None,
            Ok(o) => {
                self.ui.rt.opening = None;
                // the library may have changed meanwhile
                let idx = if self.playlist.get(idx).is_some_and(|it| it.path == path) { Some(idx) } else { self.playlist.iter().position(|it| it.path == path) };
                if let Some(idx) = idx.filter(|&i| self.current == Some(i)) {
                    if let Some((v, note)) = o.variant {
                        self.log(note);
                        self.ui.rt.hls_variant = Some((path, v));
                    } else if let Some(f) = o.found {
                        if !f.title.is_empty() {
                            self.playlist[idx].title = f.title.clone();
                        }
                        self.ui.rt.hls_variant = Some((path, f.video.clone()));
                        self.ui.rt.web = Some(f);
                    } else if o.needs_tool {
                        self.offer_web_tool(path, ctx);
                    }
                    self.play_streams(idx, o.streams);
                }
            }
        }
    }

    pub(super) fn start_video(&mut self, at: f64) {
        if std::env::var_os("VELIC_DEBUG").is_some() {
            eprintln!("start_video at={at:.2} track={:?}", self.video_track);
        }
        self.video = None;
        self.ui.rt.video_wall = None;
        if self.mpv().is_some() {
            return; // it has its own picture
        }
        if !self.ui.settings.flag("video.enable") || self.video_track.is_none() {
            return;
        }
        let Some(_item) = self.current.and_then(|i| self.playlist.get(i)) else { return };
        let path = self.play_source();
        let o = self.video_opts_for(&path, self.ui.screen_px);
        let reverse = self.engine.as_ref().is_some_and(|e| e.reverse());
        self.video = VideoDecoder::start(&path, at, &o, reverse);
    }

    /// Re-renders the picture after a picture setting changed.
    pub(crate) fn refresh_video_preview(&mut self) {
        if self.video_track.is_some() && self.mpv().is_none() {
            let at = self.position.as_secs_f64();
            self.start_video(at);
        }
    }

    /// The media time the picture and subtitles show (audio clock moved by
    /// the audio delay: delayed sound means the picture runs ahead).
    pub(super) fn media_time(&self) -> f64 {
        let delay = self.ui.side.st.audio_delay as f64 + self.ui.settings.user_number("audio.delay").unwrap_or(0.0) as f64;
        (self.position.as_secs_f64() + delay).max(0.0)
    }

    /// Puts the due frame on screen.
    pub(super) fn video_tick(&mut self, ctx: &egui::Context) {
        let reverse = self.engine.as_ref().is_some_and(|e| e.reverse());
        let paused = self.engine.as_ref().is_none_or(|e| e.is_paused());
        let sync = self.ui.settings.index("perf.clock_sync") != 1;
        let mut t = self.media_time();
        if !sync {
            // the picture keeps its own clock, started where it started
            let speed = self.rate as f64;
            let w = self.ui.rt.video_wall.get_or_insert((std::time::Instant::now(), t));
            if paused {
                *w = (std::time::Instant::now(), t);
            } else {
                t = w.1 + w.0.elapsed().as_secs_f64() * speed * if reverse { -1.0 } else { 1.0 };
            }
        }
        if sync && !paused && !reverse {
            // average the audio clock against the wall clock over N ticks
            let n = self.ui.settings.user_number("perf.clock_avg").unwrap_or(40.0).clamp(1.0, 400.0) as usize;
            let rate = self.rate as f64;
            let base = *self.ui.rt.clock_ref.get_or_insert_with(std::time::Instant::now);
            let wall = base.elapsed().as_secs_f64() * rate;
            let off = t - wall;
            let q = &mut self.ui.rt.clock_offs;
            let mean = if q.is_empty() { off } else { q.iter().sum::<f64>() / q.len() as f64 };
            if (off - mean).abs() > 0.25 {
                q.clear(); // a seek or a speed change: start again
            }
            q.push_back(off);
            while q.len() > n {
                q.pop_front();
            }
            if n > 1 {
                t = wall + q.iter().sum::<f64>() / q.len() as f64;
            }
        } else {
            self.ui.rt.clock_ref = None;
            self.ui.rt.clock_offs.clear();
        }
        let drop_late = self.ui.settings.flag("perf.drop");
        let Some(dec) = &mut self.video else { return };
        // a paused, freshly started decoder shows its first frame
        let frame = if self.preview.is_none() { dec.take_due(f64::INFINITY * if reverse { -1.0 } else { 1.0 }, reverse, false) } else { dec.take_due(t, reverse, drop_late) };
        if let Some(fr) = frame {
            let img = egui::ColorImage::from_rgb([fr.w, fr.h], &fr.rgb);
            self.frame_size = Some([fr.w, fr.h]);
            match &mut self.preview {
                Some(super::player::Picture::Frame(tex)) => tex.set(img, egui::TextureOptions::LINEAR),
                _ => self.preview = Some(super::player::Picture::Frame(ctx.load_texture("video-frame", img, egui::TextureOptions::LINEAR))),
            }
            self.ui.rt.stats_frames = dec.shown;
            self.ui.rt.stats_dropped = dec.dropped;
        }
        // fell too far behind the clock: start again from here
        let jitter = self.ui.settings.user_number("perf.clock_jitter").unwrap_or(5000.0).max(200.0) as f64 / 1000.0;
        let behind = dec.next_pts().map(|p| if reverse { p - t } else { t - p }).unwrap_or(0.0);
        if sync && !paused && behind > jitter {
            self.start_video(t);
            return;
        }
        if !paused {
            if let Some(next) = self.video.as_ref().and_then(|d| d.next_pts()) {
                let wait = ((next - t).abs() / self.rate.max(0.01) as f64).clamp(0.004, 0.05);
                ctx.request_repaint_after(Duration::from_secs_f64(wait));
            } else {
                ctx.request_repaint_after(Duration::from_millis(8));
            }
        } else if self.preview.is_none() {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }

    fn is_live(&self) -> bool {
        let Some(item) = self.current.and_then(|i| self.playlist.get(i)) else { return false };
        media::capture_parts(&item.path).is_some() || (media::is_url(&item.path) && self.duration.is_none())
    }

    /// Pausing a live source starts the time-shift buffer
    /// (Settings › Playback › Time-shift buffer folder / size).
    pub(super) fn timeshift_pause(&mut self) {
        if !self.is_live() || self.ui.rt.timeshift.is_some() || self.mpv().is_some() {
            return;
        }
        let Some(ff) = media::ffmpeg() else { return };
        let Some(item) = self.current.and_then(|i| self.playlist.get(i)).cloned() else { return };
        let s = &self.ui.settings;
        let dir = s.user_text("playback.timeshift_dir").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join(format!("Velic timeshift {}.ts", std::process::id()));
        let bytes: u64 = [256u64, 1024, 4096][s.index("playback.timeshift_size").min(2)] * 1024 * 1024;
        let mut c = crate::platform::command(ff);
        let src = self.variant_of(&item.path);
        c.args(["-v", "error", "-y"]).args(self.input_args(&src));
        let (pre, inp) = media::input_for(&src, 'b');
        c.args(pre).arg("-i").arg(inp);
        let live_capture = media::capture_parts(&item.path).is_some();
        if live_capture {
            c.args(["-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:a", "aac"]);
        } else {
            c.args(["-c", "copy"]);
        }
        c.args(["-fs", &bytes.to_string(), "-f", "mpegts"]).arg(&file);
        c.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        match c.spawn() {
            Ok(child) => {
                self.ui.rt.timeshift = Some((child, file));
                self.osd("Paused \u{2014} buffering the live stream");
            }
            Err(e) => self.log(format!("Time-shift couldn't start: {e}")),
        }
    }

    /// Resuming plays the buffer from where it was paused.
    pub(super) fn timeshift_resume(&mut self) -> bool {
        let Some((_, file)) = &self.ui.rt.timeshift else { return false };
        if self.ui.rt.ts_source.is_some() {
            return false;
        }
        let file = file.clone();
        // wait for the first bytes
        for _ in 0..30 {
            if std::fs::metadata(&file).map(|m| m.len() > 64 * 1024).unwrap_or(false) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        self.ui.rt.ts_source = Some(file);
        self.position = Duration::ZERO;
        self.playing = true;
        self.reload_current();
        self.osd("Playing behind live");
        true
    }

    /// Ends time-shift and deletes its buffer file.
    pub(super) fn timeshift_end(&mut self) {
        self.ui.rt.ts_source = None;
        if let Some((mut child, file)) = self.ui.rt.timeshift.take() {
            if let Some(stdin) = child.stdin.as_mut() {
                use std::io::Write;
                let _ = stdin.write_all(b"q\n");
            }
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(file);
        }
    }

    /// Things that happen when a new item starts.
    pub(super) fn on_media_started(&mut self) {
        self.ui.sys.video_window_closed = false;
        let Some(item) = self.current.and_then(|i| self.playlist.get(i)).cloned() else { return };
        if self.ui.settings.flag("ext.load") {
            self.run_addons("media", Some(&item.path));
        }
        if item.kind == MediaKind::Video && self.ui.settings.flag("subs.osd_filename") {
            let secs = self.ui.settings.number("subs.osd_name_secs").max(0.5);
            self.osd_for(item.title.clone(), secs);
        }
        if item.kind == MediaKind::Video && self.start_fullscreen {
            self.ui.rt.pending_fullscreen = true;
        }
        let popup = self.ui.settings.index("interface.popup");
        if popup > 0 {
            let who = if item.artist.is_empty() { String::new() } else { format!(" \u{2014} {}", item.artist) };
            self.ui.rt.pending_popup = Some(format!("{}{who}", item.title));
        }
        // resize the window to the video
        if let Some(st) = &self.streams {
            if st.width > 0 && st.height > 0 && self.ui.settings.index("interface.resize") > 0 {
                self.ui.rt.pending_resize = Some(vec2(st.width as f32, st.height as f32));
            }
        }
        if self.ui.settings.flag("privacy.lastfm") {
            self.scrobble_now_playing(&item);
        }
        if item.kind == MediaKind::Audio || self.ui.side.st.waveform {
            self.start_waveform(&item.path);
        }
        if item.kind == MediaKind::Audio || self.video_track.is_none() {
            self.start_cover(&item);
        }
    }

    /// Reads the real waveform of `path` in the background.
    pub(super) fn start_waveform(&mut self, path: &std::path::Path) {
        if self.ui.rt.waveform.as_ref().is_some_and(|(p, _)| p == path) || media::is_url(path) {
            return;
        }
        let slot = Arc::new(Mutex::new(None));
        let (p, s2) = (path.to_path_buf(), slot.clone());
        std::thread::spawn(move || {
            let peaks = media::waveform_peaks(&p, 400);
            if let Ok(mut g) = s2.lock() {
                *g = Some(peaks.unwrap_or_default());
            }
        });
        self.ui.rt.waveform_job = Some((path.to_path_buf(), slot));
    }

    /// Per-frame housekeeping for the engine (waveform, screensaver, resize, popups).
    pub(super) fn engine_tick(&mut self, ctx: &egui::Context) {
        self.cover_tick(ctx);
        if let Some((p, slot)) = &self.ui.rt.waveform_job {
            let done = slot.lock().ok().and_then(|mut g| g.take());
            if let Some(peaks) = done {
                self.ui.rt.waveform = Some((p.clone(), peaks));
                self.ui.rt.waveform_job = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }
        if self.ui.side.st.waveform && self.ui.rt.waveform_job.is_none() {
            if let Some(p) = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.path.clone()) {
                self.start_waveform(&p);
            }
        }
        // keep the display awake while a video plays
        let want = self.playing && self.has_video() && self.ui.settings.flag("video.screensaver");
        match (want, self.ui.rt.caffeinate.is_some()) {
            (true, false) => {
                self.ui.rt.caffeinate = Some(crate::platform::KeepAwake::start());
            }
            (false, true) => {
                self.ui.rt.caffeinate = None;
            }
            _ => {}
        }
        if self.ui.rt.pending_resize_pts.is_some() && ctx.cumulative_pass_nr() > 3 {
            if let Some(size) = self.ui.rt.pending_resize_pts.take() {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            }
        }
        if let Some(size) = self.ui.rt.pending_resize.take() {
            if !self.fullscreen && self.screenshot_path.is_none() {
                let screen = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
                let ppp = ctx.pixels_per_point();
                let mut want = size / ppp + vec2(0.0, 140.0);
                let cur = ctx.input(|i| i.viewport().inner_rect).map(|r| r.size()).unwrap_or(want);
                let only_larger = self.ui.settings.index("interface.resize") == 1;
                let max = screen * 0.9;
                if want.x > max.x || want.y > max.y {
                    let k = (max.x / want.x).min(max.y / want.y);
                    want *= k;
                }
                // never smaller than Video › Normal Size allows
                want = want.max(vec2(720.0, 420.0));
                if !only_larger || want.x > cur.x || want.y > cur.y {
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(want));
                }
            }
        }
        if let Some(text) = self.ui.rt.pending_popup.take() {
            let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false) || !i.focused);
            let mode = self.ui.settings.index("interface.popup");
            let posted = (mode == 2 || (mode == 1 && minimized)) && notify("Now playing", &text);
            if mode == 2 && (!minimized || !posted) {
                let secs = self.ui.settings.number("interface.popup_secs").max(0.5);
                self.osd_for(format!("Now playing: {text}"), secs);
            }
        }
    }

    /// Opens the current item again at the same position (after the sound
    /// was switched on or off).
    pub(super) fn reload_current(&mut self) {
        let Some(_idx) = self.current else { return };
        let at = self.position;
        let was = self.playing;
        let (a, v) = (self.audio_track, self.video_track);
        let path = self.play_source();
        let has_audio = self.ui.settings.flag("audio.enable") && self.streams.as_ref().map(|s| !s.audio.is_empty()).unwrap_or(true);
        let pipe = self.audio_pipeline();
        let dur = self.duration.map(|d| d.as_secs_f64());
        let on_mpv = self.wants_mpv(&path);
        if on_mpv {
            self.load_on_mpv(&path, at.as_secs_f64());
        }
        if let Some(e) = &mut self.engine {
            if !on_mpv {
                let _ = e.load(&path, pipe, has_audio, dur, at.as_secs_f64());
            }
            e.set_volume(if self.muted { 0.0 } else { self.volume });
            if was {
                e.play();
            }
        }
        self.audio_track = a;
        self.video_track = v;
        self.start_video(at.as_secs_f64());
    }

    /// Plays backwards (or forwards again) from the current position.
    pub(super) fn set_reverse(&mut self, on: bool) {
        self.ui.rt.reversing = on;
        if self.engine.as_ref().is_some_and(|e| e.has_mpv()) {
            // the two directions play on different engines
            self.reload_current();
        }
        if let Some(e) = &mut self.engine {
            e.set_reverse(on);
        }
        let at = self.position.as_secs_f64();
        self.start_video(at);
        self.osd(if on { "Playing in reverse" } else { "Playing forwards" });
    }

    /// Picks another audio track (or an external file) and restarts the sound.
    pub(super) fn set_audio_track(&mut self, t: Option<usize>, external: Option<PathBuf>) {
        self.audio_track = t;
        self.ext_audio = external;
        self.refresh_audio();
    }

    pub(super) fn set_video_track(&mut self, t: usize) {
        self.video_track = Some(t);
        self.refresh_video_preview();
    }
}

impl VelicApp {
    /// Saves the picture at the current time, at full size, with the
    /// picture settings, named and placed as Settings › Video says.
    pub(super) fn snapshot(&mut self) {
        let Some(item) = self.current.and_then(|i| self.playlist.get(i)).cloned() else { return };
        if self.video_track.is_none() {
            self.log("This item has no picture to capture");
            return;
        }
        let s = &self.ui.settings;
        let dir = s.user_text("video.snap_dir").map(|d| crate::platform::expand(&d)).unwrap_or_else(crate::platform::desktop_dir);
        let prefix = s.user_text("video.snap_prefix").unwrap_or_else(|| "velic-".into());
        let ext = if s.index("video.snap_format") == 1 { "jpg" } else { "png" };
        let _ = std::fs::create_dir_all(&dir);
        let name = if s.flag("video.snap_seq") {
            let mut n = 1;
            loop {
                let cand = format!("{prefix}{n:05}.{ext}");
                if !dir.join(&cand).exists() {
                    break cand;
                }
                n += 1;
            }
        } else {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            format!("{prefix}{t}.{ext}")
        };
        let out = dir.join(name);
        // libmpv has the very picture; ffmpeg looks it up in the file again,
        // which is only needed to leave subtitles out
        let shows_subs = self.ui.trk.sub_choice.is_some() && !self.ui.rt.subs_hidden || self.ui.trk.sub2.is_some() && !self.ui.rt.sub2_hidden;
        if s.flag("video.snap_subs") || !shows_subs || media::is_url(&item.path) {
            if let Some((w, h, px)) = self.grab_picture() {
                let preview = s.flag("video.snap_preview");
                let slot = Arc::new(Mutex::new(None));
                let s2 = slot.clone();
                std::thread::spawn(move || {
                    let res = save_picture(out, w, h, px, preview);
                    if let Ok(mut g) = s2.lock() {
                        *g = Some(res);
                    }
                });
                self.ui.rt.snap_job = Some(slot);
                return;
            }
        }
        let mut vf = self.video_chain();
        if s.index("video.snap_size") == 1 {
            if let Some([w, _]) = self.frame_size {
                vf = if vf.is_empty() { format!("scale={w}:-2") } else { format!("{vf},scale={w}:-2") };
            }
        }
        // the frame on screen began at this time: a rounded-up one is the next frame's
        let at = if self.mpv().is_some() { (self.position.as_secs_f64() - 0.002).max(0.0) } else { self.media_time() };
        let path = item.path.clone();
        let input = self.input_args(&path);
        let track = self.video_track.unwrap_or(0);
        let preview = s.flag("video.snap_preview");
        let slot = Arc::new(Mutex::new(None));
        let s2 = slot.clone();
        std::thread::spawn(move || {
            let res = (|| -> Result<(PathBuf, u32, u32, Vec<u8>), String> {
                let ff = media::ffmpeg().ok_or("Snapshots need ffmpeg")?;
                let mut c = crate::platform::command(ff);
                c.args(["-v", "error", "-nostdin", "-y"]).args(&input).args(["-ss", &format!("{at:.3}")]).arg("-i").arg(&path);
                c.args(["-map", &format!("0:v:{track}"), "-frames:v", "1"]);
                if !vf.is_empty() {
                    c.args(["-vf", &vf]);
                }
                if ext == "jpg" {
                    c.args(["-q:v", "2"]);
                }
                let st = c.arg(&out).status().map_err(|e| e.to_string())?;
                if !st.success() || !out.is_file() {
                    return Err("The snapshot couldn't be written".into());
                }
                if preview {
                    if let Ok((w, h, rgba)) = media::extract_frame(&out, 0.0, 320) {
                        return Ok((out, w, h, rgba));
                    }
                }
                Ok((out, 0, 0, Vec::new()))
            })();
            if let Ok(mut g) = s2.lock() {
                *g = Some(res);
            }
        });
        self.ui.rt.snap_job = Some(slot);
    }

    pub(super) fn snapshot_tick(&mut self, ctx: &egui::Context) {
        if let Some(slot) = &self.ui.rt.snap_job {
            let done = slot.lock().ok().and_then(|mut g| g.take());
            match done {
                Some(Ok((path, w, h, rgba))) => {
                    self.ui.rt.snap_job = None;
                    self.log(format!("Snapshot saved to {}", path.display()));
                    if w > 0 {
                        let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                        let tex = ctx.load_texture("snapshot-preview", img, egui::TextureOptions::LINEAR);
                        self.ui.rt.snap_preview = Some((tex, path, std::time::Instant::now() + Duration::from_secs(3)));
                    } else {
                        self.osd_for("Snapshot saved", 1.5);
                    }
                }
                Some(Err(e)) => {
                    self.ui.rt.snap_job = None;
                    self.log(e);
                }
                None => ctx.request_repaint_after(Duration::from_millis(100)),
            }
        }
        if let Some((_, _, until)) = &self.ui.rt.snap_preview {
            let now = std::time::Instant::now();
            if now >= *until {
                self.ui.rt.snap_preview = None;
            } else {
                ctx.request_repaint_after(*until - now);
            }
        }
    }

    /// The snapshot card in the corner of the video.
    pub(super) fn draw_snap_preview(&self, ui: &Ui, well: Rect) {
        let Some((tex, path, _)) = &self.ui.rt.snap_preview else { return };
        let size = tex.size_vec2();
        let w = 240.0;
        let h = w * size.y / size.x.max(1.0);
        // top-right, clear of the shortcut feedback in the top-left
        let card = Rect::from_min_size(pos2(well.right() - 20.0 - (w + 16.0), well.top() + 20.0), vec2(w + 16.0, h + 44.0));
        let p = ui.painter();
        p.rect_filled(card, CornerRadius::same(10), crate::design::alpha(crate::design::POPUP(), 242));
        let img = Rect::from_min_size(card.min + vec2(8.0, 8.0), vec2(w, h));
        p.image(tex.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        p.text(pos2(img.left(), img.bottom() + 18.0), Align2::LEFT_CENTER, format!("{} {name}", crate::i18n::tr("Saved")), crate::design::regular(13.0), crate::design::FG_A2());
    }
}

impl VelicApp {
    /// `VELIC_TEST="seek=20;rate=2;reverse;vis=3;set=audio.eq:B:1"` runs once
    /// after the first item starts (for automated checks).
    pub(super) fn test_hooks(&mut self, ctx: &egui::Context) {
        if self.ui.rt.test_done || self.current.is_none() || self.frames < 10 {
            return;
        }
        self.ui.rt.test_done = true;
        let Ok(spec) = std::env::var("VELIC_TEST") else { return };
        for step in spec.split(';') {
            let (k, v) = step.split_once('=').unwrap_or((step, ""));
            match k {
                "seek" => self.seek_to(Duration::from_secs_f64(v.parse().unwrap_or(0.0))),
                "rate" => self.set_rate(v.parse().unwrap_or(1.0)),
                "reverse" => self.set_reverse(true),
                "vis" => self.ui.side.st.visualizer = v.parse().unwrap_or(0),
                "eq" => {
                    self.ui.side.st.eq = v.parse().unwrap_or(0);
                    let before = super::side::SideState::default();
                    self.apply_side_pub(&before);
                }
                "snapshot" => self.snapshot(),
                "convert" => {
                    if let Some(src) = self.current.and_then(|i| self.playlist.get(i)).map(|i| i.path.clone()) {
                        self.convert_to(src, v.into());
                    }
                }
                "record" => self.toggle_record(),
                "mtab" => self.ui.lib.music_tab = v.parse().unwrap_or(0),
                "about" => self.show_about = true,
                "pip" => self.ui.sys.pip = true,
                "castloc" => {
                    // a renderer at a known description address (skips network discovery)
                    let r = super::stream::renderer_at(v);
                    eprintln!("RENDERER {r:?}");
                    if let Some(r) = r {
                        self.start_stream(Some(r));
                    }
                }
                "stopstream" => self.stop_stream(),
                "cast" => {
                    let found = super::stream::discover_renderers();
                    eprintln!("RENDERERS {:?}", found.iter().map(|r| r.name.clone()).collect::<Vec<_>>());
                    if let Some(r) = found.into_iter().find(|r| r.name == v || v.is_empty()) {
                        self.start_stream(Some(r));
                        if let Some(s) = &self.ui.st.streaming {
                            eprintln!("STREAM {}", s.url);
                        }
                    }
                }
                "devices" => {
                    for (name, path) in self.capture_rows() {
                        eprintln!("DEVICE {name} -> {}", path.display());
                    }
                }
                "move" => {
                    let n: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                    if n.len() == 4 {
                        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(n[0], n[1])));
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(n[2], n[3])));
                    }
                }
                "remote" => {
                    self.start_remote();
                    if let Some(u) = self.remote_url() {
                        eprintln!("REMOTE {u}");
                    }
                }
                "stream" => {
                    self.start_stream(None);
                    if let Some(s) = &self.ui.st.streaming {
                        eprintln!("STREAM {}", s.url);
                    }
                }
                "set" => {
                    let mut it = v.splitn(3, ':');
                    if let (Some(key), Some(t), Some(val)) = (it.next(), it.next(), it.next()) {
                        if let Some(key) = super::settings::static_key(key) {
                            self.ui.rt.test_settings = true;
                            let val = match t {
                                "B" => super::settings::Val::B(val == "1"),
                                "I" => super::settings::Val::I(val.parse().unwrap_or(0)),
                                "F" => super::settings::Val::F(val.parse().unwrap_or(0.0)),
                                _ => super::settings::Val::S(val.to_string()),
                            };
                            self.ui.settings.set(key, val);
                            self.apply_settings_pub(ctx, key);
                            eprintln!("TESTSET {key} -> {}", self.ui.settings.flag(key));
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// "2.39:1, 5:4" → [("2.39:1", 2.39), ("5:4", 1.25)]
pub fn parse_ratios(t: &str) -> Vec<(String, Option<f32>)> {
    t.split([',', ';', ' '])
        .filter_map(|r| {
            let r = r.trim();
            let (a, b) = r.split_once(':')?;
            let (a, b): (f32, f32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
            (a > 0.0 && b > 0.0).then(|| (r.to_string(), Some(a / b)))
        })
        .collect()
}

/// A "Now playing" system notification; false when this copy can't post one.
pub fn notify(title: &str, text: &str) -> bool {
    crate::notice::post("Velic", title, text)
}

/// Video codecs ffmpeg can encode (or decode), as "name — description".
pub fn codec_list(encoders: bool) -> Vec<String> {
    let Some(ff) = media::ffmpeg() else { return Vec::new() };
    let out = crate::platform::command(ff).args(["-hide_banner", if encoders { "-encoders" } else { "-decoders" }]).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let mut v = Vec::new();
    let mut started = false;
    for line in text.lines() {
        if line.trim_start().starts_with("------") {
            started = true;
            continue;
        }
        if !started {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(flags), Some(name)) = (parts.next(), parts.next()) else { continue };
        if flags.starts_with('V') {
            v.push(name.to_string());
        }
    }
    v
}

/// The chosen encoder/decoder name ("" = automatic).
pub fn codec_at(encoders: bool, idx: usize) -> String {
    if idx == 0 {
        return String::new();
    }
    codec_list(encoders).get(idx - 1).cloned().unwrap_or_default()
}

/// Settings › Playback › Preferred video quality for HLS streams: the best
/// variant of a master list that fits (1080p, 720p, 480p), and a message.
pub(super) fn pick_hls_variant(p: &std::path::Path, limit: u32) -> Option<(PathBuf, String)> {
    let url = p.to_string_lossy().to_string();
    if !url.split('?').next().unwrap_or("").ends_with(".m3u8") {
        return None;
    }
    let Ok(o) = media::curl().args(["-s", "-L", "-m", "6"]).arg(&url).output() else { return None };
    let text = String::from_utf8_lossy(&o.stdout).to_string();
    // separate audio renditions would be lost by opening one variant alone
    if text.lines().any(|l| l.starts_with("#EXT-X-MEDIA:") && l.contains("TYPE=AUDIO") && l.contains("URI=")) {
        return None;
    }
    let attr = |line: &str, key: &str| -> Option<String> {
        let i = line.find(&format!("{key}="))? + key.len() + 1;
        let rest = &line[i..];
        Some(if let Some(r) = rest.strip_prefix('"') { r.split('"').next()?.to_string() } else { rest.split(',').next()?.to_string() })
    };
    let mut variants: Vec<(u32, u64, String)> = Vec::new(); // height, bandwidth, uri
    let mut lines = text.lines().peekable();
    while let Some(l) = lines.next() {
        if let Some(info) = l.strip_prefix("#EXT-X-STREAM-INF:") {
            let h = attr(info, "RESOLUTION").and_then(|r| r.split('x').nth(1).and_then(|v| v.parse().ok())).unwrap_or(0);
            let bw = attr(info, "BANDWIDTH").and_then(|b| b.parse().ok()).unwrap_or(0);
            while let Some(next) = lines.peek() {
                if next.trim().is_empty() || next.starts_with('#') {
                    lines.next();
                    continue;
                }
                break;
            }
            if let Some(u) = lines.next() {
                variants.push((h, bw, u.trim().to_string()));
            }
        }
    }
    if variants.len() < 2 {
        return None;
    }
    let fits: Vec<&(u32, u64, String)> = variants.iter().filter(|v| v.0 <= limit).collect();
    let pick = if fits.is_empty() { variants.iter().min_by_key(|v| (v.0, v.1)) } else { fits.into_iter().max_by_key(|v| (v.0, v.1)) };
    let Some((h, _, uri)) = pick else { return None };
    let full = if uri.starts_with("http") {
        uri.clone()
    } else {
        let base = url.split('?').next().unwrap_or(&url);
        let dir = &base[..base.rfind('/').map_or(base.len(), |i| i + 1)];
        if let Some(abs) = uri.strip_prefix('/') {
            let origin_end = base.find("://").map(|i| i + 3).and_then(|i| base[i..].find('/').map(|j| i + j)).unwrap_or(base.len());
            format!("{}/{abs}", &base[..origin_end])
        } else {
            format!("{dir}{uri}")
        }
    };
    Some((PathBuf::from(full), format!("Stream quality: {}p of {} available", h, variants.len())))
}
