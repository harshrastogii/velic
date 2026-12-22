//! Colors, icons and small widgets drawn to match VLC's macOS dark look.

use egui::{
    vec2, Color32, CornerRadius, Stroke,
};

pub const BG: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2a);
pub const TEXT: Color32 = Color32::from_rgb(0xe9, 0xe9, 0xe9);
pub const ORANGE: Color32 = Color32::from_rgb(0xf2, 0x8c, 0x1e);

pub fn install(ctx: &egui::Context) {
    // Popups, menus, tooltips and the remaining egui dialogs use the Figma
    // dark tokens (BG/A3 surfaces, BG/A1 hover, FG/A2 text, 6-pt corners).
    use crate::design::{BG_A1, BG_A3, BG_A4, BG_A5, BG_B1, BG_B2, FG_1, FG_2, FG_A2};
    let light = crate::design::is_light();
    let mut visuals = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
    visuals.panel_fill = BG_B1();
    visuals.window_fill = if light { Color32::from_rgba_unmultiplied(250, 250, 250, 248) } else { Color32::from_rgba_unmultiplied(25, 25, 25, 242) };
    visuals.extreme_bg_color = BG_B2();
    visuals.faint_bg_color = BG_A5();
    visuals.code_bg_color = BG_A4();
    visuals.override_text_color = None;
    visuals.widgets.noninteractive.bg_fill = BG_A3();
    visuals.widgets.noninteractive.weak_bg_fill = BG_A3();
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BG_A1());
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, FG_A2());
    for (w, bg, fg) in [
        (&mut visuals.widgets.inactive, BG_A4(), FG_A2()),
        (&mut visuals.widgets.hovered, BG_A1(), FG_1()),
        (&mut visuals.widgets.active, BG_A1(), FG_1()),
        (&mut visuals.widgets.open, BG_A1(), FG_2()),
    ] {
        w.bg_fill = bg;
        w.weak_bg_fill = bg;
        w.bg_stroke = Stroke::NONE;
        w.fg_stroke = Stroke::new(1.0_f32, fg);
        w.corner_radius = CornerRadius::same(4);
        w.expansion = 0.0;
    }
    visuals.selection.bg_fill = crate::design::accent_bg();
    visuals.selection.stroke = Stroke::new(1.0_f32, crate::design::accent());
    visuals.hyperlink_color = crate::design::accent();
    visuals.window_stroke = Stroke::NONE;
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.window_shadow = egui::epaint::Shadow { offset: [0, 8], blur: 15, spread: 0, color: Color32::from_black_alpha(90) };
    visuals.popup_shadow = egui::epaint::Shadow { offset: [0, 8], blur: 15, spread: 0, color: Color32::from_black_alpha(117) };
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = vec2(6.0, 4.0);
    style.spacing.button_padding = vec2(10.0, 5.0);
    style.spacing.menu_margin = egui::Margin::same(4);
    style.spacing.window_margin = egui::Margin::same(16);
    style.spacing.interact_size.y = 28.0;
    ctx.set_style(style);
}

pub fn fmt_time(d: std::time::Duration) -> String {
    let total = d.as_secs();
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{}:{:02}:{:02}", h, m, s)
    } else {
        format!("{}:{:02}", m, s)
    }
}
