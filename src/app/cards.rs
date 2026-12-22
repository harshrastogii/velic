//! Small centred dialogs in the app's own style: About, Media Information,
//! Jump to Time, Messages and Licence. Esc, the close button or a click
//! outside closes them.

use super::*;
use crate::design::{self as d, *};
use egui::Ui;

/// Draws the scrim and a card of `size` with a title bar; `add` fills the
/// body. Returns false when the card should close.
pub(super) fn card(ctx: &egui::Context, id: &str, title: &str, size: Vec2, add: impl FnOnce(&mut Ui, Rect)) -> bool {
    let screen = ctx.screen_rect();
    let size = vec2(size.x.min(screen.width() - 40.0), size.y.min(screen.height() - 40.0));
    let frame = Rect::from_center_size(screen.center(), size);
    let mut open = true;
    super::raise_scrim(ctx, egui::Id::new((id, "scrim")));
    egui::Area::new(egui::Id::new((id, "scrim"))).fixed_pos(screen.min).order(super::SCRIM_ORDER).show(ctx, |ui| {
        ui.painter().rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(140));
        if ui.allocate_rect(screen, Sense::click()).clicked() {
            open = false;
        }
    });
    egui::Area::new(egui::Id::new((id, "card"))).fixed_pos(frame.min).order(egui::Order::Foreground).show(ctx, |ui| {
        // the card's layer covers its whole frame, so clicks on it stay on it
        ui.expand_to_include_rect(frame);
        let sh = super::dialogs::shell(ui, frame, crate::i18n::tr(title), super::dialogs::SHELL, false);
        if sh.close {
            open = false;
        }
        let body = Rect::from_min_max(sh.body.min, frame.max).shrink2(vec2(20.0, 16.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(body);
        add(&mut child, body);
    });
    open
}

/// A label / value line in a card.
fn row(ui: &mut Ui, label: &str, value: &str) {
    let w = ui.available_width();
    let font = regular(13.0);
    let galley = ui.painter().layout(value.to_string(), font.clone(), FG_1(), w - 150.0);
    let h = galley.size().y.max(18.0) + 8.0;
    let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    ui.painter().text(pos2(r.left(), r.top() + 4.0), Align2::LEFT_TOP, crate::i18n::tr(label), font, FG_A3());
    ui.painter().galley(pos2(r.left() + 150.0, r.top() + 4.0), galley, FG_1());
}

/// A wide button in the card's footer row.
pub(super) fn button(ui: &mut Ui, rect: Rect, label: &str, primary: bool) -> bool {
    let resp = ui.interact(rect, ui.id().with(("card-btn", label)), Sense::click());
    let fill = match (primary, resp.hovered()) {
        (true, false) => accent_bg(),
        (true, true) => d::lerp(accent_bg(), accent(), 0.15),
        (false, false) => BG_A3(),
        (false, true) => BG_A1(),
    };
    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    let c = if primary { accent() } else if resp.hovered() { FG_1() } else { FG_A2() };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, crate::i18n::tr(label), semibold(14.0), c);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

impl VelicApp {
    pub(super) fn any_card_open(&self) -> bool {
        self.show_about || self.show_media_info || self.show_jump || self.show_messages || self.show_license || self.ui.update.show_soon || self.ui.lib.add_to.is_some()
    }

    pub(super) fn close_cards(&mut self) {
        self.show_about = false;
        self.show_media_info = false;
        self.show_jump = false;
        self.show_messages = false;
        self.show_license = false;
        self.ui.update.show_soon = false;
        self.ui.lib.add_to = None;
    }

    pub(super) fn draw_cards(&mut self, ctx: &egui::Context) {
        if self.show_about {
            let mut licence = false;
            let mut check = false;
            let mut soon = false;
            let mut closed = false;
            self.show_about = card(ctx, "about", "About Velic", vec2(400.0, 460.0), |ui, body| {
                let cx = body.center().x;
                let p = ui.painter();
                d::icon(ui, Rect::from_center_size(pos2(cx, body.top() + 48.0), Vec2::splat(72.0)), "velic", 72.0, theme::ORANGE);
                p.text(pos2(cx, body.top() + 112.0), Align2::CENTER_CENTER, crate::i18n::trs("Velic"), semibold(20.0), FG_1());
                p.text(pos2(cx, body.top() + 138.0), Align2::CENTER_CENTER, format!("{} {} \u{00b7} {}", crate::i18n::tr("Version"), crate::platform::VERSION, crate::platform::machine()), regular(13.0), FG_A3());
                p.hline(body.x_range().shrink(40.0), body.top() + 166.0, Stroke::new(1.0_f32, BG_A1()));
                p.text(pos2(cx, body.top() + 192.0), Align2::CENTER_CENTER, crate::i18n::tr("Made by Harsh Rastogi"), medium(15.0), FG_1());
                p.text(pos2(cx, body.top() + 216.0), Align2::CENTER_CENTER, crate::i18n::tr("Designed by JUXTOPPOSED"), regular(14.0), FG_A2());
                let tag = p.layout(crate::i18n::tr("Plays video, music, network streams and discs.").to_string(), regular(13.0), FG_A3(), body.width() - 40.0);
                p.galley(pos2(cx - tag.size().x / 2.0, body.top() + 244.0), tag, FG_A3());
                let y = body.bottom() - 40.0;
                let half = vec2(body.width() / 2.0 - 6.0, 36.0);
                if button(ui, Rect::from_min_size(pos2(body.left(), y - 46.0), half), "Check for updates", false) {
                    check = true;
                }
                if button(ui, Rect::from_min_size(pos2(cx + 6.0, y - 46.0), half), "Coming soon", false) {
                    soon = true;
                }
                if button(ui, Rect::from_min_size(pos2(body.left(), y), half), "Licence", false) {
                    licence = true;
                }
                if button(ui, Rect::from_min_size(pos2(cx + 6.0, y), vec2(body.width() / 2.0 - 6.0, 36.0)), "Close", true) {
                    closed = true;
                }
            });
            if closed || check || soon {
                self.show_about = false;
            }
            if check {
                self.check_updates(true);
            }
            self.ui.update.show_soon |= soon;
            if licence {
                self.show_about = false;
                self.show_license = true;
            }
        }

        if self.show_license {
            self.show_license = card(ctx, "licence", "Licence", vec2(480.0, 330.0), |ui, body| {
                let text = crate::i18n::tr("Velic is free software: you can use, study, share and change it under the GNU General Public License, version 3 or later.\n\nVelic is an independent player. It isn't made or endorsed by VideoLAN, the makers of VLC, and contains none of VLC's code. Its look is based on JUXTOPPOSED's \u{201c}VLC Redesign\u{201d}.\n\nVelic includes ffmpeg, which is also under the GPL, and the Inter typeface, under the SIL Open Font License.");
                let g = ui.painter().layout(text.to_string(), regular(13.0), FG_A2(), body.width());
                ui.painter().galley(body.min, g, FG_A2());
            });
        }

        if self.show_jump {
            let mut go = false;
            self.show_jump = card(ctx, "jump", "Jump to Time", vec2(380.0, 200.0), |ui, body| {
                ui.painter().text(body.min, Align2::LEFT_TOP, crate::i18n::tr("Go to time (mm:ss or hh:mm:ss)"), regular(13.0), FG_A3());
                let f = Rect::from_min_size(pos2(body.left(), body.top() + 26.0), vec2(body.width() - 112.0, 36.0));
                super::dialogs::field(ui, f);
                let te = super::dialogs::plain_edit(ui, f.shrink2(vec2(12.0, 9.0)), &mut self.jump_text, "0:00", egui::Id::new("jump-time"), false, FG_1());
                if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    go = true;
                } else if !te.has_focus() && ui.ctx().memory(|m| m.focused().is_none()) {
                    te.request_focus();
                }
                if button(ui, Rect::from_min_size(pos2(f.right() + 12.0, f.top()), vec2(100.0, 36.0)), "Go", true) {
                    go = true;
                }
                let total = self.duration.map(theme::fmt_time).unwrap_or_default();
                if !total.is_empty() {
                    ui.painter().text(pos2(body.left(), f.bottom() + 14.0), Align2::LEFT_TOP, format!("{} {total}", crate::i18n::tr("Length:")), regular(12.0), FG_A3());
                }
            });
            if go {
                if let Some(secs) = parse_time_text(&self.jump_text) {
                    self.seek_to(Duration::from_secs_f64(secs));
                    self.show_jump = false;
                } else {
                    self.osd("Type a time such as 1:30 or 1:02:03");
                }
            }
        }

        if self.show_messages {
            let msgs = self.messages.clone();
            let mut clear = false;
            self.show_messages = card(ctx, "messages", "Messages", vec2(640.0, 420.0), |ui, body| {
                let list = Rect::from_min_max(body.min, pos2(body.right(), body.bottom() - 48.0));
                ui.painter().rect_filled(list, CornerRadius::same(6), BG_B2());
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list.shrink(10.0)).layout(egui::Layout::top_down(egui::Align::Min)));
                egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(&mut child, |ui| {
                    if msgs.is_empty() {
                        ui.label(egui::RichText::new(crate::i18n::tr("No messages yet.")).font(regular(13.0)).color(FG_A3()));
                    }
                    for m in &msgs {
                        let c = match super::system::level_of(m) {
                            super::system::Level::Error => Color32::from_rgb(0xff, 0x6b, 0x5e),
                            super::system::Level::Warning => Color32::from_rgb(0xf0, 0xb4, 0x40),
                            _ => FG_A2(),
                        };
                        ui.label(egui::RichText::new(m).font(FontId::monospace(12.0)).color(c));
                    }
                });
                let y = body.bottom() - 36.0;
                if button(ui, Rect::from_min_size(pos2(body.left(), y), vec2(120.0, 36.0)), "Copy All", false) {
                    ui.ctx().copy_text(msgs.join("\n"));
                }
                if button(ui, Rect::from_min_size(pos2(body.left() + 132.0, y), vec2(120.0, 36.0)), "Clear", false) {
                    clear = true;
                }
            });
            if clear {
                self.messages.clear();
            }
        }

        if self.show_media_info {
            let idx = self.current.or(self.selected).filter(|&i| i < self.playlist.len());
            let title = idx.map(|i| self.playlist[i].title.clone()).unwrap_or_default();
            let rows = idx.map(|i| self.media_info_rows(i)).unwrap_or_default();
            let path = idx.map(|i| self.playlist[i].path.clone());
            self.show_media_info = card(ctx, "media-info", "Media Information", vec2(560.0, 520.0), |ui, body| {
                if rows.is_empty() {
                    ui.label(egui::RichText::new(crate::i18n::tr("Nothing is selected.")).font(regular(13.0)).color(FG_A3()));
                    return;
                }
                let g = ui.painter().layout(title.clone(), semibold(16.0), FG_1(), body.width());
                let h = g.size().y;
                ui.painter().galley(body.min, g, FG_1());
                ui.add_space(h + 12.0);
                let area = Rect::from_min_max(pos2(body.left(), body.top() + h + 12.0), pos2(body.right(), body.bottom() - 48.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)));
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut child, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (k, v) in &rows {
                        row(ui, k, v);
                    }
                });
                if let Some(p) = &path {
                    let y = body.bottom() - 36.0;
                    if button(ui, Rect::from_min_size(pos2(body.left(), y), vec2(160.0, 36.0)), crate::platform::reveal_label(), false) {
                        reveal_in_finder(p);
                    }
                    if button(ui, Rect::from_min_size(pos2(body.left() + 172.0, y), vec2(140.0, 36.0)), "Copy Path", false) {
                        ui.ctx().copy_text(p.display().to_string());
                    }
                }
            });
        }
    }

    /// What Media Information lists for item `idx`.
    fn media_info_rows(&self, idx: usize) -> Vec<(&'static str, String)> {
        let item = &self.playlist[idx];
        let mut v: Vec<(&'static str, String)> = Vec::new();
        v.push(("Location", item.path.display().to_string()));
        v.push(("Type", crate::i18n::tr(if item.kind == MediaKind::Audio { "Audio" } else { "Video" }).to_string()));
        v.push(("Format", item.extension().to_uppercase()));
        v.push(("Duration", item.duration.or(if self.current == Some(idx) { self.duration } else { None }).map(theme::fmt_time).unwrap_or_else(|| crate::i18n::tr("Unknown").to_string())));
        if let Ok(meta) = std::fs::metadata(&item.path) {
            v.push(("File size", format_bytes(meta.len())));
            if let Some(since) = meta.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()) {
                v.push(("Modified", format_epoch(since.as_secs())));
            }
            if let Some(d) = item.duration.or(self.duration) {
                if d.as_secs_f64() > 0.0 && self.current == Some(idx) {
                    v.push(("Average bitrate", format!("{:.0} kb/s", meta.len() as f64 * 8.0 / d.as_secs_f64() / 1000.0)));
                }
            }
        }
        if self.ui.settings.flag("general.stats") && self.current == Some(idx) {
            if let Some(st) = &self.streams {
                if st.width > 0 {
                    v.push(("Picture", format!("{}\u{00d7}{}  {:.3} fps{}", st.width, st.height, st.fps, if st.hdr { "  HDR" } else { "" })));
                }
                v.push(("Tracks", format!("{} video, {} audio, {} subtitle", st.video.len(), st.audio.len(), st.subs.len())));
                let codecs: Vec<String> = st.video.iter().chain(st.audio.iter()).map(|t| t.codec.clone()).filter(|c| !c.is_empty()).collect();
                if !codecs.is_empty() {
                    v.push(("Codecs", codecs.join(", ")));
                }
            }
            if let Some(vd) = &self.video {
                v.push(("Frames", format!("{} decoded, {} shown, {} dropped", vd.decoded.load(std::sync::atomic::Ordering::Relaxed), vd.shown, vd.dropped)));
            }
            v.push(("Playback speed", format!("{:.2}\u{00d7}", self.rate)));
        }
        v
    }
}
