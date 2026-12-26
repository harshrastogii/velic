//! Pieces of the redesign the video describes beyond the frame mock-ups:
//! the main "…" menu (Figma "menu" 6062:13354) with Open Recent and
//! Profiles (6648:20666), the video right-click menu (6065:13616) with
//! "Hide UI", profiles, Convert, and the on-screen shortcut feedback.

use super::*;
use crate::design::{self as d, *};
use egui::{pos2, vec2, Align2, CornerRadius, Rect, Sense, Stroke, Ui, Vec2};
use std::sync::{Arc, Mutex};
use super::side::SideTab;

/// The trailing part of a Figma "option" row.
#[derive(Clone, Copy, PartialEq)]
pub enum Tail<'a> {
    Nothing,
    Key(&'a str),
    Sub,
}

/// State for the features in this file.
pub struct Extras {
    /// the open submenu: (menu key, the row it hangs off)
    pub submenu: Option<(&'static str, Rect)>,
    /// where the video right-click menu was opened
    pub ctx_menu: Option<egui::Pos2>,
    pub ctx_menu_rect: Rect,
    pub sub_rect: Rect,
    /// the active profile (Figma "Profile (Movies)")
    pub profile: String,
    /// "New" profile being named
    pub new_profile: Option<String>,
    /// a running Convert job's result
    pub convert_job: Option<Arc<Mutex<Option<String>>>>,
    /// on-screen feedback: (text, until)
    pub osd: Option<(String, std::time::Instant)>,
    /// a recent item picked from the menu
    pub pending_path: Option<PathBuf>,
}

impl Default for Extras {
    fn default() -> Self {
        Self {
            submenu: None,
            ctx_menu: None,
            ctx_menu_rect: Rect::NOTHING,
            sub_rect: Rect::NOTHING,
            profile: profiles::current(),
            new_profile: None,
            convert_job: None,
            osd: None,
            pending_path: None,
        }
    }
}

/// A row of the Figma "menu" / "right-click menu": 48 tall, icon at 14,
/// label at 48, a right-aligned shortcut (FG/A3) or a chevron.
pub fn fig_option(ui: &mut Ui, icon: &str, label: &str, tail: Tail, lit: bool, enabled: bool) -> egui::Response {
    let label = crate::i18n::tr(label);
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 48.0), if enabled { Sense::click() } else { Sense::hover() });
    let hot = enabled && (resp.hovered() || lit);
    if hot {
        ui.painter().rect_filled(rect, CornerRadius::same(6), BG_A2());
    }
    let fg = if !enabled { FG_A3() } else if resp.hovered() { FG_1() } else { FG_A2() };
    if !icon.is_empty() {
        d::icon(ui, Rect::from_min_size(pos2(rect.left() + 14.0, rect.center().y - 12.0), Vec2::splat(24.0)), icon, 24.0, fg);
    }
    ui.painter().text(pos2(rect.left() + 48.0, rect.center().y), Align2::LEFT_CENTER, crate::i18n::trs(label), regular(14.0), fg);
    match tail {
        Tail::Key(k) => {
            ui.painter().text(pos2(rect.right() - 14.0, rect.center().y), Align2::RIGHT_CENTER, crate::i18n::trs(crate::platform::keys(&k)), regular(14.0), FG_A3());
        }
        Tail::Sub => {
            d::icon(ui, Rect::from_min_size(pos2(rect.right() - 14.0 - 24.0, rect.center().y - 12.0), Vec2::splat(24.0)), "chevron-right", 24.0, fg);
        }
        Tail::Nothing => {}
    }
    resp
}

/// The 1-pt rule between groups of rows.
pub fn fig_sep(ui: &mut Ui) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0_f32, BG_A2()));
}

/// A submenu hung 11 pt to the right of `anchor` (Profiles 6648:20666).
fn submenu_area(ctx: &egui::Context, key: &str, anchor: Rect, width: f32, add: impl FnOnce(&mut Ui)) -> Rect {
    let area = egui::Area::new(egui::Id::new(("velic-submenu", key)))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(anchor.right() + 4.0 + 11.0, anchor.top() - 4.0))
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_min_width(width);
                ui.set_max_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                add(ui);
            });
        });
    ctx.move_to_top(area.response.layer_id);
    area.response.rect
}

/// Opens / keeps / closes a submenu from the row that was just drawn.
fn track_sub(x: &mut Extras, key: &'static str, resp: &egui::Response, is_sub: bool) {
    if resp.hovered() {
        if is_sub {
            x.submenu = Some((key, resp.rect));
        } else {
            x.submenu = None;
        }
    }
}

pub mod profiles {
    use std::path::PathBuf;

    pub const BUILTIN: [&str; 4] = ["Movies", "Shows", "Music", "Work"];
    const FILES: [&str; 3] = ["settings.txt", "layout.txt", "effects.txt"];

    fn dir() -> Option<PathBuf> {
        super::super::onboarding::store_dir()
    }

    pub fn current() -> String {
        dir()
            .and_then(|d| std::fs::read_to_string(d.join("profile.txt")).ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Movies".to_string())
    }

    pub fn list() -> Vec<String> {
        let mut v: Vec<String> = BUILTIN.iter().map(|s| s.to_string()).collect();
        if let Some(rd) = dir().and_then(|d| std::fs::read_dir(d.join("Profiles")).ok()) {
            let mut extra: Vec<String> = rd
                .flatten()
                .filter(|e| e.path().is_dir())
                .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
                .filter(|n| !BUILTIN.contains(&n.as_str()))
                .collect();
            extra.sort();
            v.extend(extra);
        }
        v
    }

    /// Stores the live settings, layout and effects under `from` and puts
    /// `to`'s in their place (missing files mean defaults).
    pub fn switch(from: &str, to: &str) -> std::io::Result<()> {
        let Some(root) = dir() else { return Ok(()) };
        let pf = root.join("Profiles").join(from);
        let pt = root.join("Profiles").join(to);
        std::fs::create_dir_all(&pf)?;
        std::fs::create_dir_all(&pt)?;
        for f in FILES {
            let live = root.join(f);
            if live.exists() {
                std::fs::copy(&live, pf.join(f))?;
            } else {
                let _ = std::fs::remove_file(pf.join(f));
            }
            let saved = pt.join(f);
            if saved.exists() {
                std::fs::copy(&saved, &live)?;
            } else {
                let _ = std::fs::remove_file(&live);
            }
        }
        std::fs::write(root.join("profile.txt"), to)?;
        Ok(())
    }
}

impl VelicApp {
    // ------------------------------------------------------------ "…" menu

    /// The main menu (Figma "menu" 6062:13354): 375 wide, 48-pt rows.
    pub(super) fn main_menu(&mut self, ui: &mut Ui, anchor: &egui::Response, id: &str) {
        let popup_id = ui.id().with(id);
        if anchor.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup_id));
        }
        if self.ui.open_popup.as_deref() == Some("main") || self.ui.open_popup.as_deref() == Some("profiles") {
            if self.ui.open_popup.as_deref() == Some("profiles") {
                self.ui.x.submenu = Some(("main:profile", Rect::NOTHING));
            }
            self.ui.open_popup = None;
            ui.memory_mut(|m| m.open_popup(popup_id));
        }
        if !ui.memory(|m| m.is_popup_open(popup_id)) {
            if self.ui.x.submenu.is_some_and(|(k, _)| k.starts_with("main:")) {
                self.ui.x.submenu = None;
                self.ui.x.new_profile = None;
            }
            return;
        }
        let mut act: Option<&'static str> = None;
        egui::popup::popup_below_widget(ui, popup_id, anchor, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            let _theme = d::glass(false);
            ui.set_min_width(367.0);
            ui.set_max_width(367.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            let rows: [(&str, &str, &str, Tail); 7] = [
                ("open", "file-tt", "Open File(s)", Tail::Key("\u{2318}O")),
                ("folder", "folder-tt", "Open Folder", Tail::Key("\u{21e7}\u{2318}O")),
                ("network", "streaming-tt", "Open Network Stream", Tail::Key("\u{2318}N")),
                ("disc", "disc-tt", "Open Disc", Tail::Key("\u{2318}D")),
                ("capture", "capture-device-tt", "Open Capture Device", Tail::Sub),
                ("convert", "swap-tt", "Convert", Tail::Key("\u{21e7}\u{2318}S")),
                ("recent", "recent-tt", "Open Recent", Tail::Sub),
            ];
            let mut profile_row = Rect::NOTHING;
            for (key, icon, label, tail) in rows {
                let sub_key = if key == "capture" { "main:capture" } else { "main:recent" };
                let has_sub = key == "recent" || key == "capture";
                let lit = has_sub && self.ui.x.submenu.is_some_and(|(k, _)| k == sub_key);
                let resp = fig_option(ui, icon, label, tail, lit, true);
                track_sub(&mut self.ui.x, sub_key, &resp, has_sub);
                if resp.clicked() && !has_sub {
                    act = Some(key);
                }
            }
            fig_sep(ui);
            let profile_label = format!("Profile ({})", self.ui.x.profile);
            let lit = self.ui.x.submenu.is_some_and(|(k, _)| k == "main:profile");
            let resp = fig_option(ui, "profile-tt", &profile_label, Tail::Sub, lit, true);
            track_sub(&mut self.ui.x, "main:profile", &resp, true);
            profile_row = profile_row.union(resp.rect);
            if let Some((k, r)) = &mut self.ui.x.submenu {
                if *k == "main:profile" && *r == Rect::NOTHING {
                    *r = resp.rect;
                }
            }
            for (key, icon, label, tail) in [
                ("keys", "hotkeys-tt", "Keyboard Shortcuts", Tail::Sub),
                ("customize", "paint-tt", "Customize Player", Tail::Sub),
                ("settings", "settings-tt", "Settings", Tail::Key("\u{2318},")),
                ("about", "info-tt", "About Velic", Tail::Nothing),
            ] {
                let resp = fig_option(ui, icon, label, tail, false, true);
                track_sub(&mut self.ui.x, "main:none", &resp, false);
                if resp.clicked() {
                    act = Some(key);
                }
            }
            let _ = profile_row;
            // submenus
            match self.ui.x.submenu {
                Some(("main:capture", row)) => {
                    let devs = self.capture_rows();
                    let mut pick = None;
                    self.ui.x.sub_rect = submenu_area(ui.ctx(), "main:capture", row, 300.0, |ui| {
                        if devs.is_empty() {
                            fig_option(ui, "", "No cameras or microphones", Tail::Nothing, false, false);
                        }
                        for (name, p) in &devs {
                            if d::menu_item(ui, None, name, false).clicked() {
                                pick = Some(p.clone());
                            }
                        }
                    });
                    if let Some(p) = pick {
                        self.ui.x.pending_path = Some(p);
                        act = Some("capture-item");
                    }
                }
                Some(("main:recent", row)) => {
                    let recents = self.recent.clone();
                    self.ui.x.sub_rect = submenu_area(ui.ctx(), "main:recent", row, 257.0, |ui| {
                        if recents.is_empty() {
                            fig_option(ui, "", "No recent media", Tail::Nothing, false, false);
                        }
                        for p in recents.iter().take(10) {
                            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("item").to_string();
                            if d::menu_item(ui, None, &name, false).clicked() {
                                act = Some("recent-item");
                                self.ui.x.pending_path = Some(p.clone());
                            }
                        }
                        if !recents.is_empty() {
                            fig_sep(ui);
                            if d::menu_item(ui, Some("remove"), "Clear Recent", false).clicked() {
                                act = Some("recent-clear");
                            }
                        }
                    });
                }
                Some(("main:profile", row)) => {
                    let names = profiles::list();
                    let cur = self.ui.x.profile.clone();
                    let mut pick: Option<String> = None;
                    let mut create: Option<String> = None;
                    let naming = &mut self.ui.x.new_profile;
                    self.ui.x.sub_rect = submenu_area(ui.ctx(), "main:profile", row, 257.0, |ui| {
                        for n in &names {
                            if profile_item(ui, n, *n == cur).clicked() && *n != cur {
                                pick = Some(n.clone());
                            }
                        }
                        fig_sep(ui);
                        match naming {
                            Some(text) => {
                                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
                                d::icon(ui, Rect::from_min_size(pos2(r.left() + 14.0, r.center().y - 12.0), Vec2::splat(24.0)), "add", 24.0, FG_A2());
                                let field = Rect::from_min_max(pos2(r.left() + 48.0, r.top() + 8.0), pos2(r.right() - 10.0, r.bottom() - 8.0));
                                ui.painter().rect_filled(field, CornerRadius::same(6), BG_B2());
                                let te = ui.put(
                                    field.shrink2(vec2(10.0, 0.0)),
                                    egui::TextEdit::singleline(text).hint_text(crate::i18n::trs("Profile name")).frame(false).font(regular(14.0)).text_color(FG_1()),
                                );
                                if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    let name = text.trim().replace(['/', ':'], "-");
                                    if !name.is_empty() {
                                        create = Some(name);
                                    }
                                } else if !te.has_focus() {
                                    te.request_focus();
                                }
                            }
                            None => {
                                if d::menu_item(ui, Some("add"), "New", false).clicked() {
                                    *naming = Some(String::new());
                                }
                            }
                        }
                    });
                    if let Some(n) = create.or(pick) {
                        self.ui.x.new_profile = None;
                        self.switch_profile(ui.ctx(), &n);
                        ui.memory_mut(|m| m.close_popup());
                    }
                }
                _ => {}
            }
        });
        if let Some(a) = act {
            ui.memory_mut(|m| m.close_popup());
            self.ui.x.submenu = None;
            self.run_menu_action(ui.ctx(), a);
        }
    }

    pub(super) fn run_menu_action(&mut self, ctx: &egui::Context, a: &str) {
        match a {
            "open" => self.open_dialog(),
            "folder" => {
                if let Some(dir) = rfd::FileDialog::new().set_title("Open Folder").pick_folder() {
                    self.add_paths(vec![dir], true);
                }
            }
            "network" => self.ui.network = Some(Default::default()),
            "disc" => {
                // a mounted DVD / Blu-ray / audio CD is a folder of media;
                // Settings › Playback › Default optical drive opens it directly
                let drive = self.ui.settings.index("playback.drive");
                let drives = crate::platform::drives();
                let chosen = (drive > 0).then(|| drives.get(drive - 1).map(|(_, p)| p.clone())).flatten().filter(|p| p.is_dir());
                if let Some(dir) = chosen.or_else(|| rfd::FileDialog::new().set_title("Open Disc").set_directory(crate::platform::drives_folder()).pick_folder()) {
                    self.add_paths(vec![dir], true);
                }
            }
            "capture" => {
                // Ctrl+C: the first camera with the first microphone
                if let Some((_, p)) = self.capture_rows().into_iter().next() {
                    self.add_paths(vec![p], true);
                } else {
                    self.log("No camera or microphone found (the system may need to allow Velic to use them)");
                }
            }
            "capture-item" => {
                if let Some(p) = self.ui.x.pending_path.take() {
                    self.add_paths(vec![p], true);
                }
            }
            "stream" => self.open_stream_dialog(),
            "record" => self.toggle_record(),
            "soon" => self.ui.update.show_soon = true,
            "convert" => self.start_convert(),
            "recent-item" => {
                if let Some(p) = self.ui.x.pending_path.take() {
                    self.add_paths(vec![p], true);
                }
            }
            "recent-clear" => self.recent.clear(),
            "keys" => self.open_shortcuts(),
            "customize" => self.open_customize(),
            "settings" => self.show_prefs = true,
            "about" => self.show_about = true,
            "hide-ui" => {
                self.ui.force_hide = !self.ui.force_hide;
                let msg = if self.ui.force_hide { "Interface hidden" } else { "Interface shown" };
                self.osd_key("\u{2318}\\", msg);
            }
            "quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            _ => {}
        }
    }

    /// Saves this profile's settings, layout and effects and loads `to`'s.
    pub(super) fn switch_profile(&mut self, ctx: &egui::Context, to: &str) {
        if self.screenshot_path.is_some() {
            self.ui.x.profile = to.to_string();
            return;
        }
        self.ui.settings.save();
        self.ui.fx.save();
        let from = self.ui.x.profile.clone();
        if let Err(e) = profiles::switch(&from, to) {
            self.log(format!("Couldn't switch profiles: {e}"));
            return;
        }
        self.ui.x.profile = to.to_string();
        // back to defaults for everything this profile had changed, then load the new one
        let old: Vec<&'static str> = self.ui.settings.values.keys().copied().collect();
        self.ui.settings.values.clear();
        let new = self.ui.settings.load();
        for key in old.into_iter().chain(new) {
            if super::settings::is_value_row(key) {
                self.apply_settings_pub(ctx, key);
            }
        }
        self.ui.fx = Default::default();
        self.ui.fx.load();
        self.ui.layout = super::customize::load_layout();
        self.osd(format!("Profile: {to}"));
    }

    // --------------------------------------------------------- right-click

    /// Opens the video right-click menu at the pointer.
    pub(super) fn open_video_menu(&mut self, pos: egui::Pos2) {
        self.ui.x.ctx_menu = Some(pos);
        self.ui.x.submenu = None;
    }

    /// Figma "right-click menu" (6065:13616): 292 wide.
    pub(super) fn draw_video_menu(&mut self, ctx: &egui::Context) {
        let Some(pos) = self.ui.x.ctx_menu else { return };
        let screen = ctx.screen_rect();
        let (w, h) = (292.0, 683.0);
        let x0 = pos.x.min(screen.right() - w - 4.0).max(screen.left() + 4.0);
        let y0 = pos.y.min(screen.bottom() - h - 4.0).max(screen.top() + 4.0);
        let mut act: Option<&'static str> = None;
        let hidden = self.ui.force_hide;
        let has = self.has_media();
        let area = egui::Area::new(egui::Id::new("velic-video-menu")).order(egui::Order::Foreground).fixed_pos(pos2(x0, y0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_min_width(284.0);
                ui.set_max_width(284.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                let play_label = if self.playing { "Pause" } else { "Play" };
                let rec_label = if self.is_recording() { "Stop Recording" } else { "Record" };
                let hk = |id: &str| self.ui.hotkeys.get(id).map(|k| key_label(*k)).unwrap_or_default();
                let keys = [hk("play_pause"), hk("stop"), hk("prev"), hk("next"), hk("record")];
                for ((key, icon, label), k) in [
                    ("play", "playback-tt", play_label),
                    ("stop", "stop-tt", "Stop"),
                    ("prev", "previous-tt", "Previous Item"),
                    ("next", "next-tt", "Next Item"),
                    ("record", "record-tt", rec_label),
                ]
                .into_iter()
                .zip(keys.iter())
                {
                    let tail = if k.is_empty() { Tail::Nothing } else { Tail::Key(k) };
                    let resp = fig_option(ui, icon, label, tail, false, key == "play" || key == "record" || has);
                    track_sub(&mut self.ui.x, "ctx:none", &resp, false);
                    if resp.clicked() {
                        act = Some(key);
                    }
                }
                fig_sep(ui);
                let resp = fig_option(ui, "hide-ui-tt", if hidden { "Show UI" } else { "Hide UI" }, Tail::Key("\u{2318}\\"), false, true);
                track_sub(&mut self.ui.x, "ctx:none", &resp, false);
                if resp.clicked() {
                    act = Some("hide-ui");
                }
                fig_sep(ui);
                for (key, icon, label) in [
                    ("ctx:playback", "playback-selected-tt", "Playback"),
                    ("ctx:video", "video-tt", "Video"),
                    ("ctx:audio", "audio-tt", "Audio"),
                    ("ctx:subtitle", "subtitles-tt", "Subtitle"),
                ] {
                    let lit = self.ui.x.submenu.is_some_and(|(k, _)| k == key);
                    let resp = fig_option(ui, icon, label, Tail::Sub, lit, true);
                    track_sub(&mut self.ui.x, key, &resp, true);
                }
                fig_sep(ui);
                for (key, icon, label) in [("ctx:more", "settings-tt", "More Settings"), ("ctx:playlist", "playlist-tt", "Playlist"), ("ctx:open", "file-tt", "Open Media")] {
                    let lit = self.ui.x.submenu.is_some_and(|(k, _)| k == key);
                    let resp = fig_option(ui, icon, label, Tail::Sub, lit, true);
                    track_sub(&mut self.ui.x, key, &resp, true);
                }
                let resp = fig_option(ui, "quit-tt", "Quit Velic", Tail::Key("\u{2318}Q"), false, true);
                track_sub(&mut self.ui.x, "ctx:none", &resp, false);
                if resp.clicked() {
                    act = Some("quit");
                }
            });
        });
        self.ui.x.ctx_menu_rect = area.response.rect;
        let mut sub_act: Option<&'static str> = None;
        if let Some((key, row)) = self.ui.x.submenu.filter(|(k, _)| k.starts_with("ctx:")) {
            self.ui.x.sub_rect = submenu_area(ctx, key, row, 257.0, |ui| {
                sub_act = self.video_submenu(ui, key);
            });
        } else {
            self.ui.x.sub_rect = Rect::NOTHING;
        }
        // a click outside both closes the menu
        let (clicked, ptr) = ctx.input(|i| (i.pointer.any_click(), i.pointer.interact_pos()));
        let outside = ptr.is_some_and(|p| !self.ui.x.ctx_menu_rect.contains(p) && !self.ui.x.sub_rect.contains(p));
        let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if act.is_some() || sub_act.is_some() || esc || (clicked && outside) {
            self.ui.x.ctx_menu = None;
            self.ui.x.submenu = None;
        }
        if let Some(a) = act.or(sub_act) {
            match a {
                "play" => self.toggle_play(),
                "stop" => self.stop_playback(false),
                "prev" => {
                    self.go_previous();
                }
                "next" => {
                    if let Some(n) = self.next_index(self.repeat != RepeatMode::Off) {
                        self.play_index(n);
                    }
                }
                "record" => self.toggle_record(),
                other => self.run_menu_action(ctx, other),
            }
        }
    }

    /// The contents of a right-click submenu; returns an action to run.
    fn video_submenu(&mut self, ui: &mut Ui, key: &str) -> Option<&'static str> {
        let mut act = None;
        let ctx = ui.ctx().clone();
        match key {
            "ctx:playback" => {
                for (label, rate) in [("0.5\u{00d7}", 0.5_f32), ("0.75\u{00d7}", 0.75), ("Normal speed", 1.0), ("1.25\u{00d7}", 1.25), ("1.5\u{00d7}", 1.5), ("2\u{00d7}", 2.0)] {
                    if d::menu_item(ui, None, label, (self.rate - rate).abs() < 0.01).clicked() {
                        self.set_rate(rate);
                        act = Some("done");
                    }
                }
                fig_sep(ui);
                if d::menu_item(ui, Some("forward-10-sec"), "Jump forward 10 s", false).clicked() {
                    self.seek_rel(10.0);
                    act = Some("done");
                }
                if d::menu_item(ui, Some("backward-10-sec"), "Jump back 10 s", false).clicked() {
                    self.seek_rel(-10.0);
                    act = Some("done");
                }
                if d::menu_item(ui, Some("bookmark"), "Add Bookmark", false).clicked() {
                    self.add_bookmark();
                    act = Some("done");
                }
            }
            "ctx:video" => {
                if d::menu_item(ui, Some("fullscreen"), "Fullscreen", self.fullscreen).clicked() {
                    self.toggle_fullscreen(&ctx);
                    act = Some("done");
                }
                if d::menu_item(ui, Some("window"), "Float on Top", self.always_on_top).clicked() {
                    self.always_on_top = !self.always_on_top;
                    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.always_on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal }));
                    act = Some("done");
                }
                if d::menu_item(ui, Some("snapshot"), "Take Snapshot", false).clicked() {
                    self.snapshot();
                    act = Some("done");
                }
                fig_sep(ui);
                if d::menu_item(ui, Some("playback_settings"), "Video Settings", false).clicked() {
                    self.open_side(SideTab::Video);
                    act = Some("done");
                }
            }
            "ctx:audio" => {
                if d::menu_item(ui, Some("volume-high"), "Mute", self.muted).clicked() {
                    self.toggle_mute();
                    act = Some("done");
                }
                fig_sep(ui);
                let track = if self.has_media() { "Track 1" } else { "No audio track" };
                d::menu_item(ui, None, track, self.has_media());
                d::menu_item(ui, None, "System default output", true);
                fig_sep(ui);
                if d::menu_item(ui, Some("playback_settings"), "Audio Settings", false).clicked() {
                    self.open_side(SideTab::Audio);
                    act = Some("done");
                }
            }
            "ctx:subtitle" => {
                if d::menu_item(ui, None, "Disable", self.subtitle.is_none()).clicked() {
                    self.subtitle = None;
                    act = Some("done");
                }
                if let Some(name) = self.subtitle.as_ref().map(|s| s.name.clone()) {
                    d::menu_item(ui, None, &name, true);
                }
                fig_sep(ui);
                if d::menu_item(ui, Some("add"), "Add Subtitle File\u{2026}", false).clicked() {
                    self.ui.add_tracks = Some(super::dialogs::TrackKind::Subtitles);
                    act = Some("done");
                }
                if crate::opensubtitles::api().is_some() && d::menu_item(ui, Some("search"), "Find Subtitles Online\u{2026}", false).clicked() {
                    self.find_subtitles();
                    act = Some("done");
                }
                if d::menu_item(ui, Some("playback_settings"), "Subtitle Settings", false).clicked() {
                    self.open_side(SideTab::Subtitles);
                    act = Some("done");
                }
            }
            "ctx:more" => {
                if d::menu_item(ui, Some("playback_settings"), "Playback Settings", false).clicked() {
                    self.open_side(SideTab::Playback);
                    act = Some("done");
                }
                if d::menu_item(ui, Some("hotkeys"), "Keyboard Shortcuts", false).clicked() {
                    act = Some("keys");
                }
                if d::menu_item(ui, Some("paint"), "Customize Player", false).clicked() {
                    act = Some("customize");
                }
                if d::menu_item(ui, Some("settings"), "Settings", false).clicked() {
                    act = Some("settings");
                }
                if d::menu_item(ui, Some("info"), "Properties & Metadata", false).clicked() {
                    self.show_media_info = true;
                    act = Some("done");
                }
                let label = if self.ui.st.streaming.is_some() { "Streaming\u{2026}" } else { "Stream / Cast" };
                if d::menu_item(ui, Some("streaming"), label, self.ui.st.streaming.is_some()).clicked() {
                    act = Some("stream");
                }
            }
            "ctx:playlist" => {
                if d::menu_item(ui, Some("queue"), if self.ui.player_panel { "Hide Queue" } else { "Show Queue" }, false).clicked() {
                    self.ui.player_panel = !self.ui.player_panel;
                    self.ui.loc.page = super::views::Page::Playlists;
                    act = Some("done");
                }
                if d::menu_item(ui, Some("shuffle-right"), "Shuffle", self.shuffle).clicked() {
                    self.shuffle = !self.shuffle;
                    act = Some("done");
                }
                let rep = match self.repeat {
                    RepeatMode::Off => "Repeat: Off",
                    RepeatMode::All => "Repeat: All",
                    RepeatMode::One => "Repeat: One",
                };
                if d::menu_item(ui, Some("repeat-right"), rep, self.repeat != RepeatMode::Off).clicked() {
                    self.repeat = match self.repeat {
                        RepeatMode::Off => RepeatMode::All,
                        RepeatMode::All => RepeatMode::One,
                        RepeatMode::One => RepeatMode::Off,
                    };
                    act = Some("done");
                }
                if d::menu_item(ui, Some("save"), "Save Playlist\u{2026}", false).clicked() {
                    self.save_playlist_dialog();
                    act = Some("done");
                }
            }
            "ctx:open" => {
                for (k, icon, label) in [("open", "file", "Open File(s)"), ("folder", "folder", "Open Folder"), ("network", "streaming", "Open Network Stream"), ("disc", "disc", "Open Disc")] {
                    if d::menu_item(ui, Some(icon), label, false).clicked() {
                        act = Some(k);
                    }
                }
            }
            _ => {}
        }
        act
    }

    // --------------------------------------------------------------- convert

    /// Convert (Ctrl + R): re-encodes a file with ffmpeg in the background.
    pub(super) fn start_convert(&mut self) {
        let cur = self.current.and_then(|i| self.playlist.get(i)).map(|c| c.path.clone());
        self.convert_file(cur);
    }

    /// Converts `src` (or a picked file) with ffmpeg; the encoder follows
    /// Settings › Performance › Encoder and the Streaming preset / tuning.
    pub(super) fn convert_file(&mut self, src: Option<PathBuf>) {
        if media::ffmpeg().is_none() {
            self.log("Converting needs ffmpeg, which wasn't found on this computer");
            return;
        }
        let src = match src.filter(|p| !media::is_url(p) || media::capture_parts(p).is_none()) {
            Some(p) => Some(p),
            None => rfd::FileDialog::new().set_title("Convert \u{2014} choose a file").pick_file(),
        };
        let Some(src) = src else { return };
        let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("converted").to_string();
        let Some(dst) = rfd::FileDialog::new()
            .set_title("Convert \u{2014} save as")
            .set_file_name(format!("{stem} (converted).mp4"))
            .add_filter("MP4 video", &["mp4"])
            .add_filter("MKV video", &["mkv"])
            .add_filter("MP3 audio", &["mp3"])
            .add_filter("M4A audio", &["m4a"])
            .save_file()
        else {
            return;
        };
        self.convert_to(src, dst);
    }

    /// The conversion itself, in the background.
    pub(super) fn convert_to(&mut self, src: PathBuf, dst: PathBuf) {
        let Some(ff) = media::ffmpeg() else { return };
        if src == dst {
            self.log("Pick another name: a file can't be converted into itself");
            return;
        }
        let enc = super::engine::codec_at(true, self.ui.settings.index("perf.encoder"));
        let preset = ["ultrafast", "fast", "medium", "slow"][self.ui.settings.index("rec.preset").min(3)].to_string();
        let tune = ["", "film", "animation", "grain"][self.ui.settings.index("rec.tuning").min(3)].to_string();
        let slot = Arc::new(Mutex::new(None));
        let out = slot.clone();
        let name = dst.file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string();
        std::thread::spawn(move || {
            let ext = dst.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let mut cmd = crate::platform::command(ff);
            cmd.arg("-y").arg("-loglevel").arg("error").arg("-i").arg(&src);
            match ext.as_str() {
                "mp3" => {
                    cmd.args(["-vn", "-c:a", "libmp3lame", "-q:a", "2"]);
                }
                "m4a" => {
                    cmd.args(["-vn", "-c:a", "aac", "-b:a", "192k"]);
                }
                _ => {
                    let v = if enc.is_empty() { "libx264".to_string() } else { enc.clone() };
                    cmd.args(["-c:v", &v]);
                    if v.starts_with("libx26") {
                        cmd.args(["-preset", &preset, "-crf", "20"]);
                        if !tune.is_empty() {
                            cmd.args(["-tune", &tune]);
                        }
                    }
                    cmd.args(["-c:a", "aac", "-b:a", "160k"]);
                }
            }
            cmd.arg(&dst);
            let msg = match cmd.output() {
                Ok(o) if o.status.success() => format!("Converted: {name}"),
                Ok(o) => format!("Convert failed: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("ffmpeg error")),
                Err(e) => format!("Convert failed: {e}"),
            };
            if let Ok(mut g) = out.lock() {
                *g = Some(msg);
            }
        });
        self.ui.x.convert_job = Some(slot);
        self.log("Converting\u{2026} you can keep watching meanwhile");
    }

    /// Per-frame upkeep for this file's features.
    pub(super) fn extras_tick(&mut self, ctx: &egui::Context) {
        if let Some(slot) = &self.ui.x.convert_job {
            let done = slot.lock().ok().and_then(|mut g| g.take());
            if let Some(msg) = done {
                self.ui.x.convert_job = None;
                self.log(msg);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
        // the Figma "menu" shortcuts (Ctrl, as labelled)
        if !ctx.wants_keyboard_input() {
            use egui::{Key, Modifiers};
            let mut acts: Vec<&'static str> = Vec::new();
            ctx.input_mut(|i| {
                // the keys shown in the menus (the Mac menu bar takes most of them first)
                let cmd = Modifiers::COMMAND;
                let shift_cmd = Modifiers::COMMAND | Modifiers::SHIFT;
                for (m, k, a) in [
                    (shift_cmd, Key::O, "folder"),
                    (cmd, Key::N, "network"),
                    (cmd, Key::D, "disc"),
                    (shift_cmd, Key::S, "convert"),
                    (cmd, Key::Backslash, "hide-ui"),
                    // the Figma file's Ctrl keys still work
                    (Modifiers::CTRL, Key::O, "open"),
                    (Modifiers::CTRL, Key::F, "folder"),
                    (Modifiers::CTRL, Key::N, "network"),
                    (Modifiers::CTRL, Key::D, "disc"),
                    (Modifiers::CTRL, Key::C, "capture"),
                    (Modifiers::CTRL, Key::R, "convert"),
                    (Modifiers::CTRL, Key::P, "settings"),
                    (Modifiers::CTRL, Key::Backslash, "hide-ui"),
                ] {
                    if crate::platform::pressed(i, m, k) {
                        acts.push(a);
                    }
                }
                // Windows and Linux send Ctrl+C as "copy", not as a key
                if !crate::platform::MAC && i.events.iter().any(|e| matches!(e, egui::Event::Copy)) {
                    acts.push("capture");
                }
                if crate::platform::pressed(i, Modifiers::SHIFT, Key::F1) {
                    acts.push("about");
                }
            });
            for a in acts {
                if a == "hide-ui" && !self.ui.in_player {
                    continue;
                }
                self.run_menu_action(ctx, a);
            }
        }
        if let Some((_, until)) = &self.ui.x.osd {
            let now = std::time::Instant::now();
            if now >= *until {
                self.ui.x.osd = None;
            } else {
                ctx.request_repaint_after(*until - now);
            }
        }
    }

    // ------------------------------------------------------------------ OSD

    /// On-screen feedback (Settings › Subtitles › "Show feedback for shortcuts").
    pub(super) fn osd(&mut self, text: impl Into<String>) {
        if !self.ui.settings.flag("subs.osd_feedback") {
            return;
        }
        let secs = self.ui.settings.number("subs.osd_secs").clamp(0.5, 5.0);
        self.ui.x.osd = Some((text.into(), std::time::Instant::now() + std::time::Duration::from_secs_f32(secs)));
    }

    /// On-screen text for a set time (file name, track-change popup); not
    /// tied to the shortcut-feedback switch.
    pub(super) fn osd_for(&mut self, text: impl Into<String>, secs: f32) {
        self.ui.x.osd = Some((text.into(), std::time::Instant::now() + std::time::Duration::from_secs_f32(secs.clamp(0.5, 30.0))));
    }

    /// Feedback that names the key that was pressed as well as the action.
    pub(super) fn osd_key(&mut self, key: &str, action: &str) {
        self.osd(format!("{action}\u{2003}{}", crate::platform::keys(key)));
    }

    /// Feedback after a single-key hotkey: the action and the key pressed.
    pub(super) fn hotkey_osd(&mut self, id: &str) {
        let Some(h) = super::dialogs::HOTKEYS.iter().find(|h| h.id == id) else { return };
        let key = self.ui.hotkeys.get(h.id).map(|k| key_label(*k)).unwrap_or_default();
        let action = match id {
            "play_pause" => (if self.playing { "Play" } else { "Pause" }).to_string(),
            "vol_up" | "vol_down" => format!("Volume {:.0}%", self.volume * 100.0),
            "mute" => (if self.muted { "Muted" } else { "Unmuted" }).to_string(),
            "faster" | "slower" => format!("Speed {:.2}\u{00d7}", self.rate),
            "jump_fwd" => format!("Forward {} s", self.skip_secs("controls.short", 10.0)),
            "jump_back" => format!("Back {} s", self.skip_secs("controls.short", 10.0)),
            "show_time" | "show_controls" | "close" | "record" | "frame_fwd" | "frame_back" | "sub_next" | "sub_prev" | "sub_toggle" => return,
            _ => h.label.to_string(),
        };
        self.osd_key(&key, &action);
    }

    /// Draws the feedback in the top-left of the video.
    pub(super) fn draw_osd(&self, ui: &Ui, well: Rect) {
        let Some((text, _)) = &self.ui.x.osd else { return };
        let (action, key) = text.split_once('\u{2003}').unwrap_or((text.as_str(), ""));
        let p = ui.painter();
        // over the video: always light text on a dark plate, whatever the theme
        let fg = egui::Color32::from_gray(0xea);
        let font = medium(22.0);
        let at = pos2(well.left() + 32.0, well.top() + 28.0);
        let g = ui.fonts(|f| f.layout_no_wrap(crate::i18n::trs(action.to_string()), font.clone(), fg));
        let mut box_w = g.size().x + 24.0;
        let kg = (!key.is_empty()).then(|| ui.fonts(|f| f.layout_no_wrap(crate::i18n::trs(key.to_string()), medium(14.0), fg)));
        if let Some(kg) = &kg {
            box_w += kg.size().x + 20.0 + 12.0;
        }
        let bg = Rect::from_min_size(at - vec2(12.0, 8.0), vec2(box_w, g.size().y + 16.0));
        p.rect_filled(bg, CornerRadius::same(6), egui::Color32::from_black_alpha(170));
        p.galley(at, g.clone(), fg);
        if let Some(kg) = kg {
            let kr = Rect::from_min_size(pos2(at.x + g.size().x + 12.0, bg.center().y - 13.0), vec2(kg.size().x + 20.0, 26.0));
            p.rect_filled(kr, CornerRadius::same(4), egui::Color32::from_gray(0x22));
            p.rect_stroke(kr, CornerRadius::same(4), Stroke::new(1.0_f32, egui::Color32::from_gray(0x6b)), egui::StrokeKind::Inside);
            p.galley(pos2(kr.left() + 10.0, kr.center().y - kg.size().y / 2.0), kg, accent());
        }
    }
}

/// A row of the Profiles submenu: the current one checked (Figma 6648:20514).
fn profile_item(ui: &mut Ui, name: &str, current: bool) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 48.0), Sense::click());
    if resp.hovered() || current {
        ui.painter().rect_filled(rect, CornerRadius::same(6), BG_A2());
    }
    if current {
        d::icon(ui, Rect::from_min_size(pos2(rect.left() + 14.0, rect.center().y - 12.0), Vec2::splat(24.0)), "check-active", 24.0, accent());
    }
    let fg = if resp.hovered() || current { FG_1() } else { FG_A2() };
    ui.painter().text(pos2(rect.left() + 48.0, rect.center().y), Align2::LEFT_CENTER, crate::i18n::trs(name), regular(14.0), fg);
    resp
}

/// A key as printed on the keyboard.
pub fn key_label(k: egui::Key) -> String {
    use egui::Key;
    match k {
        Key::Space => "Space".into(),
        Key::ArrowUp => "\u{2191}".into(),
        Key::ArrowDown => "\u{2193}".into(),
        Key::ArrowLeft => "\u{2190}".into(),
        Key::ArrowRight => "\u{2192}".into(),
        Key::OpenBracket => "[".into(),
        Key::CloseBracket => "]".into(),
        other => other.name().to_string(),
    }
}

impl VelicApp {
    /// The bar's subtitle button: the tracks and adding one (video: "a
    /// subtitle icon on the right side that opens a list of subtitle tracks").
    pub(super) fn subs_popup(&mut self, ui: &mut Ui) {
        let choices = self.subtitle_rows();
        if d::menu_item(ui, None, "Disabled", self.ui.trk.sub_choice.is_none()).clicked() {
            self.choose_subtitle(None);
            ui.memory_mut(|m| m.close_popup());
        }
        for (name, c) in choices {
            let on = self.ui.trk.sub_choice.as_ref() == Some(&c);
            if d::menu_item(ui, None, &name, on).clicked() {
                self.choose_subtitle(Some(c));
                ui.memory_mut(|m| m.close_popup());
            }
        }
        fig_sep(ui);
        if d::menu_item(ui, Some("add"), "Add Subtitles\u{2026}", false).clicked() {
            self.ui.add_tracks = Some(super::dialogs::TrackKind::Subtitles);
            ui.memory_mut(|m| m.close_popup());
        }
        if crate::opensubtitles::api().is_some() && d::menu_item(ui, Some("search"), "Find Subtitles Online\u{2026}", false).clicked() {
            self.find_subtitles();
            ui.memory_mut(|m| m.close_popup());
        }
        if d::menu_item(ui, Some("playback_settings"), "Subtitle Settings", false).clicked() {
            self.open_side(SideTab::Subtitles);
            ui.memory_mut(|m| m.close_popup());
        }
    }

    /// The bar's audio button: audio tracks and the output device.
    pub(super) fn audio_popup(&mut self, ui: &mut Ui) {
        let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
        ui.painter().text(pos2(hr.left() + 14.0, hr.center().y), Align2::LEFT_CENTER, crate::i18n::trs("Audio track"), regular(12.0), FG_A3());
        let rows = self.audio_rows();
        let sel = self.audio_row_selected(&rows);
        if rows.is_empty() {
            d::menu_item(ui, None, "No audio track", false);
        }
        for (k, (name, t, f)) in rows.iter().enumerate() {
            if d::menu_item(ui, None, name, sel == Some(k)).clicked() {
                self.set_audio_track(*t, f.clone());
                ui.memory_mut(|m| m.close_popup());
            }
        }
        fig_sep(ui);
        let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
        ui.painter().text(pos2(hr.left() + 14.0, hr.center().y), Align2::LEFT_CENTER, crate::i18n::trs("Output"), regular(12.0), FG_A3());
        let devs = self.output_devices();
        let cur = self.current_device();
        if d::menu_item(ui, Some("volume-high"), "System default", cur.is_empty()).clicked() {
            self.choose_device("");
            ui.memory_mut(|m| m.close_popup());
        }
        for dev in devs {
            if d::menu_item(ui, Some("volume-high"), &dev, cur == dev).clicked() {
                self.choose_device(&dev);
                ui.memory_mut(|m| m.close_popup());
            }
        }
        fig_sep(ui);
        if d::menu_item(ui, Some("add"), "Add Audio Track\u{2026}", false).clicked() {
            self.ui.add_tracks = Some(super::dialogs::TrackKind::Audio);
            ui.memory_mut(|m| m.close_popup());
        }
        if d::menu_item(ui, Some("playback_settings"), "Audio Settings", false).clicked() {
            self.open_side(SideTab::Audio);
            ui.memory_mut(|m| m.close_popup());
        }
    }

    /// The bar's Zoom button (Figma menu style): zoom, aspect, crop,
    /// deinterlacing and window size.
    pub(super) fn zoom_popup(&mut self, ui: &mut Ui) {
        let head = |ui: &mut Ui, t: &str| {
            let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
            ui.painter().text(pos2(hr.left() + 14.0, hr.center().y), Align2::LEFT_CENTER, crate::i18n::trs(t), regular(12.0), FG_A3());
        };
        head(ui, "Zoom");
        for (k, name) in ["Fit to window", "1:4", "1:2", "Original size (1:1)", "2:1"].iter().enumerate() {
            if d::menu_item(ui, None, name, self.ui.settings.index("video.zoom") == k).clicked() {
                self.ui.settings.set("video.zoom", super::settings::Val::I(k));
                self.ui.settings.save();
                self.osd(format!("Zoom: {name}"));
            }
        }
        fig_sep(ui);
        head(ui, "Aspect ratio");
        let st = self.ui.side.st.aspect;
        for (k, (name, _)) in super::side::ASPECTS.iter().enumerate() {
            if d::menu_item(ui, None, name, st == k).clicked() {
                self.ui.side.st.aspect = k;
                self.save_side();
            }
        }
        fig_sep(ui);
        head(ui, "Crop");
        let crops = self.crop_choices();
        let cur = self.ui.settings.index("video.crop");
        for (k, (name, _)) in crops.iter().enumerate() {
            if d::menu_item(ui, None, name, cur == k).clicked() {
                self.ui.settings.set("video.crop", super::settings::Val::I(k));
                self.ui.settings.save();
                self.refresh_video_preview();
            }
        }
        fig_sep(ui);
        head(ui, "Deinterlace");
        let cur = self.ui.settings.index("video.deint");
        for (k, name) in ["Automatic", "On", "Off"].iter().enumerate() {
            if d::menu_item(ui, None, name, cur == k).clicked() {
                self.ui.settings.set("video.deint", super::settings::Val::I(k));
                self.ui.settings.save();
                self.refresh_video_preview();
            }
        }
        fig_sep(ui);
        head(ui, "Window");
        for (name, size) in [("Half size", 0.5_f32), ("Original size", 1.0), ("Double size", 2.0)] {
            if d::menu_item(ui, None, name, false).clicked() {
                if let Some(st) = &self.streams {
                    if st.width > 0 {
                        let ppp = ui.ctx().pixels_per_point();
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(st.width as f32 * size / ppp, st.height as f32 * size / ppp + 140.0)));
                    }
                }
                ui.memory_mut(|m| m.close_popup());
            }
        }
        if d::menu_item(ui, None, "Fit to screen", false).clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(true));
            ui.memory_mut(|m| m.close_popup());
        }
    }
}
