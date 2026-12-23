//! Audio output. With ffmpeg present every file or stream is decoded by an
//! ffmpeg process (`-f f32le`, 48 kHz stereo) whose filter chain carries the
//! speed (`atempo`, so the pitch stays), the equalizer and effects, the audio
//! track and reverse playback; rodio plays the samples and the samples played
//! are the clock. Media without sound run on a wall clock. Without ffmpeg,
//! rodio decodes plain audio files itself.

use crate::mpv::Mpv;
use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const RATE: u32 = 48_000;
const CH: u16 = 2;
/// seconds of audio decoded per step when playing backwards
const REVERSE_CHUNK: f64 = 3.0;

/// What ffmpeg does to the sound (rebuilt by the app from the settings).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Pipeline {
    /// effect filters (equalizer, compressor …), comma separated
    pub af: String,
    /// `-map 0:a:N`
    pub track: Option<usize>,
    /// extra input options (proxy, timeouts, user options)
    pub input_args: Vec<String>,
    /// an external audio file played instead of the media's own sound
    pub external: Option<PathBuf>,
    /// output channels (2, 6 or 8)
    pub channels: u16,
}

/// `atempo` steps for a speed (each step must stay within 0.5 … 2).
pub fn tempo_chain(speed: f32) -> String {
    let mut s = speed as f64;
    if (s - 1.0).abs() < 0.001 || s <= 0.0 {
        return String::new();
    }
    let mut parts = Vec::new();
    while s > 2.0 {
        parts.push("atempo=2.0".to_string());
        s /= 2.0;
    }
    while s < 0.5 {
        parts.push("atempo=0.5".to_string());
        s /= 0.5;
    }
    parts.push(format!("atempo={s:.5}"));
    parts.join(",")
}

/// Samples coming from the ffmpeg reader thread.
struct PipeSource {
    rx: Receiver<Vec<f32>>,
    buf: Vec<f32>,
    idx: usize,
    consumed: Arc<AtomicU64>,
    eof: Arc<AtomicBool>,
    tap: Arc<Mutex<Vec<f32>>>,
    ch: u16,
}

impl Iterator for PipeSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.idx >= self.buf.len() {
            match self.rx.try_recv() {
                Ok(v) => {
                    if let Ok(mut t) = self.tap.lock() {
                        let ch = self.ch as usize;
                        t.extend(v.chunks(ch).map(|c| (c[0] + c.get(1).copied().unwrap_or(c[0])) * 0.5));
                        let n = t.len();
                        if n > 4096 {
                            t.drain(..n - 4096);
                        }
                    }
                    self.buf = v;
                    self.idx = 0;
                }
                // not decoded yet: play silence without moving the clock
                Err(TryRecvError::Empty) => return Some(0.0),
                Err(TryRecvError::Disconnected) => {
                    self.eof.store(true, Ordering::Relaxed);
                    return None;
                }
            }
        }
        let s = self.buf[self.idx];
        self.idx += 1;
        if self.idx % self.ch as usize == 0 {
            self.consumed.fetch_add(1, Ordering::Relaxed);
        }
        Some(s)
    }
}

impl Source for PipeSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        self.ch
    }
    fn sample_rate(&self) -> u32 {
        RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// Runs ffmpeg and sends its samples in ~40 ms chunks until the receiver goes away.
fn pump(mut cmd: Command, tx: &std::sync::mpsc::SyncSender<Vec<f32>>, ch: usize) -> bool {
    let Ok(mut child) = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return false };
    let mut out = child.stdout.take().expect("piped");
    let mut bytes = vec![0u8; 16 * 1024];
    let mut carry: Vec<u8> = Vec::new();
    let mut alive = true;
    loop {
        match out.read(&mut bytes) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                carry.extend_from_slice(&bytes[..n]);
                let whole = carry.len() / (4 * ch) * (4 * ch); // whole frames
                if whole == 0 {
                    continue;
                }
                let v: Vec<f32> = carry[..whole].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
                carry.drain(..whole);
                if tx.send(v).is_err() {
                    alive = false;
                    break;
                }
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    alive
}

pub struct AudioEngine {
    /// the libmpv player, when the library is there
    mpv: Option<Rc<Mpv>>,
    /// the loaded file plays on it (else on the ffmpeg pipelines below)
    on_mpv: bool,
    /// None on a computer with no sound output: everything plays silently
    out: Option<(OutputStream, OutputStreamHandle)>,
    sink: Option<Sink>,
    loaded: Option<PathBuf>,
    volume: f32,
    speed: f32,
    paused: bool,
    reverse: bool,
    pipe: Pipeline,
    has_audio: bool,
    native: bool,
    duration: Option<f64>,
    /// source position where the current decode started
    start: f64,
    consumed: Arc<AtomicU64>,
    eof: Arc<AtomicBool>,
    /// wall clock for media without sound: (running since, position then)
    wall: (Option<Instant>, f64),
    /// the last ~4096 mono samples played (visualizer)
    pub tap: Arc<Mutex<Vec<f32>>>,
    device: String,
}

impl AudioEngine {
    pub fn new(mpv: Option<Rc<Mpv>>) -> Self {
        let mut e = Self::with_device("", mpv.is_none());
        e.mpv = mpv;
        e
    }

    /// The libmpv player while it plays the loaded file.
    pub fn mpv(&self) -> Option<&Rc<Mpv>> {
        self.mpv.as_ref().filter(|_| self.on_mpv)
    }

    /// The libmpv player, whatever plays now.
    pub fn any_mpv(&self) -> Option<&Rc<Mpv>> {
        self.mpv.as_ref()
    }

    pub fn has_mpv(&self) -> bool {
        self.mpv.is_some()
    }

    /// Hands `path` over to libmpv, paused; the caller loads it there.
    pub fn begin_mpv(&mut self, path: &Path) {
        self.stop();
        let Some(m) = &self.mpv else { return };
        m.set("pause", "yes");
        self.loaded = Some(path.to_path_buf());
        self.on_mpv = true;
        self.paused = true;
    }

    /// libmpv went on to `path` by itself: keep up, without touching the sound.
    pub fn adopt(&mut self, path: &Path) {
        self.loaded = Some(path.to_path_buf());
    }

    /// Opens a named output device ("" = system default).
    fn with_device(name: &str, open: bool) -> Self {
        Self {
            mpv: None,
            on_mpv: false,
            out: if open { open_output(name) } else { None },
            sink: None,
            loaded: None,
            volume: 1.0,
            speed: 1.0,
            paused: true,
            reverse: false,
            pipe: Pipeline::default(),
            has_audio: true,
            native: false,
            duration: None,
            start: 0.0,
            consumed: Arc::new(AtomicU64::new(0)),
            eof: Arc::new(AtomicBool::new(false)),
            wall: (None, 0.0),
            tap: Arc::new(Mutex::new(Vec::new())),
            device: name.to_string(),
        }
    }

    /// Names of the output devices.
    pub fn devices() -> Vec<String> {
        let host = rodio::cpal::default_host();
        host.output_devices().map(|it| it.filter_map(|d| d.name().ok()).collect()).unwrap_or_default()
    }

    pub fn device(&self) -> &str {
        &self.device
    }

    /// Moves playback to another output device, keeping the position.
    pub fn set_device(&mut self, name: &str) -> bool {
        if name == self.device {
            return true;
        }
        if let Some(m) = &self.mpv {
            m.set_device(name);
            self.device = name.to_string();
            if self.on_mpv || self.loaded.is_none() {
                self.out = None; // opened again when the ffmpeg pipeline needs it
                return true;
            }
        }
        let Some(out) = open_output(name) else { return false };
        let pos = self.position_secs();
        self.out = Some(out);
        self.device = name.to_string();
        if self.loaded.is_some() {
            self.start_at(pos);
        }
        true
    }

    /// Prepares `path` (paused at `at` seconds).
    pub fn load(&mut self, path: &Path, pipe: Pipeline, has_audio: bool, duration: Option<f64>, at: f64) -> Result<Option<Duration>, String> {
        self.stop();
        if self.out.is_none() {
            // headphones or speakers may have been plugged in since
            self.out = open_output(&self.device);
        }
        self.loaded = Some(path.to_path_buf());
        self.pipe = pipe;
        self.has_audio = has_audio || self.pipe.external.is_some();
        self.duration = duration;
        self.paused = true;
        self.reverse = false;
        self.native = crate::media::ffmpeg().is_none();
        if self.native {
            let file = File::open(path).map_err(|e| format!("Cannot open file: {e}"))?;
            let dec = Decoder::new(BufReader::new(file)).map_err(|e| format!("This format needs ffmpeg, which isn't installed: {e}"))?;
            self.duration = dec.total_duration().map(|d| d.as_secs_f64()).or(duration);
        }
        self.start_at(at);
        Ok(self.duration.map(Duration::from_secs_f64))
    }

    fn start_at(&mut self, pos: f64) {
        if let Some(s) = self.sink.take() {
            s.stop();
        }
        let pos = pos.max(0.0);
        self.start = pos;
        self.consumed = Arc::new(AtomicU64::new(0));
        self.eof = Arc::new(AtomicBool::new(false));
        self.wall = (if self.paused { None } else { Some(Instant::now()) }, pos);
        let Some(path) = self.loaded.clone() else { return };
        if self.silent() {
            return;
        }
        let Some(Ok(sink)) = self.out.as_ref().map(|(_, h)| Sink::try_new(h)) else { return };
        sink.set_volume(self.volume);
        sink.pause();
        if self.native {
            if let Ok(file) = File::open(&path) {
                if let Ok(dec) = Decoder::new(BufReader::new(file)) {
                    sink.append(dec);
                    sink.set_speed(self.speed);
                    if pos > 0.0 {
                        let _ = sink.try_seek(Duration::from_secs_f64(pos));
                    }
                }
            }
        } else {
            let (tx, rx) = sync_channel::<Vec<f32>>(24);
            let src = self.pipe.external.clone().unwrap_or(path);
            let pipe = self.pipe.clone();
            let speed = self.speed;
            let reverse = self.reverse;
            let ch = if matches!(self.pipe.channels, 6 | 8) { self.pipe.channels } else { CH };
            std::thread::spawn(move || {
                let build = |from: f64, len: Option<f64>, rev: bool| -> Command {
                    let mut c = crate::media::decoder_command(&crate::media::ffmpeg().unwrap_or_else(|| "ffmpeg".into()));
                    c.args(["-nostdin", "-v", "error"]);
                    c.args(&pipe.input_args);
                    if from > 0.0 {
                        c.args(["-ss", &format!("{from:.3}")]);
                    }
                    if let Some(l) = len {
                        c.args(["-t", &format!("{l:.3}")]);
                    }
                    let (pre, inp) = crate::media::input_for(&src, 'a');
                    c.args(&pre);
                    c.arg("-i").arg(inp);
                    c.arg("-vn");
                    if pipe.external.is_none() {
                        if let Some(t) = pipe.track {
                            c.args(["-map", &format!("0:a:{t}?")]);
                        }
                    }
                    let mut chain: Vec<String> = Vec::new();
                    if rev {
                        chain.push("areverse".into());
                    }
                    if !pipe.af.is_empty() {
                        chain.push(pipe.af.clone());
                    }
                    let t = tempo_chain(speed);
                    if !t.is_empty() {
                        chain.push(t);
                    }
                    if !chain.is_empty() {
                        c.args(["-af", &chain.join(",")]);
                    }
                    c.args(["-f", "f32le", "-ac", &ch.to_string(), "-ar", &RATE.to_string(), "-"]);
                    c
                };
                if reverse {
                    let mut end = pos;
                    while end > 0.0 {
                        let begin = (end - REVERSE_CHUNK).max(0.0);
                        if !pump(build(begin, Some(end - begin), true), &tx, ch as usize) {
                            break;
                        }
                        end = begin;
                    }
                } else {
                    pump(build(pos, None, false), &tx, ch as usize);
                }
            });
            sink.append(PipeSource {
                rx,
                buf: Vec::new(),
                idx: 0,
                consumed: self.consumed.clone(),
                eof: self.eof.clone(),
                tap: self.tap.clone(),
                ch,
            });
        }
        if !self.paused {
            sink.play();
        }
        self.sink = Some(sink);
    }

    /// Restarts decoding at the current position (after a filter change).
    pub fn restart(&mut self) {
        if self.loaded.is_some() {
            let pos = self.position_secs();
            self.start_at(pos);
        }
    }

    pub fn set_pipeline(&mut self, pipe: Pipeline) {
        if !self.on_mpv && pipe != self.pipe {
            let had_ext = self.pipe.external.is_some();
            self.pipe = pipe;
            if had_ext != self.pipe.external.is_some() && self.pipe.external.is_some() {
                self.has_audio = true;
            }
            self.restart();
        }
    }

    pub fn set_reverse(&mut self, on: bool) {
        if on != self.reverse && !self.native {
            let pos = self.position_secs();
            self.reverse = on;
            self.start_at(pos);
        }
    }

    pub fn reverse(&self) -> bool {
        self.reverse
    }

    pub fn loaded(&self) -> Option<&Path> {
        self.loaded.as_deref()
    }

    pub fn play(&mut self) {
        if let Some(m) = self.mpv() {
            m.set("pause", "no");
        }
        if let Some(s) = &self.sink {
            s.play();
        }
        if self.paused {
            self.wall = (Some(Instant::now()), self.wall.1);
        }
        self.paused = false;
    }

    pub fn pause(&mut self) {
        if let Some(m) = self.mpv() {
            m.set("pause", "yes");
        }
        if !self.paused {
            let p = self.wall_pos();
            self.wall = (None, p);
        }
        if let Some(s) = &self.sink {
            s.pause();
        }
        self.paused = true;
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn stop(&mut self) {
        if let Some(m) = self.mpv() {
            m.stop();
        }
        self.on_mpv = false;
        if let Some(s) = self.sink.take() {
            s.stop();
        }
        self.loaded = None;
        self.paused = true;
        self.reverse = false;
        self.wall = (None, 0.0);
        // a stopped player shows 0:00, not where it was
        self.start = 0.0;
        self.consumed.store(0, Ordering::Relaxed);
        if let Ok(mut t) = self.tap.lock() {
            t.clear();
        }
    }

    pub fn seek(&mut self, pos: Duration) -> bool {
        if self.loaded.is_none() {
            return false;
        }
        if let Some(m) = self.mpv() {
            m.seek(pos.as_secs_f64(), true);
            return true;
        }
        if self.native && !self.silent() {
            if let Some(s) = &self.sink {
                return s.try_seek(pos).is_ok();
            }
            return false;
        }
        self.start_at(pos.as_secs_f64());
        true
    }

    /// Nothing to hear: no sound in the file, or no sound output here.
    fn silent(&self) -> bool {
        !self.has_audio || self.out.is_none()
    }

    fn wall_pos(&self) -> f64 {
        let (since, base) = self.wall;
        let run = since.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0) * self.speed as f64;
        if self.reverse {
            (base - run).max(0.0)
        } else {
            base + run
        }
    }

    pub fn position_secs(&self) -> f64 {
        if let Some(m) = self.mpv() {
            return m.position((!self.paused).then_some(self.speed));
        }
        if self.silent() {
            let p = self.wall_pos();
            return match self.duration {
                Some(d) => p.min(d),
                None => p,
            };
        }
        if self.native {
            return self.sink.as_ref().map(|s| s.get_pos().as_secs_f64()).unwrap_or(self.start);
        }
        let played = self.consumed.load(Ordering::Relaxed) as f64 / RATE as f64 * self.speed as f64;
        if self.reverse {
            (self.start - played).max(0.0)
        } else {
            self.start + played
        }
    }

    pub fn position(&self) -> Duration {
        Duration::from_secs_f64(self.position_secs().max(0.0))
    }

    pub fn is_finished(&self) -> bool {
        if self.loaded.is_none() {
            return true;
        }
        if let Some(m) = self.mpv() {
            return m.finished();
        }
        if self.silent() {
            return if self.reverse {
                self.wall_pos() <= 0.0
            } else {
                self.duration.is_some_and(|d| self.wall_pos() >= d)
            };
        }
        match &self.sink {
            Some(s) => {
                if self.native {
                    s.empty()
                } else {
                    self.eof.load(Ordering::Relaxed) && s.empty()
                }
            }
            None => true,
        }
    }

    pub fn set_volume(&mut self, v: f32) {
        self.volume = v;
        if let Some(m) = &self.mpv {
            m.set("volume", crate::mpv::volume(v));
        }
        if let Some(s) = &self.sink {
            s.set_volume(v);
        }
    }

    pub fn set_speed(&mut self, v: f32) {
        if (v - self.speed).abs() < 0.0001 {
            return;
        }
        if let Some(m) = &self.mpv {
            m.set("speed", v);
            if self.on_mpv {
                self.speed = v;
                return;
            }
        }
        if self.native && !self.silent() {
            self.speed = v;
            if let Some(s) = &self.sink {
                s.set_speed(v);
            }
            return;
        }
        let pos = self.position_secs();
        if !self.paused {
            self.wall = (Some(Instant::now()), self.wall_pos());
        }
        self.speed = v;
        if self.loaded.is_some() && !self.silent() {
            self.start_at(pos);
        } else {
            self.wall = (self.wall.0.map(|_| Instant::now()), pos);
        }
    }

}

fn open_output(name: &str) -> Option<(OutputStream, OutputStreamHandle)> {
    if std::env::var_os("VELIC_NO_SOUND").is_some() {
        return None; // for tests: behave like a computer without speakers
    }
    if !name.is_empty() {
        let host = rodio::cpal::default_host();
        if let Ok(mut devs) = host.output_devices() {
            if let Some(d) = devs.find(|d| d.name().ok().as_deref() == Some(name)) {
                if let Ok(s) = OutputStream::try_from_device(&d) {
                    return Some(s);
                }
            }
        }
    }
    OutputStream::try_default().ok()
}
