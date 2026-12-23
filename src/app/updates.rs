//! The update notice in the corner and the "Coming soon" card.

use super::cards::{button, card};
use super::*;
use crate::design::*;
use crate::i18n::{tr, trs};
use crate::update::{self, Download, Update};

/// Where an update check has got to.
#[derive(Default)]
pub enum Step {
    #[default]
    Idle,
    Checking(Arc<Mutex<Option<Result<Option<Update>, String>>>>),
    Latest,
    Found(Update),
    Downloading(Update, Download),
    Installing(Arc<Mutex<Option<Result<(), String>>>>),
    Failed(String),
}

#[derive(Default)]
pub struct UpdateState {
    pub step: Step,
    /// asked for by the person, so "up to date" and errors are shown too
    asked: bool,
    pub show_soon: bool,
}

/// What the player doesn't do yet: (title, what works now).
const SOON: [(&str, &str); 12] = [
    ("HDR on HDR screens", "HDR films are shown in normal brightness, not yet in the screen's extra brightness."),
    ("Online subtitle search", "Subtitles come from files for now."),
    ("DVD and Blu-ray menus", "Discs play title by title; copy-protected discs don't open yet."),
    ("Chromecast and AirPlay", "Casting reaches DLNA TVs and speakers for now."),
    ("Tray icon on Windows and Linux", "The menu-bar icon is on the Mac only."),
    ("Notifications on Windows and Linux", "\u{201c}Now playing\u{201d} notifications are on the Mac only."),
    ("Video wallpaper on Windows and Linux", "Playing a video as the desktop is on the Mac only."),
    ("Pausing for other apps on Windows and Linux", "Velic can pause when another app plays sound on the Mac only."),
    ("Full skins", "Skins change the accent colour; whole skin files don't load yet."),
    ("Last.fm without a helper app", "Songs you play are sent through an address you enter in Settings."),
    ("Camera recordings with sound on Linux", "The camera's picture is recorded without the microphone."),
    ("Screen readers", "The window doesn't describe itself to them yet."),
];

impl VelicApp {
    /// Starts a check. `asked`: from a menu or button, so any answer is shown.
    pub(super) fn check_updates(&mut self, asked: bool) {
        let u = &mut self.ui.update;
        u.asked = asked;
        if matches!(u.step, Step::Checking(_) | Step::Downloading(..) | Step::Installing(_)) {
            return;
        }
        let slot = Arc::new(Mutex::new(None));
        let s2 = slot.clone();
        std::thread::spawn(move || {
            let r = update::check();
            if let Ok(mut g) = s2.lock() {
                *g = Some(r);
            }
        });
        u.step = Step::Checking(slot);
    }

    fn update_tick(&mut self, ctx: &egui::Context) {
        let u = &mut self.ui.update;
        let next = match &u.step {
            Step::Checking(slot) => match slot.lock().ok().and_then(|mut g| g.take()) {
                Some(Ok(Some(up))) => {
                    self.log(format!("Velic {} is available", up.version));
                    Some(Step::Found(up))
                }
                Some(Ok(None)) => Some(Step::Latest),
                Some(Err(e)) => {
                    self.log(format!("Couldn't check for updates: {e}"));
                    Some(Step::Failed("Couldn't check for updates".into()))
                }
                None => None,
            },
            Step::Downloading(_, d) => match d.take() {
                Some(Ok(file)) => {
                    let slot = Arc::new(Mutex::new(None));
                    let s2 = slot.clone();
                    std::thread::spawn(move || {
                        let r = update::install(&file);
                        if let Ok(mut g) = s2.lock() {
                            *g = Some(r);
                        }
                    });
                    Some(Step::Installing(slot))
                }
                Some(Err(e)) => Some(Step::Failed(e)),
                None => None,
            },
            Step::Installing(slot) => match slot.lock().ok().and_then(|mut g| g.take()) {
                Some(Ok(())) => {
                    // the new version opens as soon as this one is gone
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    None
                }
                Some(Err(e)) => {
                    self.log(format!("Couldn't install the update: {e}"));
                    Some(Step::Failed("Couldn't install the update".into()))
                }
                None => None,
            },
            _ => return,
        };
        match next {
            Some(s) => self.ui.update.step = s,
            None => ctx.request_repaint_after(Duration::from_millis(200)),
        }
    }

    /// A small panel in the bottom-right corner; it never covers a film
    /// playing with the controls hidden.
    pub(super) fn draw_update(&mut self, ctx: &egui::Context) {
        self.update_tick(ctx);
        self.draw_soon(ctx);
        let asked = self.ui.update.asked;
        let (title, text, progress, actions): (String, String, Option<f32>, &[&str]) = match &self.ui.update.step {
            Step::Idle => return,
            Step::Checking(_) | Step::Latest | Step::Failed(_) if !asked => return,
            Step::Checking(_) => (trs("Checking for updates\u{2026}"), String::new(), None, &[]),
            Step::Latest => (trs("Velic is up to date"), format!("{} {}", tr("Version"), crate::platform::VERSION), None, &["Close"]),
            Step::Found(up) => {
                let can = up.file.is_some();
                (format!("Velic {}", up.version), if up.notes.is_empty() { trs("A new version is ready.") } else { up.notes.clone() }, None, if can { &["Later", "Update and restart"] } else { &["Later", "Download"] })
            }
            Step::Downloading(up, d) => (format!("Velic {}", up.version), format!("{} {:.0}%", tr("Downloading\u{2026}"), d.progress() * 100.0), Some(d.progress()), &[]),
            Step::Installing(_) => (trs("Installing\u{2026}"), trs("Velic will restart in a moment."), Some(1.0), &[]),
            Step::Failed(e) => (trs(e), trs("You can also get it from the download page."), None, &["Close", "Download page"]),
        };
        if self.chrome_hidden() || self.screenshot_path.is_some() && !matches!(self.ui.update.step, Step::Found(_)) {
            return;
        }
        let screen = ctx.screen_rect();
        let w = 340.0;
        let text_h = if text.is_empty() { 0.0 } else { ctx.fonts(|f| f.layout(text.clone(), regular(13.0), FG_A2(), w - 40.0).size().y).min(54.0) + 8.0 };
        let h = 20.0 + 20.0 + text_h + if progress.is_some() { 18.0 } else { 0.0 } + if actions.is_empty() { 0.0 } else { 50.0 } + 18.0;
        let bottom = if self.ui.in_player { 120.0 } else { 20.0 };
        let rect = Rect::from_min_size(pos2(screen.right() - w - 20.0, screen.bottom() - h - bottom), vec2(w, h));
        let mut picked = None;
        egui::Area::new(egui::Id::new("update-panel")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
            ui.allocate_rect(rect, Sense::click());
            let p = ui.painter().clone();
            p.add(egui::epaint::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(rect, CornerRadius::same(12)));
            p.rect_filled(rect, CornerRadius::same(12), POPUP());
            border(ui, rect, 12, 1.0, BG_A1());
            let x = rect.left() + 20.0;
            let mut y = rect.top() + 20.0;
            p.text(pos2(x, y + 10.0), Align2::LEFT_CENTER, &title, semibold(15.0), FG_1());
            y += 28.0;
            if !text.is_empty() {
                let g = p.layout(text.clone(), regular(13.0), FG_A2(), w - 40.0);
                p.with_clip_rect(Rect::from_min_size(pos2(x, y), vec2(w - 40.0, text_h))).galley(pos2(x, y), g, FG_A2());
                y += text_h;
            }
            if let Some(f) = progress {
                let track = Rect::from_min_size(pos2(x, y + 4.0), vec2(w - 40.0, 4.0));
                p.rect_filled(track, CornerRadius::same(2), BG_A1());
                p.rect_filled(Rect::from_min_size(track.min, vec2(track.width() * f, 4.0)), CornerRadius::same(2), accent());
            }
            // buttons from the right, the main one last
            let mut right = rect.right() - 20.0;
            for (i, a) in actions.iter().enumerate().rev() {
                let bw = text_width(ui, tr(a), semibold(14.0)) + 32.0;
                let r = Rect::from_min_size(pos2(right - bw, rect.bottom() - 18.0 - 34.0), vec2(bw, 34.0));
                if button(ui, r, a, actions.len() > 1 && i == actions.len() - 1) {
                    picked = Some(*a);
                }
                right -= bw + 8.0;
            }
        });
        match picked {
            Some("Update and restart") => {
                if let Step::Found(up) = std::mem::take(&mut self.ui.update.step) {
                    if let Some(f) = &up.file {
                        let d = update::download(f, ctx.clone());
                        self.ui.update.step = Step::Downloading(up, d);
                        self.ui.update.asked = true;
                    }
                }
            }
            Some("Download" | "Download page") => {
                crate::platform::open(update::RELEASES);
                self.ui.update.step = Step::Idle;
            }
            Some(_) => self.ui.update.step = Step::Idle,
            None => {}
        }
    }

    fn draw_soon(&mut self, ctx: &egui::Context) {
        if !self.ui.update.show_soon {
            return;
        }
        self.ui.update.show_soon = card(ctx, "soon", "Coming soon", vec2(520.0, 560.0), |ui, _| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let w = ui.available_width() - 14.0;
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, (title, now)) in SOON.iter().enumerate() {
                    let detail = ui.painter().layout(trs(now), regular(13.0), FG_A3(), w);
                    let (r, _) = ui.allocate_exact_size(vec2(w, detail.size().y + 46.0), Sense::hover());
                    if i > 0 {
                        ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0_f32, BG_A2()));
                    }
                    ui.painter().text(pos2(r.left(), r.top() + 21.0), Align2::LEFT_CENTER, trs(title), medium(14.0), FG_1());
                    ui.painter().galley(pos2(r.left(), r.top() + 34.0), detail, FG_A3());
                }
            });
        });
    }
}
