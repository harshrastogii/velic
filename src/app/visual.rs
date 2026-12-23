//! Audio visualizers drawn from the samples the engine just played:
//! spectrum bars, a "spectometer" with peak caps, an oscilloscope, a
//! rolling waveform and a VU meter.

use super::*;
use crate::design::{self as d, *};

#[derive(Default)]
pub struct VisState {
    /// smoothed band levels and their falling peaks
    pub bands: Vec<f32>,
    pub peaks: Vec<f32>,
    /// rolling loudness history (waveform visualizer)
    pub history: std::collections::VecDeque<f32>,
    /// the sound around the clock, when libmpv plays
    ahead: Ahead,
}

/// What libmpv is playing, decoded a second time in pieces of 20 seconds:
/// libmpv keeps the samples it plays to itself.
#[derive(Default)]
struct Ahead {
    of: Option<(PathBuf, usize)>,
    /// (second it starts at, samples)
    pieces: std::collections::VecDeque<(f64, Vec<f32>)>,
    job: Option<(f64, Arc<Mutex<Option<Vec<f32>>>>)>,
}

const PIECE: f64 = 20.0;

impl Ahead {
    /// The 2048 samples that lead up to `at`.
    fn samples(&mut self, path: &std::path::Path, track: usize, at: f64) -> Vec<f32> {
        if self.of.as_ref().is_none_or(|(p, t)| p != path || *t != track) {
            *self = Self { of: Some((path.to_path_buf(), track)), ..Default::default() };
        }
        if let Some((from, slot)) = &self.job {
            let done = slot.lock().ok().and_then(|mut g| g.take());
            if let Some(v) = done {
                self.pieces.push_back((*from, v));
                while self.pieces.len() > 3 {
                    self.pieces.pop_front();
                }
                self.job = None;
            }
        }
        // the piece for now, or the one for soon
        for t in [at, at + PIECE / 2.0] {
            let from = (t / PIECE).floor() * PIECE;
            if self.job.is_none() && !self.pieces.iter().any(|p| p.0 == from) {
                let slot = Arc::new(Mutex::new(None));
                let (s2, path) = (slot.clone(), path.to_path_buf());
                std::thread::spawn(move || {
                    let v = decode_piece(&path, track, from);
                    if let Ok(mut g) = s2.lock() {
                        *g = Some(v);
                    }
                });
                self.job = Some((from, slot));
            }
        }
        let from = (at / PIECE).floor() * PIECE;
        let Some((_, v)) = self.pieces.iter().find(|p| p.0 == from) else { return Vec::new() };
        let end = (((at - from) * crate::audio::RATE as f64) as usize).min(v.len());
        v[end.saturating_sub(2048)..end].to_vec()
    }
}

fn decode_piece(path: &std::path::Path, track: usize, from: f64) -> Vec<f32> {
    let Some(ff) = media::ffmpeg() else { return Vec::new() };
    let out = crate::platform::command(ff)
        .args(["-v", "error", "-nostdin", "-ss", &from.to_string(), "-t", &PIECE.to_string(), "-i"])
        .arg(path)
        .args(["-map", &format!("0:a:{track}"), "-ac", "1", "-ar", &crate::audio::RATE.to_string(), "-f", "f32le", "-"])
        .output();
    out.map(|o| o.stdout.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()).unwrap_or_default()
}

/// Level of one frequency in `x` (48 kHz), Goertzel.
fn goertzel(x: &[f32], freq: f32) -> f32 {
    let w = 2.0 * std::f32::consts::PI * freq / crate::audio::RATE as f32;
    let c = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    let n = x.len() as f32;
    for (i, v) in x.iter().enumerate() {
        // Hann window
        let win = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n).cos();
        let s0 = v * win + c * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let p = s1 * s1 + s2 * s2 - c * s1 * s2;
    (p.max(0.0).sqrt() / n * 4.0).max(1e-6)
}

impl VelicApp {
    /// 0 none, 1 spectometer, 2 scope, 3 spectrum, 4 waveform, 5 VU meter.
    pub(super) fn visualizer_kind(&self) -> usize {
        let side = self.ui.side.st.visualizer;
        if side > 0 {
            return side;
        }
        match self.ui.settings.index("audio.visualizer") {
            1 => 3,
            2 => 2,
            3 => 5,
            _ => 0,
        }
    }

    pub(super) fn draw_visualizer(&mut self, ui: &Ui, rect: Rect) {
        let kind = self.visualizer_kind();
        if kind == 0 {
            return;
        }
        let samples: Vec<f32> = if self.mpv().is_some() {
            let src = self.play_source();
            if media::is_url(&src) {
                Vec::new() // a second connection to the server isn't worth it
            } else {
                let (track, at) = (self.audio_track.unwrap_or(0), self.position.as_secs_f64());
                self.ui.vis.ahead.samples(&src, track, at)
            }
        } else {
            self.engine.as_ref().and_then(|e| e.tap.lock().ok().map(|t| t.clone())).unwrap_or_default()
        };
        let playing = self.playing;
        let vis = &mut self.ui.vis;
        let p = ui.painter();
        let acc = accent();
        let dim = Color32::from_rgba_unmultiplied(acc.r(), acc.g(), acc.b(), 90);
        match kind {
            1 | 3 => {
                let n = if kind == 1 { 64 } else { 24 };
                if vis.bands.len() != n {
                    vis.bands = vec![0.0; n];
                    vis.peaks = vec![0.0; n];
                }
                let x: &[f32] = if samples.len() >= 1024 { &samples[samples.len() - 1024..] } else { &samples };
                for b in 0..n {
                    let f = 40.0 * (16000.0f32 / 40.0).powf(b as f32 / (n - 1) as f32);
                    let lvl = if x.len() >= 256 && playing { ((20.0 * goertzel(x, f).log10() + 60.0) / 60.0).clamp(0.0, 1.0) } else { 0.0 };
                    vis.bands[b] = if lvl > vis.bands[b] { lvl } else { vis.bands[b] * 0.85 + lvl * 0.15 };
                    vis.peaks[b] = if vis.bands[b] > vis.peaks[b] { vis.bands[b] } else { (vis.peaks[b] - 0.01).max(0.0) };
                }
                let gap = if kind == 1 { 2.0 } else { 6.0 };
                let bw = (rect.width() - gap * (n as f32 - 1.0)) / n as f32;
                for b in 0..n {
                    let x0 = rect.left() + b as f32 * (bw + gap);
                    let h = rect.height() * vis.bands[b];
                    p.rect_filled(Rect::from_min_max(pos2(x0, rect.bottom() - h), pos2(x0 + bw, rect.bottom())), CornerRadius::same(2), acc);
                    if kind == 1 {
                        let py = rect.bottom() - rect.height() * vis.peaks[b];
                        p.rect_filled(Rect::from_min_max(pos2(x0, py - 2.0), pos2(x0 + bw, py)), CornerRadius::ZERO, FG_1());
                    }
                }
            }
            2 => {
                let x: &[f32] = if samples.len() >= 1024 { &samples[samples.len() - 1024..] } else { &samples };
                if x.len() > 2 {
                    let pts: Vec<egui::Pos2> = x.iter().enumerate().map(|(i, v)| pos2(rect.left() + rect.width() * i as f32 / (x.len() - 1) as f32, rect.center().y - v.clamp(-1.0, 1.0) * rect.height() * 0.48)).collect();
                    p.add(egui::Shape::line(pts, Stroke::new(2.0_f32, acc)));
                } else {
                    p.hline(rect.x_range(), rect.center().y, Stroke::new(2.0_f32, dim));
                }
            }
            4 => {
                let rms = if samples.is_empty() || !playing { 0.0 } else { (samples.iter().rev().take(1024).map(|v| v * v).sum::<f32>() / 1024.0).sqrt() };
                vis.history.push_back((rms * 3.0).min(1.0));
                while vis.history.len() > 200 {
                    vis.history.pop_front();
                }
                let n = vis.history.len().max(1);
                let step = rect.width() / 200.0;
                for (i, v) in vis.history.iter().enumerate() {
                    let x = rect.right() - (n - i) as f32 * step;
                    let h = rect.height() * v * 0.95;
                    p.vline(x, (rect.center().y - h / 2.0)..=(rect.center().y + h / 2.0), Stroke::new((step - 1.0).max(1.0), acc));
                }
            }
            _ => {
                // VU meter
                let rms = if samples.is_empty() || !playing { 0.0 } else { (samples.iter().rev().take(2048).map(|v| v * v).sum::<f32>() / 2048.0).sqrt() };
                let db = (20.0 * rms.max(1e-5).log10()).clamp(-60.0, 0.0);
                let lvl = (db + 60.0) / 60.0;
                for k in 0..2 {
                    let row = Rect::from_min_size(pos2(rect.left(), rect.center().y - 26.0 + k as f32 * 32.0), vec2(rect.width(), 20.0));
                    p.rect_filled(row, CornerRadius::same(4), BG_B2());
                    let segs = 40;
                    let sw = row.width() / segs as f32;
                    for sgm in 0..((lvl * segs as f32) as usize) {
                        let f = sgm as f32 / segs as f32;
                        let c = if f > 0.9 { Color32::from_rgb(0xd3, 0x37, 0x18) } else if f > 0.75 { Color32::from_rgb(0xe8, 0xc0, 0x30) } else { acc };
                        p.rect_filled(Rect::from_min_size(pos2(row.left() + sgm as f32 * sw + 1.0, row.top() + 2.0), vec2(sw - 2.0, 16.0)), CornerRadius::same(1), c);
                    }
                }
                p.text(pos2(rect.left(), rect.center().y + 34.0), Align2::LEFT_TOP, crate::i18n::trs(format!("{db:.0} dB")), d::regular(12.0), FG_A3());
            }
        }
        if playing {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
    }
}
