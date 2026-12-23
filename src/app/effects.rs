//! Effect settings groups from Figma ("Audio - Equalizer", "Audio -
//! Compressor Settings", "Audio - Spatializer Settings", "Audio - Stereo
//! Widener", "Video - Essential", "Video - Crop", "Video - Colors"): a
//! 360-pt component that is either a 48-pt B2 "Expand Settings" button or a
//! BG/A3 panel headed "Collapse Settings" with its controls.

use super::*;
use crate::design::{self as d, *};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui, Vec2};
use std::collections::{HashMap, HashSet};

pub const GROUP_W: f32 = 360.0;

pub const EQUALIZER: u8 = 0;
pub const SPATIALIZER: u8 = 1;
pub const STEREO: u8 = 2;
pub const COMPRESSOR: u8 = 3;
pub const ESSENTIAL: u8 = 4;
pub const CROP: u8 = 5;
pub const COLORS: u8 = 6;

#[derive(Clone, Copy, PartialEq)]
enum Unit {
    Num,
    Ms,
    Db,
    Ratio,
    Pct,
    Hidden,
}

#[derive(Clone, Copy)]
struct S {
    id: &'static str,
    label: &'static str,
    min: f32,
    max: f32,
    def: f32,
    ticks: u8,
    unit: Unit,
}

const fn s(id: &'static str, label: &'static str, min: f32, max: f32, def: f32, ticks: u8, unit: Unit) -> S {
    S { id, label, min, max, def, ticks, unit }
}

const COMPRESSOR_S: [S; 7] = [
    s("comp.rms", "RMS / Peak", 0.0, 1.0, 0.2, 0, Unit::Num),
    s("comp.attack", "Attack", 1.5, 400.0, 25.0, 0, Unit::Ms),
    s("comp.release", "Release", 2.0, 800.0, 100.0, 0, Unit::Ms),
    s("comp.threshold", "Threshold", -30.0, 0.0, -11.0, 0, Unit::Db),
    s("comp.ratio", "Ratio", 1.0, 20.0, 4.0, 0, Unit::Ratio),
    s("comp.knee", "Knee Radius", 1.0, 10.0, 5.0, 0, Unit::Db),
    s("comp.makeup", "Makeup Gain", 0.0, 24.0, 7.0, 0, Unit::Db),
];

const SPATIALIZER_S: [S; 5] = [
    s("spat.size", "Size", 0.0, 11.0, 8.0, 11, Unit::Num),
    s("spat.width", "Width", 0.0, 10.0, 10.0, 10, Unit::Num),
    s("spat.wet", "Wet", 0.0, 10.0, 4.0, 10, Unit::Num),
    s("spat.dry", "Dry", 0.0, 10.0, 5.0, 10, Unit::Num),
    s("spat.damp", "Damp", 0.0, 10.0, 5.0, 10, Unit::Num),
];

const STEREO_S: [S; 4] = [
    s("stereo.delay", "Delay Time", 1.0, 80.0, 20.0, 0, Unit::Ms),
    s("stereo.feedback", "Feedback Gain", 0.0, 0.9, 0.2, 9, Unit::Pct),
    s("stereo.crossfeed", "Crossfeed", 0.0, 0.8, 0.3, 8, Unit::Pct),
    s("stereo.dry", "Dry Mix", 0.0, 1.0, 0.8, 10, Unit::Pct),
];

/// The first five are the Picture settings (video.*), kept in sync.
const ESSENTIAL_S: [S; 8] = [
    s("video.hue", "Hue", -180.0, 180.0, 0.0, 0, Unit::Hidden),
    s("video.brightness", "Brightness", 0.0, 2.0, 1.0, 0, Unit::Hidden),
    s("video.contrast", "Contrast", 0.0, 2.0, 1.0, 0, Unit::Hidden),
    s("video.saturation", "Saturation", 0.0, 3.0, 1.0, 3, Unit::Hidden),
    s("video.gamma", "Gamma", 0.01, 10.0, 1.0, 10, Unit::Hidden),
    s("vfx.sharpen", "Sharpen Sigma", 0.0, 2.0, 0.0, 4, Unit::Hidden),
    s("vfx.banding", "Banding Removal Radius", 1.0, 64.0, 28.0, 7, Unit::Hidden),
    s("vfx.grain", "Film Grain Variance", 0.0, 10.0, 2.0, 10, Unit::Hidden),
];

const EQ_PREAMP: S = s("eq.preamp", "Preamp", -20.0, 20.0, 12.0, 0, Unit::Db);
const EQ_BANDS: [S; 10] = [
    s("eq.60", "60 Hz", -20.0, 20.0, 0.0, 0, Unit::Db),
    s("eq.170", "170 Hz", -20.0, 20.0, 0.0, 0, Unit::Db),
    s("eq.310", "310 Hz", -20.0, 20.0, 0.0, 0, Unit::Db),
    s("eq.600", "600 Hz", -20.0, 20.0, 0.0, 0, Unit::Db),
    s("eq.1k", "1 KHz", -20.0, 20.0, 0.0, 0, Unit::Db),
    s("eq.3k", "3 KHz", -20.0, 20.0, 0.0, 0, Unit::Db),
    s("eq.6k", "6 KHz", -20.0, 20.0, 0.0, 0, Unit::Db),
    s("eq.12k", "12 KHz", -20.0, 20.0, 0.0, 0, Unit::Db),
    s("eq.14k", "14 KHz", -20.0, 20.0, 0.0, 0, Unit::Db),
    s("eq.16k", "16 KHz", -20.0, 20.0, 0.0, 0, Unit::Db),
];

const COLOR_SAT: S = s("color.saturation", "Saturation", 0.0, 255.0, 50.0, 0, Unit::Hidden);
const COLOR_SIM: S = s("color.similarity", "Similarity", 0.0, 255.0, 50.0, 0, Unit::Hidden);
const SEPIA: S = s("color.sepia", "Sepia Intensity", 0.0, 255.0, 90.0, 3, Unit::Hidden);

/// EQ presets (dB for the ten bands, then the preamp; source in THIRD_PARTY.md).
const PRESETS: [[f32; 11]; 18] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 12.0],
    [-1.1, -1.1, -1.1, -1.1, -1.1, -1.1, -7.2, -7.2, -7.2, -9.6, 12.0],
    [-1.1, -1.1, 8.0, 5.6, 5.6, 5.6, 3.2, -1.1, -1.1, -1.1, 6.0],
    [9.6, 7.2, 2.4, -1.1, -1.1, -5.6, -7.2, -7.2, -1.1, -1.1, 5.0],
    [-8.0, 9.6, 9.6, 5.6, 1.6, -4.0, -8.0, -10.3, -11.1, -11.1, 5.0],
    [7.2, 5.6, -1.1, -7.2, -4.8, 1.6, 8.0, 11.2, 12.0, 12.0, 4.0],
    [-9.6, -9.6, -9.6, -4.0, 2.4, 11.2, 16.0, 16.0, 16.0, 16.8, 3.0],
    [4.8, 11.2, 5.6, -3.2, -2.4, 1.6, 4.8, 9.6, 12.8, 14.4, 4.0],
    [10.3, 10.3, 5.6, 5.6, -1.1, -4.8, -4.8, -4.8, -1.1, -1.1, 5.0],
    [-4.8, -1.1, 4.0, 5.6, 5.6, 5.6, 4.0, 2.4, 2.4, 2.4, 7.0],
    [7.2, 7.2, -1.1, -1.1, -1.1, -1.1, -1.1, -1.1, 7.2, 7.2, 6.0],
    [-1.6, 4.8, 7.2, 8.0, 5.6, -1.1, -2.4, -2.4, -1.6, -1.6, 6.0],
    [-1.1, -1.1, -1.1, -5.6, -1.1, 6.4, 6.4, -1.1, -1.1, -1.1, 8.0],
    [8.0, 4.8, -5.6, -8.0, -3.2, 4.0, 8.8, 11.2, 11.2, 11.2, 5.0],
    [-2.4, -4.8, -4.0, -1.1, 4.0, 5.6, 8.8, 9.6, 11.2, 9.6, 6.0],
    [4.8, 1.6, -1.1, -2.4, -1.1, 4.0, 8.0, 9.6, 11.2, 12.0, 5.0],
    [4.0, 4.0, 2.4, -1.1, -4.0, -5.6, -3.2, -1.1, 2.4, 8.8, 6.0],
    [8.0, 5.6, -1.1, -5.6, -4.8, -1.1, 8.0, 9.6, 9.6, 8.8, 5.0],
];

pub struct FxState {
    pub vals: HashMap<&'static str, f32>,
    pub flags: HashSet<&'static str>,
    pub open: HashSet<u8>,
    pub hex: [String; 2],
    pub gradient: usize,
    pub crop: [String; 4],
    pub crop_link: [bool; 2],
}

impl Default for FxState {
    fn default() -> Self {
        Self {
            vals: HashMap::new(),
            flags: HashSet::new(),
            open: HashSet::new(),
            hex: ["#FF0000".into(), "#FF0000".into()],
            gradient: 0,
            crop: ["0".into(), "0".into(), "0".into(), "0".into()],
            crop_link: [false, false],
        }
    }
}

fn all_sliders() -> impl Iterator<Item = &'static S> {
    COMPRESSOR_S.iter().chain(SPATIALIZER_S.iter()).chain(STEREO_S.iter()).chain(ESSENTIAL_S.iter()).chain(EQ_BANDS.iter()).chain([&EQ_PREAMP, &COLOR_SAT, &COLOR_SIM, &SEPIA])
}

fn fmt(v: f32, unit: Unit) -> String {
    match unit {
        Unit::Num => format!("{v:.1}"),
        Unit::Ms => format!("{v:.1} ms"),
        Unit::Db => format!("{v:.1} dB"),
        Unit::Ratio => format!("{v:.1} : 1"),
        Unit::Pct => format!("{v:.1} %"),
        Unit::Hidden => String::new(),
    }
}

fn store() -> Option<PathBuf> {
    super::onboarding::store_dir().map(|d| d.join("effects.txt"))
}

impl FxState {
    pub fn load(&mut self) {
        let Some(text) = store().and_then(|f| std::fs::read_to_string(f).ok()) else { return };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            if let Some(sl) = all_sliders().find(|s| s.id == k) {
                if let Ok(f) = v.parse() {
                    self.vals.insert(sl.id, f);
                }
            }
            for f in FLAG_IDS {
                if f == k && v == "1" {
                    self.flags.insert(f);
                }
            }
            match k {
                "hex0" => self.hex[0] = v.to_string(),
                "hex1" => self.hex[1] = v.to_string(),
                "gradient" => self.gradient = v.parse().unwrap_or(0),
                _ => {}
            }
        }
    }

    pub fn save(&self) {
        let Some(f) = store() else { return };
        let mut out = String::new();
        let mut keys: Vec<_> = self.vals.iter().collect();
        keys.sort_by_key(|(k, _)| **k);
        for (k, v) in keys {
            out.push_str(&format!("{k}={v}\n"));
        }
        for f in FLAG_IDS {
            if self.flags.contains(f) {
                out.push_str(&format!("{f}=1\n"));
            }
        }
        out.push_str(&format!("hex0={}\nhex1={}\ngradient={}\n", self.hex[0], self.hex[1], self.gradient));
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(f, out);
    }
}

const FLAG_IDS: [&str; 7] = ["color.extract", "color.threshold", "color.negate", "color.posterize", "color.gradient", "color.gradient_color", "color.cartoon"];

/// Group height for the current state.
pub fn group_height(kind: u8, open: bool) -> f32 {
    if !open {
        return 48.0;
    }
    48.0 + 10.0
        + match kind {
            EQUALIZER => 90.0 * 11.0,
            SPATIALIZER => 76.0 * 5.0,
            STEREO => 76.0 * 4.0,
            COMPRESSOR => 76.0 * 7.0,
            ESSENTIAL => 76.0 * 8.0,
            CROP => 6.0 + 33.0 + 16.0 + 33.0 + 6.0,
            _ => 58.0 + 220.0 + 62.0 + 52.0 + 219.0 + 86.0,
        }
}

/// A 328-pt B2 track with an Accent Bright fill, optional ticks and an
/// 8×24 Accent Dim thumb; greyed (luminosity) when `enabled` is false.
fn fx_slider(ui: &mut Ui, track: Rect, id: &str, v: &mut f32, sl: &S, enabled: bool) -> bool {
    let resp = ui.interact(track.expand2(vec2(4.0, 4.0)), ui.id().with(("fx", id)), if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_filled(track, CornerRadius::same(6), BG_B2());
    let t = ((*v - sl.min) / (sl.max - sl.min)).clamp(0.0, 1.0);
    let inner = track.width() - 4.0;
    let x = track.left() + 2.0 + inner * t;
    let (fill, thumb) = if enabled { (accent_bg(), accent_dim()) } else { (BG_A4(), FG_A4()) }; // greyed, in either theme
    if x > track.left() + 2.5 {
        p.rect_filled(Rect::from_min_max(track.min + vec2(2.0, 2.0), pos2(x, track.bottom() - 2.0)), CornerRadius::same(4), fill);
    }
    if sl.ticks > 1 {
        for k in 1..sl.ticks {
            let tx = (track.left() + 4.0 + (track.width() - 8.0) * k as f32 / sl.ticks as f32).round() + 0.5;
            if (tx - x).abs() > 6.0 {
                p.vline(tx, (track.center().y - 3.0)..=(track.center().y + 3.0), Stroke::new(1.0_f32, Color32::from_white_alpha(22)));
            }
        }
    }
    p.rect_filled(Rect::from_center_size(pos2(x, track.center().y), vec2(8.0, 24.0)), CornerRadius::same(4), thumb);
    let mut changed = false;
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let nt = ((pos.x - track.left() - 2.0) / inner).clamp(0.0, 1.0);
            let nv = sl.min + (sl.max - sl.min) * nt;
            let nv = (nv * 100.0).round() / 100.0;
            if (nv - *v).abs() > f32::EPSILON {
                *v = nv;
                changed = true;
            }
        }
    }
    if resp.double_clicked() {
        *v = sl.def;
        changed = true;
    }
    changed
}

fn fx_toggle(ui: &mut Ui, rect: Rect, on: &mut bool) -> bool {
    // a child ui so the parent's cursor stays where the group allocated it
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    d::toggle(&mut child, on).changed()
}

impl VelicApp {
    fn fx_val(&self, sl: &S) -> f32 {
        if sl.id.starts_with("video.") {
            return self.ui.settings.number(sl.id);
        }
        self.ui.fx.vals.get(sl.id).copied().unwrap_or(sl.def)
    }

    fn fx_set(&mut self, ctx: &egui::Context, sl: &S, v: f32) {
        if sl.id.starts_with("video.") {
            self.ui.settings.set(sl.id, super::settings::Val::F(v));
            self.apply_settings_pub(ctx, sl.id);
        } else {
            self.ui.fx.vals.insert(sl.id, v);
        }
    }

    /// A settings row holding one effect group, right-aligned under its
    /// toggle.
    pub(super) fn fx_row(&mut self, ui: &mut Ui, kind: u8, w: f32) -> bool {
        let open = self.ui.fx.open.contains(&kind);
        let h = group_height(kind, open);
        let (row, _) = ui.allocate_exact_size(vec2(w, h + 10.0), Sense::hover());
        let g = Rect::from_min_size(pos2(row.right() - GROUP_W, row.top() + 5.0), vec2(GROUP_W, h));
        let head = Rect::from_min_size(g.min, vec2(GROUP_W, 48.0));
        let hresp = ui.interact(head, ui.id().with(("fx-head", kind)), Sense::click());
        let p = ui.painter();
        let label_c = if hresp.hovered() { FG_A2() } else { FG_A3() };
        if open {
            p.rect_filled(g, CornerRadius::same(6), BG_A3());
            p.text(pos2(g.left() + 16.0, head.center().y), Align2::LEFT_CENTER, crate::i18n::trs("Collapse Settings"), regular(14.0), label_c);
            d::icon(ui, Rect::from_min_size(pos2(g.right() - 10.0 - 24.0, head.center().y - 12.0), Vec2::splat(24.0)), "chevron-down", 24.0, FG_A2());
        } else {
            p.rect_filled(g, CornerRadius::same(6), BG_B2());
            p.text(pos2(g.left() + 16.0, head.center().y), Align2::LEFT_CENTER, crate::i18n::trs("Expand Settings"), regular(14.0), label_c);
            d::icon(ui, Rect::from_min_size(pos2(g.right() - 10.0 - 24.0, head.center().y - 12.0), Vec2::splat(24.0)), "chevron-right", 24.0, FG_A2());
        }
        if hresp.clicked() {
            if open {
                self.ui.fx.open.remove(&kind);
            } else {
                self.ui.fx.open.insert(kind);
            }
        }
        if !open {
            return false;
        }
        let ctx = ui.ctx().clone();
        let x = g.left() + 16.0;
        let cw = GROUP_W - 32.0;
        let mut y = head.bottom();
        let mut changed = false;
        match kind {
            EQUALIZER => {
                for sl in std::iter::once(&EQ_PREAMP).chain(EQ_BANDS.iter()) {
                    let mut v = self.fx_val(sl);
                    // label row: py10 around a 136×32 value field
                    ui.painter().text(pos2(x, y + 12.0 + 16.0), Align2::LEFT_CENTER, crate::i18n::trs(sl.label), regular(14.0), FG_A3());
                    let field = Rect::from_min_size(pos2(g.right() - 18.0 - 136.0, y + 12.0), vec2(136.0, 32.0));
                    ui.painter().rect_filled(field, CornerRadius::same(4), BG_B2());
                    ui.painter().text(pos2(field.left() + 12.0, field.center().y), Align2::LEFT_CENTER, crate::i18n::trs(fmt(v, sl.unit)), regular(12.0), FG_A2());
                    let fresp = ui.interact(field, ui.id().with(("fx-field", sl.id)), Sense::click());
                    let scroll = if fresp.hovered() { ui.input(|i| i.raw_scroll_delta.y) } else { 0.0 };
                    if scroll.abs() > 0.0 {
                        v = (v + scroll.signum() * 0.5).clamp(sl.min, sl.max);
                        changed = true;
                        self.fx_set(&ctx, sl, v);
                    }
                    let track = Rect::from_min_size(pos2(x, y + 51.0 + 5.0 + 4.0), vec2(cw, 16.0));
                    if fx_slider(ui, track, sl.id, &mut v, sl, true) {
                        self.fx_set(&ctx, sl, v);
                        changed = true;
                    }
                    y += 90.0;
                }
            }
            CROP => {
                let labels = ["Top", "Bottom", "Left", "Right"];
                for r in 0..2 {
                    let ry = y + 6.0 + r as f32 * 49.0;
                    for c in 0..2 {
                        let i = r * 2 + c;
                        let f = Rect::from_min_size(pos2(x + c as f32 * 149.0, ry), vec2(141.0, 33.0));
                        ui.painter().rect_filled(f, CornerRadius::same(6), BG_B2());
                        ui.painter().text(pos2(f.left() + 12.0, f.center().y), Align2::LEFT_CENTER, crate::i18n::trs(labels[i]), regular(14.0), FG_A3());
                        let vr = Rect::from_min_max(pos2(f.left() + 72.0, f.center().y - 9.0), pos2(f.right() - 30.0, f.center().y + 9.0));
                        let tw = d::text_width(ui, &self.ui.fx.crop[i], regular(14.0)).max(8.0);
                        ui.painter().text(pos2(vr.left() + tw + 4.0, f.center().y), Align2::LEFT_CENTER, crate::i18n::trs("px"), regular(14.0), FG_A3());
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(vr).layout(egui::Layout::left_to_right(egui::Align::Center)));
                        child.style_mut().visuals.extreme_bg_color = Color32::TRANSPARENT;
                        let mut text = self.ui.fx.crop[i].clone();
                        let resp = child.add(egui::TextEdit::singleline(&mut text).id(egui::Id::new(("crop", i))).frame(false).font(regular(14.0)).text_color(FG_A2()).desired_width(vr.width()).margin(egui::Margin::ZERO));
                        if resp.changed() {
                            let clean: String = text.chars().filter(|ch| ch.is_ascii_digit()).take(5).collect();
                            self.ui.fx.crop[i] = clean.clone();
                            // a linked pair follows: top ↔ bottom, left ↔ right
                            if self.ui.fx.crop_link[r] {
                                self.ui.fx.crop[r * 2 + (1 - c)] = clean;
                            }
                            changed = true;
                        }
                    }
                    let lr = Rect::from_center_size(pos2(g.right() - 30.0, ry + 16.5), vec2(28.0, 28.0));
                    let name = if self.ui.fx.crop_link[r] { "link-active" } else { "link" };
                    if d::icon_at(ui, lr, ("crop-link", r), name, "Link the two sides").clicked() {
                        self.ui.fx.crop_link[r] = !self.ui.fx.crop_link[r];
                        if self.ui.fx.crop_link[r] {
                            self.ui.fx.crop[r * 2 + 1] = self.ui.fx.crop[r * 2].clone();
                        }
                        changed = true;
                    }
                }
            }
            COLORS => changed |= self.colors_group(ui, g, y),
            _ => {
                let list: &[S] = match kind {
                    SPATIALIZER => &SPATIALIZER_S,
                    STEREO => &STEREO_S,
                    COMPRESSOR => &COMPRESSOR_S,
                    _ => &ESSENTIAL_S,
                };
                for sl in list {
                    let mut v = self.fx_val(sl);
                    let ly = y + 10.0 + 8.5;
                    ui.painter().text(pos2(x, ly), Align2::LEFT_CENTER, crate::i18n::trs(sl.label), regular(14.0), FG_A3());
                    if sl.unit != Unit::Hidden {
                        ui.painter().text(pos2(x + cw, ly), Align2::RIGHT_CENTER, crate::i18n::trs(fmt(v, sl.unit)), regular(14.0), FG_A3());
                    }
                    let track = Rect::from_min_size(pos2(x, y + 37.0 + 5.0 + 4.0), vec2(cw, 16.0));
                    if fx_slider(ui, track, sl.id, &mut v, sl, true) {
                        self.fx_set(&ctx, sl, v);
                        changed = true;
                    }
                    y += 76.0;
                }
            }
        }
        if changed && self.screenshot_path.is_none() {
            self.ui.fx.save();
            if kind >= ESSENTIAL {
                self.refresh_video_preview();
            } else {
                self.refresh_audio();
            }
        }
        changed
    }

    fn colors_group(&mut self, ui: &mut Ui, g: Rect, top: f32) -> bool {
        let x = g.left() + 16.0;
        let right = g.right() - 16.0;
        let cw = GROUP_W - 32.0;
        let mut changed = false;
        let flag = |app: &mut Self, ui: &mut Ui, id: &'static str, cy: f32| -> bool {
            let mut on = app.ui.fx.flags.contains(id);
            let r = Rect::from_min_size(pos2(right - 68.0, cy - 16.0), vec2(68.0, 32.0));
            if fx_toggle(ui, r, &mut on) {
                if on {
                    app.ui.fx.flags.insert(id);
                } else {
                    app.ui.fx.flags.remove(id);
                }
                return true;
            }
            false
        };
        let label = |ui: &Ui, cy: f32, s: &str| {
            ui.painter().text(pos2(x, cy), Align2::LEFT_CENTER, crate::i18n::trs(s), regular(14.0), FG_A3());
        };
        let divider = |ui: &Ui, y: f32| ui.painter().hline(g.left()..=g.right(), y, Stroke::new(1.0_f32, DIVIDER_DIM()));
        let color_field = |app: &mut Self, ui: &mut Ui, i: usize, cy: f32| {
            let f = Rect::from_min_size(pos2(right - 68.0 - 8.0 - 116.0, cy - 16.0), vec2(116.0, 32.0));
            ui.painter().rect_filled(f, CornerRadius::same(6), BG_B2());
            ui.painter().text(pos2(f.left() + 12.0, cy), Align2::LEFT_CENTER, crate::i18n::trs(&app.ui.fx.hex[i]), regular(14.0), FG_A3());
            let sw = Rect::from_min_size(pos2(f.right() - 5.0 - 22.0, cy - 11.0), vec2(22.0, 22.0));
            let col = parse_hex(&app.ui.fx.hex[i]).unwrap_or(Color32::RED);
            ui.painter().rect_filled(sw, CornerRadius::same(2), col);
            ui.painter().rect_stroke(sw, CornerRadius::same(2), Stroke::new(1.5_f32, Color32::from_white_alpha(54)), egui::StrokeKind::Inside);
            let resp = ui.interact(sw, ui.id().with(("fx-swatch", i)), Sense::click());
            let pid = ui.id().with(("fx-swatch-pop", i));
            if resp.clicked() {
                ui.memory_mut(|m| m.toggle_popup(pid));
            }
            let mut c = col;
            let mut picked = false;
            egui::popup::popup_below_widget(ui, pid, &resp, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                picked = egui::widgets::color_picker::color_picker_color32(ui, &mut c, egui::widgets::color_picker::Alpha::Opaque);
            });
            if picked {
                app.ui.fx.hex[i] = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                return true;
            }
            false
        };

        // Color Extraction (pt6 pb20)
        let mut y = top;
        let cy = y + 6.0 + 16.0;
        label(ui, cy, "Color Extraction");
        changed |= color_field(self, ui, 0, cy);
        changed |= flag(self, ui, "color.extract", cy);
        y += 58.0;
        divider(ui, y);
        // Color Threshold with its two sliders (py20)
        let cy = y + 20.0 + 16.0;
        label(ui, cy, "Color Threshold");
        changed |= color_field(self, ui, 1, cy);
        changed |= flag(self, ui, "color.threshold", cy);
        let enabled = self.ui.fx.flags.contains("color.threshold");
        let mut sy = y + 20.0 + 38.0;
        for sl in [&COLOR_SAT, &COLOR_SIM] {
            label(ui, sy + 10.0 + 8.5, sl.label);
            let track = Rect::from_min_size(pos2(x, sy + 37.0 + 5.0 + 4.0), vec2(cw, 16.0));
            let mut v = self.fx_val(sl);
            if fx_slider(ui, track, sl.id, &mut v, sl, enabled) {
                self.ui.fx.vals.insert(sl.id, v);
                changed = true;
            }
            sy += 76.0;
        }
        y += 220.0;
        divider(ui, y);
        let cy = y + 20.0 + 16.0;
        label(ui, cy, "Negate Colors");
        changed |= flag(self, ui, "color.negate", cy);
        y += 62.0;
        divider(ui, y);
        let cy = y + 10.0 + 16.0;
        label(ui, cy, "Posterize");
        changed |= flag(self, ui, "color.posterize", cy);
        y += 52.0;
        divider(ui, y);
        // Gradient block (py15, gap15)
        let cy = y + 15.0 + 16.0;
        label(ui, cy, "Gradient");
        changed |= flag(self, ui, "color.gradient", cy);
        let dd = Rect::from_min_size(pos2(x, y + 15.0 + 32.0 + 15.0), vec2(cw, 48.0));
        let resp = ui.interact(dd, ui.id().with("fx-gradient"), Sense::click());
        ui.painter().rect_filled(dd, CornerRadius::same(6), BG_B1());
        ui.painter().rect_filled(dd.shrink(2.0), CornerRadius::same(4), if resp.hovered() { BG_A1() } else { BG_A4() });
        let modes = ["Gradient", "Edge", "Hough"];
        ui.painter().text(pos2(dd.left() + 18.0, dd.center().y), Align2::LEFT_CENTER, crate::i18n::trs(modes[self.ui.fx.gradient.min(2)]), regular(14.0), FG_A3());
        d::icon(ui, Rect::from_min_size(pos2(dd.left() + 290.0, dd.center().y - 12.0), Vec2::splat(24.0)), "chevron-down", 24.0, FG_A2());
        let pid = ui.id().with("fx-gradient-pop");
        if resp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(pid));
        }
        let mut pick = None;
        egui::popup::popup_below_widget(ui, pid, &resp, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, m) in modes.iter().enumerate() {
                if d::menu_item(ui, None, m, self.ui.fx.gradient == i).clicked() {
                    pick = Some(i);
                    ui.memory_mut(|m| m.close_popup());
                }
            }
        });
        if let Some(i) = pick {
            self.ui.fx.gradient = i;
            changed = true;
        }
        let cy = dd.bottom() + 15.0 + 16.0;
        label(ui, cy, "Color");
        changed |= flag(self, ui, "color.gradient_color", cy);
        let cy = cy + 16.0 + 15.0 + 16.0;
        label(ui, cy, "Cartoon");
        changed |= flag(self, ui, "color.cartoon", cy);
        y += 219.0;
        divider(ui, y);
        // Sepia Intensity
        label(ui, y + 10.0 + 10.0 + 8.5, SEPIA.label);
        let track = Rect::from_min_size(pos2(x, y + 10.0 + 37.0 + 5.0 + 4.0), vec2(cw, 16.0));
        let mut v = self.fx_val(&SEPIA);
        if fx_slider(ui, track, SEPIA.id, &mut v, &SEPIA, true) {
            self.ui.fx.vals.insert(SEPIA.id, v);
            changed = true;
        }
        changed
    }

    /// Applies an EQ preset to the ten bands and the preamp.
    pub(super) fn apply_eq_preset(&mut self, i: usize) {
        let Some(p) = PRESETS.get(i) else { return };
        for (k, b) in EQ_BANDS.iter().enumerate() {
            self.ui.fx.vals.insert(b.id, p[k]);
        }
        self.ui.fx.vals.insert(EQ_PREAMP.id, p[10]);
    }

    /// The ffmpeg filter chain for the picture settings, used for the
    /// paused-frame preview.
    pub(super) fn video_filter(&self) -> String {
        let n = |k: &'static str, def: f32| self.ui.settings.number(k).max(-1000.0).min(1000.0) + 0.0 * def;
        let mut f = vec![format!(
            "eq=brightness={:.3}:contrast={:.3}:saturation={:.3}:gamma={:.3}",
            n("video.brightness", 1.0) - 1.0,
            n("video.contrast", 1.0),
            n("video.saturation", 1.0),
            n("video.gamma", 1.0).max(0.1)
        )];
        let hue = n("video.hue", 0.0);
        if hue.abs() > 0.01 {
            f.push(format!("hue=h={hue:.1}"));
        }
        f.extend(self.picture_effects());
        f.extend(self.side_filters());
        f.join(",")
    }

    /// The effects that need their own ffmpeg filters on either engine.
    pub(super) fn picture_effects(&self) -> Vec<String> {
        let mut f = Vec::new();
        let sharpen = self.ui.fx.vals.get("vfx.sharpen").copied().unwrap_or(0.0);
        if sharpen > 0.01 {
            f.push(format!("unsharp=5:5:{sharpen:.2}"));
        }
        let grain = self.ui.fx.vals.get("vfx.grain").copied().unwrap_or(0.0);
        if grain > 2.01 {
            f.push(format!("noise=alls={}:allf=t", (grain * 3.0) as i32));
        }
        if self.ui.fx.flags.contains("color.negate") {
            f.push("negate".into());
        }
        if self.ui.fx.flags.contains("color.posterize") {
            f.push("lutrgb=r='bitand(val,224)':g='bitand(val,224)':b='bitand(val,224)'".into());
        }
        let banding = self.ui.fx.vals.get("vfx.banding").copied();
        if let Some(r) = banding.filter(|r| (r - 28.0).abs() > 0.5) {
            f.push(format!("deband=range={}", (r.round() as i32).clamp(1, 64)));
        }
        let sim = self.ui.fx.vals.get("color.similarity").copied().unwrap_or(COLOR_SIM.def) / 255.0;
        let sat = self.ui.fx.vals.get("color.saturation").copied().unwrap_or(COLOR_SAT.def) / 255.0;
        let hex = |i: usize| parse_hex(&self.ui.fx.hex[i]).map(|c| format!("0x{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())).unwrap_or_else(|| "0xFF0000".into());
        if self.ui.fx.flags.contains("color.extract") {
            // keep one colour, everything else turns grey
            f.push(format!("colorhold=color={}:similarity=0.3:blend=0", hex(0)));
        }
        if self.ui.fx.flags.contains("color.threshold") {
            f.push(format!("colorhold=color={}:similarity={:.3}:blend={:.3}", hex(1), sim.clamp(0.01, 1.0), (1.0 - sat).clamp(0.0, 1.0)));
        }
        if self.ui.fx.flags.contains("color.gradient") {
            let mode = match self.ui.fx.gradient {
                1 => "wires",
                2 => "canny",
                _ => "colormix",
            };
            let mode = if self.ui.fx.flags.contains("color.gradient_color") && mode != "colormix" { "colormix" } else { mode };
            f.push(format!("edgedetect=mode={mode}"));
        }
        if self.ui.fx.flags.contains("color.cartoon") {
            f.push("split[cA][cB];[cB]edgedetect=mode=wires:low=0.1:high=0.3,negate[cE];[cA]lutrgb=r='bitand(val,192)+32':g='bitand(val,192)+32':b='bitand(val,192)+32'[cP];[cP][cE]blend=all_mode=multiply".into());
        }
        let sepia = self.ui.fx.vals.get("color.sepia").copied().unwrap_or(SEPIA.def) / 255.0;
        if sepia > 0.4 {
            let k = ((sepia - 0.4) / 0.6).clamp(0.0, 1.0);
            let mix = |a: f32, b: f32| a * (1.0 - k) + b * k;
            f.push(format!(
                "colorchannelmixer={:.3}:{:.3}:{:.3}:0:{:.3}:{:.3}:{:.3}:0:{:.3}:{:.3}:{:.3}",
                mix(1.0, 0.393), mix(0.0, 0.769), mix(0.0, 0.189),
                mix(0.0, 0.349), mix(1.0, 0.686), mix(0.0, 0.168),
                mix(0.0, 0.272), mix(0.0, 0.534), mix(1.0, 0.131)
            ));
        }
        f
    }
}

/// The ten band gains of EQ preset `i` (for the preset glyphs).
pub fn preset_values(i: usize) -> Vec<f32> {
    PRESETS.get(i).map(|p| p[..10].to_vec()).unwrap_or_default()
}

pub fn parse_hex(s: &str) -> Option<Color32> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// A settings-page range without labels (Figma "Video Defaults › Picture"):
/// the same 320×16 well, fill, ticks and 8×24 thumb as the effect sliders.
#[allow(clippy::too_many_arguments)]
pub(super) fn plain_slider(ui: &mut Ui, track: Rect, key: &'static str, v: &mut f32, min: f32, max: f32, def: f32, ticks: u8) -> bool {
    let sl = S { id: key, label: "", min, max, def, ticks, unit: Unit::Hidden };
    fx_slider(ui, track, key, v, &sl, true)
}

/// A range that snaps to labelled stops (Figma "Default playback speed"):
/// the stop labels sit 27 pt under the well, the first left-aligned, the
/// last right-aligned, the rest centred 44.3 pt apart.
pub(super) fn step_slider(ui: &mut Ui, track: Rect, key: &'static str, stops: &[&str], i: &mut usize) -> bool {
    let n = stops.len().max(2);
    let last = (n - 1) as f32;
    let mut v = *i as f32;
    let sl = S { id: key, label: "", min: 0.0, max: last, def: *i as f32, ticks: (n - 1) as u8, unit: Unit::Hidden };
    let mut changed = false;
    if fx_slider(ui, track, key, &mut v, &sl, true) {
        let ni = (v.round() as usize).min(n - 1);
        if ni != *i {
            *i = ni;
            changed = true;
        }
    }
    let p = ui.painter();
    let y = track.top() + 37.5;
    let step = (track.width() - 2.0 * 49.29) / (n as f32 - 3.0).max(1.0);
    for (k, label) in stops.iter().enumerate() {
        let (x, align) = if k == 0 {
            (track.left() + 2.0, Align2::LEFT_CENTER)
        } else if k == n - 1 {
            (track.right() - 2.0, Align2::RIGHT_CENTER)
        } else {
            (track.left() + 49.29 + step * (k - 1) as f32, Align2::CENTER_CENTER)
        };
        p.text(pos2(x, y), align, crate::i18n::trs(*label), regular(12.0), FG_A3());
    }
    changed
}

impl VelicApp {
    /// The equalizer as the Figma "Audio Defaults" page draws it: a full-width
    /// BG/A4 panel headed "Close Equalizer", eleven 16×320 vertical ranges
    /// 68 pt apart (Preamp + ten bands), their labels and 60×31 dB wells.
    /// Closed, it is a 38-pt "Open Equalizer" bar.
    pub(super) fn eq_panel_row(&mut self, ui: &mut Ui, w: f32) -> bool {
        let open = self.ui.fx.open.contains(&EQUALIZER);
        let h = if open { 490.0 } else { 38.0 };
        let (r, _) = ui.allocate_exact_size(vec2(w, h + 12.0), Sense::hover());
        let panel = Rect::from_min_size(r.min + vec2(0.0, 6.0), vec2(w, h));
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        p.rect_filled(panel, CornerRadius::same(2), crate::design::POPUP());
        let head = Rect::from_min_size(panel.min, vec2(w, 38.0));
        let hr = ui.interact(head, ui.id().with("eq-wide-head"), Sense::click());
        let label = if open { "Close Equalizer" } else { "Open Equalizer" };
        let tw = d::text_width(ui, label, regular(14.0));
        let col = if hr.hovered() { FG_1() } else { FG_A2() };
        p.text(pos2(head.center().x - 17.0, head.center().y), Align2::CENTER_CENTER, crate::i18n::trs(label), regular(14.0), col);
        d::icon(ui, Rect::from_center_size(pos2(head.center().x - 17.0 + tw / 2.0 + 22.0, head.center().y), Vec2::splat(24.0)), if open { "chevron-down" } else { "chevron-right" }, 24.0, col);
        if hr.clicked() {
            if open {
                self.ui.fx.open.remove(&EQUALIZER);
            } else {
                self.ui.fx.open.insert(EQUALIZER);
            }
        }
        if !open {
            return false;
        }
        let mut changed = false;
        for (k, sl) in std::iter::once(&EQ_PREAMP).chain(EQ_BANDS.iter()).enumerate() {
            let cx = panel.left() + 52.0 + 68.0 * k as f32;
            let track = Rect::from_min_size(pos2(cx - 8.0, panel.top() + 54.0), vec2(16.0, 321.0));
            let mut v = self.fx_val(sl);
            let resp = ui.interact(track.expand2(vec2(6.0, 4.0)), ui.id().with(("eq-wide", sl.id)), Sense::click_and_drag());
            let (top, bot) = (track.top() + 2.0, track.bottom() - 2.0);
            if resp.dragged() || resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let t = ((bot - pos.y) / (bot - top)).clamp(0.0, 1.0);
                    let nv = ((sl.min + (sl.max - sl.min) * t) * 10.0).round() / 10.0;
                    if (nv - v).abs() > f32::EPSILON {
                        v = nv;
                        self.fx_set(&ctx, sl, v);
                        changed = true;
                    }
                }
            }
            if resp.double_clicked() {
                v = sl.def;
                self.fx_set(&ctx, sl, v);
                changed = true;
            }
            let t = ((v - sl.min) / (sl.max - sl.min)).clamp(0.0, 1.0);
            let y = bot - (bot - top) * t;
            p.rect_filled(track, CornerRadius::same(4), BG_B2());
            p.rect_filled(Rect::from_min_max(pos2(track.left() + 2.0, y), pos2(track.right() - 2.0, bot)), CornerRadius::same(3), accent_bg());
            p.rect_filled(Rect::from_center_size(pos2(track.center().x, y), vec2(24.0, 8.0)), CornerRadius::same(3), accent_dim());
            p.text(pos2(cx, panel.top() + 416.0), Align2::CENTER_CENTER, crate::i18n::trs(sl.label), regular(13.0), FG_A3());
            let well = Rect::from_center_size(pos2(cx, panel.top() + 453.5), vec2(60.0, 31.0));
            p.rect_filled(well, CornerRadius::same(4), BG_B2());
            p.text(well.center(), Align2::CENTER_CENTER, crate::i18n::trs(fmt(v, sl.unit)), regular(12.0), FG_A2());
        }
        if changed && self.screenshot_path.is_none() {
            self.ui.fx.save();
        }
        changed
    }
}
