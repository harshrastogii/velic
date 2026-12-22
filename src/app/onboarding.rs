//! First-run onboarding (Figma frames "Onboarding", 1090×759):
//! 0 — welcome and media folder, 1 — theme and accent colour over a live
//! preview of the player, 2 — the basic keyboard shortcuts.

use super::settings::Val;
use super::*;
use crate::design::{self as d, *};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Sense, Shape, Stroke, Ui, Vec2};

// the theme tiles show their theme, whichever one is on
const LIGHT_TILE: Color32 = Color32::from_rgb(0xe9, 0xe9, 0xe9);
const DARK_TILE: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2a);
pub const ONB_W: f32 = 1090.0;
pub const ONB_H: f32 = 759.0;

/// Where the "onboarded" marker and the saved settings live.
pub fn store_dir() -> Option<PathBuf> {
    crate::platform::data_dir()
}

pub fn onboarded() -> bool {
    store_dir().map(|d| d.join("onboarded").exists()).unwrap_or(true)
}

fn mark_onboarded() {
    if let Some(dir) = store_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("onboarded"), "1\n");
    }
}

/// A 100×32 button with 6-pt corners and SemiBold 16 text.
fn onb_button(ui: &mut Ui, rect: Rect, label: &str, primary: bool) -> egui::Response {
    let resp = ui.interact(rect, ui.id().with(("onb-btn", label)), Sense::click());
    let p = ui.painter();
    if primary {
        let fill = if resp.hovered() { d::lerp(d::accent_raw(), Color32::WHITE, 0.12) } else { d::accent_raw() };
        p.rect_filled(rect, CornerRadius::same(6), fill);
        p.text(rect.center(), Align2::CENTER_CENTER, crate::i18n::trs(label), semibold(16.0), Color32::from_rgb(0x16, 0x16, 0x16));
    } else {
        p.rect_filled(rect, CornerRadius::same(6), if resp.hovered() { BG_A1() } else { BG_A3() });
        p.text(rect.center(), Align2::CENTER_CENTER, crate::i18n::trs(label), semibold(16.0), if resp.hovered() { FG_1() } else { FG_A2() });
    }
    resp
}

/// A keycap: BG/A3, 3-pt #373737 border, 12-pt corners and a solid 6-pt
/// drop below; Light 16 FG/1.
fn keycap(ui: &Ui, x: f32, cy: f32, label: &str, pad_x: f32) -> f32 {
    let tw = d::text_width(ui, label, light(16.0));
    let r = Rect::from_min_size(pos2(x, cy - 21.0), vec2(tw + pad_x * 2.0 + 6.0, 42.0));
    let p = ui.painter();
    p.rect_filled(r.translate(vec2(0.0, 6.0)), CornerRadius::same(12), Color32::from_rgba_unmultiplied(92, 92, 92, 64));
    p.rect_filled(r, CornerRadius::same(12), BG_A3());
    p.rect_stroke(r, CornerRadius::same(12), Stroke::new(3.0_f32, Color32::from_rgb(0x37, 0x37, 0x37)), egui::StrokeKind::Inside);
    p.text(r.center(), Align2::CENTER_CENTER, crate::i18n::trs(label), light(16.0), FG_1());
    r.width()
}

/// The player at 55 % (1056×594): the same top bar, video well and controls
/// bar the app draws, so a new accent shows up in place.
fn player_preview(ui: &mut Ui, rect: Rect) {
    let s = rect.width() / 1920.0;
    let p = ui.painter().clone();
    let at = |x: f32, y: f32| pos2(rect.left() + x * s, rect.top() + y * s);
    p.rect_filled(rect, CornerRadius::ZERO, BG_B2());
    // top bar
    let top = Rect::from_min_size(rect.min, vec2(rect.width(), 40.0 * s));
    p.rect_filled(top, CornerRadius::ZERO, BG_A3());
    d::icon(ui, Rect::from_center_size(at(25.0, 20.0), Vec2::splat(24.0 * s)), "velic", 24.0 * s, accent());
    for (x, name) in [(1788.0, "minimize"), (1824.0, "maximize"), (1860.0, "fullscreen"), (1896.0, "close")] {
        d::icon(ui, Rect::from_center_size(at(x, 20.0), Vec2::splat(24.0 * s)), name, 24.0 * s, FG_A2());
    }
    // controls bar
    let bar = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 54.0 * s), rect.max);
    p.rect_filled(bar, CornerRadius::ZERO, BG_A3());
    let cy = 1080.0 - 27.0;
    let ic = |name: &str, x: f32, c: Color32| d::icon(ui, Rect::from_center_size(at(x, cy), Vec2::splat(24.0 * s)), name, 24.0 * s, c);
    ic("previous", 35.0, FG_A2());
    p.rect_filled(Rect::from_min_size(at(58.0, cy - 14.0), vec2(54.0 * s, 28.0 * s)), CornerRadius::same((6.0 * s) as u8), accent());
    ic("play", 85.0, Color32::from_rgb(0x16, 0x16, 0x16));
    ic("next", 135.0, FG_A2());
    p.text(at(208.0, cy), Align2::CENTER_CENTER, crate::i18n::trs("00:02:10"), regular(15.0 * s), FG_A2());
    let seek = Rect::from_min_max(at(266.0, cy - 14.0), at(1492.0, cy + 14.0));
    p.rect_filled(seek, CornerRadius::same(3), BG_B2());
    let f = 0.084;
    let fill = Rect::from_min_size(seek.min + vec2(1.0, 1.0), vec2((seek.width() - 2.0) * f, seek.height() - 2.0));
    p.rect_filled(fill, CornerRadius::same(2), accent_bg());
    p.rect_filled(Rect::from_center_size(pos2(fill.right(), seek.center().y), vec2(8.0 * s, seek.height())), CornerRadius::same(2), accent());
    p.text(at(1537.0, cy), Align2::CENTER_CENTER, crate::i18n::trs("00:25:40"), regular(15.0 * s), FG_A2());
    ic("volume-high", 1608.0, FG_A2());
    ic("audio", 1751.0, FG_A2());
    ic("subtitles", 1793.0, FG_A2());
    ic("playback_settings", 1835.0, FG_A2());
    ic("lists", 1885.0, FG_A2());
    let _ = d::volume_wedge(ui, Rect::from_min_max(at(1630.0, cy - 14.0), at(1718.0, cy + 14.0)), 0.4);
}

impl VelicApp {
    pub(super) fn draw_onboarding(&mut self, ctx: &egui::Context) {
        let Some(step) = self.ui.onboarding else { return };
        let screen = ctx.screen_rect();
        super::raise_scrim(ctx, egui::Id::new("onboarding-scrim"));
        egui::Area::new(egui::Id::new("onboarding-scrim"))
            .fixed_pos(screen.min)
            .order(super::SCRIM_ORDER)
            .show(ctx, |ui| {
                ui.painter().rect_filled(screen, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0x0e, 0x0e, 0x0e, 235));
                ui.allocate_rect(screen, Sense::click());
            });
        let frame = Rect::from_center_size(screen.center(), vec2(ONB_W, ONB_H));
        let mut next: Option<Option<usize>> = None;
        egui::Area::new(egui::Id::new("onboarding"))
            .fixed_pos(frame.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let p = ui.painter().clone();
                p.add(egui::epaint::Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(97) }.as_shape(frame, CornerRadius::same(14)));
                p.rect_filled(frame, CornerRadius::same(14), BG_B1());
                let at = |x: f32, y: f32| frame.min + vec2(x, y);
                let next_r = Rect::from_min_size(at(ONB_W - 62.0 - 100.0, ONB_H - 56.0 - 32.0), vec2(100.0, 32.0));
                let back_r = next_r.translate(vec2(-108.0, 0.0));
                match step {
                    0 => {
                        d::icon(ui, Rect::from_min_size(at(ONB_W / 2.0 + 0.5 - 70.5, 116.0), Vec2::splat(141.0)), "velic", 141.0, accent());
                        p.text(at(ONB_W / 2.0, 286.0), Align2::CENTER_TOP, crate::i18n::trs("Welcome to Velic!"), light(32.0), FG_1());
                        let body = "Velic is a free and open source player for video and music. It opens almost any file, network stream or disc, and works the same on macOS, Windows and Linux.";
                        let mut job = egui::text::LayoutJob::single_section(crate::i18n::trs(body), egui::TextFormat { font_id: light(16.0), color: FG_A1(), line_height: Some(28.0), ..Default::default() });
                        job.wrap.max_width = 595.0;
                        let galley = ui.fonts(|f| f.layout_job(job));
                        p.galley(at(248.0, 362.0), galley, FG_A1());
                        p.text(at(248.0, 500.0), Align2::LEFT_TOP, crate::i18n::trs("Choose a Media Folder to get started with"), regular(14.0), FG_A2());
                        let field = Rect::from_min_size(at(248.0, 533.0), vec2(595.0 - 10.0 - 114.0, 36.0));
                        p.rect_filled(field, CornerRadius::same(6), BG_B2());
                        d::border(ui, field, 6, 2.0, BG_A4());
                        let shown = if self.ui.onb_folder.is_empty() { crate::i18n::trs("No folder chosen yet") } else { self.ui.onb_folder.clone() };
                        d::text_clipped(ui, pos2(field.left() + 12.0, field.center().y), Align2::LEFT_CENTER, &shown, regular(16.0), if self.ui.onb_folder.is_empty() { FG_A3() } else { FG_2() }, field.width() - 30.0);
                        let browse = Rect::from_min_size(pos2(field.right() + 10.0, field.top()), vec2(114.0, 36.0));
                        let bresp = ui.interact(browse, ui.id().with("onb-browse"), Sense::click());
                        p.rect_filled(browse, CornerRadius::same(6), if bresp.hovered() { BG_A1() } else { BG_A3() });
                        p.text(browse.center(), Align2::CENTER_CENTER, crate::i18n::trs("Browse"), regular(16.0), if bresp.hovered() { FG_1() } else { FG_A2() });
                        if bresp.clicked() {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                self.ui.onb_folder = dir.display().to_string();
                            }
                        }
                        if onb_button(ui, next_r, "Next", true).clicked() {
                            next = Some(Some(1));
                        }
                    }
                    1 => {
                        player_preview(ui, Rect::from_min_size(at(17.0, 19.0), vec2(1056.0, 594.0)));
                        p.text(at(ONB_W / 2.0, 194.0), Align2::CENTER_CENTER, crate::i18n::trs("Select your preferred theme and color."), light(24.0), FG_A1());
                        // Light / Dark / System, centred on 389, 545 and 701
                        let theme = self.ui.settings.index("general.theme");
                        for (i, (label, idx)) in [("Light", 1usize), ("Dark", 0), ("System", 2)].iter().enumerate() {
                            let cx = 389.0 + 156.0 * i as f32;
                            let tile = Rect::from_center_size(at(cx, 344.0), Vec2::splat(100.0));
                            let resp = ui.interact(tile.expand(12.0), ui.id().with(("onb-theme", i)), Sense::click());
                            match i {
                                0 => {
                                    p.rect_filled(tile, CornerRadius::same(12), LIGHT_TILE);
                                }
                                1 => {
                                    p.rect_filled(tile, CornerRadius::same(12), DARK_TILE);
                                }
                                _ => {
                                    p.rect_filled(tile, CornerRadius::same(12), LIGHT_TILE);
                                    // dark part left of the 238.7° diagonal (16 pt in at the top, 75 at the bottom)
                                    let outline = d::rounded_outline(tile, 12.0);
                                    let dark = d::clip_left_of(&outline, pos2(tile.left() + 75.0, tile.bottom()), pos2(tile.left() + 16.0, tile.top()));
                                    p.add(Shape::convex_polygon(dark, DARK_TILE, Stroke::NONE));
                                }
                            }
                            p.rect_stroke(tile, CornerRadius::same(12), Stroke::new(1.0_f32, d::LINE()), egui::StrokeKind::Outside);
                            if theme == *idx {
                                p.rect_stroke(tile.expand(12.0), CornerRadius::same(19), Stroke::new(4.0_f32, accent()), egui::StrokeKind::Inside);
                            } else if resp.hovered() {
                                p.rect_stroke(tile.expand(12.0), CornerRadius::same(19), Stroke::new(2.0_f32, BG_A1()), egui::StrokeKind::Inside);
                            }
                            p.text(at(cx, 433.0), Align2::CENTER_CENTER, crate::i18n::trs(*label), light(16.0), FG_A2());
                            if resp.clicked() {
                                self.ui.settings.set("general.theme", Val::I(*idx));
                                self.apply_settings_pub(ctx, "general.theme");
                            }
                        }
                        // accent swatches: 64-pt frames 80 apart, a 40-pt dot,
                        // the chosen one ringed at 30 % and the rest at 50 %
                        let cur = d::accent_raw();
                        for (i, c) in ACCENTS.iter().enumerate() {
                            let center = at(41.0 + 32.0 + 80.0 * i as f32, 655.0 + 32.0);
                            let hit = Rect::from_center_size(center, Vec2::splat(64.0));
                            let resp = ui.interact(hit, ui.id().with(("onb-accent", i)), Sense::click());
                            if *c == cur {
                                p.circle_stroke(center, 28.0, Stroke::new(4.0_f32, c.gamma_multiply(0.3)));
                                p.circle_filled(center, 20.0, *c);
                            } else {
                                let a = if resp.hovered() { 0.75 } else { 0.5 };
                                p.circle_filled(center, 20.0, d::lerp(BG_B1(), *c, a));
                            }
                            if resp.clicked() {
                                self.ui.settings.set("general.accent", Val::I(i));
                                self.apply_settings_pub(ctx, "general.accent");
                            }
                        }
                        if onb_button(ui, back_r, "Back", false).clicked() {
                            next = Some(Some(0));
                        }
                        if onb_button(ui, next_r, "Next", true).clicked() {
                            next = Some(Some(2));
                        }
                    }
                    _ => {
                        p.text(at(ONB_W / 2.0, 81.0), Align2::CENTER_CENTER, crate::i18n::trs("Learn the basic keyboard shortcuts."), regular(24.0), FG_A1());
                        let left: [(&str, &[&str]); 6] = [
                            ("Play / Pause", &["Space"]),
                            ("Seek Backward / Forward", &["\u{2190}", "/", "\u{2192}"]),
                            ("Previous / Next Item", &["<", "/", ">"]),
                            ("Previous / Next Frame", &[",", "/", "."]),
                            ("Cycle Subtitle Track", &["V"]),
                            ("Cycle Audio Track", &["B"]),
                        ];
                        let right: [(&str, &[&str]); 6] = [
                            ("Toggle Fullscreen", &["F"]),
                            ("Increase / Decrease Volume", &["\u{2191}", "/", "\u{2193}"]),
                            ("Show / Hide Queue", &["Q"]),
                            ("Show / Hide File Browser", &["L"]),
                            ("Take a Snapshot", &["SHIFT", "+", "S"]),
                            ("Record", &["SHIFT", "+", "R"]),
                        ];
                        for (col_x, rows) in [(62.0, left), (605.0, right)] {
                            for (i, (label, keys)) in rows.iter().enumerate() {
                                let cy = frame.top() + 175.0 + 82.0 * i as f32;
                                p.text(pos2(frame.left() + col_x, cy), Align2::LEFT_CENTER, crate::i18n::trs(*label), light(16.0), FG_A1());
                                let mut x = frame.left() + col_x + 240.0;
                                let pair = keys.contains(&"/");
                                for k in keys.iter() {
                                    match *k {
                                        "/" => {
                                            p.text(pos2(x, cy), Align2::LEFT_CENTER, crate::i18n::trs("/"), light(16.0), FG_A1());
                                            x += d::text_width(ui, "/", light(16.0)) + 10.0;
                                        }
                                        "+" => x -= 6.0, // SHIFT and its key sit 4 pt apart
                                        _ => {
                                            let w = keycap(ui, x, cy, k, if pair && *k != "SHIFT" { 12.0 } else { 20.0 });
                                            x += w + 10.0;
                                        }
                                    }
                                }
                            }
                        }
                        p.text(at(62.0, 685.0), Align2::LEFT_CENTER, crate::i18n::trs("Find the full list in the menu."), regular(16.0), FG_A3());
                        if onb_button(ui, back_r, "Back", false).clicked() {
                            next = Some(Some(1));
                        }
                        if onb_button(ui, next_r, "Finish", true).clicked() {
                            next = Some(None);
                        }
                    }
                }
            });
        if let Some(n) = next {
            if step == 0 && n == Some(1) && !self.ui.onb_folder.is_empty() {
                let dir = PathBuf::from(&self.ui.onb_folder);
                if dir.is_dir() {
                    self.add_paths(vec![dir], false);
                }
            }
            if n.is_none() && self.screenshot_path.is_none() {
                mark_onboarded();
            }
            self.ui.onboarding = n;
        }
    }
}
