//! Full screen: the picture always fills the screen, and the title row, the
//! Controls bar and the side panels lie on top of it. They come and go with
//! the pointer, and the picture never changes size for them.

use super::views::{PANEL_W, RAIL_W, TOPBAR_H};
use super::*;
use crate::design as d;
use egui::{pos2, vec2, Color32, CornerRadius, Rect, Sense, Ui};

/// Space below the floating Controls bar.
const GAP: f32 = 28.0;
/// Its widest, on large screens.
const MAX_W: f32 = 1120.0;
const RADIUS: u8 = 14;

impl VelicApp {
    /// Whether the bars lie on the picture. Customize Player keeps them docked.
    pub(super) fn floating(&self) -> bool {
        self.fullscreen && self.ui.in_player && !self.customizing()
    }

    /// How far things at the bottom of the screen stay up to be clear of the
    /// floating Controls bar (0 when there is none).
    pub(super) fn bar_clearance(&self) -> f32 {
        if self.floating() && self.ui.settings.flag("interface.fs_controls") {
            GAP + self.controls_height() + 14.0
        } else {
            0.0
        }
    }

    /// Everything on top of the full-screen picture. `no_title` leaves out the
    /// title row (Settings › Interface › Show window decorations).
    pub(super) fn draw_floating(&mut self, ctx: &egui::Context, hidden: bool, no_title: bool) {
        let screen = ctx.screen_rect();
        let bars = !hidden && self.ui.settings.flag("interface.fs_controls");
        let shown = d::ease(ctx, egui::Id::new("fs-bars"), bars, 0.18);
        self.ui.rt.bar_cover = if bars { self.bar_clearance() / screen.height().max(1.0) } else { 0.0 };
        if hidden {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }
        let (left, right) = (!hidden && self.ui.player_panel, !hidden && self.ui.side.open);
        if left {
            self.draw_player_panel(ctx);
        }
        if right {
            self.draw_side(ctx);
        }
        if shown <= 0.01 {
            return;
        }
        if !no_title {
            self.float_title(ctx, Rect::from_min_size(screen.min, vec2(screen.width(), TOPBAR_H)), shown);
        }
        // centred in what the side panels leave free
        let free = Rect::from_min_max(
            screen.min + vec2(if left { RAIL_W + PANEL_W } else { 0.0 }, 0.0),
            screen.max - vec2(if right { super::side::SIDE_W } else { 0.0 }, 0.0),
        );
        let h = self.controls_height();
        // only for measuring text
        let ruler = Ui::new(ctx.clone(), egui::Id::new("fs-ruler"), egui::UiBuilder::new().max_rect(free));
        let w = MAX_W.max(self.bar_min_width(&ruler)).min(free.width() - 32.0);
        let rect = Rect::from_min_size(pos2(free.center().x - w / 2.0, screen.bottom() - GAP - h), vec2(w, h));
        // no larger than the bar: clicks beside it belong to the picture
        egui::Area::new(egui::Id::new("fs-controls")).order(egui::Order::Middle).fixed_pos(rect.min).constrain(false).fade_in(false).show(ctx, |ui| {
            ui.set_opacity(shown);
            self.glass_plate(ui, rect);
            let _glass = d::glass(true);
            let mut bar = ui.new_child(egui::UiBuilder::new().id_salt("bar").max_rect(rect));
            self.draw_bar_rows(&mut bar, rect);
        });
    }

    fn float_title(&mut self, ctx: &egui::Context, rect: Rect, shown: f32) {
        // the shade belongs to the picture's layer: always below the side panels
        let p = ctx.layer_painter(egui::LayerId::background());
        let shade = |y0: f32, y1: f32, a0: f32, a1: f32| {
            let mut m = egui::Mesh::default();
            for (y, a) in [(y0, a0), (y1, a1)] {
                let c = Color32::from_black_alpha((a * shown) as u8);
                m.colored_vertex(pos2(rect.left(), rect.top() + y), c);
                m.colored_vertex(pos2(rect.right(), rect.top() + y), c);
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(1, 2, 3);
            p.add(m);
        };
        shade(0.0, TOPBAR_H, 200.0, 140.0);
        shade(TOPBAR_H, TOPBAR_H + 24.0, 140.0, 45.0);
        shade(TOPBAR_H + 24.0, TOPBAR_H + 60.0, 45.0, 0.0);
        egui::Area::new(egui::Id::new("fs-title")).order(egui::Order::Middle).fixed_pos(rect.min).constrain(false).fade_in(false).show(ctx, |ui| {
            ui.set_opacity(shown);
            ui.allocate_rect(rect, Sense::hover());
            let _glass = d::glass(true);
            self.topbar_ui(ui, rect);
        });
    }

    /// Frosted dark glass: the picture behind `rect`, blurred and darkened.
    fn glass_plate(&self, ui: &mut Ui, rect: Rect) {
        ui.allocate_rect(rect, Sense::hover());
        let p = ui.painter();
        let radius = CornerRadius::same(RADIUS);
        p.add(egui::epaint::Shadow { offset: [0, 6], blur: 28, spread: 0, color: Color32::from_black_alpha(120) }.as_shape(rect, radius));
        if let Some((tex, at, uv)) = self.ui.rt.glass_src {
            // the average of shifted copies, spread evenly over a disc
            const N: usize = 36;
            for i in 0..N {
                let r = 34.0 * ((i as f32 + 0.5) / N as f32).sqrt();
                let a = i as f32 * 2.399_963;
                let part = part_of(rect.translate(vec2(r * a.cos(), r * a.sin())), at, uv);
                let tint = Color32::from_white_alpha((255.0 / (i + 1) as f32).round() as u8);
                p.add(egui::Shape::Rect(egui::epaint::RectShape::filled(rect, radius, tint).with_texture(tex, part)));
            }
        }
        p.rect_filled(rect, radius, Color32::from_rgba_unmultiplied(0x10, 0x10, 0x10, 178));
        d::border(ui, rect, RADIUS, 1.0, Color32::from_white_alpha(24));
    }
}

/// The part of a texture that lies under `r` when its `uv` part is drawn at `at`.
fn part_of(r: Rect, at: Rect, uv: Rect) -> Rect {
    let k = uv.size() / at.size().max(vec2(1.0, 1.0));
    let map = |p: egui::Pos2| (uv.min + (p - at.min) * k).clamp(uv.min, uv.max);
    Rect::from_min_max(map(r.min), map(r.max))
}

/// A full-height side panel: beside the picture, or on top of it below the
/// title row in full screen.
#[allow(clippy::too_many_arguments)]
pub(super) fn side_panel(ctx: &egui::Context, id: &'static str, right: bool, width: f32, fill: Color32, margin: egui::Margin, floating: bool, add: impl FnOnce(&mut Ui)) {
    if floating {
        let screen = ctx.screen_rect();
        let x = if right { screen.right() - width } else { screen.left() };
        let rect = Rect::from_min_max(pos2(x, screen.top() + TOPBAR_H), pos2(x + width, screen.bottom()));
        egui::Area::new(egui::Id::new((id, "fs"))).order(egui::Order::Middle).fixed_pos(rect.min).constrain(false).fade_in(false).show(ctx, |ui| {
            // clicks between its controls stay in the panel
            ui.allocate_rect(rect, Sense::click_and_drag());
            ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
            let mut inner = ui.new_child(egui::UiBuilder::new().id_salt("panel").max_rect(rect - margin));
            inner.shrink_clip_rect(rect);
            add(&mut inner);
        });
        return;
    }
    let panel = if right { egui::SidePanel::right(id) } else { egui::SidePanel::left(id) };
    panel
        .exact_width(width)
        .resizable(false)
        .frame(egui::Frame::NONE.fill(fill).inner_margin(margin))
        .show_separator_line(false)
        .show(ctx, add);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_shows_what_is_behind_it() {
        let at = Rect::from_min_size(pos2(100.0, 0.0), vec2(200.0, 100.0));
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 0.5));
        let part = part_of(Rect::from_min_size(pos2(150.0, 50.0), vec2(100.0, 25.0)), at, uv);
        assert_eq!(part, Rect::from_min_max(pos2(0.25, 0.25), pos2(0.75, 0.375)));
        // never past the edge of the picture
        assert!(uv.contains_rect(part_of(Rect::from_min_size(pos2(0.0, 90.0), vec2(400.0, 50.0)), at, uv)));
    }
}
