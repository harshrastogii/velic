//! Moving video: an ffmpeg process decodes frames (PPM over a pipe, so every
//! frame carries its own size) at a constant rate from a start position; the
//! app shows whichever frame is due on the audio clock.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;

pub struct Frame {
    pub pts: f64,
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct VideoOpts {
    /// picture filters, comma separated (applied before scaling)
    pub vf: String,
    /// `-map 0:v:N`
    pub track: Option<usize>,
    pub input_args: Vec<String>,
    /// largest decoded width
    pub max_w: u32,
    pub fps: f64,
    pub hwaccel: bool,
    pub threads: u32,
    /// "", "nonref" or "all"
    pub skip_loop_filter: String,
}

pub struct VideoDecoder {
    rx: Receiver<Frame>,
    next: Option<Frame>,
    pub decoded: Arc<AtomicU64>,
    pub dropped: u64,
    pub shown: u64,
}

const REVERSE_CHUNK: f64 = 1.0;

fn read_ppm(r: &mut impl BufRead) -> Option<(usize, usize, Vec<u8>)> {
    // "P6\n<w> <h>\n255\n" then w*h*3 bytes
    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    while tokens.len() < 4 {
        let mut b = [0u8; 1];
        r.read_exact(&mut b).ok()?;
        let c = b[0] as char;
        if c.is_ascii_whitespace() {
            if !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if tokens[0] != "P6" {
        return None;
    }
    let w: usize = tokens[1].parse().ok()?;
    let h: usize = tokens[2].parse().ok()?;
    let mut data = vec![0u8; w * h * 3];
    r.read_exact(&mut data).ok()?;
    Some((w, h, data))
}

impl VideoDecoder {
    /// Starts decoding `src` at `pos` seconds (backwards from `pos` when `reverse`).
    pub fn start(src: &Path, pos: f64, o: &VideoOpts, reverse: bool) -> Option<Self> {
        let ff = crate::media::ffmpeg()?;
        let (tx, rx) = sync_channel::<Frame>(if reverse { 64 } else { 8 });
        let decoded = Arc::new(AtomicU64::new(0));
        let dec2 = decoded.clone();
        let src: PathBuf = src.to_path_buf();
        let o = o.clone();
        let fps = o.fps.clamp(1.0, 60.0);
        std::thread::spawn(move || {
            let build = |from: f64, len: Option<f64>, rev: bool| -> Command {
                let mut c = crate::media::decoder_command(&ff);
                c.args(["-nostdin", "-v", "error"]);
                if o.hwaccel {
                    c.args(["-hwaccel", if crate::platform::MAC { "videotoolbox" } else { "auto" }]);
                }
                if !o.skip_loop_filter.is_empty() {
                    c.args(["-skip_loop_filter:v", &o.skip_loop_filter]);
                }
                if o.threads > 0 {
                    c.args(["-threads", &o.threads.to_string()]);
                }
                c.args(&o.input_args);
                if from > 0.0 {
                    c.args(["-ss", &format!("{from:.3}")]);
                }
                if let Some(l) = len {
                    c.args(["-t", &format!("{l:.3}")]);
                }
                let (pre, inp) = crate::media::input_for(&src, 'v');
                c.args(&pre);
                c.arg("-i").arg(inp);
                c.args(["-an", "-sn", "-map", &format!("0:v:{}?", o.track.unwrap_or(0))]);
                let max_w = if rev { o.max_w.min(854) } else { o.max_w }.max(64);
                let mut chain = vec!["scale=trunc(iw*sar/2)*2:ih".to_string(), "setsar=1".to_string()];
                if !o.vf.is_empty() {
                    chain.push(o.vf.clone());
                }
                chain.push(format!("scale='min({max_w},iw)':-2"));
                chain.push(format!("fps={fps:.4}"));
                if rev {
                    chain.push("reverse".into());
                }
                c.args(["-vf", &chain.join(",")]);
                c.args(["-f", "image2pipe", "-vcodec", "ppm", "-"]);
                // VELIC_DEBUG=1: decoder errors go to the cache folder (video-errors.log)
                let err = std::env::var_os("VELIC_DEBUG")
                    .and_then(|_| crate::media::cache_file("video-errors.log"))
                    .and_then(|f| std::fs::OpenOptions::new().create(true).append(true).open(f).ok())
                    .map(Stdio::from)
                    .unwrap_or_else(Stdio::null);
                c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(err);
                c
            };
            // returns false once the app no longer wants frames
            let run = |cmd: &mut Command, first_pts: f64, step: f64| -> bool {
                let Ok(mut child) = cmd.spawn() else { return true };
                let mut out = BufReader::with_capacity(1 << 20, child.stdout.take().expect("piped"));
                let mut n = 0u64;
                let mut alive = true;
                while let Some((w, h, rgb)) = read_ppm(&mut out) {
                    let pts = first_pts + step * n as f64;
                    n += 1;
                    dec2.fetch_add(1, Ordering::Relaxed);
                    if tx.send(Frame { pts, w, h, rgb }).is_err() {
                        alive = false;
                        break;
                    }
                }
                let _ = child.kill();
                let _ = child.wait();
                alive
            };
            if reverse {
                let mut end = pos;
                while end > 0.0 {
                    let begin = (end - REVERSE_CHUNK).max(0.0);
                    if !run(&mut build(begin, Some(end - begin), true), end - 1.0 / fps, -1.0 / fps) {
                        break;
                    }
                    end = begin;
                }
            } else {
                run(&mut build(pos, None, false), pos, 1.0 / fps);
            }
        });
        Some(Self { rx, next: None, decoded, dropped: 0, shown: 0 })
    }

    /// The newest frame due at clock `t` (older due frames are skipped).
    /// `reverse` flips the comparison; `max_drop` limits how many late frames
    /// may be thrown away in one call (0 = show every frame).
    pub fn take_due(&mut self, t: f64, reverse: bool, drop_late: bool) -> Option<Frame> {
        let due = |f: &Frame| if reverse { f.pts >= t - 0.005 } else { f.pts <= t + 0.005 };
        let mut best: Option<Frame> = None;
        loop {
            if self.next.is_none() {
                match self.rx.try_recv() {
                    Ok(f) => self.next = Some(f),
                    Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
                }
            }
            match self.next.take() {
                Some(f) if due(&f) => {
                    if best.is_some() {
                        self.dropped += 1;
                    }
                    best = Some(f);
                    if !drop_late {
                        break;
                    }
                }
                Some(f) => {
                    self.next = Some(f);
                    break;
                }
                None => break,
            }
        }
        if best.is_some() {
            self.shown += 1;
        }
        best
    }

    /// Seconds until the next decoded frame is due (for repaint scheduling).
    pub fn next_pts(&self) -> Option<f64> {
        self.next.as_ref().map(|f| f.pts)
    }

}
