//! Design tokens, fonts, icons and widgets taken from JUXTOPPOSED's Figma design
//! file (dark theme). Every number here is a Figma value in points.

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Mesh, Pos2, Rect, Response,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

// ------------------------------------------------------------------ tokens
// Names follow the Figma color styles ("Dark/FG/A1" -> FG_A1 …).
static LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Text on the video, which is dark in both themes.
pub const STAGE_1: Color32 = Color32::from_rgb(0xf0, 0xf0, 0xf0);
pub const STAGE_2: Color32 = Color32::from_rgb(0xa8, 0xa8, 0xa8);

/// Switches every token between the Figma "Dark/…" and "Light/…" styles.
pub fn set_light(on: bool) {
    LIGHT.store(on, Ordering::Relaxed);
}

pub fn is_light() -> bool {
    LIGHT.load(Ordering::Relaxed) && !on_glass()
}

/// Set while the floating full-screen bars are drawn: they lie on the video,
/// so they are dark in both themes, with brighter text and see-through fills.
static GLASS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn on_glass() -> bool {
    GLASS.load(Ordering::Relaxed)
}

/// Turns the glass colours on or off until the result is dropped.
#[must_use]
pub fn glass(on: bool) -> Glass {
    Glass(GLASS.swap(on, Ordering::Relaxed))
}

pub struct Glass(bool);

impl Drop for Glass {
    fn drop(&mut self) {
        GLASS.store(self.0, Ordering::Relaxed);
    }
}

macro_rules! token {
    ($name:ident, $dr:expr, $dg:expr, $db:expr, $lr:expr, $lg:expr, $lb:expr) => {
        #[allow(non_snake_case)]
        #[inline]
        pub fn $name() -> Color32 {
            if is_light() {
                Color32::from_rgb($lr, $lg, $lb)
            } else {
                Color32::from_rgb($dr, $dg, $db)
            }
        }
    };
    ($name:ident, $dr:expr, $dg:expr, $db:expr, $lr:expr, $lg:expr, $lb:expr, glass $g:expr) => {
        #[allow(non_snake_case)]
        #[inline]
        pub fn $name() -> Color32 {
            if on_glass() {
                $g
            } else if is_light() {
                Color32::from_rgb($lr, $lg, $lb)
            } else {
                Color32::from_rgb($dr, $dg, $db)
            }
        }
    };
}

token!(FG_1, 0xea,0xea,0xea, 0x16,0x16,0x16, glass Color32::WHITE);
token!(FG_2, 0xc6,0xc6,0xc6, 0x26,0x26,0x26);
token!(FG_A1, 0xa6,0xa6,0xa6, 0x4a,0x4a,0x4a);
token!(FG_A2, 0xa0,0xa0,0xa0, 0x36,0x36,0x36, glass Color32::from_gray(0xe0));
token!(FG_A3, 0x82,0x82,0x82, 0x66,0x66,0x66);
token!(FG_A4, 0x5a,0x5a,0x5a, 0x90,0x90,0x90, glass Color32::from_gray(0x9a));
token!(BG_A1, 0x26,0x26,0x26, 0xd3,0xd3,0xd3, glass Color32::from_white_alpha(38));
token!(BG_A2, 0x1f,0x1f,0x1f, 0xdc,0xdc,0xdc);
token!(BG_A3, 0x1b,0x1b,0x1b, 0xe6,0xe6,0xe6);
token!(BG_A4, 0x19,0x19,0x19, 0xe8,0xe8,0xe8);
token!(BG_A5, 0x15,0x15,0x15, 0xe4,0xe4,0xe4);
token!(BG_B1, 0x0e,0x0e,0x0e, 0xf4,0xf4,0xf4);
token!(BG_B2, 0x09,0x09,0x09, 0xfd,0xfd,0xfd, glass Color32::from_black_alpha(130));
token!(CARD_BG, 0x17,0x17,0x17, 0xe2,0xe2,0xe2);
token!(FOLDER_CARD, 0x1e,0x1e,0x1e, 0xe4,0xe4,0xe4);
token!(DIVIDER_DIM, 0x22,0x22,0x22, 0xd8,0xd8,0xd8);
token!(DIVIDER, 0x1c,0x1c,0x1c, 0xdc,0xdc,0xdc);
// panels drawn by hand (settings, dialogs, cards); light values follow the light window fill
token!(PANEL, 0x0e,0x0e,0x0e, 0xf0,0xf0,0xf0);
token!(POPUP, 0x19,0x19,0x19, 0xf8,0xf8,0xf8);
// neutral fills that used to be fixed greys
token!(LINE, 0x22,0x22,0x22, 0xd4,0xd4,0xd4, glass Color32::TRANSPARENT);
token!(WELL, 0x30,0x30,0x30, 0xcf,0xcf,0xcf);
token!(BUTTON, 0x1b,0x1b,0x1b, 0xe0,0xe0,0xe0);
token!(OFF, 0x4a,0x4a,0x4a, 0x96,0x96,0x96);
token!(ROW, 0x1e,0x1e,0x1e, 0xe3,0xe3,0xe3);

/// `c` at the given opacity (0–255).
pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}
pub const MUSIC_TILE: Color32 = Color32::from_rgb(0x30, 0x3d, 0x34);
pub const MUSIC_NOTE: Color32 = Color32::from_rgb(0x1e, 0xd7, 0x60);

/// The nine accent swatches of Settings › General › Accent color.
pub const ACCENTS: [Color32; 9] = [
    Color32::from_rgb(0xd3, 0x79, 0x18),
    Color32::from_rgb(0xe1, 0x50, 0x32),
    Color32::from_rgb(0xc4, 0x9e, 0x23),
    Color32::from_rgb(0x19, 0xa2, 0x34),
    Color32::from_rgb(0x18, 0xaa, 0xd3),
    Color32::from_rgb(0x18, 0x5d, 0xd3),
    Color32::from_rgb(0x8e, 0x42, 0xff),
    Color32::from_rgb(0xf0, 0x52, 0xb3),
    Color32::from_rgb(0xaf, 0xaf, 0xaf),
];

static ACCENT: AtomicU32 = AtomicU32::new(0xd37918);

pub fn set_accent(c: Color32) {
    ACCENT.store(
        ((c.r() as u32) << 16) | ((c.g() as u32) << 8) | c.b() as u32,
        Ordering::Relaxed,
    );
}

/// The chosen accent swatch as picked (the play button keeps it in both themes).
pub fn accent_raw() -> Color32 {
    let v = ACCENT.load(Ordering::Relaxed);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// The accent for text, icons and fills. Darker in the light theme, so orange
/// text stays readable on near-white.
pub fn accent() -> Color32 {
    let c = accent_raw();
    if is_light() {
        scale(c, 0.80)
    } else {
        c
    }
}

fn scale(c: Color32, f: f32) -> Color32 {
    Color32::from_rgb(
        (c.r() as f32 * f) as u8,
        (c.g() as f32 * f) as u8,
        (c.b() as f32 * f) as u8,
    )
}

/// "Dark/BG/Accent Bright" (#371F06 for the default orange = 26 % of the accent).
pub fn accent_bg() -> Color32 {
    if is_light() {
        return lerp(BG_B2(), accent_raw(), 0.28);
    }
    scale(accent(), 0.26)
}

/// "Dark/Accent/Dim" (#AB6314 = 81 % of the accent).
pub fn accent_dim() -> Color32 {
    scale(accent(), 0.81)
}

// ------------------------------------------------------------------- fonts

pub fn install_fonts(ctx: &egui::Context) {
    ctx.set_fonts(font_defs(None));
}

/// Uses a font file's bytes for subtitles (None = the app font).
pub fn set_subtitle_font(ctx: &egui::Context, bytes: Option<Vec<u8>>) {
    ctx.set_fonts(font_defs(bytes));
}

fn font_defs(sub: Option<Vec<u8>>) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    let add = |fonts: &mut egui::FontDefinitions, name: &str, bytes: &'static [u8]| {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(egui::FontData::from_static(bytes)));
    };
    add(&mut fonts, "Inter-Regular", include_bytes!("../assets/fonts/Inter-Regular.ttf"));
    add(&mut fonts, "Inter-Medium", include_bytes!("../assets/fonts/Inter-Medium.ttf"));
    add(&mut fonts, "Inter-SemiBold", include_bytes!("../assets/fonts/Inter-SemiBold.ttf"));
    add(&mut fonts, "Inter-Light", include_bytes!("../assets/fonts/Inter-Light.ttf"));
    let mut fallback: Vec<String> = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    // Chinese, Japanese and Korean (interface languages, file names, tags)
    // come from the system's own fonts, opened once
    static CJK: std::sync::OnceLock<Vec<(&'static str, Arc<egui::FontData>)>> = std::sync::OnceLock::new();
    let cjk = CJK.get_or_init(|| {
        let mut v = Vec::new();
        for (name, path) in crate::platform::cjk_fonts() {
            // SAFETY: a system font file: the system replaces such files, it
            // doesn't rewrite them in place. Mapped, only the parts that get
            // drawn take up memory (read whole, these fonts need 160 MB).
            let map = std::fs::File::open(path).and_then(|f| unsafe { memmap2::Mmap::map(&f) });
            if let Ok(map) = map {
                let bytes: &'static [u8] = Box::leak(Box::new(map));
                let tweak = egui::FontTweak { baseline_offset_factor: baseline_shift(bytes), ..Default::default() };
                v.push((name, Arc::new(egui::FontData::from_static(bytes).tweak(tweak))));
            }
        }
        v
    });
    for (name, data) in cjk {
        fonts.font_data.insert((*name).to_owned(), data.clone());
        fallback.push((*name).to_owned());
    }
    let mut regular = vec!["Inter-Regular".to_owned()];
    regular.extend(fallback.iter().cloned());
    fonts.families.insert(FontFamily::Proportional, regular);
    for (family, face) in [("medium", "Inter-Medium"), ("semibold", "Inter-SemiBold"), ("light", "Inter-Light")] {
        let mut list = vec![face.to_owned()];
        list.extend(fallback.iter().cloned());
        fonts.families.insert(FontFamily::Name(family.into()), list);
    }
    // subtitles: the chosen font (bold is the same face, drawn heavier by
    // the semibold fallback when the font has no bold of its own)
    let user = sub.map(|b| {
        fonts.font_data.insert("subs-user".into(), Arc::new(egui::FontData::from_owned(b)));
        "subs-user".to_string()
    });
    for (family, face) in [("subs", "Inter-Regular"), ("subs-bold", "Inter-SemiBold")] {
        let mut list: Vec<String> = Vec::new();
        if let Some(u) = &user {
            list.push(u.clone());
        }
        list.push(face.to_owned());
        list.extend(fallback.iter().cloned());
        fonts.families.insert(FontFamily::Name(family.into()), list);
    }
    fonts
}

/// How far down (in font sizes) a fallback font has to move to share Inter's
/// baseline: egui centers lines of different heights instead.
fn baseline_shift(font: &[u8]) -> f32 {
    // baseline measured from the middle of the line, from `head` and `hhea`
    fn baseline(b: &[u8]) -> Option<f32> {
        let long = |at: usize| Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize);
        let short = |at: usize| Some(i16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?) as f32);
        let start = if b.starts_with(b"ttcf") { long(12)? } else { 0 };
        let table = |tag: &[u8]| (0..short(start + 4)? as usize).map(|i| start + 12 + 16 * i).find(|&e| b.get(e..e + 4) == Some(tag)).and_then(|e| long(e + 8));
        let (em, hhea) = (short(table(b"head")? + 18)?, table(b"hhea")?);
        let (up, down, gap) = (short(hhea + 4)?, short(hhea + 6)?, short(hhea + 8)?);
        (em > 0.0).then(|| (up - (up - down + gap) / 2.0) / em)
    }
    let inter = baseline(include_bytes!("../assets/fonts/Inter-Regular.ttf"));
    match (inter, baseline(font)) {
        (Some(a), Some(b)) => (a - b).clamp(-0.4, 0.4),
        _ => 0.0,
    }
}

#[test]
fn inter_is_on_its_own_baseline() {
    assert_eq!(baseline_shift(include_bytes!("../assets/fonts/Inter-Medium.ttf")), 0.0);
    assert_eq!(baseline_shift(b"not a font"), 0.0);
}

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}

pub fn light(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("light".into()))
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

// ------------------------------------------------------------------- icons

fn hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

fn icon_bytes(name: &str) -> Option<&'static [u8]> {
    static MAP: OnceLock<HashMap<&'static str, &'static [u8]>> = OnceLock::new();
    MAP.get_or_init(|| crate::icon_data::ICONS.iter().copied().collect())
        .get(name)
        .copied()
}

/// An icon from the Figma sheet, with its gray (#8F8F8F) recolored to `color`
/// and its orange (#D37918) recolored to the current accent.
pub fn icon_source(name: &str, color: Color32) -> egui::ImageSource<'static> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<[u8]>>>> = OnceLock::new();
    let accent = accent();
    let uri = format!("bytes://icon/{name}/{}/{}.svg", hex(color), hex(accent));
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache.lock().unwrap();
    let bytes = guard
        .entry(uri.clone())
        .or_insert_with(|| {
            let raw = icon_bytes(name).unwrap_or(b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\"/>");
            let text = String::from_utf8_lossy(raw)
                .replace("#8F8F8F", &hex(color))
                .replace("#D37918", &hex(accent))
                .replace("#AB6314", &hex(accent_dim()));
            Arc::from(text.into_bytes().into_boxed_slice())
        })
        .clone();
    egui::ImageSource::Bytes {
        uri: uri.into(),
        bytes: egui::load::Bytes::Shared(bytes),
    }
}

/// Paints a 24-pt Figma icon centred in `rect` at `size` points.
pub fn icon(ui: &Ui, rect: Rect, name: &str, size: f32, color: Color32) {
    let r = Rect::from_center_size(rect.center(), Vec2::splat(size));
    egui::Image::new(icon_source(name, color))
        .fit_to_exact_size(r.size())
        .paint_at(ui, r);
}

pub fn paint_icon_button(ui: &Ui, rect: Rect, resp: &Response, name: &str, active: bool) {
    if resp.hovered() || resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(4),
            if resp.is_pointer_button_down_on() { BG_B2() } else { BG_A1() },
        );
    }
    let color = if active || resp.hovered() { FG_1() } else { FG_A2() };
    icon(ui, rect, name, 24.0, color);
}

/// A click target at an absolute rect that draws an icon.
pub fn icon_at(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, name: &str, tip: &str) -> Response {
    let resp = ui.interact(rect, ui.id().with(id), Sense::click());
    paint_icon_button(ui, rect, &resp, name, false);
    if tip.is_empty() {
        resp
    } else {
        resp.on_hover_text(crate::i18n::trs(tip))
    }
}

// ----------------------------------------------------------------- widgets

/// Text clipped to `max_w` with an ellipsis.
pub fn text_clipped(
    ui: &Ui,
    pos: Pos2,
    align: Align2,
    s: &str,
    font: FontId,
    color: Color32,
    max_w: f32,
) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(crate::i18n::trs(s), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w.max(8.0));
    let galley = ui.fonts(|f| f.layout_job(job));
    let rect = align.anchor_size(pos, galley.size());
    ui.painter().galley(rect.min, galley, color);
    rect
}

pub fn text_width(ui: &Ui, s: &str, font: FontId) -> f32 {
    ui.fonts(|f| f.layout_no_wrap(crate::i18n::trs(s.to_owned()), font, Color32::WHITE).size().x)
}

/// Settings › Toggle (68×32, ON = accent knob on the right).
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(68.0, 32.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), BG_B2());
    let cy = rect.center().y;
    if *on {
        p.rect_filled(
            Rect::from_min_size(pos2(rect.left() + 3.0, cy - 13.0), vec2(33.0, 26.0)),
            CornerRadius::same(3),
            accent_bg(),
        );
        p.rect_filled(
            Rect::from_min_size(pos2(rect.left() + 39.0, cy - 13.0), vec2(26.0, 26.0)),
            CornerRadius::same(3),
            accent_dim(),
        );
        p.text(pos2(rect.left() + 10.0, cy), Align2::LEFT_CENTER, crate::i18n::trs("ON"), regular(12.0), accent());
    } else {
        p.rect_filled(
            Rect::from_min_size(pos2(rect.left() + 32.0, cy - 13.0), vec2(33.0, 26.0)),
            CornerRadius::same(3),
            BG_A4(),
        );
        p.rect_filled(
            Rect::from_min_size(pos2(rect.left() + 3.0, cy - 13.0), vec2(26.0, 26.0)),
            CornerRadius::same(3),
            FG_A4(),
        );
        p.text(pos2(rect.center().x + 2.0, cy), Align2::LEFT_CENTER, crate::i18n::trs("OFF"), regular(12.0), FG_A3());
    }
    resp
}

/// Settings › Values (segmented control, 320×36).
pub fn segmented(ui: &mut Ui, width: f32, options: &[&str], selected: &mut usize) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 36.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(6), BG_B2());
    let n = options.len().max(1) as f32;
    let inner = rect.shrink(2.0);
    let w = (inner.width() - 2.0 * (n - 1.0)) / n;
    let mut changed = false;
    for (i, label) in options.iter().enumerate() {
        let r = Rect::from_min_size(pos2(inner.left() + i as f32 * (w + 2.0), inner.top()), vec2(w, inner.height()));
        let resp = ui.interact(r, ui.id().with(("seg", label, i)), Sense::click());
        let sel = *selected == i;
        let bg = if sel { accent_bg() } else if resp.hovered() { BG_A1() } else { BG_A4() };
        ui.painter().rect_filled(r, CornerRadius::same(4), bg);
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            crate::i18n::trs(*label),
            regular(14.0),
            if sel { accent() } else { FG_A3() },
        );
        if resp.clicked() && !sel {
            *selected = i;
            changed = true;
        }
    }
    changed
}

/// Settings › Dropdown (320 wide, 2-pt well, 32-pt option with a chevron).
pub fn dropdown(ui: &mut Ui, id: &str, width: f32, options: &[&str], selected: &mut usize) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), BG_B2());
    let inner = rect.shrink(2.0);
    p.rect_filled(inner, CornerRadius::same(4), if resp.hovered() { BG_A1() } else { BG_A4() });
    let current = options.get(*selected).copied().unwrap_or("");
    p.text(pos2(inner.left() + 14.0, inner.center().y), Align2::LEFT_CENTER, crate::i18n::trs(current), regular(14.0), FG_A2());
    icon(ui, Rect::from_center_size(pos2(inner.right() - 26.0, inner.center().y), Vec2::splat(24.0)), "chevron-down", 24.0, FG_A2());
    let popup_id = ui.id().with(("dropdown", id));
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    let mut changed = false;
    // open where there is room, never over the button itself (a list pushed
    // up over its button sent the click to both and reopened at once)
    let screen = ui.ctx().screen_rect();
    let need = options.len() as f32 * 32.0 + 16.0;
    let below = screen.bottom() - 8.0 - rect.bottom();
    let above = rect.top() - screen.top() - 8.0;
    let (side, room) = if need <= below || below >= above { (egui::AboveOrBelow::Below, below) } else { (egui::AboveOrBelow::Above, above) };
    egui::popup::popup_above_or_below_widget(ui, popup_id, &resp, side, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(width - 12.0);
        egui::ScrollArea::vertical().max_height((room - 16.0).max(96.0)).show(ui, |ui| {
            for (i, opt) in options.iter().enumerate() {
                if menu_row(ui, opt, *selected == i, "").clicked() && *selected != i {
                    *selected = i;
                    changed = true;
                }
            }
        });
    });
    changed
}

/// Figma "option" row of the context menus (View Options, file / folder /
/// playlist menus): 48 tall, 14-pt sides, 10-pt gap, BG/A2 when hovered or
/// chosen, Regular 14 FG/A2, an optional two-tone icon and an accent check.
pub fn menu_item(ui: &mut Ui, icon: Option<&str>, label: &str, checked: bool) -> Response {
    let w = ui.available_width().max(257.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 48.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() || checked {
        p.rect_filled(rect, CornerRadius::same(6), BG_A2());
    }
    let mut x = rect.left() + 14.0;
    if let Some(name) = icon {
        icon_paint(ui, Rect::from_min_size(pos2(x, rect.center().y - 12.0), Vec2::splat(24.0)), name, if resp.hovered() { FG_1() } else { FG_A2() });
        x += 34.0;
    }
    ui.painter().text(pos2(x, rect.center().y), Align2::LEFT_CENTER, crate::i18n::trs(label), regular(14.0), if resp.hovered() { FG_1() } else { FG_A2() });
    if checked {
        icon_paint(ui, Rect::from_min_size(pos2(rect.right() - 14.0 - 24.0, rect.center().y - 12.0), Vec2::splat(24.0)), "check-active", accent());
    }
    resp
}

fn icon_paint(ui: &Ui, rect: Rect, name: &str, color: Color32) {
    icon(ui, rect, name, 24.0, color);
}

/// One row of a context menu / dropdown list.
pub fn menu_row(ui: &mut Ui, label: &str, checked: bool, shortcut: &str) -> Response {
    let w = ui.available_width().max(180.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), BG_A1());
    }
    let color = if checked { accent() } else if resp.hovered() { FG_1() } else { FG_A2() };
    ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, crate::i18n::trs(label), regular(14.0), color);
    if !shortcut.is_empty() {
        ui.painter().text(pos2(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, crate::i18n::trs(shortcut), regular(12.0), FG_A3());
    }
    resp
}

/// Flat button ("Browse"): BG/A4, 6-pt corners, SemiBold 14.
pub fn flat_button(ui: &mut Ui, label: &str, size: Vec2) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = if resp.hovered() { BG_A1() } else { BG_A4() };
    ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, crate::i18n::trs(label), semibold(14.0), FG_A2());
    resp
}

/// The seek bar of the Controls component: a 28-pt B2 well, an Accent-Bright
/// played region and an 8-pt accent handle.
pub fn seek_bar(ui: &mut Ui, rect: Rect, frac: f32, enabled: bool, id: &str) -> Option<f32> {
    let resp = ui.interact(rect, ui.id().with(("seek", id)), if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), BG_B2());
    let inner = rect.shrink(2.0);
    let mut out = None;
    let mut f = frac.clamp(0.0, 1.0);
    if enabled && (resp.dragged() || resp.clicked()) {
        if let Some(pos) = resp.interact_pointer_pos() {
            f = ((pos.x - inner.left()) / inner.width()).clamp(0.0, 1.0);
            out = Some(f);
        }
    }
    if enabled {
        let x = inner.left() + inner.width() * f;
        let played = Rect::from_min_max(inner.min, pos2(x.max(inner.left() + 8.0), inner.bottom()));
        p.rect_filled(played, CornerRadius::same(4), accent_bg());
        let knob = Rect::from_min_max(pos2((x - 8.0).max(inner.left()), inner.top()), pos2(x.max(inner.left() + 8.0), inner.bottom()));
        p.rect_filled(knob, CornerRadius::same(4), accent());
        if resp.hovered() {
            if let Some(pos) = resp.hover_pos() {
                p.vline(pos.x, inner.y_range(), Stroke::new(1.0_f32, FG_A4()));
            }
        }
    }
    out
}

/// The audio-track seek bar of "Player - Music": waveform ticks instead of a fill.
pub fn waveform_bar(ui: &mut Ui, rect: Rect, frac: f32, seed: u64, enabled: bool, peaks: Option<&[f32]>) -> Option<f32> {
    let resp = ui.interact(rect, ui.id().with("waveform"), if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), BG_B2());
    let inner = rect.shrink2(vec2(6.0, 4.0));
    let mut f = frac.clamp(0.0, 1.0);
    let mut out = None;
    if enabled && (resp.dragged() || resp.clicked()) {
        if let Some(pos) = resp.interact_pointer_pos() {
            f = ((pos.x - inner.left()) / inner.width()).clamp(0.0, 1.0);
            out = Some(f);
        }
    }
    let step = 4.0;
    let n = (inner.width() / step) as usize;
    let mut s = seed | 1;
    let cut = inner.left() + inner.width() * f;
    for i in 0..n {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        let x = inner.left() + i as f32 * step + 1.0;
        let amp = match peaks.filter(|p| !p.is_empty()) {
            Some(pk) => 0.08 + pk[(i * pk.len() / n.max(1)).min(pk.len() - 1)] * 0.86,
            None => 0.15 + (s % 1000) as f32 / 1000.0 * 0.6,
        };
        let h = inner.height() * amp;
        let color = if x <= cut { accent() } else { FG_A4() };
        p.vline(x, (inner.center().y - h / 2.0)..=(inner.center().y + h / 2.0), Stroke::new(1.5_f32, color));
    }
    if enabled {
        p.rect_filled(
            Rect::from_center_size(pos2(cut.max(inner.left() + 1.5), inner.center().y), vec2(3.0, inner.height() + 2.0)),
            CornerRadius::same(1),
            accent(),
        );
    }
    out
}

/// Volume component (88×28): a wedge that widens to the right, filled with a
/// green → olive → amber → red gradient up to the current volume. Click or
/// drag to set it, scroll over it to nudge it.
pub fn volume_wedge(ui: &mut Ui, rect: Rect, frac: f32) -> Option<f32> {
    // a few points of slack so the ends are easy to hit
    let resp = ui.interact(rect.expand2(vec2(4.0, 2.0)), ui.id().with("volume-wedge"), Sense::click_and_drag());
    let mut f = frac.clamp(0.0, 1.0);
    let mut out = None;
    if resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on() {
        if let Some(pos) = resp.interact_pointer_pos() {
            f = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            out = Some(f);
        }
    }
    if resp.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y + i.smooth_scroll_delta.x);
        if scroll.abs() > 0.0 {
            f = (f + scroll / 600.0).clamp(0.0, 1.0);
            out = Some(f);
        }
    }
    let hot = resp.hovered() || resp.dragged() || resp.is_pointer_button_down_on();
    let t = ui.ctx().animate_bool_with_time(resp.id.with("hot"), hot, 0.12);
    paint_volume_wedge_hot(ui, rect, f, t);
    if resp.dragged() || resp.is_pointer_button_down_on() {
        // live readout above the handle while dragging
        let x = wedge_fill_end(rect, f);
        let label = format!("{}%", (f * 100.0).round());
        let font = egui::FontId::proportional(12.0);
        let galley = ui.painter().layout_no_wrap(crate::i18n::trs(label), font, Color32::from_rgb(0xee, 0xee, 0xee));
        let size = galley.size() + vec2(12.0, 6.0);
        let bubble = Rect::from_center_size(pos2(x.clamp(rect.left() + size.x / 2.0, rect.right() - size.x / 2.0), rect.top() - 6.0 - size.y / 2.0), size);
        let fg = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, resp.id.with("readout")));
        fg.rect_filled(bubble, CornerRadius::same(5), Color32::from_rgb(0x2a, 0x2a, 0x2a));
        fg.rect_stroke(bubble, CornerRadius::same(5), Stroke::new(1.0_f32, Color32::from_rgb(0x3a, 0x3a, 0x3a)), egui::StrokeKind::Inside);
        fg.galley(bubble.center() - galley.size() / 2.0, galley, Color32::WHITE);
    }
    out
}

/// The volume wedge's look, at rest.
pub fn paint_volume_wedge(ui: &Ui, rect: Rect, f: f32) {
    paint_volume_wedge_hot(ui, rect, f, 0.0);
}

const WEDGE_TIP: f32 = 4.5; // half-height at the left tip

fn wedge_half(rect: Rect, x: f32) -> f32 {
    let t = ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
    WEDGE_TIP + (rect.height() / 2.0 - WEDGE_TIP) * t
}

fn wedge_fill_end(rect: Rect, f: f32) -> f32 {
    let x0 = rect.left() + WEDGE_TIP;
    x0 + (rect.right() - 1.5 - x0) * f.clamp(0.0, 1.0)
}

/// Outline of the wedge from `rect.left()` to `x_end`, `inset` points inside
/// the track: a round tip on the left, softly rounded corners on the right.
fn wedge_outline(rect: Rect, x_end: f32, inset: f32, corner: f32) -> Vec<Pos2> {
    let cy = rect.center().y;
    let tip_r = (WEDGE_TIP - inset).max(0.5);
    let tip_c = pos2(rect.left() + WEDGE_TIP, cy);
    let h_end = (wedge_half(rect, x_end) - inset).max(tip_r);
    let corner = corner.min((x_end - tip_c.x) / 2.0).min(h_end / 2.0).max(0.0);
    let mut pts = Vec::new();
    // left tip: a half circle from the bottom round to the top
    for i in 0..=10 {
        let a = std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 10.0;
        pts.push(tip_c + vec2(a.cos(), a.sin()) * tip_r);
    }
    // top edge to the top-right corner
    let top = |x: f32| cy - (wedge_half(rect, x) - inset).max(tip_r);
    let bot = |x: f32| cy + (wedge_half(rect, x) - inset).max(tip_r);
    if corner > 0.2 {
        let c = pos2(x_end - corner, top(x_end) + corner);
        for i in 0..=4 {
            let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_2 * i as f32 / 4.0;
            pts.push(c + vec2(a.cos(), a.sin()) * corner);
        }
        let c = pos2(x_end - corner, bot(x_end) - corner);
        for i in 0..=4 {
            let a = std::f32::consts::FRAC_PI_2 * i as f32 / 4.0;
            pts.push(c + vec2(a.cos(), a.sin()) * corner);
        }
    } else {
        pts.push(pos2(x_end, top(x_end)));
        pts.push(pos2(x_end, bot(x_end)));
    }
    pts
}

/// Fills a convex outline with a colour that depends on x, with a one-pixel
/// feathered edge (egui's plain meshes have no anti-aliasing).
fn fill_convex_gradient(ui: &Ui, pts: &[Pos2], color: impl Fn(f32) -> Color32) {
    let n = pts.len();
    if n < 3 {
        return;
    }
    let feather = 1.0 / ui.ctx().pixels_per_point();
    let centre = pts.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / n as f32;
    // the outline runs counter-clockwise on screen; outward normals point away from the centre
    let normal = |i: usize| -> Vec2 {
        let prev = pts[(i + n - 1) % n];
        let next = pts[(i + 1) % n];
        let e1 = (pts[i] - prev).normalized();
        let e2 = (next - pts[i]).normalized();
        let mut m = vec2(e1.y + e2.y, -(e1.x + e2.x)).normalized();
        if m.dot(pts[i].to_vec2() - centre) < 0.0 {
            m = -m;
        }
        m
    };
    let mut mesh = Mesh::default();
    let c0 = mesh.vertices.len() as u32;
    mesh.colored_vertex(centre.to_pos2(), color(centre.x));
    for (i, p) in pts.iter().enumerate() {
        let nm = normal(i) * (feather / 2.0);
        mesh.colored_vertex(*p - nm, color(p.x)); // inner (opaque)
        mesh.colored_vertex(*p + nm, Color32::TRANSPARENT); // outer (feather)
        let _ = i;
    }
    for i in 0..n as u32 {
        let j = (i + 1) % n as u32;
        let (ai, ao) = (c0 + 1 + i * 2, c0 + 2 + i * 2);
        let (bi, bo) = (c0 + 1 + j * 2, c0 + 2 + j * 2);
        mesh.add_triangle(c0, ai, bi);
        mesh.add_triangle(ai, ao, bi);
        mesh.add_triangle(bi, ao, bo);
    }
    ui.painter().add(mesh);
}

/// The wedge, `hot` 0…1 while the pointer is on it (brighter track, handle).
pub fn paint_volume_wedge_hot(ui: &Ui, rect: Rect, f: f32, hot: f32) {
    let f = f.clamp(0.0, 1.0);
    let track = lerp(BG_B2(), Color32::from_rgb(0x06, 0x06, 0x06), hot);
    let full = wedge_outline(rect, rect.right(), 0.0, 3.0);
    fill_convex_gradient(ui, &full, |_| track);
    let stops = [
        (0.0, Color32::from_rgb(0x6f, 0xb4, 0x12)),
        (0.45, Color32::from_rgb(0x8c, 0xa0, 0x16)),
        (0.8, Color32::from_rgb(0xc9, 0x93, 0x1f)),
        (1.0, Color32::from_rgb(0xd8, 0x5a, 0x1e)),
    ];
    let grad = |x: f32| -> Color32 {
        let t = ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        for w in stops.windows(2) {
            if t <= w[1].0 {
                return lerp(w[0].1, w[1].1, (t - w[0].0) / (w[1].0 - w[0].0));
            }
        }
        stops[3].1
    };
    let x1 = wedge_fill_end(rect, f);
    if f > 0.001 {
        let fill = wedge_outline(rect, x1.max(rect.left() + WEDGE_TIP + 0.5), 1.5, 2.0);
        let lift = 0.12 * hot;
        fill_convex_gradient(ui, &fill, |x| lerp(grad(x), Color32::WHITE, lift));
    }
    if hot > 0.01 {
        // a slim handle at the level
        let h = wedge_half(rect, x1) - 0.5;
        let handle = Rect::from_center_size(pos2(x1.max(rect.left() + 3.0), rect.center().y), vec2(2.5, h * 2.0));
        ui.painter().rect_filled(handle, CornerRadius::same(1), Color32::from_rgba_unmultiplied(0xf2, 0xf2, 0xf2, (230.0 * hot) as u8));
    }
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Search field: BG/A5 pill with a search icon and FG/A4 placeholder.
pub fn search_field(ui: &mut Ui, rect: Rect, text: &mut String, id: egui::Id) -> Response {
    ui.painter().rect_filled(rect, CornerRadius::same(6), BG_A5());
    icon(ui, Rect::from_min_size(pos2(rect.left() + 8.0, rect.center().y - 12.0), Vec2::splat(24.0)), "search", 24.0, FG_A2());
    let edit_rect = Rect::from_min_max(pos2(rect.left() + 42.0, rect.top()), pos2(rect.right() - 8.0, rect.bottom()));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(edit_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.style_mut().visuals.extreme_bg_color = Color32::TRANSPARENT;
    child.style_mut().visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    child.style_mut().visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    child.style_mut().visuals.widgets.active.bg_stroke = Stroke::NONE;
    child.style_mut().visuals.selection.stroke = Stroke::NONE;
    child.add(
        egui::TextEdit::singleline(text)
            .id(id)
            .frame(false)
            .font(regular(14.0))
            .text_color(FG_A1())
            .hint_text(egui::RichText::new(crate::i18n::tr("Search")).color(FG_A3()).font(regular(14.0)))
            .desired_width(edit_rect.width())
            .margin(egui::Margin::ZERO),
    )
}

/// Rounded image/texture painter used for thumbnails.
pub fn paint_texture_rounded(ui: &Ui, rect: Rect, tex: &egui::TextureHandle, radius: u8, cover: bool) {
    let size = tex.size_vec2();
    let (uv, target) = if cover {
        // crop to fill
        let ra = rect.width() / rect.height();
        let ta = size.x / size.y;
        let uv = if ta > ra {
            let w = ra / ta;
            Rect::from_min_max(pos2((1.0 - w) / 2.0, 0.0), pos2((1.0 + w) / 2.0, 1.0))
        } else {
            let h = ta / ra;
            Rect::from_min_max(pos2(0.0, (1.0 - h) / 2.0), pos2(1.0, (1.0 + h) / 2.0))
        };
        (uv, rect)
    } else {
        (Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::app::fit_rect_pub(rect, size))
    };
    ui.painter().add(egui::Shape::Rect(
        egui::epaint::RectShape::filled(target, CornerRadius::same(radius), Color32::WHITE)
            .with_texture(tex.id(), uv),
    ));
}

/// 0 → 1 as `on` turns true, eased; jumps when the system asks for less motion.
pub fn ease(ctx: &egui::Context, id: egui::Id, on: bool, secs: f32) -> f32 {
    if crate::platform::reduce_motion() {
        return on as u8 as f32;
    }
    egui::emath::easing::cubic_out(ctx.animate_bool_with_time(id, on, secs))
}

/// Stroke helper with the inside stroke kind used by Figma borders.
pub fn border(ui: &Ui, rect: Rect, radius: u8, width: f32, color: Color32) {
    ui.painter().rect_stroke(rect, CornerRadius::same(radius), Stroke::new(width, color), StrokeKind::Inside);
}

/// Outline of a rounded rectangle (clockwise in screen space, 8 points per corner).
pub fn rounded_outline(r: Rect, radius: f32) -> Vec<Pos2> {
    let mut pts = Vec::new();
    let corners = [
        (pos2(r.right() - radius, r.top() + radius), -90.0f32),
        (pos2(r.right() - radius, r.bottom() - radius), 0.0),
        (pos2(r.left() + radius, r.bottom() - radius), 90.0),
        (pos2(r.left() + radius, r.top() + radius), 180.0),
    ];
    for (c, start) in corners {
        for i in 0..=8 {
            let a = (start + 90.0 * i as f32 / 8.0).to_radians();
            pts.push(pos2(c.x + radius * a.cos(), c.y + radius * a.sin()));
        }
    }
    pts
}

/// Keeps the part of a convex polygon on the left of the line a → b
/// (Sutherland–Hodgman against one edge).
pub fn clip_left_of(poly: &[Pos2], a: Pos2, b: Pos2) -> Vec<Pos2> {
    let side = |p: Pos2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let mut out = Vec::new();
    for i in 0..poly.len() {
        let p = poly[i];
        let q = poly[(i + 1) % poly.len()];
        let (sp, sq) = (side(p), side(q));
        if sp <= 0.0 {
            out.push(p);
        }
        if (sp <= 0.0) != (sq <= 0.0) {
            let t = sp / (sp - sq);
            out.push(pos2(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t));
        }
    }
    out
}
