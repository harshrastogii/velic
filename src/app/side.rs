//! The player settings sidebar from the video: the "extended settings"
//! window moved to a 400-pt right sidebar with four tabs (Subtitles, Audio,
//! Video, Playback), built from the Figma sidebar components — Setting
//! Preset (2372:8834), EQ presets (2372:8487), Audio Visualizer (2372:8639),
//! HDR Options (2372:8733) and the effect groups — plus presets, the
//! subtitle timeline, the sleep timer, bookmarks and chapters.

use super::*;
use crate::design::{self as d, *};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui, Vec2};
use std::collections::HashMap;

pub const SIDE_W: f32 = 400.0;
const CW: f32 = 360.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SideTab {
    Subtitles,
    Audio,
    Video,
    Playback,
}

pub const SUB_LANGS: [&str; 9] = ["None", "First track", "English", "Spanish", "French", "German", "Japanese", "Hindi", "Arabic"];
pub const REL_SIZES: [(&str, f32); 5] = [("Smaller", 14.0), ("Small", 17.0), ("Normal", 20.0), ("Large", 28.0), ("Larger", 36.0)];
pub const OUTLINES: [(&str, u8); 4] = [("None", 0), ("Thin", 1), ("Normal", 2), ("Thick", 4)];
pub const SUB_COLORS: [(&str, Color32); 5] = [
    ("White", Color32::WHITE),
    ("Yellow", Color32::from_rgb(0xff, 0xe0, 0x40)),
    ("Cyan", Color32::from_rgb(0x40, 0xe0, 0xff)),
    ("Green", Color32::from_rgb(0x60, 0xff, 0x60)),
    ("Orange", Color32::from_rgb(0xff, 0x8c, 0x00)),
];
pub const VISUALIZERS: [(&str, &str); 5] = [("", "Disabled"), ("spectometer-tt", "Spectometer"), ("scope-tt", "Scope"), ("spectrum-tt", "Spectrum"), ("waveform-tt", "Waveform")];
pub const HDR: [&str; 6] = ["Auto", "Off", "HDR10", "HDR10+", "Dolby Vision", "HLG"];
pub const ASPECTS: [(&str, f32); 7] = [("Automatic", 0.0), ("16:9", 16.0 / 9.0), ("4:3", 4.0 / 3.0), ("1:1", 1.0), ("16:10", 1.6), ("21:9", 21.0 / 9.0), ("2.35:1", 2.35)];
pub const ROTATIONS: [&str; 4] = ["0\u{00b0}", "90\u{00b0}", "180\u{00b0}", "270\u{00b0}"];
pub const SLEEP: [(&str, u32); 8] = [("Off", 0), ("15 minutes", 15), ("30 minutes", 30), ("45 minutes", 45), ("1 hour", 60), ("1.5 hours", 90), ("2 hours", 120), ("End of current item", u32::MAX)];
pub const SPEEDS: [&str; 8] = ["0.25", "0.5", "0.75", "1", "1.25", "1.5", "1.75", "2"];
const EQ_NAMES: [&str; 19] = ["None", "Flat", "Classical", "Club", "Dance", "Full bass", "Full bass & treble", "Full treble", "Headphones", "Large hall", "Live", "Party", "Pop", "Reggae", "Rock", "Ska", "Soft", "Soft rock", "Techno"];

/// Everything a preset remembers.
#[derive(Clone, Debug, PartialEq)]
pub struct SideState {
    pub sub_delay: f32,
    pub sub_speed: f32,
    pub sub_duration: f32,
    pub sub_precise: bool,
    pub sub_rel: usize,
    pub sub_px: f32,
    pub sub_outline: usize,
    pub sub_position: f32,
    pub sub_color: usize,
    pub sub_default: usize,
    pub audio_delay: f32,
    pub audio_default: usize,
    pub eq: usize,
    pub visualizer: usize,
    pub hdr: usize,
    pub aspect: usize,
    pub zoom: f32,
    pub rotate: usize,
    pub flip_h: bool,
    pub flip_v: bool,
    pub sub_timeline: bool,
    pub waveform: bool,
    pub metadata: bool,
}

impl Default for SideState {
    fn default() -> Self {
        Self {
            sub_delay: 0.0,
            sub_speed: 1.0,
            sub_duration: 1.0,
            sub_precise: false,
            sub_rel: 2,
            sub_px: 20.0,
            sub_outline: 2,
            sub_position: 4.0,
            sub_color: 0,
            sub_default: 1,
            audio_delay: 0.0,
            audio_default: 1,
            eq: 0,
            visualizer: 0,
            hdr: 0,
            aspect: 0,
            zoom: 1.0,
            rotate: 0,
            flip_h: false,
            flip_v: false,
            sub_timeline: false,
            waveform: false,
            metadata: false,
        }
    }
}

impl SideState {
    fn pairs(&self) -> Vec<(&'static str, String)> {
        let b = |v: bool| (v as u8).to_string();
        vec![
            ("sub_delay", self.sub_delay.to_string()),
            ("sub_speed", self.sub_speed.to_string()),
            ("sub_duration", self.sub_duration.to_string()),
            ("sub_precise", b(self.sub_precise)),
            ("sub_rel", self.sub_rel.to_string()),
            ("sub_px", self.sub_px.to_string()),
            ("sub_outline", self.sub_outline.to_string()),
            ("sub_position", self.sub_position.to_string()),
            ("sub_color", self.sub_color.to_string()),
            ("sub_default", self.sub_default.to_string()),
            ("audio_delay", self.audio_delay.to_string()),
            ("audio_default", self.audio_default.to_string()),
            ("eq", self.eq.to_string()),
            ("visualizer", self.visualizer.to_string()),
            ("hdr", self.hdr.to_string()),
            ("aspect", self.aspect.to_string()),
            ("zoom", self.zoom.to_string()),
            ("rotate", self.rotate.to_string()),
            ("flip_h", b(self.flip_h)),
            ("flip_v", b(self.flip_v)),
            ("sub_timeline", b(self.sub_timeline)),
            ("waveform", b(self.waveform)),
            ("metadata", b(self.metadata)),
        ]
    }
    pub fn to_text(&self) -> String {
        self.pairs().into_iter().map(|(k, v)| format!("{k}={v}\n")).collect()
    }
    pub fn from_text(t: &str) -> Self {
        let mut st = Self::default();
        for (k, v) in t.lines().filter_map(|l| l.split_once('=')) {
            let f = v.parse::<f32>().ok();
            let u = v.parse::<usize>().ok();
            let bo = v == "1";
            match k {
                "sub_delay" => st.sub_delay = f.unwrap_or(st.sub_delay),
                "sub_speed" => st.sub_speed = f.unwrap_or(st.sub_speed),
                "sub_duration" => st.sub_duration = f.unwrap_or(st.sub_duration),
                "sub_precise" => st.sub_precise = bo,
                "sub_rel" => st.sub_rel = u.unwrap_or(st.sub_rel).min(REL_SIZES.len() - 1),
                "sub_px" => st.sub_px = f.unwrap_or(st.sub_px),
                "sub_outline" => st.sub_outline = u.unwrap_or(st.sub_outline).min(OUTLINES.len() - 1),
                "sub_position" => st.sub_position = f.unwrap_or(st.sub_position),
                "sub_color" => st.sub_color = u.unwrap_or(st.sub_color).min(SUB_COLORS.len() - 1),
                "sub_default" => st.sub_default = u.unwrap_or(st.sub_default).min(SUB_LANGS.len() - 1),
                "audio_delay" => st.audio_delay = f.unwrap_or(st.audio_delay),
                "audio_default" => st.audio_default = u.unwrap_or(st.audio_default).min(SUB_LANGS.len() - 1),
                "eq" => st.eq = u.unwrap_or(st.eq).min(EQ_NAMES.len() - 1),
                "visualizer" => st.visualizer = u.unwrap_or(st.visualizer).min(VISUALIZERS.len() - 1),
                "hdr" => st.hdr = u.unwrap_or(st.hdr).min(HDR.len() - 1),
                "aspect" => st.aspect = u.unwrap_or(st.aspect).min(ASPECTS.len() - 1),
                "zoom" => st.zoom = f.unwrap_or(st.zoom),
                "rotate" => st.rotate = u.unwrap_or(st.rotate).min(3),
                "flip_h" => st.flip_h = bo,
                "flip_v" => st.flip_v = bo,
                "sub_timeline" => st.sub_timeline = bo,
                "waveform" => st.waveform = bo,
                "metadata" => st.metadata = bo,
                _ => {}
            }
        }
        st
    }
}

/// Bookmarks and the rest of the sidebar's state.
pub struct SideUi {
    pub open: bool,
    pub tab: SideTab,
    pub st: SideState,
    pub preset: String,
    pub sleep: usize,
    pub sleep_at: Option<std::time::Instant>,
    pub bookmarks: HashMap<PathBuf, Vec<(f64, String)>>,
    pub chapters: HashMap<PathBuf, Vec<(f64, String)>>,
    pub dirty: bool,
    /// the timeline drag: (pointer x at start, delay at start)
    pub tl_drag: Option<(f32, f32)>,
    /// seek-bar hover thumbnail: (path, second, pending/ready)
    pub thumb: Option<(PathBuf, u32, super::views::Thumb)>,
    pub thumb_want: Option<(PathBuf, u32, std::time::Instant)>,
    pub thumb_prev: Option<egui::TextureHandle>,
}

impl Default for SideUi {
    fn default() -> Self {
        let mut s = Self {
            open: false,
            tab: SideTab::Subtitles,
            st: SideState::default(),
            preset: "Default Preset".into(),
            sleep: 0,
            sleep_at: None,
            bookmarks: HashMap::new(),
            chapters: HashMap::new(),
            dirty: false,
            tl_drag: None,
            thumb: None,
            thumb_want: None,
            thumb_prev: None,
        };
        if let Some(dir) = super::onboarding::store_dir() {
            if let Ok(t) = std::fs::read_to_string(dir.join("player.txt")) {
                s.preset = t.lines().find_map(|l| l.strip_prefix("preset=")).unwrap_or("Default Preset").to_string();
                s.st = SideState::from_text(&t);
            }
            if let Ok(t) = std::fs::read_to_string(dir.join("bookmarks.txt")) {
                for line in t.lines() {
                    let mut it = line.splitn(3, '\t');
                    if let (Some(p), Some(at), Some(name)) = (it.next(), it.next(), it.next()) {
                        if let Ok(at) = at.parse() {
                            s.bookmarks.entry(PathBuf::from(p)).or_default().push((at, name.to_string()));
                        }
                    }
                }
            }
        }
        s
    }
}

fn presets_dir() -> Option<PathBuf> {
    super::onboarding::store_dir().map(|d| d.join("Presets"))
}

pub fn preset_names() -> Vec<String> {
    let mut v: Vec<String> = presets_dir()
        .and_then(|d| std::fs::read_dir(d).ok())
        .map(|rd| rd.flatten().filter_map(|e| e.path().file_stem().and_then(|s| s.to_str()).map(|s| s.to_string())).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Section title inside the sidebar.
fn title(ui: &mut Ui, s: &str) {
    ui.add_space(8.0);
    let (r, _) = ui.allocate_exact_size(vec2(CW, 30.0), Sense::hover());
    ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, crate::i18n::trs(s), medium(16.0), FG_2());
}

/// "Label            value" above a control.
fn label(ui: &mut Ui, s: &str, value: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(CW, 28.0), Sense::hover());
    ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, crate::i18n::trs(s), regular(14.0), FG_A2());
    if !value.is_empty() {
        ui.painter().text(pos2(r.right(), r.center().y), Align2::RIGHT_CENTER, crate::i18n::trs(value), regular(14.0), FG_A3());
    }
}

/// A Figma "Dropdown" / "Setting Preset" well: 46 tall, B2 fill, 2-pt border.
/// `rows` are (icon, label); returns the picked index.
fn side_dropdown(ui: &mut Ui, id: &str, rows: &[(&str, String)], selected: usize, paint_icon: &dyn Fn(&Ui, Rect, usize)) -> Option<usize> {
    let (rect, resp) = ui.allocate_exact_size(vec2(CW, 46.0), Sense::click());
    let pid = ui.id().with(("side-dd", id));
    let open = ui.memory(|m| m.is_popup_open(pid));
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), BG_B2());
    d::border(ui, rect, 6, 2.0, if resp.hovered() || open { BG_A1() } else { BG_A4() });
    let cur = rows.get(selected).map(|r| r.1.as_str()).unwrap_or("");
    ui.painter().text(pos2(rect.left() + 16.0, rect.center().y), Align2::LEFT_CENTER, crate::i18n::trs(cur), regular(14.0), FG_A2());
    d::icon(ui, Rect::from_center_size(pos2(rect.right() - 28.0, rect.center().y), Vec2::splat(24.0)), if open { "chevron-up" } else { "chevron-down" }, 24.0, FG_A2());
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(pid));
    }
    let mut pick = None;
    // open where there is room (above when the list would run under the
    // controls bar), and scroll when it is longer than the space
    let screen = ui.ctx().screen_rect();
    let need = rows.len() as f32 * 46.0 + 12.0;
    let below = screen.bottom() - 76.0 - rect.bottom();
    let above = rect.top() - screen.top() - 48.0;
    let (side, room) = if need <= below || below >= above { (egui::AboveOrBelow::Below, below) } else { (egui::AboveOrBelow::Above, above) };
    egui::popup::popup_above_or_below_widget(ui, pid, &resp, side, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(CW - 8.0);
        ui.set_max_width(CW - 8.0);
        egui::ScrollArea::vertical().max_height(room.max(140.0) - 12.0).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (i, (_, text)) in rows.iter().enumerate() {
            let (r, rr) = ui.allocate_exact_size(vec2(CW - 8.0, 46.0), Sense::click());
            let sel = i == selected;
            if rr.hovered() || sel {
                ui.painter().rect_filled(r, CornerRadius::same(4), BG_A2());
            }
            let has_icon = !rows[i].0.is_empty() || id == "eq";
            let x = if has_icon { r.left() + 50.0 } else { r.left() + 16.0 };
            if has_icon {
                paint_icon(ui, Rect::from_min_size(pos2(r.left() + 14.0, r.center().y - 12.0), Vec2::splat(24.0)), i);
            }
            ui.painter().text(pos2(x, r.center().y), Align2::LEFT_CENTER, crate::i18n::trs(text), regular(14.0), if rr.hovered() || sel { FG_1() } else { FG_A2() });
            if sel {
                d::icon(ui, Rect::from_min_size(pos2(r.right() - 14.0 - 24.0, r.center().y - 12.0), Vec2::splat(24.0)), "check-active", 24.0, accent());
            }
            if rr.clicked() {
                pick = Some(i);
            }
        }
        });
    });
    pick.filter(|&i| i != selected || id == "preset")
}

fn simple_rows(opts: &[&str]) -> Vec<(&'static str, String)> {
    opts.iter().map(|s| ("", s.to_string())).collect()
}

fn no_icon(_: &Ui, _: Rect, _: usize) {}

/// A labelled slider; returns true when moved.
fn side_slider(ui: &mut Ui, key: &'static str, name: &str, v: &mut f32, min: f32, max: f32, def: f32, ticks: u8, fmt: &dyn Fn(f32) -> String) -> bool {
    label(ui, name, &fmt(*v));
    let (r, _) = ui.allocate_exact_size(vec2(CW, 24.0), Sense::hover());
    let track = Rect::from_min_size(pos2(r.left(), r.top() + 4.0), vec2(CW, 16.0));
    let changed = super::effects::plain_slider(ui, track, key, v, min, max, def, ticks);
    ui.add_space(6.0);
    changed
}

/// "Label …… [toggle]" on one 42-pt line.
fn side_toggle(ui: &mut Ui, name: &str, on: &mut bool, enabled: bool) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(CW, 42.0), Sense::hover());
    ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, crate::i18n::trs(name), regular(14.0), if enabled { FG_A2() } else { FG_A4() });
    let tr = Rect::from_min_size(pos2(r.right() - 68.0, r.center().y - 16.0), vec2(68.0, 32.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(tr));
    if !enabled {
        child.disable();
        child.multiply_opacity(0.5);
    }
    d::toggle(&mut child, on).changed()
}

/// The small curve in front of each EQ preset (Figma "EQ presets").
fn eq_glyph(ui: &Ui, r: Rect, i: usize) {
    if i == 0 {
        return;
    }
    let vals = super::effects::preset_values(i - 1);
    let n = vals.len().max(2) as f32;
    let pts: Vec<egui::Pos2> = vals
        .iter()
        .enumerate()
        .map(|(k, v)| pos2(r.left() + 1.0 + k as f32 * (r.width() - 2.0) / (n - 1.0), r.center().y - (v / 20.0).clamp(-1.0, 1.0) * 7.0))
        .collect();
    let base = r.center().y;
    let mut poly = pts.clone();
    poly.push(pos2(r.right() - 1.0, base));
    poly.push(pos2(r.left() + 1.0, base));
    ui.painter().add(egui::Shape::convex_polygon(poly.clone(), accent_bg(), Stroke::NONE));
    ui.painter().add(egui::Shape::line(pts, Stroke::new(1.5_f32, accent())));
    ui.painter().hline(r.left() + 1.0..=r.right() - 1.0, base, Stroke::new(1.0_f32, FG_A2()));
}

impl VelicApp {
    pub(super) fn open_side(&mut self, tab: SideTab) {
        self.ui.side.open = true;
        self.ui.side.tab = tab;
        self.ui.in_player = true;
    }

    /// The right sidebar (player only).
    pub(super) fn draw_side(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("player-settings")
            .exact_width(SIDE_W)
            .resizable(false)
            .frame(egui::Frame::NONE.fill(BG_A3()).inner_margin(egui::Margin { left: 20, right: 20, top: 16, bottom: 16 }))
            .show_separator_line(false)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                // header: title + close
                let (hr, _) = ui.allocate_exact_size(vec2(CW, 32.0), Sense::hover());
                ui.painter().text(pos2(hr.left(), hr.center().y), Align2::LEFT_CENTER, crate::i18n::trs("Player Settings"), medium(16.0), FG_1());
                let cr = Rect::from_min_size(pos2(hr.right() - 32.0, hr.top()), vec2(32.0, 32.0));
                if d::icon_at(ui, cr, "side-close", "close", "Close").clicked() {
                    self.ui.side.open = false;
                }
                ui.add_space(12.0);
                // Setting Preset (2372:8834)
                let mut names = preset_names();
                names.retain(|n| n != "Default Preset");
                let mut rows: Vec<(&str, String)> = vec![("add", "New Preset".to_string())];
                rows.extend(names.iter().map(|n| ("more", n.clone())));
                rows.push(("", "Default Preset".to_string()));
                let cur = rows.iter().position(|r| r.1 == self.ui.side.preset && r.0 != "add").unwrap_or(rows.len() - 1);
                let icons: Vec<&str> = rows.iter().map(|r| r.0).collect();
                let paint = move |ui: &Ui, r: Rect, i: usize| {
                    if let Some(n) = icons.get(i).filter(|n| !n.is_empty()) {
                        d::icon(ui, r, n, 24.0, FG_A2());
                    }
                };
                if let Some(i) = side_dropdown(ui, "preset", &rows, cur, &paint) {
                    if i == 0 {
                        self.new_preset();
                    } else {
                        let name = rows[i].1.clone();
                        self.load_preset(&name);
                    }
                }
                ui.add_space(14.0);
                let mut tab = match self.ui.side.tab {
                    SideTab::Subtitles => 0,
                    SideTab::Audio => 1,
                    SideTab::Video => 2,
                    SideTab::Playback => 3,
                };
                if d::segmented(ui, CW, &["Subtitles", "Audio", "Video", "Playback"], &mut tab) {
                    self.ui.side.tab = [SideTab::Subtitles, SideTab::Audio, SideTab::Video, SideTab::Playback][tab];
                }
                ui.add_space(8.0);
                // the scroll bar sits in the panel's right margin, clear of the values
                let mut area = ui.available_rect_before_wrap();
                area.max.x += 14.0;
                let mut scroll_ui = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)));
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut scroll_ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.set_width(CW);
                    let before = self.ui.side.st.clone();
                    match self.ui.side.tab {
                        SideTab::Subtitles => self.side_subtitles(ui),
                        SideTab::Audio => self.side_audio(ui),
                        SideTab::Video => self.side_video(ui),
                        SideTab::Playback => self.side_playback(ui),
                    }
                    ui.add_space(24.0);
                    if self.ui.side.st != before {
                        self.apply_side(&before);
                    }
                });
            });
    }

    fn side_subtitles(&mut self, ui: &mut Ui) {
        title(ui, "Track");
        let choices = self.subtitle_rows();
        let mut rows = vec![("", "Disabled".to_string())];
        rows.extend(choices.iter().map(|(n, _)| ("", n.clone())));
        let sel = self.ui.trk.sub_choice.as_ref().and_then(|c| choices.iter().position(|(_, x)| x == c)).map(|i| i + 1).unwrap_or(0);
        if let Some(i) = side_dropdown(ui, "sub-track", &rows, sel, &no_icon) {
            let pick = if i == 0 { None } else { choices.get(i - 1).map(|c| c.1.clone()) };
            self.choose_subtitle(pick);
        }
        if self.mpv().is_some() && !choices.is_empty() {
            label(ui, "Second subtitles", "");
            let sel = self.ui.trk.sub2.as_ref().and_then(|c| choices.iter().position(|(_, x)| x == c)).map(|i| i + 1).unwrap_or(0);
            if let Some(i) = side_dropdown(ui, "sub-track2", &rows, sel, &no_icon) {
                self.ui.trk.sub2 = if i == 0 { None } else { choices.get(i - 1).map(|c| c.1.clone()) };
            }
        }
        ui.add_space(8.0);
        if d::flat_button(ui, "Add Subtitles\u{2026}", vec2(CW, 36.0)).clicked() {
            self.ui.add_tracks = Some(super::dialogs::TrackKind::Subtitles);
        }
        ui.add_space(8.0);
        label(ui, "Select automatically", "");
        let st = &mut self.ui.side.st;
        if let Some(i) = side_dropdown(ui, "sub-default", &simple_rows(&SUB_LANGS), st.sub_default, &no_icon) {
            st.sub_default = i;
        }
        title(ui, "Timing");
        let secs = |v: f32| format!("{:+.1} s", v);
        let times = |v: f32| format!("{:.2}\u{00d7}", v);
        side_slider(ui, "side.sub_delay", "Delay", &mut st.sub_delay, -10.0, 10.0, 0.0, 4, &secs);
        side_slider(ui, "side.sub_speed", "Speed", &mut st.sub_speed, 0.5, 2.0, 1.0, 6, &times);
        side_slider(ui, "side.sub_duration", "Duration factor", &mut st.sub_duration, 0.5, 3.0, 1.0, 5, &times);
        title(ui, "Formatting");
        label(ui, "Font size", "");
        let mut mode = st.sub_precise as usize;
        if d::segmented(ui, CW, &["Relative", "Precise"], &mut mode) {
            st.sub_precise = mode == 1;
        }
        ui.add_space(8.0);
        if st.sub_precise {
            side_slider(ui, "side.sub_px", "Size", &mut st.sub_px, 10.0, 72.0, 20.0, 0, &|v| format!("{v:.0} px"));
        } else {
            let names: Vec<&str> = REL_SIZES.iter().map(|r| r.0).collect();
            if let Some(i) = side_dropdown(ui, "sub-rel", &simple_rows(&names), st.sub_rel, &no_icon) {
                st.sub_rel = i;
            }
            ui.add_space(6.0);
        }
        label(ui, "Outline", "");
        let names: Vec<&str> = OUTLINES.iter().map(|r| r.0).collect();
        if let Some(i) = side_dropdown(ui, "sub-outline", &simple_rows(&names), st.sub_outline, &no_icon) {
            st.sub_outline = i;
        }
        ui.add_space(6.0);
        label(ui, "Color", "");
        let names: Vec<&str> = SUB_COLORS.iter().map(|r| r.0).collect();
        let swatch = |ui: &Ui, r: Rect, i: usize| {
            ui.painter().rect_filled(r.shrink(4.0), CornerRadius::same(3), SUB_COLORS[i].1);
        };
        let rows: Vec<(&str, String)> = names.iter().map(|n| ("swatch", n.to_string())).collect();
        if let Some(i) = side_dropdown(ui, "sub-color", &rows, st.sub_color, &swatch) {
            st.sub_color = i;
        }
        ui.add_space(6.0);
        side_slider(ui, "side.sub_position", "Position", &mut st.sub_position, 0.0, 40.0, 4.0, 0, &|v| format!("{v:.0}% from bottom"));
    }

    fn side_audio(&mut self, ui: &mut Ui) {
        title(ui, "Track");
        let arows = self.audio_rows();
        let rows: Vec<(&str, String)> = if arows.is_empty() { vec![("", "No audio track".to_string())] } else { arows.iter().map(|r| ("", r.0.clone())).collect() };
        let sel = self.audio_row_selected(&arows).unwrap_or(0);
        if let Some(i) = side_dropdown(ui, "audio-track", &rows, sel, &no_icon) {
            if let Some((_, t, f)) = arows.get(i).cloned() {
                self.set_audio_track(t, f);
            }
        }
        ui.add_space(8.0);
        label(ui, "Output", "");
        let devs = self.output_devices();
        let cur = self.current_device();
        let mut orows = vec![("", "System default".to_string())];
        orows.extend(devs.iter().map(|d| ("", d.clone())));
        let osel = devs.iter().position(|d| *d == cur).map(|i| i + 1).unwrap_or(0);
        if let Some(i) = side_dropdown(ui, "audio-out", &orows, osel, &no_icon) {
            let name = if i == 0 { String::new() } else { devs[i - 1].clone() };
            self.choose_device(&name);
        }
        ui.add_space(8.0);
        label(ui, "Select automatically", "");
        let st = &mut self.ui.side.st;
        if let Some(i) = side_dropdown(ui, "audio-default", &simple_rows(&SUB_LANGS), st.audio_default, &no_icon) {
            st.audio_default = i;
        }
        title(ui, "Timing");
        side_slider(ui, "side.audio_delay", "Audio delay", &mut st.audio_delay, -5.0, 5.0, 0.0, 4, &|v| format!("{:+.2} s", v));
        title(ui, "Equalizer");
        let rows = simple_rows(&EQ_NAMES);
        if let Some(i) = side_dropdown(ui, "eq", &rows, st.eq, &eq_glyph) {
            st.eq = i;
        }
        ui.add_space(4.0);
        if self.fx_row(ui, super::effects::EQUALIZER, CW) {
            self.ui.side.dirty = true;
        }
        title(ui, "Visualizer");
        let rows: Vec<(&str, String)> = VISUALIZERS.iter().map(|(ic, n)| (*ic, n.to_string())).collect();
        let vis_icon = |ui: &Ui, r: Rect, i: usize| {
            if !VISUALIZERS[i].0.is_empty() {
                d::icon(ui, r, VISUALIZERS[i].0, 24.0, FG_A2());
            }
        };
        let st = &mut self.ui.side.st;
        if let Some(i) = side_dropdown(ui, "vis", &rows, st.visualizer, &vis_icon) {
            st.visualizer = i;
        }
        for (name, kind) in [("Compressor", super::effects::COMPRESSOR), ("Spatializer", super::effects::SPATIALIZER), ("Stereo Widener", super::effects::STEREO)] {
            title(ui, name);
            self.fx_row(ui, kind, CW);
        }
    }

    fn side_video(&mut self, ui: &mut Ui) {
        title(ui, "Track");
        let vrows = self.video_rows();
        let rows: Vec<(&str, String)> = if vrows.is_empty() { vec![("", "No video track".to_string())] } else { vrows.iter().map(|r| ("", r.clone())).collect() };
        if let Some(i) = side_dropdown(ui, "video-track", &rows, self.video_track.unwrap_or(0), &no_icon) {
            if i < vrows.len() {
                self.set_video_track(i);
            }
        }
        title(ui, "HDR");
        let st = &mut self.ui.side.st;
        if let Some(i) = side_dropdown(ui, "hdr", &simple_rows(&HDR), st.hdr, &no_icon) {
            st.hdr = i;
        }
        title(ui, "Picture");
        label(ui, "Aspect ratio", "");
        let names: Vec<&str> = ASPECTS.iter().map(|a| a.0).collect();
        if let Some(i) = side_dropdown(ui, "aspect", &simple_rows(&names), st.aspect, &no_icon) {
            st.aspect = i;
        }
        ui.add_space(6.0);
        side_slider(ui, "side.zoom", "Zoom", &mut st.zoom, 1.0, 4.0, 1.0, 3, &|v| format!("{:.0}%", v * 100.0));
        label(ui, "Rotate", "");
        d::segmented(ui, CW, &ROTATIONS, &mut st.rotate);
        ui.add_space(4.0);
        side_toggle(ui, "Flip horizontally", &mut st.flip_h, true);
        side_toggle(ui, "Flip vertically", &mut st.flip_v, true);
        for (name, kind) in [("Essential", super::effects::ESSENTIAL), ("Crop", super::effects::CROP), ("Colors", super::effects::COLORS)] {
            title(ui, name);
            if self.fx_row(ui, kind, CW) {
                self.refresh_video_preview();
            }
        }
    }

    fn side_playback(&mut self, ui: &mut Ui) {
        title(ui, "Speed");
        let mut i = SPEEDS.iter().position(|s| (s.parse::<f32>().unwrap_or(1.0) - self.rate).abs() < 0.01).unwrap_or(3);
        let (r, _) = ui.allocate_exact_size(vec2(CW, 58.0), Sense::hover());
        let track = Rect::from_min_size(pos2(r.left(), r.top() + 6.0), vec2(CW, 16.0));
        if super::effects::step_slider(ui, track, "side.speed", &SPEEDS, &mut i) {
            self.set_rate(SPEEDS[i].parse().unwrap_or(1.0));
        }
        let mut rev = self.engine.as_ref().is_some_and(|e| e.reverse());
        let can = self.has_media() && crate::media::ffmpeg().is_some() && self.duration.is_some();
        if side_toggle(ui, "Play in reverse", &mut rev, can) {
            self.set_reverse(rev);
        }
        title(ui, "Sleep timer");
        let names: Vec<String> = SLEEP
            .iter()
            .enumerate()
            .map(|(k, s)| match (k == self.ui.side.sleep, self.ui.side.sleep_at) {
                (true, Some(at)) if s.1 != u32::MAX => {
                    let left = at.saturating_duration_since(std::time::Instant::now()).as_secs();
                    format!("{} ({}:{:02} left)", s.0, left / 60, left % 60)
                }
                _ => s.0.to_string(),
            })
            .collect();
        let rows: Vec<(&str, String)> = names.into_iter().map(|n| ("", n)).collect();
        if let Some(k) = side_dropdown(ui, "sleep", &rows, self.ui.side.sleep, &no_icon) {
            self.set_sleep(k);
        }
        title(ui, "Show");
        let st = &mut self.ui.side.st;
        side_toggle(ui, "Subtitle timeline", &mut st.sub_timeline, true);
        side_toggle(ui, "Waveform on the seek bar", &mut st.waveform, true);
        side_toggle(ui, "Metadata", &mut st.metadata, true);
        // bookmarks (Ctrl + B) and chapters
        title(ui, "Bookmarks");
        if d::flat_button(ui, &crate::platform::keys_in(crate::i18n::tr("Add Bookmark  (\u{2318}B)")), vec2(CW, 36.0)).clicked() {
            self.add_bookmark();
        }
        ui.add_space(6.0);
        let path = self.current.and_then(|c| self.playlist.get(c)).map(|c| c.path.clone());
        let marks = path.as_ref().and_then(|p| self.ui.side.bookmarks.get(p)).cloned().unwrap_or_default();
        if marks.is_empty() {
            label(ui, "No bookmarks yet", "");
        }
        let mut seek: Option<f64> = None;
        let mut remove: Option<usize> = None;
        for (k, (at, name)) in marks.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(CW, 40.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(4), BG_A1());
            }
            d::icon(ui, Rect::from_min_size(pos2(r.left() + 6.0, r.center().y - 12.0), Vec2::splat(24.0)), "bookmark", 24.0, accent());
            ui.painter().text(pos2(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, crate::i18n::trs(name), regular(14.0), FG_A2());
            ui.painter().text(pos2(r.right() - 44.0, r.center().y), Align2::RIGHT_CENTER, crate::i18n::trs(theme::fmt_time(Duration::from_secs_f64(*at))), regular(14.0), FG_A3());
            let xr = Rect::from_min_size(pos2(r.right() - 36.0, r.center().y - 14.0), vec2(28.0, 28.0));
            if d::icon_at(ui, xr, ("bm-x", k), "close", "Remove bookmark").clicked() {
                remove = Some(k);
            } else if resp.clicked() {
                seek = Some(*at);
            }
        }
        if let (Some(p), Some(k)) = (&path, remove) {
            if let Some(v) = self.ui.side.bookmarks.get_mut(p) {
                v.remove(k);
            }
            self.save_bookmarks();
        }
        if let Some(at) = seek {
            self.seek_to(Duration::from_secs_f64(at));
        }
        title(ui, "Chapters");
        let chapters = path.as_ref().map(|p| self.chapters_of(p)).unwrap_or_default();
        if chapters.is_empty() {
            label(ui, "This media has no chapters", "");
        }
        for (k, (at, name)) in chapters.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(CW, 40.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(4), BG_A1());
            }
            d::icon(ui, Rect::from_min_size(pos2(r.left() + 6.0, r.center().y - 12.0), Vec2::splat(24.0)), "chapters", 24.0, FG_A2());
            ui.painter().text(pos2(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, crate::i18n::trs(if name.is_empty() { format!("Chapter {}", k + 1) } else { name.clone() }), regular(14.0), FG_A2());
            ui.painter().text(pos2(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, crate::i18n::trs(theme::fmt_time(Duration::from_secs_f64(*at))), regular(14.0), FG_A3());
            if resp.clicked() {
                self.seek_to(Duration::from_secs_f64(*at));
            }
        }
    }

    /// Pushes a changed sidebar state into the player and saves it.
    pub(super) fn apply_side_pub(&mut self, before: &SideState) {
        self.apply_side(before);
    }

    fn apply_side(&mut self, before: &SideState) {
        let st = self.ui.side.st.clone();
        self.subtitle_size = if st.sub_precise { st.sub_px } else { REL_SIZES[st.sub_rel.min(4)].1 };
        self.subtitle_outline = OUTLINES[st.sub_outline.min(3)].1;
        self.subtitle_color = SUB_COLORS[st.sub_color.min(4)].1;
        if st.eq != before.eq {
            self.ui.settings.set("audio.eq_preset", super::settings::Val::I(st.eq));
            if st.eq > 0 {
                self.apply_eq_preset(st.eq - 1);
            }
            self.refresh_audio();
        }
        if (st.rotate, st.flip_h, st.flip_v, st.hdr) != (before.rotate, before.flip_h, before.flip_v, before.hdr) {
            self.refresh_video_preview();
        }
        if (st.audio_default, st.sub_default) != (before.audio_default, before.sub_default) {
            if let Some(p) = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.path.clone()) {
                self.pick_default_tracks();
                self.refresh_audio();
                self.autoload_subtitle(&p);
            }
        }
        self.ui.side.dirty = true;
        self.save_side();
    }

    pub(super) fn save_side(&mut self) {
        if self.screenshot_path.is_some() {
            return;
        }
        self.ui.side.dirty = false;
        let text = format!("preset={}\n{}", self.ui.side.preset, self.ui.side.st.to_text());
        if let Some(dir) = super::onboarding::store_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("player.txt"), text);
        }
        // a custom preset follows the changes made while it is selected
        if self.ui.side.preset != "Default Preset" {
            if let Some(d) = presets_dir() {
                let _ = std::fs::create_dir_all(&d);
                let _ = std::fs::write(d.join(format!("{}.txt", self.ui.side.preset)), self.ui.side.st.to_text());
            }
        }
    }

    fn new_preset(&mut self) {
        let names = preset_names();
        let mut n = 1;
        let name = loop {
            let c = format!("Custom Preset {n:02}");
            if !names.contains(&c) {
                break c;
            }
            n += 1;
        };
        self.ui.side.preset = name.clone();
        self.save_side();
        self.osd(format!("Preset saved: {name}"));
    }

    fn load_preset(&mut self, name: &str) {
        let before = self.ui.side.st.clone();
        let st = if name == "Default Preset" {
            SideState::default()
        } else {
            presets_dir().and_then(|d| std::fs::read_to_string(d.join(format!("{name}.txt"))).ok()).map(|t| SideState::from_text(&t)).unwrap_or_default()
        };
        self.ui.side.preset = name.to_string();
        self.ui.side.st = st;
        self.apply_side(&before);
        self.osd(format!("Preset: {name}"));
    }

    // -------------------------------------------------------- sleep timer

    fn set_sleep(&mut self, k: usize) {
        self.ui.side.sleep = k;
        let mins = SLEEP[k].1;
        self.ui.side.sleep_at = (mins != 0 && mins != u32::MAX).then(|| std::time::Instant::now() + Duration::from_secs(mins as u64 * 60));
        if k != 0 {
            self.osd(format!("Sleep timer: {}", SLEEP[k].0));
        }
    }

    /// Pauses when the sleep timer runs out.
    pub(super) fn side_tick(&mut self, ctx: &egui::Context) {
        if let Some(at) = self.ui.side.sleep_at {
            let now = std::time::Instant::now();
            if now >= at {
                self.ui.side.sleep_at = None;
                self.ui.side.sleep = 0;
                if self.playing {
                    self.toggle_play();
                }
                self.osd("Sleep timer: paused");
            } else if self.ui.side.open {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        }
        if !ctx.wants_keyboard_input() && ctx.input_mut(|i| crate::platform::pressed(i, egui::Modifiers::COMMAND, egui::Key::B) || crate::platform::pressed(i, egui::Modifiers::CTRL, egui::Key::B)) {
            self.add_bookmark();
        }
    }

    /// "End of current item" for the sleep timer.
    pub(super) fn sleeps_after_item(&self) -> bool {
        SLEEP[self.ui.side.sleep].1 == u32::MAX
    }

    pub(super) fn sleep_after_item(&mut self) -> bool {
        if SLEEP[self.ui.side.sleep].1 == u32::MAX {
            self.ui.side.sleep = 0;
            self.osd("Sleep timer: stopped after this item");
            return true;
        }
        false
    }

    // ---------------------------------------------------------- bookmarks

    pub(super) fn add_bookmark(&mut self) {
        let Some(p) = self.current.and_then(|c| self.playlist.get(c)).map(|c| c.path.clone()) else {
            self.osd_key("\u{2318}B", "Nothing is playing");
            return;
        };
        let at = self.position.as_secs_f64();
        let list = self.ui.side.bookmarks.entry(p).or_default();
        let name = format!("Bookmark {}", list.len() + 1);
        list.push((at, name.clone()));
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.save_bookmarks();
        self.osd_key("\u{2318}B", &format!("{name} at {}", theme::fmt_time(Duration::from_secs_f64(at))));
    }

    fn save_bookmarks(&self) {
        if self.screenshot_path.is_some() {
            return;
        }
        let Some(dir) = super::onboarding::store_dir() else { return };
        let mut out = String::new();
        for (p, v) in &self.ui.side.bookmarks {
            for (at, name) in v {
                out.push_str(&format!("{}\t{at}\t{name}\n", p.display()));
            }
        }
        let _ = std::fs::write(dir.join("bookmarks.txt"), out);
    }

    /// Bookmarks of the current item, for the bar's "Bookmarks" popup.
    pub(super) fn bookmarks_menu(&mut self, ui: &mut Ui) {
        let path = self.current.and_then(|c| self.playlist.get(c)).map(|c| c.path.clone());
        let marks = path.as_ref().and_then(|p| self.ui.side.bookmarks.get(p)).cloned().unwrap_or_default();
        if d::menu_item(ui, Some("add"), "Add Bookmark", false).clicked() {
            self.add_bookmark();
            ui.memory_mut(|m| m.close_popup());
        }
        for (at, name) in marks {
            if d::menu_item(ui, Some("bookmark"), &format!("{name}  \u{00b7}  {}", theme::fmt_time(Duration::from_secs_f64(at))), false).clicked() {
                self.seek_to(Duration::from_secs_f64(at));
                ui.memory_mut(|m| m.close_popup());
            }
        }
    }

    /// Chapters of the current item, for the bar's "Chapters" popup.
    pub(super) fn chapters_menu(&mut self, ui: &mut Ui) {
        let Some(p) = self.current.and_then(|c| self.playlist.get(c)).map(|c| c.path.clone()) else {
            d::menu_item(ui, None, "Nothing is playing", false);
            return;
        };
        let ch = self.chapters_of(&p);
        if ch.is_empty() {
            d::menu_item(ui, None, "This media has no chapters", false);
        }
        for (k, (at, name)) in ch.iter().enumerate() {
            let label = if name.is_empty() { format!("Chapter {}", k + 1) } else { name.clone() };
            if d::menu_item(ui, Some("chapters"), &format!("{label}  \u{00b7}  {}", theme::fmt_time(Duration::from_secs_f64(*at))), false).clicked() {
                self.seek_to(Duration::from_secs_f64(*at));
                ui.memory_mut(|m| m.close_popup());
            }
        }
    }

    /// Chapter marks via ffprobe (cached per file).
    pub(super) fn chapters_of_pub(&mut self, p: &PathBuf) -> Vec<(f64, String)> {
        self.chapters_of(p)
    }

    pub(super) fn set_sleep_pub(&mut self, k: usize) {
        self.set_sleep(k);
    }

    fn chapters_of(&mut self, p: &PathBuf) -> Vec<(f64, String)> {
        if let Some(v) = self.ui.side.chapters.get(p) {
            return v.clone();
        }
        let mut v = Vec::new();
        if let Some(probe) = media::ffprobe() {
            if let Ok(o) = crate::platform::command(probe)
                .args(["-v", "quiet", "-print_format", "compact=p=0:nk=0", "-show_chapters"])
                .arg(p)
                .output()
            {
                for line in String::from_utf8_lossy(&o.stdout).lines() {
                    let kv: HashMap<&str, &str> = line.split('|').filter_map(|f| f.split_once('=')).collect();
                    if let Some(st) = kv.get("start_time").and_then(|s| s.parse::<f64>().ok()) {
                        v.push((st, kv.get("tag:title").map(|s| s.to_string()).unwrap_or_default()));
                    }
                }
            }
        }
        self.ui.side.chapters.insert(p.clone(), v.clone());
        v
    }

    // ------------------------------------------------- subtitles & picture

    /// The subtitle text at the current time with delay, speed and the
    /// duration factor applied.
    pub(super) fn subtitle_text_now(&self) -> Option<String> {
        let track = self.subtitle.as_ref()?;
        let st = &self.ui.side.st;
        let delay = st.sub_delay + self.ui.settings.number("subs.delay");
        let sound = if self.mpv().is_some() { 0.0 } else { st.audio_delay as f64 };
        let t = ((self.position.as_secs_f64() - sound - delay as f64) * st.sub_speed as f64).max(0.0);
        track
            .cues
            .iter()
            .find(|c| c.start <= t && t <= c.start + (c.end - c.start) * st.sub_duration as f64)
            .map(|c| c.text.clone())
    }

    /// Subtitle baseline offset from the bottom of the video.
    pub(super) fn subtitle_lift(&self, well: Rect) -> f32 {
        well.height() * self.ui.side.st.sub_position / 100.0
    }

    /// ffmpeg filters for rotate / flip.
    pub(super) fn side_filters(&self) -> Vec<String> {
        let st = &self.ui.side.st;
        let mut f = Vec::new();
        match st.rotate {
            1 => f.push("transpose=1".to_string()),
            2 => f.push("hflip,vflip".to_string()),
            3 => f.push("transpose=2".to_string()),
            _ => {}
        }
        if st.flip_h {
            f.push("hflip".into());
        }
        if st.flip_v {
            f.push("vflip".into());
        }
        f
    }

    /// The chosen aspect ratio: sidebar, else Settings › Video (0 = the file's).
    pub(super) fn wanted_aspect(&self) -> f32 {
        let st = &self.ui.side.st;
        let s = &self.ui.settings;
        let mut ar = ASPECTS[st.aspect.min(ASPECTS.len() - 1)].1;
        if ar <= 0.0 {
            let i = s.index("video.aspect");
            let fixed = [0.0, 16.0 / 9.0, 4.0 / 3.0, 1.0, 21.0 / 9.0];
            ar = if i < fixed.len() {
                fixed[i]
            } else {
                s.user_text("video.custom_aspects").map(|t| super::engine::parse_ratios(&t)).and_then(|v| v.get(i - fixed.len()).and_then(|r| r.1)).unwrap_or(0.0)
            };
        }
        ar
    }

    /// The image rect and uv window for the video: aspect ratio (sidebar,
    /// else Settings › Video), the Settings zoom / scale / position, the
    /// monitor's pixel aspect, then the sidebar zoom as a centred crop.
    pub(super) fn video_geometry(&self, well: Rect, tex: Vec2) -> (Rect, Rect) {
        let st = &self.ui.side.st;
        let s = &self.ui.settings;
        let ar = self.wanted_aspect();
        let mut size = if ar > 0.0 { vec2(tex.y * ar, tex.y) } else { tex };
        // a monitor whose pixels aren't square
        if let Some(par) = s.user_text("video.monitor_par").and_then(|t| super::engine::parse_ratios(&t).first().and_then(|r| r.1)) {
            if par > 0.0 {
                size.x /= par;
            }
        }
        let ppp = self.ui.ppp.max(0.5);
        let zoom = match s.index("video.zoom") {
            1 => Some(0.25),
            2 => Some(0.5),
            3 => Some(1.0),
            4 => Some(2.0),
            _ => None,
        };
        let fixed_size = match zoom {
            Some(z) => Some(size * z / ppp),
            None if !s.flag("video.scale") => Some(size / ppp),
            None => None,
        };
        let mut target = match fixed_size {
            Some(sz) => Rect::from_center_size(well.center(), sz),
            None => super::fit_rect_pub(well, size),
        };
        match s.index("video.position") {
            1 => target = target.translate(vec2(0.0, well.top() - target.top())),
            2 => target = target.translate(vec2(0.0, well.bottom() - target.bottom())),
            _ => {}
        }
        let z = st.zoom.max(1.0);
        let half = 0.5 / z;
        let uv = Rect::from_min_max(pos2(0.5 - half, 0.5 - half), pos2(0.5 + half, 0.5 + half));
        (target, uv)
    }

    /// The subtitle timeline (video: "a subtitle timeline that showed the
    /// times that text appear"): cues around the playhead; drag to shift.
    pub(super) fn draw_sub_timeline(&mut self, ui: &mut Ui, well: Rect) {
        if !self.ui.side.st.sub_timeline {
            return;
        }
        let Some(track) = self.subtitle.clone() else { return };
        let strip = Rect::from_min_max(pos2(well.left() + 24.0, well.bottom() - 74.0), pos2(well.right() - 24.0, well.bottom() - 24.0));
        let p = ui.painter();
        p.rect_filled(strip, CornerRadius::same(6), Color32::from_black_alpha(180));
        let span = 30.0_f64; // seconds shown
        let st = self.ui.side.st.clone();
        let delay = (st.sub_delay + self.ui.settings.number("subs.delay")) as f64 + st.audio_delay as f64;
        let now = self.position.as_secs_f64();
        let px = strip.width() as f64 / span;
        let x_of = |t: f64| strip.center().x + ((t - now) * px) as f32;
        let inner = strip.shrink2(vec2(0.0, 12.0));
        for c in &track.cues {
            let a = c.start / st.sub_speed as f64 + delay;
            let b = (c.start + (c.end - c.start) * st.sub_duration as f64) / st.sub_speed as f64 + delay;
            if b < now - span / 2.0 || a > now + span / 2.0 {
                continue;
            }
            let r = Rect::from_min_max(pos2(x_of(a).max(strip.left()), inner.top()), pos2(x_of(b).min(strip.right()), inner.bottom()));
            if r.width() < 1.0 {
                continue;
            }
            let active = a <= now && now <= b;
            p.rect_filled(r, CornerRadius::same(3), if active { accent_bg() } else { BG_A1() });
            p.rect_stroke(r, CornerRadius::same(3), Stroke::new(1.0_f32, if active { accent() } else { FG_A4() }), egui::StrokeKind::Inside);
            let first = c.text.lines().next().unwrap_or("");
            d::text_clipped(ui, pos2(r.left() + 6.0, r.center().y), Align2::LEFT_CENTER, first, regular(12.0), if active { FG_1() } else { FG_A2() }, r.width() - 12.0);
        }
        // playhead
        let p = ui.painter();
        p.vline(strip.center().x, strip.y_range(), Stroke::new(2.0_f32, accent()));
        p.text(pos2(strip.left() + 8.0, strip.top() + 7.0), Align2::LEFT_TOP, crate::i18n::trs(format!("Subtitle delay {:+.1} s \u{00b7} drag to shift", st.sub_delay)), regular(11.0), FG_A3());
        let resp = ui.interact(strip, ui.id().with("sub-timeline"), Sense::drag());
        if resp.drag_started() {
            self.ui.side.tl_drag = resp.interact_pointer_pos().map(|p| (p.x, st.sub_delay));
        }
        if let (Some((x0, d0)), Some(pos)) = (self.ui.side.tl_drag, resp.interact_pointer_pos()) {
            if resp.dragged() {
                let before = self.ui.side.st.clone();
                self.ui.side.st.sub_delay = ((d0 as f64 + (pos.x - x0) as f64 / px) as f32 * 10.0).round() / 10.0;
                self.ui.side.st.sub_delay = self.ui.side.st.sub_delay.clamp(-30.0, 30.0);
                if self.ui.side.st != before {
                    self.apply_side(&before);
                }
            }
        }
        if resp.drag_stopped() {
            self.ui.side.tl_drag = None;
        }
    }

    /// Title, resolution and duration in the top-right of the video.
    pub(super) fn draw_metadata(&self, ui: &Ui, well: Rect) {
        if !self.ui.side.st.metadata {
            return;
        }
        let Some(item) = self.current.and_then(|c| self.playlist.get(c)) else { return };
        let mut lines = vec![item.title.clone()];
        lines.push(item.path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string());
        if let Some(st) = self.streams.as_ref().filter(|st| st.width > 0) {
            lines.push(format!("{} \u{00d7} {}", st.width, st.height));
        } else if let Some([w, h]) = self.frame_size {
            lines.push(format!("{w} \u{00d7} {h}"));
        }
        if let Some(dur) = item.duration {
            lines.push(theme::fmt_time(dur));
        }
        lines.push(item.extension().to_uppercase());
        let w = lines.iter().map(|l| d::text_width(ui, l, regular(13.0))).fold(0.0, f32::max) + 24.0;
        let r = Rect::from_min_size(pos2(well.right() - 20.0 - w, well.top() + 20.0), vec2(w, lines.len() as f32 * 20.0 + 16.0));
        ui.painter().rect_filled(r, CornerRadius::same(6), Color32::from_black_alpha(170));
        for (k, l) in lines.iter().enumerate() {
            ui.painter().text(pos2(r.left() + 12.0, r.top() + 8.0 + k as f32 * 20.0), Align2::LEFT_TOP, crate::i18n::trs(l), if k == 0 { medium(13.0) } else { regular(13.0) }, if k == 0 { d::STAGE_1 } else { d::STAGE_2 });
        }
    }

    // ------------------------------------------------- seek-bar thumbnail

    /// Figma "thumbnail" (2151:9673): a 272×189 card above the seek bar
    /// with the frame at the hovered time.
    pub(super) fn seek_thumbnail(&mut self, ui: &Ui, bar: Rect, hover_x: f32, total: f32) {
        if !self.ui.settings.flag("playback.scrub_thumbs") {
            return;
        }
        let Some(item) = self.current.and_then(|c| self.playlist.get(c)) else { return };
        if item.kind != MediaKind::Video || total <= 0.0 {
            return;
        }
        let path = item.path.clone();
        let f = ((hover_x - bar.left()) / bar.width()).clamp(0.0, 1.0);
        let secs = (total * f) as u32;
        let bucket = secs / 2 * 2;
        let card = Rect::from_min_size(pos2((hover_x - 136.0).clamp(4.0, ui.ctx().screen_rect().right() - 276.0), bar.top() - 12.0 - 189.0), vec2(272.0, 189.0));
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("seek-thumb"));
        let p = ui.ctx().layer_painter(layer);
        p.rect_filled(card, CornerRadius::same(6), crate::design::POPUP());
        let img = Rect::from_min_size(card.min + vec2(10.0, 10.0), vec2(252.0, 142.0));
        p.rect_filled(img, CornerRadius::same(4), BG_A3());
        // the frame for this bucket, or the nearest one we have
        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let ready = match &self.ui.side.thumb {
            Some((tp, b, super::views::Thumb::Ready(tex))) if *tp == path => {
                p.image(tex.id(), super::fit_rect_pub(img, tex.size_vec2()), full, Color32::WHITE);
                *b == bucket
            }
            Some((tp, _, super::views::Thumb::Pending(_))) if *tp == path => {
                if let Some(tex) = &self.ui.side.thumb_prev {
                    p.image(tex.id(), super::fit_rect_pub(img, tex.size_vec2()), full, Color32::WHITE);
                }
                false
            }
            _ => false,
        };
        p.text(pos2(card.center().x, card.bottom() - 18.0), Align2::CENTER_CENTER, crate::i18n::trs(theme::fmt_time(Duration::from_secs(secs as u64))), regular(14.0), FG_A2());
        if !ready {
            // counted from when the pointer came here, not from the last redraw
            if !matches!(&self.ui.side.thumb_want, Some((p, b, _)) if *p == path && *b == bucket) {
                self.ui.side.thumb_want = Some((path, bucket, std::time::Instant::now()));
            }
            ui.ctx().request_repaint_after(Duration::from_millis(120));
        }
    }

    /// Fetches the wanted seek thumbnail after a short pause in movement.
    pub(super) fn thumb_tick(&mut self, ctx: &egui::Context) {
        // a finished extraction becomes a texture
        if let Some((p, b, super::views::Thumb::Pending(slot))) = &self.ui.side.thumb {
            let res = slot.lock().ok().and_then(|mut g| g.take());
            if let Some(res) = res {
                let (p, b) = (p.clone(), *b);
                self.ui.side.thumb = match res {
                    Ok((w, h, data)) => {
                        let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &data);
                        Some((p, b, super::views::Thumb::Ready(ctx.load_texture("seek-thumb", img, egui::TextureOptions::LINEAR))))
                    }
                    Err(_) => Some((p, b, super::views::Thumb::Failed)),
                };
            } else {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
            return;
        }
        let Some((path, bucket, at)) = self.ui.side.thumb_want.clone() else { return };
        if at.elapsed() < Duration::from_millis(90) {
            ctx.request_repaint_after(Duration::from_millis(90));
            return;
        }
        self.ui.side.thumb_want = None;
        if matches!(&self.ui.side.thumb, Some((p, b, _)) if *p == path && *b == bucket) {
            return;
        }
        let slot = Arc::new(Mutex::new(None));
        let out = slot.clone();
        let pth = path.clone();
        std::thread::spawn(move || {
            let r = media::extract_frame(&pth, bucket as f64 + 0.5, 272);
            if let Ok(mut g) = out.lock() {
                *g = Some(r);
            }
        });
        // keep showing the last frame while the next one loads
        let keep = std::mem::take(&mut self.ui.side.thumb);
        if let Some((_, _, super::views::Thumb::Ready(tex))) = keep {
            self.ui.side.thumb_prev = Some(tex);
        }
        self.ui.side.thumb = Some((path, bucket, super::views::Thumb::Pending(slot)));
    }
}
