//! Add Subtitles › From OpenSubtitles: the results, the sign-in and the
//! download. The requests themselves are in `opensubtitles.rs`.

use super::dialogs::{plain_edit, TracksDialog};
use super::*;
use crate::design::{self as d, *};
use crate::opensubtitles::{self as os, Account, Fail, Hit, Page, LANGUAGES};
use egui::{pos2, vec2, Align2, CornerRadius, Key, Rect, Sense, Ui, Vec2};
use std::time::Instant;

/// Something running in the background, and its answer when it is there.
type Job<T> = Arc<Mutex<Option<T>>>;

fn start<T: Send + 'static>(ctx: &egui::Context, f: impl FnOnce() -> T + Send + 'static) -> Job<T> {
    let job: Job<T> = Default::default();
    let (theirs, ctx) = (job.clone(), ctx.clone());
    std::thread::spawn(move || {
        let v = f();
        if let Ok(mut g) = theirs.lock() {
            *g = Some(v);
        }
        ctx.request_repaint();
    });
    job
}

fn done<T>(job: &mut Option<Job<T>>) -> Option<T> {
    let v = job.as_ref()?.lock().ok()?.take();
    if v.is_some() {
        *job = None;
    }
    v
}

/// What a search was for: words, language, video.
type Wanted = (String, usize, Option<PathBuf>);

pub struct Online {
    hits: Vec<Hit>,
    page: u64,
    pages: u64,
    pub picked: Option<u64>,
    /// the search on screen, or on its way
    asked: Option<Wanted>,
    /// words being typed, and since when they are the same
    typing: Option<(Wanted, Instant)>,
    search: Option<Job<Result<Page, Fail>>>,
    fetch: Option<Job<Result<PathBuf, Fail>>>,
    login: Option<Job<Result<Account, Fail>>>,
    trouble: Option<&'static str>,
    account: Option<Account>,
    signing_in: bool,
    user: String,
    password: String,
}

fn state_file() -> Option<PathBuf> {
    super::onboarding::store_dir().map(|d| d.join("opensubtitles.txt"))
}

impl Online {
    /// Also gives the language used last time.
    pub fn load() -> (Self, usize) {
        let text = state_file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        let line = |k: &str| text.lines().find_map(|l| l.strip_prefix(k));
        let lang = line("language=").and_then(|c| LANGUAGES.iter().position(|l| l.1 == c)).unwrap_or_else(|| os::language_index(&crate::platform::locale()));
        let me = Self {
            hits: Vec::new(),
            page: 1,
            pages: 1,
            picked: None,
            asked: None,
            typing: None,
            search: None,
            fetch: None,
            login: None,
            trouble: None,
            account: line("account=").and_then(Account::from_line),
            signing_in: false,
            user: line("user=").unwrap_or("").to_string(),
            password: String::new(),
        };
        (me, lang)
    }

    fn save(&self, lang: usize) {
        let Some(f) = state_file() else { return };
        let mut s = format!("language={}\nuser={}\n", LANGUAGES[lang.min(LANGUAGES.len() - 1)].1, self.user.replace(['\n', '\r'], " "));
        if let Some(a) = &self.account {
            s += &format!("account={}\n", a.to_line());
        }
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // only this person may read it: the sign-in is in here
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        let _ = o.open(f).and_then(|mut f| std::io::Write::write_all(&mut f, s.as_bytes()));
    }

    pub fn downloading(&self) -> bool {
        self.fetch.is_some()
    }

    pub fn ready(&self) -> bool {
        self.picked.is_some() && self.fetch.is_none() && !self.signing_in
    }

    /// Starts over for another video.
    pub fn reset(&mut self) {
        self.hits.clear();
        self.picked = None;
        self.asked = None;
        self.typing = None;
        self.search = None;
        self.trouble = None;
    }

    fn look(&mut self, ctx: &egui::Context, want: Wanted, page: u64) {
        let Some(api) = os::api() else { return };
        let (words, lang, video) = want.clone();
        // the video's own fingerprint finds the subtitles made for it, as
        // long as it is still the one being looked for
        let file = video.filter(|v| words == default_words(v));
        if page == 1 {
            self.hits.clear();
            self.picked = None;
        }
        self.trouble = None;
        self.asked = Some(want);
        self.search = Some(start(ctx, move || api.search(&words, LANGUAGES[lang].1, file.as_deref(), page)));
    }

    /// Searches at once for a new video or language, and for new words when
    /// the typing stops.
    fn follow(&mut self, ctx: &egui::Context, want: Wanted, now: bool) {
        if want.0.is_empty() {
            self.reset();
            return;
        }
        if self.asked.as_ref() == Some(&want) {
            self.typing = None;
            if now && self.trouble.is_some() && self.search.is_none() {
                self.look(ctx, want, 1);
            }
            return;
        }
        let only_words = self.asked.as_ref().is_some_and(|a| (a.1, &a.2) == (want.1, &want.2));
        if now || !only_words {
            self.typing = None;
            self.look(ctx, want, 1);
            return;
        }
        const PAUSE: Duration = Duration::from_millis(700);
        match &self.typing {
            Some((w, since)) if *w == want => {
                let t = since.elapsed();
                if t >= PAUSE {
                    self.typing = None;
                    self.look(ctx, want, 1);
                } else {
                    ctx.request_repaint_after(PAUSE - t);
                }
            }
            _ => {
                self.typing = Some((want, Instant::now()));
                ctx.request_repaint_after(PAUSE);
            }
        }
    }

    fn failed(&mut self, f: Fail) {
        match f {
            Fail::Said(s) => self.trouble = Some(s),
            Fail::SignIn(s) => {
                self.account = None;
                self.trouble = Some(s);
                self.signing_in = true;
            }
        }
    }

    pub fn download(&mut self, ctx: &egui::Context, video: PathBuf) {
        let (Some(api), Some(hit)) = (os::api(), self.picked.and_then(|p| self.hits.iter().find(|h| h.file == p)).cloned()) else { return };
        let who = self.account.clone();
        self.trouble = None;
        self.fetch = Some(start(ctx, move || {
            let text = api.download(hit.file, who.as_ref())?;
            let own = super::onboarding::store_dir().map(|d| d.join("subtitles"));
            os::save(&text, &video, &hit.language, own).ok_or(Fail::Said("The subtitle file couldn't be saved."))
        }));
    }
}

/// The words a video is looked up with at first.
pub fn default_words(video: &std::path::Path) -> String {
    os::words_of(&video.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())
}

/// A text that is a button. Returns its place and whether it was clicked.
fn link(ui: &mut Ui, at: egui::Pos2, align: Align2, s: &str) -> (Rect, bool) {
    let s = crate::i18n::trs(s);
    let w = ui.fonts(|f| f.layout_no_wrap(s.clone(), semibold(14.0), FG_A2()).size().x);
    let r = align.anchor_size(at, vec2(w, 24.0));
    let resp = ui.interact(r, ui.id().with(("online-link", &s)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, s, semibold(14.0), if resp.hovered() { FG_1() } else { FG_A2() });
    (r, resp.clicked())
}

fn message(ui: &mut Ui, center: egui::Pos2, s: &str) -> f32 {
    let mut job = egui::text::LayoutJob::single_section(crate::i18n::trs(s), egui::TextFormat { font_id: regular(14.0), color: FG_A2(), ..Default::default() });
    job.wrap.max_width = 520.0;
    job.halign = egui::Align::Center;
    let g = ui.fonts(|f| f.layout_job(job));
    let h = g.size().y;
    ui.painter().galley(center, g, FG_A2());
    h
}

/// 12345 as "12,345".
fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    o
}

impl VelicApp {
    /// The online search for what is playing.
    pub(super) fn find_subtitles(&mut self) {
        self.ui.tracks_target = self.current.and_then(|c| self.playlist.get(c)).filter(|it| it.kind == MediaKind::Video).map(|it| it.path.clone());
        self.ui.tracks_online = true;
        self.ui.add_tracks = Some(super::dialogs::TrackKind::Subtitles);
    }

    /// Everything between the dialog's header and footer. True when the
    /// chosen subtitle has been downloaded into `dlg.chosen`.
    pub(super) fn online_ui(&mut self, ui: &mut Ui, body: Rect, footer: Rect, dlg: &mut TracksDialog, enter: bool) -> bool {
        let ctx = ui.ctx().clone();
        let lang = dlg.lang.min(LANGUAGES.len() - 1);
        let Some(on) = dlg.online.as_mut() else { return false };

        // answers that have come in
        if let Some(r) = done(&mut on.search) {
            match r {
                Ok(p) => {
                    let first = on.hits.is_empty();
                    let fresh: Vec<Hit> = p.hits.into_iter().filter(|h| !on.hits.iter().any(|o| o.file == h.file)).collect();
                    on.hits.extend(fresh);
                    (on.page, on.pages) = (p.page, p.pages);
                    // one made for this very file needs no choosing
                    if first {
                        on.picked = on.hits.first().filter(|h| h.exact).map(|h| h.file);
                    }
                }
                Err(f) => on.failed(f),
            }
        }
        if let Some(r) = done(&mut on.login) {
            match r {
                Ok(a) => {
                    on.account = Some(a);
                    on.signing_in = false;
                    on.trouble = None;
                    on.save(lang);
                }
                Err(f) => on.failed(f),
            }
        }
        if let Some(r) = done(&mut on.fetch) {
            match r {
                Ok(file) => {
                    on.save(lang);
                    dlg.chosen.retain(|c| *c != file);
                    dlg.chosen.insert(0, file);
                    return true;
                }
                Err(f) => {
                    on.failed(f);
                    on.save(lang);
                }
            }
        }

        // the credit OpenSubtitles asks for, and who is signed in
        let y = footer.top() + 36.0;
        let left = footer.left() + 140.0;
        let credit = crate::i18n::trs("Subtitles provided by");
        let cr = ui.painter().text(pos2(left, y), Align2::LEFT_CENTER, &credit, regular(14.0), FG_A3());
        let (credit_r, open) = link(ui, pos2(cr.right() + 5.0, y), Align2::LEFT_CENTER, "OpenSubtitles.com");
        if open {
            crate::platform::open(os::SITE);
        }
        // just left of the button, whose words decide how wide it is
        let action = if on.fetch.is_some() { "Downloading\u{2026}" } else { "Download" };
        let right = footer.right() - 20.0 - (d::text_width(ui, action, semibold(14.0)) + 24.0).max(100.0) - 24.0;
        if on.account.is_some() {
            let (r, out) = link(ui, pos2(right, y), Align2::RIGHT_CENTER, "Sign out");
            let a = on.account.as_ref().map(|a| (a.user.clone(), a.a_day)).unwrap_or_default();
            let mut s = a.0;
            if a.1 > 0 {
                s += &format!(" \u{b7} {} {}", a.1, crate::i18n::tr("downloads a day"));
            }
            let room = r.left() - 12.0 - credit_r.right() - 20.0;
            if room > 60.0 {
                let w = ui.fonts(|f| f.layout_no_wrap(s.clone(), regular(14.0), FG_A3()).size().x).min(room);
                d::text_clipped(ui, pos2(r.left() - 12.0 - w, y), Align2::LEFT_CENTER, &s, regular(14.0), FG_A3(), room);
            }
            if out {
                if let (Some(a), Some(api)) = (on.account.take(), os::api()) {
                    std::thread::spawn(move || api.sign_out(&a));
                }
                on.save(lang);
            }
        } else if !on.signing_in && link(ui, pos2(right, y), Align2::RIGHT_CENTER, "Sign in").1 {
            on.signing_in = true;
            on.trouble = None;
        }

        if on.signing_in {
            on.sign_in_ui(ui, body);
            return false;
        }

        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(body);

        // which video?
        if dlg.target_mode == 0 || dlg.target.is_none() {
            let mut pick = None;
            egui::ScrollArea::vertical().id_salt("online-videos").auto_shrink([false, false]).show(&mut child, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
                ui.add_space(18.0);
                let (r, _) = ui.allocate_exact_size(vec2(body.width(), 30.0), Sense::hover());
                let head = if dlg.rows.is_empty() { "No videos in this folder." } else { "Which video are the subtitles for?" };
                ui.painter().text(pos2(r.left() + 28.0, r.center().y), Align2::LEFT_CENTER, crate::i18n::trs(head), regular(14.0), FG_A3());
                for (i, (m, _)) in dlg.rows.iter().enumerate() {
                    let (r, _) = ui.allocate_exact_size(vec2(body.width(), 36.0), Sense::hover());
                    let row = r.shrink2(vec2(20.0, 0.0));
                    let resp = ui.interact(row, ui.id().with(("online-video", i)), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(row, CornerRadius::same(6), BG_A5());
                    }
                    d::icon(ui, Rect::from_min_size(pos2(row.left() + 8.0, row.center().y - 12.0), Vec2::splat(24.0)), "video", 24.0, FG_A2());
                    let name = m.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    d::text_clipped(ui, pos2(row.left() + 46.0, row.center().y), Align2::LEFT_CENTER, &name, regular(14.0), FG_A1(), row.width() - 60.0);
                    if resp.clicked() {
                        pick = Some(m.clone());
                    }
                }
            });
            if let Some(m) = pick {
                dlg.query = default_words(&m);
                dlg.chosen = self.ui.track_links.get(&m).cloned().unwrap_or_default();
                dlg.target = Some(m);
                dlg.target_mode = 1;
                on.reset();
            }
            return false;
        }

        let words = dlg.query.split_whitespace().collect::<Vec<_>>().join(" ");
        on.follow(&ctx, (words, lang, dlg.target.clone()), enter);

        let mut again = false;
        let mut more = false;
        let mut now = false;
        egui::ScrollArea::vertical().id_salt("online-hits").auto_shrink([false, false]).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.add_space(22.0);
            let w = body.width();
            if let (Some(t), false) = (on.trouble, on.hits.is_empty()) {
                let (r, _) = ui.allocate_exact_size(vec2(w, 36.0), Sense::hover());
                ui.painter().text(pos2(r.left() + 28.0, r.center().y - 2.0), Align2::LEFT_CENTER, crate::i18n::trs(t), regular(14.0), accent());
            }
            for h in &on.hits {
                let (r, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
                if !ui.is_rect_visible(r) {
                    continue;
                }
                let row = Rect::from_min_max(pos2(r.left() + 20.0, r.top()), pos2(r.right() - 20.0, r.top() + 36.0));
                let resp = ui.interact(row, ui.id().with(("online-hit", h.file)), Sense::click());
                let picked = on.picked == Some(h.file);
                if picked {
                    ui.painter().rect_filled(row, CornerRadius::same(6), BG_B2());
                } else if resp.hovered() {
                    ui.painter().rect_filled(row, CornerRadius::same(6), BG_A5());
                }
                d::icon(ui, Rect::from_min_size(pos2(row.left() + 8.0, row.center().y - 12.0), Vec2::splat(24.0)), "subtitle", 24.0, FG_A2());
                let end = row.right() - 44.0;
                if picked {
                    d::icon(ui, Rect::from_min_size(pos2(row.right() - 32.0, row.center().y - 12.0), Vec2::splat(24.0)), "check-active", 24.0, accent());
                }
                let mut tags: Vec<String> = Vec::new();
                for (yes, s) in [(h.hearing, "For the hard of hearing"), (h.ai, "Machine translated")] {
                    if yes {
                        tags.push(crate::i18n::trs(s));
                    }
                }
                tags.push(format!("{} {}", grouped(h.downloads), crate::i18n::tr("downloads")));
                let mut x = ui.painter().text(pos2(end, row.center().y), Align2::RIGHT_CENTER, tags.join(" \u{b7} "), regular(13.0), FG_A3()).left();
                if h.exact {
                    x = ui.painter().text(pos2(x - 12.0, row.center().y), Align2::RIGHT_CENTER, crate::i18n::trs("Made for this file"), regular(13.0), accent()).left();
                }
                d::text_clipped(ui, pos2(row.left() + 46.0, row.center().y), Align2::LEFT_CENTER, &h.name, regular(14.0), FG_A1(), (x - 20.0 - row.left() - 46.0).max(40.0));
                if resp.clicked() && on.fetch.is_none() {
                    // the first click of a double-click has already picked it
                    on.picked = if picked && !resp.double_clicked() { None } else { Some(h.file) };
                    now |= resp.double_clicked();
                }
            }
            if on.hits.is_empty() {
                let at = pos2(body.center().x, ui.cursor().top() + 40.0);
                if on.search.is_some() || on.typing.is_some() {
                    message(ui, at, "Searching\u{2026}");
                } else if let Some(t) = on.trouble {
                    let h = message(ui, at, t);
                    again = link(ui, pos2(at.x, at.y + h + 26.0), Align2::CENTER_CENTER, "Try Again").1;
                } else if on.asked.is_some() {
                    message(ui, at, "No subtitles found. Try fewer words, or another language.");
                } else {
                    message(ui, at, "Type the name of the film or episode.");
                }
            } else if on.search.is_some() {
                let (r, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
                ui.painter().text(r.center(), Align2::CENTER_CENTER, crate::i18n::trs("Searching\u{2026}"), regular(14.0), FG_A3());
            } else if on.page < on.pages {
                let (r, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
                more = link(ui, r.center(), Align2::CENTER_CENTER, "Show More").1;
            }
            ui.add_space(12.0);
        });
        if let Some(want) = on.asked.clone().filter(|_| again || more) {
            on.look(&ctx, want, if more { on.page + 1 } else { 1 });
        }
        if let Some(t) = dlg.target.clone().filter(|_| now && on.ready()) {
            on.download(&ctx, t);
        }
        false
    }
}

impl Online {
    fn sign_in_ui(&mut self, ui: &mut Ui, body: Rect) {
        const W: f32 = 340.0;
        let x = body.center().x - W / 2.0;
        let mut y = (body.center().y - 170.0).max(body.top() + 20.0);
        ui.painter().text(pos2(body.center().x, y), Align2::CENTER_TOP, crate::i18n::trs("Sign in to OpenSubtitles"), semibold(18.0), FG_1());
        y += 34.0;
        y += message(ui, pos2(body.center().x, y), self.trouble.unwrap_or("A few downloads a day work without an account. A free one gives you more.")) + 18.0;
        let mut go = false;
        for (id, hint, secret) in [("os-user", "Username", false), ("os-pass", "Password", true)] {
            let r = Rect::from_min_size(pos2(x, y), vec2(W, 40.0));
            ui.painter().rect_filled(r, CornerRadius::same(6), BG_B2());
            d::border(ui, r, 6, 2.0, BG_A4());
            let inner = Rect::from_min_max(pos2(r.left() + 14.0, r.center().y - 9.0), pos2(r.right() - 14.0, r.center().y + 9.0));
            let id = ui.id().with(id);
            let resp = if secret {
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                let hint = egui::RichText::new(crate::i18n::trs(hint)).color(FG_A3()).font(regular(14.0));
                c.add_sized(inner.size(), egui::TextEdit::singleline(&mut self.password).id(id).password(true).frame(false).font(regular(14.0)).text_color(FG_A1()).hint_text(hint).margin(egui::Margin::ZERO).desired_width(inner.width()))
            } else {
                plain_edit(ui, inner, &mut self.user, hint, id, false, FG_A1())
            };
            go |= resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            y += 50.0;
        }
        let busy = self.login.is_some();
        let ok = !busy && !self.user.trim().is_empty() && !self.password.is_empty();
        let r = Rect::from_min_size(pos2(x, y), vec2(W, 40.0));
        let resp = ui.interact(r, ui.id().with("os-go"), if ok { Sense::click() } else { Sense::hover() });
        ui.painter().rect_filled(r, CornerRadius::same(6), if !ok { ROW() } else if resp.hovered() { d::lerp(accent_bg(), accent(), 0.15) } else { accent_bg() });
        ui.painter().text(r.center(), Align2::CENTER_CENTER, crate::i18n::trs(if busy { "Signing in\u{2026}" } else { "Sign in" }), semibold(14.0), if ok { accent() } else { OFF() });
        if ok && (go || resp.clicked()) {
            if let Some(api) = os::api() {
                let (user, password) = (self.user.trim().to_string(), std::mem::take(&mut self.password));
                self.trouble = None;
                self.login = Some(start(ui.ctx(), move || api.sign_in(&user, &password)));
            }
        }
        y += 60.0;
        ui.painter().text(pos2(body.center().x, y), Align2::CENTER_CENTER, crate::i18n::trs("Velic doesn't keep your password."), regular(13.0), FG_A3());
        y += 30.0;
        if link(ui, pos2(x, y), Align2::LEFT_CENTER, "Back").1 {
            self.signing_in = false;
            self.trouble = None;
            self.password.clear();
        }
        if link(ui, pos2(x + W, y), Align2::RIGHT_CENTER, "Create a free account").1 {
            crate::platform::open(os::SITE);
        }
    }
}
