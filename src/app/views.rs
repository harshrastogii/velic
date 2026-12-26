//! The redesigned window, laid out from JUXTOPPOSED's Figma frames:
//! title bar (topbar), library sidebar, library pages (grid / list / home),
//! the video and music players, the player side panel, the Controls bar and
//! the mini player. Sizes are Figma points.

use super::*;
use crate::design::{self as d, *};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui, Vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const TOPBAR_H: f32 = 40.0;
pub const LIB_SIDEBAR_W: f32 = 217.0;
pub const RAIL_W: f32 = 50.0;
pub const PANEL_W: f32 = 377.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Page {
    Home,
    Videos,
    Music,
    Network,
    Playlists,
    Recent,
}

impl Page {
    pub const ALL: [Page; 6] = [
        Page::Home,
        Page::Videos,
        Page::Music,
        Page::Network,
        Page::Playlists,
        Page::Recent,
    ];
    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Page::Home => "Home",
            Page::Videos => "Videos",
            Page::Music => "Music",
            Page::Network => "Network",
            Page::Playlists => "Playlists",
            Page::Recent => "Recent",
        })
    }
    /// Sidebar icon names (default, active) from the icon sheet.
    pub fn icons(self) -> (&'static str, &'static str) {
        match self {
            Page::Home => ("home", "home-active"),
            Page::Videos => ("videos", "videos-active"),
            Page::Music => ("songs", "songs-active"),
            Page::Network => ("streaming", "streaming-active"),
            Page::Playlists => ("playlist", "playlist-active"),
            Page::Recent => ("recent", "recent"),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Location {
    pub page: Page,
    pub folder: Option<PathBuf>,
}

pub enum Thumb {
    Pending(Arc<Mutex<Option<Result<(u32, u32, Vec<u8>), String>>>>),
    Ready(egui::TextureHandle),
    Failed,
}

/// State added by the redesign.
pub struct Redesign {
    pub in_player: bool,
    pub loc: Location,
    pub back: Vec<Location>,
    pub forward: Vec<Location>,
    pub grid: bool,
    pub sort: usize,
    pub favorites: std::collections::HashSet<PathBuf>,
    pub rt: super::engine::Runtime,
    pub now: super::nowplaying::NowPlaying,
    pub trk: super::tracks::TrackState,
    pub vis: super::visual::VisState,
    pub st: super::stream::StreamState,
    pub lib: super::library::LibState,
    pub sys: super::system::SysState,
    pub update: super::updates::UpdateState,
    /// cover art of the playing item: (file, texture or None when there is none)
    pub cover: Option<(PathBuf, Option<egui::TextureHandle>)>,
    pub cover_job: Option<(PathBuf, Arc<Mutex<Option<Option<(u32, u32, Vec<u8>)>>>>)>,
    /// the window width in physical pixels (video decode size)
    pub screen_px: f32,
    pub ppp: f32,
    pub add_tracks: Option<super::dialogs::TrackKind>,
    pub tracks_target: Option<PathBuf>,
    /// open the dialog on its online search
    pub tracks_online: bool,
    pub tracks: Option<super::dialogs::TracksDialog>,
    pub network: Option<super::dialogs::NetworkDialog>,
    pub new_playlist: Option<super::dialogs::PlaylistDialog>,
    pub shortcuts: Option<super::dialogs::ShortcutsDialog>,
    pub track_links: HashMap<PathBuf, Vec<PathBuf>>,
    pub hotkeys: HashMap<&'static str, egui::Key>,
    pub open_popup: Option<String>,
    pub fx: super::effects::FxState,
    pub layout: super::customize::Layout,
    pub cust: Option<super::customize::CustState>,
    /// `--start hideui`: the chrome stays hidden (screenshots).
    pub force_hide: bool,
    pub lib_search: String,
    pub player_panel: bool,
    pub mini_left: bool,
    /// the mini player folded to its title and seek bar
    pub mini_small: bool,
    shown_loc: Option<(Location, std::time::Instant)>,
    pub thumb_idle: u32,
    pub onboarding: Option<usize>,
    pub booted: bool,
    pub onb_folder: String,
    pub thumbs: HashMap<PathBuf, Thumb>,
    pub progress: HashMap<PathBuf, f32>,
    pub last_pointer_move: std::time::Instant,
    pub last_pointer: Option<egui::Pos2>,
    pub show_remaining: bool,
    pub prev_current: Option<usize>,
    pub pending_start: Option<String>,
    /// files given at launch, opened once settings and the library are loaded
    pub launch_files: Vec<PathBuf>,
    pub settings: super::settings::SettingsState,
    pub x: super::extras::Extras,
    pub side: super::side::SideUi,
    pub mb: super::menubar::MenuBarState,
}

impl Default for Redesign {
    fn default() -> Self {
        Self {
            now: Default::default(),
            in_player: false,
            loc: Location { page: Page::Home, folder: None },
            back: Vec::new(),
            forward: Vec::new(),
            grid: true,
            sort: super::menus::SORT_TITLE_AZ,
            favorites: Default::default(),
            rt: Default::default(),
            trk: Default::default(),
            vis: Default::default(),
            st: Default::default(),
            lib: Default::default(),
            sys: Default::default(),
            update: Default::default(),
            cover: None,
            cover_job: None,
            screen_px: 1280.0,
            ppp: 1.0,
            add_tracks: None,
            tracks_target: None,
            tracks_online: false,
            tracks: None,
            network: None,
            new_playlist: None,
            shortcuts: None,
            track_links: HashMap::new(),
            hotkeys: super::dialogs::default_hotkeys(),
            open_popup: None,
            fx: Default::default(),
            layout: Default::default(),
            cust: None,
            force_hide: false,
            lib_search: String::new(),
            player_panel: false,
            mini_left: false,
            mini_small: false,
            shown_loc: None,
            thumb_idle: 0,
            onboarding: None,
            booted: false,
            onb_folder: String::new(),
            thumbs: HashMap::new(),
            progress: HashMap::new(),
            last_pointer_move: std::time::Instant::now(),
            last_pointer: None,
            show_remaining: false,
            prev_current: None,
            pending_start: None,
            launch_files: Vec::new(),
            settings: Default::default(),
            x: Default::default(),
            side: Default::default(),
            mb: Default::default(),
        }
    }
}

fn window_rect(ctx: &egui::Context) -> Rect {
    ctx.screen_rect()
}

impl VelicApp {
    // ------------------------------------------------------------ navigation

    /// `--start VIEW` for screenshots: home, videos, music, list, player,
    /// panel, settings[:N], mini-left.
    pub fn start_view(&mut self, view: &str) {
        self.ui.pending_start = Some(view.to_string());
    }

    /// Opens the player when playback starts from nothing (open / drop), and
    /// applies a pending `--start` view.
    pub(super) fn auto_views(&mut self, ctx: &egui::Context) {
        if !self.ui.booted {
            self.ui.booted = true;
            if self.screenshot_path.is_none() {
                self.load_settings(ctx);
                self.load_dialog_state();
                self.load_library();
                self.system_boot(ctx);
                if !super::onboarding::onboarded() {
                    self.ui.onboarding = Some(0);
                }
            } else if std::env::var_os("VELIC_STORE").is_some() {
                self.load_library();
                self.ui.layout = super::customize::load_layout();
                if !super::onboarding::onboarded() {
                    self.ui.onboarding = Some(0);
                }
            }
            let files = std::mem::take(&mut self.ui.launch_files);
            if !files.is_empty() {
                self.add_paths(files, true);
            }
        }
        if self.current.is_some() && self.ui.prev_current.is_none() {
            self.ui.in_player = true;
        }
        if self.current.is_none() && self.playlist.is_empty() {
            self.ui.in_player = false;
        }
        self.ui.prev_current = self.current;
        if let Some(v) = self.ui.pending_start.take() {
            let (name, arg) = v.split_once(':').unwrap_or((v.as_str(), ""));
            match name {
                "home" => self.ui.in_player = false,
                "videos" => {
                    self.ui.in_player = false;
                    self.ui.loc.page = Page::Videos;
                }
                "list" => {
                    self.ui.in_player = false;
                    self.ui.loc.page = Page::Videos;
                    self.ui.grid = false;
                }
                "music" => {
                    self.ui.in_player = false;
                    self.ui.loc.page = Page::Music;
                }
                "player" => self.ui.in_player = true,
                // fs[:VIEW] — laid out as in full screen, then VIEW
                "fs" => {
                    self.ui.in_player = true;
                    self.fullscreen = true;
                    if !arg.is_empty() {
                        self.ui.pending_start = Some(arg.to_string());
                    }
                }
                "hideui" => {
                    self.ui.in_player = true;
                    self.ui.force_hide = true;
                }
                // light:VIEW — the light theme, then VIEW
                "light" => {
                    self.ui.settings.set("general.theme", super::settings::Val::I(1));
                    self.apply_settings_pub(ctx, "general.theme");
                    if !arg.is_empty() {
                        self.ui.pending_start = Some(arg.to_string());
                    }
                }
                // cust:N — customize mode at Figma frame N (1…7);
                // layout:N — that frame's layout saved (frame 8)
                "cust" => {
                    let n: usize = arg.parse().unwrap_or(1);
                    self.ui.in_player = true;
                    self.ui.player_panel = false;
                    self.ui.cust = Some(super::customize::CustState::new(super::customize::Layout::default(), super::customize::Layout::preset(n)));
                }
                "layout" => {
                    let (n, rest) = arg.split_once(':').unwrap_or((arg, ""));
                    self.ui.in_player = true;
                    self.ui.layout = super::customize::Layout::preset(n.parse().unwrap_or(7));
                    if rest == "panel" {
                        self.ui.player_panel = true;
                    }
                }
                // panel — the play queue; panel:music|videos — the current item's folder
                "panel" => {
                    self.ui.in_player = true;
                    self.ui.player_panel = true;
                    self.ui.loc.page = Page::Playlists;
                    if arg == "music" || arg == "videos" {
                        self.ui.loc.page = if arg == "music" { Page::Music } else { Page::Videos };
                        self.ui.loc.folder = self.current.and_then(|i| self.playlist.get(i)).and_then(|it| it.path.parent()).map(|p| p.to_path_buf());
                    }
                }
                "settings" => {
                    self.show_prefs = true;
                    let (n, rest) = arg.split_once(':').unwrap_or((arg, ""));
                    self.ui.settings.page = n.parse().unwrap_or(0);
                    // settings:N:fx — every effect group expanded; fx:K only group K
                    let (rest, off) = rest.split_once('@').unwrap_or((rest, ""));
                    self.ui.settings.scroll_to = off.parse().ok();
                    if rest == "adv" {
                        self.ui.settings.advanced = true;
                    } else if rest == "fx" {
                        self.ui.fx.open.extend(0..7u8);
                    } else if let Some(k) = rest.strip_prefix("fx").and_then(|k| k.parse().ok()) {
                        self.ui.fx.open.insert(k);
                    }
                }
                "onboarding" => self.ui.onboarding = Some(arg.parse().unwrap_or(0)),
                // dialogs: dlg:subs-folder|subs-file|subs-online|audio|network|playlist|keys[:path]
                "dlg" => {
                    let (which, path) = arg.split_once(':').unwrap_or((arg, ""));
                    let target = if path.is_empty() { None } else { Some(PathBuf::from(path)) };
                    match which {
                        "network" => self.ui.network = Some(Default::default()),
                        "playlist" => self.ui.new_playlist = Some(Default::default()),
                        "keys" => self.open_shortcuts(),
                        _ => {
                            let kind = if which == "audio" { super::dialogs::TrackKind::Audio } else { super::dialogs::TrackKind::Subtitles };
                            let (dir, file) = match &target {
                                Some(t) if t.is_dir() => (t.clone(), None),
                                Some(t) => (t.parent().map(|p| p.to_path_buf()).unwrap_or_default(), Some(t.clone())),
                                None => (self.tracks_dir_pub(), None),
                            };
                            let mut dlg = super::dialogs::TracksDialog::new(kind, file, dir, &self.ui.track_links);
                            if which == "subs-folder" {
                                dlg.target_mode = 0;
                            }
                            if which == "subs-online" {
                                dlg.source = 1;
                            }
                            if which == "subs-file" {
                                dlg.chosen = dlg.files.iter().take(2).cloned().collect();
                            }
                            self.ui.tracks = Some(dlg);
                        }
                    }
                }
                // menus: menu:sort|view|folder|playlist (opened on the library header / panel)
                "menu" => {
                    self.ui.in_player = arg == "playlist";
                    if arg == "playlist" {
                        self.ui.player_panel = true;
                        self.ui.loc.page = Page::Playlists;
                    } else {
                        self.ui.loc.page = Page::Videos;
                    }
                    self.ui.open_popup = Some(arg.to_string());
                }
                // ctx — the video right-click menu; side:K — the player settings sidebar on tab K
                "ctx" => {
                    self.ui.in_player = true;
                    self.open_video_menu(egui::pos2(700.0, 200.0));
                }
                "side" => {
                    let tabs = [super::side::SideTab::Subtitles, super::side::SideTab::Audio, super::side::SideTab::Video, super::side::SideTab::Playback];
                    let (k, rest) = arg.split_once(':').unwrap_or((arg, ""));
                    self.open_side(tabs[k.parse::<usize>().unwrap_or(0).min(3)]);
                    if rest == "timeline" {
                        self.ui.side.st.sub_timeline = true;
                        self.ui.side.st.metadata = true;
                    }
                }
                "mini-left" => {
                    self.ui.in_player = false;
                    self.ui.mini_left = true;
                }
                _ => {}
            }
            if self.screenshot_path.is_some() && self.playing && std::env::var("VELIC_SHOT_AFTER").is_err() {
                // a still frame for comparisons: pause where it is
                self.toggle_play();
            }
        }
    }

    pub(super) fn navigate(&mut self, page: Page, folder: Option<PathBuf>) {
        let next = Location { page, folder };
        if next != self.ui.loc {
            let prev = std::mem::replace(&mut self.ui.loc, next);
            self.ui.back.push(prev);
            self.ui.forward.clear();
        }
        self.ui.in_player = false;
    }

    fn go_back(&mut self) {
        if let Some(prev) = self.ui.back.pop() {
            let cur = std::mem::replace(&mut self.ui.loc, prev);
            self.ui.forward.push(cur);
        }
    }

    fn go_forward(&mut self) {
        if let Some(next) = self.ui.forward.pop() {
            let cur = std::mem::replace(&mut self.ui.loc, next);
            self.ui.back.push(cur);
        }
    }

    /// Items of the current library page, after folder filter, search and sort.
    fn page_items(&self) -> Vec<usize> {
        let q = self.ui.lib_search.to_lowercase();
        // the Playlists page shows the queue as it will play
        let queue = self.ui.loc.page == Page::Playlists && self.ui.loc.folder.is_none();
        let all: Vec<usize> = if queue { self.play_order() } else { (0..self.playlist.len()).filter(|&i| !self.playlist[i].guest).collect() };
        let mut v: Vec<usize> = all
            .into_iter()
            .filter(|&i| {
                let it = &self.playlist[i];
                let kind_ok = match self.ui.loc.page {
                    Page::Videos => it.kind == MediaKind::Video,
                    Page::Music => it.kind == MediaKind::Audio,
                    _ => true,
                };
                let folder_ok = match &self.ui.loc.folder {
                    Some(f) => it.path.parent() == Some(f.as_path()),
                    None => true,
                };
                let q_ok = q.is_empty()
                    || it.title.to_lowercase().contains(&q)
                    || it.artist.to_lowercase().contains(&q)
                    || it.album.to_lowercase().contains(&q);
                kind_ok && folder_ok && q_ok && self.tab_allows(it)
            })
            .collect();
        if !queue {
            self.sort_items(&mut v);
        }
        v
    }

    pub(super) fn progress_of(&self, idx: usize) -> f32 {
        self.ui
            .progress
            .get(&self.playlist[idx].path)
            .copied()
            .unwrap_or(0.0)
    }

    /// Called every frame: remembers how far each item was played.
    pub(super) fn track_progress(&mut self) {
        if let (Some(i), Some(dur)) = (self.current, self.duration) {
            if let Some(item) = self.playlist.get(i) {
                let d = dur.as_secs_f32();
                if d > 0.0 {
                    let f = (self.position.as_secs_f32() / d).clamp(0.0, 1.0);
                    if f > 0.0 {
                        self.ui.progress.insert(item.path.clone(), f);
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ thumbnails

    /// True while thumbnails are still loading (or did within the last 30 frames).
    pub(super) fn thumbs_busy(&mut self) -> bool {
        // a finished one that isn't on this page is never picked up
        if self.ui.thumbs.values().any(|t| matches!(t, Thumb::Pending(slot) if slot.lock().is_ok_and(|s| s.is_none()))) {
            self.ui.thumb_idle = 0;
        } else {
            self.ui.thumb_idle += 1;
        }
        self.ui.thumb_idle < 8
    }

    fn thumb(&mut self, ctx: &egui::Context, idx: usize) -> Option<egui::TextureHandle> {
        let item = self.playlist.get(idx)?;
        // videos get a frame; songs get their cover art (inside the file, or
        // a cover image in the same folder) and keep the note tile without one
        let audio = item.kind == MediaKind::Audio;
        let path = item.path.clone();
        let pending = self
            .ui
            .thumbs
            .values()
            // a finished one whose card is off screen no longer holds a place
            .filter(|t| matches!(t, Thumb::Pending(slot) if slot.lock().is_ok_and(|g| g.is_none())))
            .count();
        match self.ui.thumbs.get(&path) {
            Some(Thumb::Ready(t)) => return Some(t.clone()),
            Some(Thumb::Failed) => return None,
            Some(Thumb::Pending(slot)) => {
                let got = slot.lock().ok().and_then(|mut g| g.take());
                if let Some(res) = got {
                    let entry = match res {
                        Ok((w, h, data)) => {
                            let img = egui::ColorImage::from_rgba_unmultiplied(
                                [w as usize, h as usize],
                                &data,
                            );
                            let tex = ctx.load_texture(
                                format!("thumb:{}", path.display()),
                                img,
                                egui::TextureOptions::LINEAR,
                            );
                            Thumb::Ready(tex)
                        }
                        Err(e) => { if self.screenshot_path.is_some() { eprintln!("thumb failed {}: {e}", path.display()); } Thumb::Failed }
                    };
                    let out = if let Thumb::Ready(t) = &entry { Some(t.clone()) } else { None };
                    self.ui.thumbs.insert(path, entry);
                    return out;
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return None;
            }
            None => {}
        }
        if pending >= 3 {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return None;
        }
        let slot: Arc<Mutex<Option<Result<(u32, u32, Vec<u8>), String>>>> =
            Arc::new(Mutex::new(None));
        let worker = slot.clone();
        let p = path.clone();
        let at = item.duration.map(|d| (d.as_secs_f64() * 0.2).min(30.0)).unwrap_or(1.0);
        std::thread::spawn(move || {
            let r = if audio {
                let beside = ["cover.jpg", "cover.png", "folder.jpg", "folder.png", "front.jpg", "Cover.jpg", "Folder.jpg", "AlbumArt.jpg"];
                media::decode_picture(&p, 400)
                    .or_else(|| p.parent().and_then(|dir| beside.iter().map(|n| dir.join(n)).filter(|f| f.is_file()).find_map(|f| media::decode_picture(&f, 400))))
                    .ok_or_else(|| "no cover art".to_string())
            } else {
                media::extract_frame(&p, at, 480)
            };
            if let Ok(mut g) = worker.lock() {
                *g = Some(r);
            }
        });
        self.ui.thumbs.insert(path, Thumb::Pending(slot));
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        None
    }

    // -------------------------------------------------------------- top bar

    pub(super) fn draw_topbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("topbar")
            .exact_height(TOPBAR_H)
            .frame(egui::Frame::NONE.fill(BG_A3()))
            .show_separator_line(false)
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                self.topbar_ui(ui, rect);
            });
    }

    pub(super) fn topbar_ui(&mut self, ui: &mut Ui, rect: Rect) {
        let floating = self.floating();
        let drag = ui.interact(rect, ui.id().with("topbar-drag"), Sense::click_and_drag());
        if drag.drag_started() && !floating {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            if floating {
                self.toggle_fullscreen(ui.ctx());
            } else {
                self.toggle_maximized(ui.ctx());
            }
        }
        let cy = rect.center().y;
        let l = rect.left() + 6.0;
        // the logo, 24 pt inside a 7/2 padded box.
        d::icon(ui, Rect::from_center_size(pos2(l + 19.0, cy), Vec2::splat(24.0)), "velic", 24.0, FG_A2());
        self.draw_top_items(ui, rect);
        // window buttons: minimize, maximize, fullscreen, close (36 pt apart)
        let names = ["minimize", "maximize", if self.fullscreen { "fullscreen-active" } else { "fullscreen" }, "close"];
        let tips = ["Minimize", "Maximize", "Fullscreen", "Close"];
        // fullscreen is a layout item: it may have moved to the Controls bar
        let has_fs = self.bar_layout().zone(super::customize::Zone::TopRight).contains(&super::customize::It::Fullscreen);
        let editing = self.customizing();
        // minimize and maximize mean nothing in full screen
        let order: Vec<usize> = (0..4).filter(|i| !(floating && *i < 2) && (*i != 2 || has_fs)).collect();
        let n = order.len();
        for (k, &i) in order.iter().enumerate() {
            let name = &names[i];
            let cx = rect.right() - 6.0 - 18.0 - (n - 1 - k) as f32 * 36.0;
            if editing {
                let r = Rect::from_center_size(pos2(cx, cy), vec2(36.0, 24.0));
                d::icon(ui, Rect::from_center_size(r.center(), Vec2::splat(24.0)), name, 24.0, FG_A2());
                super::customize::dashed(ui, r);
                if i == 2 && ui.interact(r, ui.id().with("cust-fs"), Sense::drag()).drag_started() {
                    let idx = self.bar_layout().zone(super::customize::Zone::TopRight).iter().position(|x| *x == super::customize::It::Fullscreen).unwrap_or(0);
                    if let Some(c) = &mut self.ui.cust {
                        c.start_drag(super::customize::It::Fullscreen, Some((super::customize::Zone::TopRight, idx)));
                    }
                }
                continue;
            }
            let r = Rect::from_center_size(pos2(cx, cy), vec2(36.0, 28.0));
            let resp = ui.interact(r, ui.id().with(("winbtn", i)), Sense::click());
            if resp.hovered() {
                let bg = if i == 3 { Color32::from_rgb(0xc4, 0x2b, 0x1c) } else { BG_A1() };
                ui.painter().rect_filled(r, CornerRadius::same(4), bg);
            }
            d::icon(ui, r, name, 24.0, if resp.hovered() { FG_1() } else { FG_A2() });
            if resp.on_hover_text(crate::i18n::trs(tips[i])).clicked() {
                match i {
                    0 => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                    1 => self.toggle_maximized(ui.ctx()),
                    2 => self.toggle_fullscreen(ui.ctx()),
                    _ => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                }
            }
        }
    }

    pub(super) fn player_folder_label_pub(&self) -> String {
        self.player_folder_label()
    }

    fn player_folder_label(&self) -> String {
        self.current
            .and_then(|i| self.playlist.get(i))
            .and_then(|it| it.path.parent())
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| self.ui.loc.page.label().to_string())
    }

    // ------------------------------------------------------- library sidebar

    /// Compact mode, or a narrow window: the sidebar becomes an icon rail.
    pub(super) fn narrow_sidebar(&self, ctx: &egui::Context) -> bool {
        self.ui.settings.flag("interface.compact") || ctx.screen_rect().width() < 900.0
    }

    pub(super) fn draw_library_sidebar(&mut self, ctx: &egui::Context) {
        let narrow = self.narrow_sidebar(ctx);
        egui::SidePanel::left("library-sidebar")
            .exact_width(if narrow { 60.0 } else { LIB_SIDEBAR_W })
            .resizable(false)
            .frame(egui::Frame::NONE.fill(BG_B1()).inner_margin(egui::Margin::same(8)))
            .show_separator_line(false)
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().rect_filled(rect, CornerRadius::same(6), BG_A4());
                let mut y = rect.top() + 12.0;
                let x = rect.left() + 16.0;
                let mut clicked: Option<Option<Page>> = None;
                let x = if narrow { rect.center().x - 15.0 } else { x };
                let row_at = |y: f32| if narrow { Rect::from_center_size(pos2(rect.center().x, y + 16.0), vec2(40.0, 34.0)) } else { Rect::from_min_size(pos2(x - 6.0, y), vec2(rect.width() - 20.0, 32.0)) };
                for page in Page::ALL {
                    let row = row_at(y);
                    let mut resp = ui.interact(row, ui.id().with(("nav", page)), Sense::click());
                    let selected = self.ui.loc.page == page && !self.ui.in_player;
                    if resp.hovered() {
                        ui.painter().rect_filled(row, CornerRadius::same(4), BG_A1());
                    }
                    let (ic, ic_act) = page.icons();
                    d::icon(ui, Rect::from_min_size(pos2(x, y), vec2(30.0, 32.0)), if selected { ic_act } else { ic }, 24.0, if resp.hovered() { FG_1() } else { FG_A2() });
                    if narrow {
                        resp = resp.on_hover_text(crate::i18n::trs(page.label()));
                    } else {
                        ui.painter().text(
                            pos2(x + 38.0, y + 16.0),
                            Align2::LEFT_CENTER,
                            crate::i18n::trs(page.label()),
                            regular(14.0),
                            if selected || resp.hovered() { FG_1() } else { FG_A2() },
                        );
                    }
                    if resp.clicked() {
                        clicked = Some(Some(page));
                    }
                    y += 46.0;
                }
                let row = row_at(y);
                let mut resp = ui.interact(row, ui.id().with("nav-add"), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(row, CornerRadius::same(4), BG_A1());
                }
                d::icon(ui, Rect::from_min_size(pos2(x, y), vec2(30.0, 32.0)), "add", 24.0, if resp.hovered() { FG_1() } else { FG_A2() });
                if narrow {
                    resp = resp.on_hover_text(crate::i18n::tr("Add item"));
                } else {
                    ui.painter().text(pos2(x + 38.0, y + 16.0), Align2::LEFT_CENTER, crate::i18n::tr("Add item"), regular(14.0), if resp.hovered() { FG_1() } else { FG_A2() });
                }
                if resp.clicked() {
                    clicked = Some(None);
                }
                match clicked {
                    Some(Some(page)) => self.navigate(page, None),
                    Some(None) => self.open_dialog(),
                    None => {}
                }
            });
    }

    // ---------------------------------------------------------- library page

    pub(super) fn draw_library(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG_B1()))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                let content = full.shrink(20.0);
                self.library_header(ui, Rect::from_min_size(content.min, vec2(content.width(), 34.0)));
                let div_y = content.top() + 34.0 + 17.0;
                ui.painter().hline(content.x_range(), div_y, Stroke::new(1.0_f32, DIVIDER()));
                let body = Rect::from_min_max(pos2(content.left(), div_y + 1.0), pos2(content.right(), full.bottom()));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
                child.multiply_opacity(self.page_fade(ctx));
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .show(&mut child, |ui| {
                        ui.add_space(20.0);
                        match self.ui.loc.page {
                            Page::Home if self.ui.lib_search.is_empty() && self.ui.loc.folder.is_none() => self.home_page(ui),
                            Page::Network => self.network_page(ui),
                            Page::Recent => self.recent_page(ui),
                            Page::Playlists => self.playlists_page(ui),
                            _ => self.items_page(ui),
                        }
                        ui.add_space(360.0);
                    });
                if let Some(paths) = self.empty_drop_target(ui, body) {
                    self.add_paths(paths, true);
                }
            });
    }

    /// Fades a page in over 160 ms after a change of page or folder.
    fn page_fade(&mut self, ctx: &egui::Context) -> f32 {
        if self.ui.shown_loc.as_ref().is_none_or(|(l, _)| *l != self.ui.loc) {
            let first = self.ui.shown_loc.is_none();
            let at = std::time::Instant::now() - Duration::from_millis(if first { 1000 } else { 0 });
            self.ui.shown_loc = Some((self.ui.loc.clone(), at));
        }
        let t = self.ui.shown_loc.as_ref().map(|(_, at)| at.elapsed().as_secs_f32() / 0.16).unwrap_or(1.0);
        if t >= 1.0 || crate::platform::reduce_motion() {
            return 1.0;
        }
        ctx.request_repaint();
        egui::emath::easing::cubic_out(t)
    }

    fn library_header(&mut self, ui: &mut Ui, row: Rect) {
        let cy = row.center().y;
        // back / forward
        let back_r = Rect::from_center_size(pos2(row.left() + 12.0, cy), vec2(28.0, 28.0));
        let fwd_r = Rect::from_center_size(pos2(row.left() + 48.0, cy), vec2(28.0, 28.0));
        let can_back = !self.ui.back.is_empty();
        let can_fwd = !self.ui.forward.is_empty();
        let b = ui.interact(back_r, ui.id().with("hdr-back"), if can_back { Sense::click() } else { Sense::hover() });
        d::icon(ui, back_r, "arrow-left", 24.0, if !can_back { FG_A4() } else if b.hovered() { FG_1() } else { FG_A2() });
        let f = ui.interact(fwd_r, ui.id().with("hdr-fwd"), if can_fwd { Sense::click() } else { Sense::hover() });
        d::icon(ui, fwd_r, "arrow-right", 24.0, if !can_fwd { FG_A4().gamma_multiply(0.6) } else if f.hovered() { FG_1() } else { FG_A2() });
        if b.clicked() {
            self.go_back();
        }
        if f.clicked() {
            self.go_forward();
        }
        // breadcrumb
        let mut crumbs: Vec<(String, Option<Location>)> = vec![(
            self.ui.loc.page.label().to_string(),
            Some(Location { page: self.ui.loc.page, folder: None }),
        )];
        if let Some(folder) = &self.ui.loc.folder {
            let parts: Vec<String> = folder
                .components()
                .rev()
                .take(3)
                .filter_map(|c| c.as_os_str().to_str().map(|s| s.to_string()))
                .collect();
            for (k, p) in parts.iter().rev().enumerate() {
                let last = k + 1 == parts.len();
                crumbs.push((p.clone(), if last { None } else { None }));
            }
        }
        let mut x = row.left() + 70.0;
        let n = crumbs.len();
        let mut go: Option<Location> = None;
        for (i, (label, target)) in crumbs.iter().enumerate() {
            let last = i + 1 == n;
            let font = if last && n > 1 { semibold(16.0) } else { regular(16.0) };
            let color = if last && n > 1 { FG_A1() } else { FG_A2() };
            let w = d::text_width(ui, label, font.clone());
            let r = Rect::from_min_size(pos2(x, cy - 12.0), vec2(w, 24.0));
            let resp = ui.interact(r, ui.id().with(("crumb", i)), Sense::click());
            ui.painter().text(pos2(x, cy), Align2::LEFT_CENTER, crate::i18n::trs(label), font, if resp.hovered() && !last { FG_1() } else { color });
            if resp.clicked() && !last {
                go = target.clone();
            }
            x += w + 6.0;
            if !last {
                ui.painter().text(pos2(x + 4.0, cy), Align2::CENTER_CENTER, crate::i18n::trs("\u{25B6}"), regular(8.0), FG_A4());
                x += 8.0 + 6.0;
            }
        }
        let crumbs_end = x;
        if let Some(loc) = go {
            self.navigate(loc.page, loc.folder);
        }
        // right side: …, + | search | view | sort | count
        let mut rx = row.right();
        let more_r = Rect::from_center_size(pos2(rx - 12.0, cy), vec2(28.0, 28.0));
        let more = d::icon_at(ui, more_r, "hdr-more", "more", "More");
        self.force_popup(ui, "folder", "hdr-folder-menu");
        self.folder_menu(ui, &more, "hdr-folder-menu");
        rx -= 24.0 + 12.0;
        let add_r = Rect::from_center_size(pos2(rx - 12.0, cy), vec2(28.0, 28.0));
        if d::icon_at(ui, add_r, "hdr-add", "add", "Add media").clicked() {
            self.open_dialog();
        }
        rx -= 24.0 + 20.0;
        let sw = 325.0_f32.min((row.width() - 700.0).max(160.0));
        let search_r = Rect::from_min_size(pos2(rx - sw, cy - 17.0), vec2(sw, 34.0));
        let id = egui::Id::new("library-search");
        d::search_field(ui, search_r, &mut self.ui.lib_search, id);
        rx -= sw + 20.0;
        let view_r = Rect::from_center_size(pos2(rx - 12.0, cy), vec2(28.0, 28.0));
        let view_icon = if self.ui.grid { "grid" } else { "list" };
        let view = d::icon_at(ui, view_r, "hdr-view", view_icon, "View Options");
        self.force_popup(ui, "view", "hdr-view-menu");
        self.view_menu(ui, &view, "hdr-view-menu");
        rx -= 24.0 + 20.0;
        let sort_r = Rect::from_center_size(pos2(rx - 12.0, cy), vec2(28.0, 28.0));
        let sort = d::icon_at(ui, sort_r, "hdr-sort", "sort", "Sorting Options");
        self.force_popup(ui, "sort", "hdr-sort-menu");
        self.sort_menu(ui, &sort, "hdr-sort-menu");
        rx -= 24.0 + 20.0;
        let count = match self.ui.loc.page {
            Page::Recent => self.recent.len(),
            Page::Network => self.saved_streams().len(),
            _ => self.page_items().len(),
        };
        let label = super::library::count_label(count);
        // only when it fits next to the breadcrumb (narrow windows drop it)
        if rx - d::text_width(ui, &label, regular(14.0)) > crumbs_end + 12.0 {
            ui.painter().text(pos2(rx, cy), Align2::RIGHT_CENTER, crate::i18n::trs(label), regular(14.0), FG_A3());
        }
    }

    fn card_width(avail: f32, min_w: f32, gap: f32) -> (usize, f32) {
        let cols = (((avail + gap) / (min_w + gap)).floor() as usize).max(1);
        let w = (avail - gap * (cols as f32 - 1.0)) / cols as f32;
        (cols, w)
    }

    /// Videos / Music / Home-with-filter: a grid (316-pt cards) or a 4-column list.
    pub(super) fn card_width_pub(avail: f32, min_w: f32, gap: f32) -> (usize, f32) {
        Self::card_width(avail, min_w, gap)
    }

    fn items_page(&mut self, ui: &mut Ui) {
        if matches!(self.ui.loc.page, Page::Music | Page::Videos) && self.ui.loc.folder.is_none() && !self.playlist.is_empty() {
            self.library_tabs(ui);
        }
        let items = self.page_items();
        if self.showing_groups() && !items.is_empty() {
            self.groups_page(ui, &items);
            return;
        }
        if items.is_empty() {
            self.empty_page(ui);
            return;
        }
        if self.ui.grid {
            let audio_only = self.ui.loc.page == Page::Music;
            let (cols, w) = if audio_only {
                Self::card_width(ui.available_width(), 200.0, 20.0)
            } else {
                Self::card_width(ui.available_width(), 316.0, 20.0)
            };
            for chunk in items.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 20.0;
                    for &idx in chunk {
                        if audio_only {
                            self.music_card(ui, idx, w);
                        } else {
                            self.video_card(ui, idx, w);
                        }
                    }
                });
                ui.add_space(40.0);
            }
        } else {
            // Figma: fixed 380-pt columns 36 apart, 32-pt rows 10 apart
            let cols = (((ui.available_width() + 36.0) / 416.0).floor() as usize).max(1);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(10.0);
            for chunk in items.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 36.0;
                    for &idx in chunk {
                        self.list_row(ui, idx, 380.0);
                    }
                });
                ui.add_space(10.0);
            }
        }
    }

    fn video_card(&mut self, ui: &mut Ui, idx: usize, w: f32) {
        let th = w * 90.0 / 160.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(w, th + 20.0 + 19.0), Sense::click());
        let thumb_r = Rect::from_min_size(rect.min, vec2(w, th));
        let tex = self.thumb(ui.ctx(), idx);
        let p = ui.painter();
        p.rect_filled(thumb_r, CornerRadius::same(12), CARD_BG());
        if let Some(t) = &tex {
            d::paint_texture_rounded(ui, thumb_r, t, 12, true);
        } else {
            d::icon(ui, thumb_r, "video", 40.0, FG_A4());
        }
        let hot = d::ease(ui.ctx(), resp.id.with("hot"), resp.hovered() || resp.has_focus(), 0.14);
        p.rect_filled(thumb_r, CornerRadius::same(12), Color32::from_black_alpha((26.0 + 70.0 * hot) as u8));
        let prog = self.progress_of(idx);
        let watched = prog >= 0.95;
        if prog > 0.0 {
            let bar = Rect::from_min_size(pos2(thumb_r.left(), thumb_r.bottom() - 4.0), vec2(w * prog, 4.0));
            let clip = p.with_clip_rect(thumb_r);
            clip.rect_filled(bar, CornerRadius { nw: 0, ne: 0, sw: 12, se: if prog > 0.98 { 12 } else { 0 } }, accent());
        }
        let item = &self.playlist[idx];
        if let Some(t) = item.duration {
            let g = p.layout_no_wrap(theme::fmt_time(t), medium(12.0), Color32::WHITE);
            let r = Rect::from_min_size(pos2(thumb_r.right() - g.size().x - 20.0, thumb_r.bottom() - 32.0), g.size() + vec2(12.0, 6.0));
            p.rect_filled(r, CornerRadius::same(5), Color32::from_black_alpha(176));
            p.galley(r.center() - g.size() / 2.0, g, Color32::WHITE);
        }
        play_badge(ui, thumb_r, hot);
        focus_ring(ui, &resp, thumb_r, 12);
        let title = item.title.clone();
        let tip = item.path.display().to_string();
        let is_current = self.current == Some(idx);
        let color = if is_current { accent() } else if watched { FG_A3() } else { FG_A1() };
        d::text_clipped(ui, pos2(rect.left(), thumb_r.bottom() + 20.0), Align2::LEFT_TOP, &title, regular(16.0), color, w);
        self.item_more(ui, &resp, Rect::from_min_size(pos2(thumb_r.right() - 40.0, thumb_r.top() + 8.0), vec2(32.0, 28.0)), idx);
        let resp = resp.on_hover_text(tip);
        if resp.clicked() {
            self.open_item(idx);
        }
        self.item_context_menu(&resp, idx);
    }

    fn music_card(&mut self, ui: &mut Ui, idx: usize, w: f32) {
        let side = w.min(200.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(side, side + 20.0 + 19.0 + 10.0 + 19.0), Sense::click());
        let tile = Rect::from_min_size(rect.min, vec2(side, side));
        let hot = d::ease(ui.ctx(), resp.id.with("hot"), resp.hovered() || resp.has_focus(), 0.14);
        match self.thumb(ui.ctx(), idx) {
            Some(cover) => {
                d::paint_texture_rounded(ui, tile, &cover, 6, true);
                ui.painter().rect_filled(tile, CornerRadius::same(6), Color32::from_black_alpha((80.0 * hot) as u8));
            }
            None => music_tile(ui, tile, resp.hovered()),
        }
        play_badge(ui, tile, hot);
        focus_ring(ui, &resp, tile, 6);
        let item = &self.playlist[idx];
        let color = if self.current == Some(idx) { accent() } else { FG_A1() };
        d::text_clipped(ui, pos2(rect.left(), tile.bottom() + 20.0), Align2::LEFT_TOP, &item.title, regular(16.0), color, side);
        let artist = item.artist.clone();
        d::text_clipped(ui, pos2(rect.left(), tile.bottom() + 49.0), Align2::LEFT_TOP, &artist, regular(14.0), FG_A3(), side - 52.0);
        if let Some(t) = item.duration {
            ui.painter().text(pos2(tile.right(), tile.bottom() + 50.0), Align2::RIGHT_TOP, theme::fmt_time(t), regular(13.0), FG_A3());
        }
        self.item_more(ui, &resp, Rect::from_min_size(pos2(tile.right() - 38.0, tile.top() + 6.0), vec2(32.0, 28.0)), idx);
        if resp.clicked() {
            self.open_item(idx);
        }
        self.item_context_menu(&resp, idx);
    }

    fn list_row(&mut self, ui: &mut Ui, idx: usize, w: f32) {
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
        let thumb_r = Rect::from_min_size(rect.min, vec2(32.0, 32.0));
        let tex = self.thumb(ui.ctx(), idx);
        let p = ui.painter();
        let hot = d::ease(ui.ctx(), resp.id.with("hot"), resp.hovered() || resp.has_focus(), 0.1);
        p.rect_filled(rect.expand(4.0), CornerRadius::same(4), BG_A4().gamma_multiply(hot));
        focus_ring(ui, &resp, rect.expand(4.0), 4);
        p.rect_filled(thumb_r, CornerRadius::same(2), CARD_BG());
        let item_kind = self.playlist[idx].kind;
        if let Some(t) = &tex {
            d::paint_texture_rounded(ui, thumb_r, t, 2, true);
        } else if item_kind == MediaKind::Audio {
            d::icon(ui, thumb_r, "music", 20.0, FG_A3());
        } else {
            d::icon(ui, thumb_r, "video", 20.0, FG_A3());
        }
        let prog = self.progress_of(idx);
        if prog > 0.0 {
            p.rect_filled(Rect::from_min_size(pos2(thumb_r.left(), thumb_r.bottom() - 2.0), vec2(32.0, 2.0)), CornerRadius::ZERO, accent());
        }
        let is_current = self.current == Some(idx);
        if is_current {
            p.rect_filled(thumb_r, CornerRadius::same(2), Color32::from_black_alpha(140));
            d::icon(ui, thumb_r, "play", 18.0, accent());
        }
        let color = if is_current { accent() } else if prog >= 0.95 { FG_A3() } else { FG_A2() };
        let item = &self.playlist[idx];
        let time = item.duration.map(theme::fmt_time).unwrap_or_default();
        d::text_clipped(ui, pos2(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, &item.title, regular(14.0), color, w - 104.0);
        ui.painter().text(pos2(rect.right() - 4.0, rect.center().y), Align2::RIGHT_CENTER, time, regular(13.0), FG_A3());
        self.item_more(ui, &resp, Rect::from_min_size(pos2(rect.right() - 82.0, rect.top() + 2.0), vec2(32.0, 28.0)), idx);
        if resp.clicked() {
            self.open_item(idx);
        }
        self.item_context_menu(&resp, idx);
    }

    /// The "…" button a hovered item shows; it opens the item's right-click menu.
    fn item_more(&mut self, ui: &mut Ui, card: &egui::Response, r: Rect, idx: usize) {
        let id = card.id.with("more");
        let popup = id.with("menu");
        let open = ui.memory(|m| m.is_popup_open(popup));
        if !open && !card.contains_pointer() {
            return;
        }
        let resp = ui.interact(r, id, Sense::click());
        let p = ui.painter();
        p.rect_filled(r, CornerRadius::same(6), Color32::from_black_alpha(if resp.hovered() || open { 220 } else { 150 }));
        d::icon(ui, r, "more", 22.0, Color32::WHITE);
        let mut act = None;
        super::menus::popup_menu(ui, &resp, popup, |ui| act = self.item_menu_contents(ui, idx));
        if let Some(a) = act {
            ui.memory_mut(|m| m.close_popup());
            self.run_item_action(idx, a);
        }
    }

    fn item_context_menu(&mut self, resp: &egui::Response, idx: usize) {
        let mut act = None;
        resp.context_menu(|ui| {
            act = self.item_menu_contents(ui, idx);
        });
        if let Some(a) = act {
            self.run_item_action(idx, a);
        }
    }

    /// Plays an item, or opens the player when it is already the current one.
    pub(super) fn open_item(&mut self, idx: usize) {
        // what is on the page plays on after it; the queue itself stays as it is
        match self.ui.loc.page {
            Page::Playlists if self.ui.loc.folder.is_none() => {}
            Page::Videos | Page::Music | Page::Playlists => {
                let v = self.page_items();
                if v.contains(&idx) {
                    self.set_queue(&v);
                }
            }
            _ => self.queue_like(idx),
        }
        if self.current != Some(idx) {
            self.play_index(idx);
        }
        self.ui.in_player = true;
    }

    fn section_title(&mut self, ui: &mut Ui, title: &str, target: Option<Page>) {
        ui.add_space(13.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
        let w = d::text_width(ui, title, regular(20.0));
        let hit = Rect::from_min_size(rect.min, vec2(w + 34.0, 30.0));
        let r = ui.interact(hit, ui.id().with(("section", title)), Sense::click());
        let c = if r.hovered() { FG_1() } else { FG_A1() };
        ui.painter().text(pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, crate::i18n::trs(title), regular(20.0), c);
        d::icon(ui, Rect::from_center_size(pos2(rect.left() + w + 18.0, rect.center().y), Vec2::splat(24.0)), "chevron-right", 24.0, c);
        let _ = resp;
        if r.clicked() {
            if let Some(p) = target {
                self.navigate(p, None);
            }
        }
        ui.add_space(13.0);
    }

    fn home_page(&mut self, ui: &mut Ui) {
        if self.playlist.is_empty() {
            self.empty_page(ui);
            return;
        }
        let videos: Vec<usize> = {
            let mut v: Vec<usize> = (0..self.playlist.len()).filter(|&i| self.playlist[i].kind == MediaKind::Video && !self.playlist[i].guest).collect();
            // started-but-unfinished first, like "Continue Watching"
            v.sort_by(|&a, &b| {
                let pa = self.progress_of(a);
                let pb = self.progress_of(b);
                let ka = (pa > 0.0 && pa < 0.95) as u8;
                let kb = (pb > 0.0 && pb < 0.95) as u8;
                kb.cmp(&ka)
            });
            v
        };
        let audio: Vec<usize> = (0..self.playlist.len()).filter(|&i| self.playlist[i].kind == MediaKind::Audio && !self.playlist[i].guest).collect();
        if !videos.is_empty() {
            let started = videos.iter().any(|&i| (0.001..0.95).contains(&self.progress_of(i)));
            self.section_title(ui, if started { "Continue Watching" } else { "Videos" }, Some(Page::Videos));
            let (cols, w) = Self::card_width(ui.available_width(), 316.0, 20.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                for &idx in videos.iter().take(cols.max(1)) {
                    self.video_card(ui, idx, w);
                }
            });
            ui.add_space(56.0);
        }
        if !audio.is_empty() {
            let played = audio.iter().any(|&i| self.progress_of(i) > 0.0);
            self.section_title(ui, if played { "Listen Again" } else { "Music" }, Some(Page::Music));
            let (cols, _) = Self::card_width(ui.available_width(), 200.0, 20.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                for &idx in audio.iter().take(cols) {
                    self.music_card(ui, idx, 200.0);
                }
            });
            ui.add_space(57.0);
        }
        // Frequently visited folders: parents of the items, most items first.
        let mut folders: Vec<(PathBuf, usize)> = Vec::new();
        for it in self.playlist.iter().filter(|it| !it.guest) {
            if let Some(p) = it.path.parent() {
                match folders.iter_mut().find(|(f, _)| f == p) {
                    Some(e) => e.1 += 1,
                    None => folders.push((p.to_path_buf(), 1)),
                }
            }
        }
        folders.sort_by(|a, b| b.1.cmp(&a.1));
        if !folders.is_empty() {
            self.section_title(ui, "Frequently Visited Folders", Some(Page::Videos));
            let (cols, _) = Self::card_width(ui.available_width(), 200.0, 20.0);
            let mut go: Option<PathBuf> = None;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                for (folder, _) in folders.iter().take(cols) {
                    let (rect, resp) = ui.allocate_exact_size(vec2(200.0, 200.0 + 20.0 + 19.0), Sense::click());
                    let tile = Rect::from_min_size(rect.min, vec2(200.0, 200.0));
                    ui.painter().rect_filled(tile, CornerRadius::same(6), if resp.hovered() { BG_A1() } else { FOLDER_CARD() });
                    d::icon(ui, tile, "folder", 48.0, if resp.hovered() { FG_1() } else { FG_A2() });
                    let name = folder.file_name().and_then(|n| n.to_str()).unwrap_or("/");
                    d::text_clipped(ui, pos2(rect.left(), tile.bottom() + 20.0), Align2::LEFT_TOP, name, regular(16.0), FG_A1(), 200.0);
                    if resp.on_hover_text(crate::i18n::trs(folder.display().to_string())).clicked() {
                        go = Some(folder.clone());
                    }
                }
            });
            if let Some(f) = go {
                self.navigate(Page::Home, Some(f));
            }
        }
    }

    fn playlists_page(&mut self, ui: &mut Ui) {
        let w = ui.available_width().min(560.0);
        let mut action: Option<i32> = None;
        for (i, (ic, label)) in [("add", "Create playlist".to_string()), ("lists", format!("{}  \u{00b7}  {}", crate::i18n::tr("Now Playing"), super::library::count_label(self.play_order().len())))].iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 42.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(rect, CornerRadius::same(4), BG_A4());
            }
            d::icon(ui, Rect::from_min_size(pos2(rect.left() + 4.0, rect.top() + 5.0), vec2(32.0, 32.0)), ic, 24.0, FG_A2());
            ui.painter().text(pos2(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, crate::i18n::trs(label), regular(14.0), if i == 0 { FG_A3() } else { FG_A2() });
            if resp.clicked() {
                action = Some(i as i32);
            }
        }
        match action {
            Some(0) => self.ui.new_playlist = Some(Default::default()),
            Some(_) if self.current.is_some() => {
                self.ui.in_player = true;
                self.ui.player_panel = true;
            }
            Some(_) => {}
            None => {}
        }
        // saved playlists
        let saved = self.saved_playlists();
        let mut open: Option<PathBuf> = None;
        let mut delete: Option<PathBuf> = None;
        for super::library::SavedPlaylist { name, path, count, picture } in &saved {
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 42.0), Sense::click());
            let del_r = Rect::from_center_size(pos2(rect.right() - 20.0, rect.center().y), Vec2::splat(28.0));
            let del = ui.interact(del_r, ui.id().with(("pl-del", path)), Sense::click());
            if resp.hovered() || del.hovered() {
                ui.painter().rect_filled(rect, CornerRadius::same(4), BG_A4());
                d::icon(ui, del_r, "remove", 20.0, if del.hovered() { FG_1() } else { FG_A3() });
            }
            let ic = Rect::from_min_size(pos2(rect.left() + 4.0, rect.top() + 5.0), vec2(32.0, 32.0));
            match picture {
                Some(p) => egui::Image::new(format!("file://{}", p.display())).corner_radius(4).paint_at(ui, ic),
                None => d::icon(ui, ic, "playlist", 24.0, FG_A2()),
            }
            let label = format!("{name}  \u{00b7}  {}", super::library::count_label(*count));
            d::text_clipped(ui, pos2(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, &label, regular(14.0), FG_A2(), w - 90.0);
            if del.on_hover_text(crate::i18n::trs("Move to Trash")).clicked() {
                delete = Some(path.clone());
            } else if resp.clicked() {
                open = Some(path.clone());
            }
        }
        if let Some(p) = delete {
            self.delete_saved_playlist(&p);
        } else if let Some(p) = open {
            self.open_saved_playlist(&p);
        }
        ui.add_space(20.0);
        let items = self.page_items();
        let (cols, cw) = Self::card_width(ui.available_width(), 380.0, 36.0);
        for chunk in items.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 36.0;
                for &idx in chunk {
                    self.list_row(ui, idx, cw);
                }
            });
            ui.add_space(10.0);
        }
    }

    fn recent_page(&mut self, ui: &mut Ui) {
        if self.recent.is_empty() {
            ui.label(egui::RichText::new(crate::i18n::tr("Nothing played yet.")).font(regular(14.0)).color(FG_A3()));
            return;
        }
        let w = ui.available_width();
        let mut play: Option<PathBuf> = None;
        for path in self.recent.clone() {
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 42.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(rect, CornerRadius::same(4), BG_A4());
            }
            d::icon(ui, Rect::from_min_size(pos2(rect.left() + 4.0, rect.top() + 5.0), vec2(32.0, 32.0)), "recent", 24.0, FG_A2());
            d::text_clipped(ui, pos2(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, &path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), regular(14.0), FG_A2(), w * 0.5);
            if let Some(dir) = path.parent() {
                d::text_clipped(ui, pos2(rect.left() + w * 0.55, rect.center().y), Align2::LEFT_CENTER, &crate::platform::tilde(dir), regular(14.0), FG_A3(), w * 0.44);
            }
            if resp.clicked() {
                play = Some(path.clone());
            }
        }
        if let Some(p) = play {
            if let Some(idx) = self.playlist.iter().position(|it| it.path == p) {
                self.open_item(idx);
            } else {
                self.add_paths(vec![p], true);
                self.ui.in_player = true;
            }
        }
    }

    fn network_page(&mut self, ui: &mut Ui) {
        let w = ui.available_width().min(760.0);
        let mut open_dialog = false;
        let mut play: Option<PathBuf> = None;
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 42.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::same(4), BG_A4());
        }
        d::icon(ui, Rect::from_min_size(pos2(rect.left() + 4.0, rect.top() + 5.0), vec2(32.0, 32.0)), "add", 24.0, FG_A2());
        ui.painter().text(pos2(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, crate::i18n::trs("Open Network Stream"), regular(14.0), FG_A3());
        if resp.clicked() {
            open_dialog = true;
        }
        let streams = self.saved_streams();
        ui.add_space(20.0);
        ui.label(egui::RichText::new(crate::i18n::tr("Saved streams")).font(regular(16.0)).color(FG_A1()));
        ui.add_space(8.0);
        if streams.is_empty() {
            ui.label(egui::RichText::new(crate::i18n::tr("Streams you open are kept here.")).font(regular(14.0)).color(FG_A3()));
        }
        for (label, url) in &streams {
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 42.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(rect, CornerRadius::same(4), BG_A4());
            }
            d::icon(ui, Rect::from_min_size(pos2(rect.left() + 4.0, rect.top() + 5.0), vec2(32.0, 32.0)), "streaming", 24.0, FG_A2());
            d::text_clipped(ui, pos2(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, label, regular(14.0), FG_A2(), w - 50.0);
            if resp.clicked() {
                play = Some(url.clone());
            }
        }
        if open_dialog {
            self.ui.network = Some(Default::default());
        }
        if let Some(p) = play {
            if let Some(idx) = self.playlist.iter().position(|it| it.path == p) {
                self.open_item(idx);
            } else {
                self.add_paths(vec![p], true);
                self.ui.in_player = true;
            }
        }
    }

    fn empty_page(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 260.0), Sense::click());
        ui.painter().rect_filled(rect, CornerRadius::same(12), BG_A4());
        d::border(ui, rect, 12, 1.0, if resp.hovered() { BG_A1() } else { BG_A4() });
        d::icon(ui, Rect::from_center_size(rect.center() - vec2(0.0, 40.0), Vec2::splat(48.0)), "open", 48.0, FG_A3());
        ui.painter().text(rect.center() + vec2(0.0, 14.0), Align2::CENTER_CENTER, crate::i18n::trs(if self.playlist.is_empty() { "Drop media here" } else { "Nothing here yet" }), regular(20.0), FG_A1());
        ui.painter().text(rect.center() + vec2(0.0, 44.0), Align2::CENTER_CENTER, crate::i18n::trs("or click to add files"), regular(14.0), FG_A3());
        if resp.clicked() {
            self.open_dialog();
        }
    }

    fn empty_drop_target(&mut self, ui: &mut Ui, rect: Rect) -> Option<Vec<PathBuf>> {
        let hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
        if hovering {
            ui.painter().rect_filled(rect, CornerRadius::same(12), accent_bg().gamma_multiply(0.6));
            d::border(ui, rect, 12, 2.0, accent());
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, crate::i18n::trs("Drop to add and play"), regular(20.0), accent());
        }
        None
    }

    // ---------------------------------------------------------- mini player

    pub(super) fn draw_mini_player(&mut self, ctx: &egui::Context) {
        let Some(cur) = self.current else { return };
        if cur >= self.playlist.len() {
            return;
        }
        let screen = window_rect(ctx);
        let shown = d::ease(ctx, egui::Id::new("mini-fold"), !self.ui.mini_small, 0.18);
        let video_h = 375.0 * 90.0 / 160.0;
        // folded, the picture slides down out of the card
        let size = vec2(391.0, 339.0 - (video_h + 4.0) * (1.0 - shown));
        let pos = if self.ui.mini_left {
            pos2(screen.left() + 6.0, screen.bottom() - 6.0 - size.y)
        } else {
            pos2(screen.right() - 6.0 - size.x, screen.bottom() - 6.0 - size.y)
        };
        egui::Area::new(egui::Id::new("mini-player"))
            .fixed_pos(pos)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let rect = Rect::from_min_size(pos, size);
                let p = ui.painter();
                p.add(egui::epaint::Shadow { offset: [0, 0], blur: 12, spread: 0, color: Color32::from_black_alpha(97) }.as_shape(rect, CornerRadius::same(14)));
                p.rect_filled(rect, CornerRadius::same(14), BG_A3());
                let inner = rect.shrink(8.0);
                let video_r = Rect::from_min_size(inner.min - vec2(0.0, (video_h + 4.0) * (1.0 - shown)), vec2(375.0, video_h));
                let vresp = ui.interact(video_r.intersect(rect), ui.id().with("mini-video"), if shown > 0.5 { Sense::click_and_drag() } else { Sense::hover() });
                let item = self.playlist[cur].clone();
                let full = ui.clip_rect();
                ui.set_clip_rect(rect.shrink(6.0).intersect(full));
                ui.set_opacity(shown);
                let p = ui.painter().clone();
                p.rect_filled(video_r, CornerRadius::same(6), Color32::from_rgb(0x30, 0x30, 0x30));
                if let Some(super::player::Picture::Frame(tex)) = &self.preview {
                    d::paint_texture_rounded(ui, video_r.shrink(2.0), tex, 4, false);
                } else if self.preview.is_some() {
                    self.paint_video(ui, video_r.shrink(2.0), CornerRadius::same(4));
                } else if item.kind == MediaKind::Audio {
                    let tile = Rect::from_center_size(video_r.center(), Vec2::splat(video_r.height() - 30.0));
                    match self.thumb(ui.ctx(), cur) {
                        Some(cover) => d::paint_texture_rounded(ui, tile, &cover, 6, true),
                        None => music_tile(ui, tile, false),
                    }
                }
                d::border(ui, video_r, 6, 2.0, BG_B2());
                if vresp.hovered() {
                    p.rect_filled(video_r.shrink(2.0), CornerRadius::same(4), Color32::from_black_alpha(90));
                    d::icon(ui, video_r, if self.playing { "pause" } else { "play" }, 40.0, FG_1());
                }
                ui.set_opacity(1.0);
                ui.set_clip_rect(full);
                let p = ui.painter().clone();
                if vresp.clicked() {
                    self.toggle_play();
                }
                if vresp.double_clicked() {
                    self.ui.in_player = true;
                }
                if vresp.drag_stopped() {
                    if let Some(pp) = vresp.interact_pointer_pos() {
                        self.ui.mini_left = pp.x < screen.center().x;
                    }
                }
                // progress strip (16 pt, B2 well, Accent-Bright fill)
                let bar = Rect::from_min_size(pos2(inner.left(), video_r.bottom() + 4.0), vec2(375.0, 16.0));
                let dur = self.duration.unwrap_or_default().as_secs_f32();
                let f = if dur > 0.0 { self.position.as_secs_f32() / dur } else { 0.0 };
                let bresp = ui.interact(bar, ui.id().with("mini-bar"), Sense::click_and_drag());
                p.rect_filled(bar, CornerRadius::same(6), BG_B2());
                let fill = Rect::from_min_size(bar.min + vec2(2.0, 2.0), vec2(((bar.width() - 4.0) * f).max(0.0), 12.0));
                if f > 0.0 {
                    p.rect_filled(fill, CornerRadius::same(4), accent_bg());
                }
                if (bresp.clicked() || bresp.dragged()) && dur > 0.0 {
                    if let Some(pp) = bresp.interact_pointer_pos() {
                        let nf = ((pp.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
                        self.seek_with(Duration::from_secs_f32(dur * nf), !bresp.dragged());
                    }
                }
                // info block
                let info = Rect::from_min_max(pos2(inner.left() + 8.0, bar.bottom() + 20.0 + 4.0), pos2(inner.right() - 8.0, inner.bottom() - 4.0));
                let title_r = Rect::from_min_size(info.min, vec2(info.width(), 19.0));
                let tresp = ui.interact(title_r, ui.id().with("mini-title"), Sense::click());
                d::text_clipped(ui, info.min, Align2::LEFT_TOP, &item.title, regular(16.0), if tresp.hovered() { FG_1() } else { FG_A1() }, info.width());
                if tresp.on_hover_text(crate::i18n::trs("Open the player")).clicked() {
                    self.ui.in_player = true;
                }
                let row_y = info.top() + 19.0 + 14.0 + 15.0;
                let folder = item.path.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("").to_string();
                d::icon(ui, Rect::from_center_size(pos2(info.left() + 12.0, row_y), Vec2::splat(24.0)), "folder", 24.0, FG_A2());
                let fw = d::text_clipped(ui, pos2(info.left() + 32.0, row_y), Align2::LEFT_CENTER, &folder, regular(16.0), FG_A1(), 120.0).width();
                let ax = info.left() + 32.0 + fw + 20.0;
                // the artist, or the time when no artist is known
                let (ic, text) = if item.artist.is_empty() {
                    ("recent", format!("{} / {}", theme::fmt_time(self.position), theme::fmt_time(self.duration.unwrap_or_default())))
                } else {
                    ("artist", item.artist.clone())
                };
                d::icon(ui, Rect::from_center_size(pos2(ax + 12.0, row_y), Vec2::splat(24.0)), ic, 24.0, FG_A2());
                d::text_clipped(ui, pos2(ax + 32.0, row_y), Align2::LEFT_CENTER, &text, regular(16.0), FG_A1(), 100.0);
                let fold = Rect::from_center_size(pos2(info.right() - 45.0, row_y), vec2(30.0, 32.0));
                let small = self.ui.mini_small;
                if d::icon_at(ui, fold, "mini-fold", if small { "chevron-up" } else { "chevron-down" }, if small { "Show the picture" } else { "Hide the picture" }).clicked() {
                    self.ui.mini_small = !small;
                }
                if small {
                    let pp = Rect::from_center_size(pos2(info.right() - 79.0, row_y), vec2(30.0, 32.0));
                    if d::icon_at(ui, pp, "mini-play", if self.playing { "pause" } else { "play" }, if self.playing { "Pause" } else { "Play" }).clicked() {
                        self.toggle_play();
                    }
                }
                let q = Rect::from_center_size(pos2(info.right() - 15.0 + 4.0, row_y), vec2(30.0, 32.0));
                if d::icon_at(ui, q, "mini-queue", "lists", "Open the player").clicked() {
                    self.ui.in_player = true;
                    self.ui.player_panel = true;
                    self.ui.loc.page = Page::Playlists;
                }
            });
    }

    // -------------------------------------------------------------- player

    pub(super) fn chrome_hidden(&self) -> bool {
        if self.ui.cust.is_some() {
            return false;
        }
        if self.ui.force_hide && self.ui.in_player {
            return true;
        }
        // in full screen a paused picture is left alone too
        if !(self.ui.in_player && (self.playing || self.floating() && self.current.is_some())) {
            return false;
        }
        // Never / Always / In fullscreen only
        let mode = self.ui.settings.index("interface.autohide");
        if mode == 0 || (mode == 2 && !self.fullscreen) {
            return false;
        }
        let secs = self.ui.settings.number("interface.hide_after").max(1.0);
        self.ui.last_pointer_move.elapsed().as_secs_f32() > secs
    }

    pub(super) fn note_pointer(&mut self, ctx: &egui::Context) {
        let pos = ctx.input(|i| i.pointer.latest_pos());
        if pos != self.ui.last_pointer {
            self.ui.last_pointer = pos;
            self.ui.last_pointer_move = std::time::Instant::now();
        }
        // nothing disappears while it is being used
        let busy = ctx.memory(|m| m.any_popup_open()) || self.ui.x.ctx_menu.is_some() || ctx.input(|i| i.pointer.any_down());
        if self.fullscreen && busy {
            self.ui.last_pointer_move = std::time::Instant::now();
        }
        if self.ui.in_player && self.fullscreen && (self.playing || !self.chrome_hidden()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    pub(super) fn draw_controls_bar(&mut self, ctx: &egui::Context) {
        let h = self.controls_height();
        egui::TopBottomPanel::bottom("controls-bar")
            .exact_height(h)
            .frame(egui::Frame::NONE.fill(BG_A3()))
            .show_separator_line(false)
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                self.draw_bar_rows(ui, rect);
            });
    }

    pub(super) fn current_is_audio(&self) -> bool {
        self.current
            .and_then(|i| self.playlist.get(i))
            .map(|it| it.kind == MediaKind::Audio)
            .unwrap_or(false)
    }

    /// Player side panel (frame 187:328): a 50-pt icon rail and a 377-pt list.
    pub(super) fn draw_player_panel(&mut self, ctx: &egui::Context) {
        let float = self.floating();
        super::floating::side_panel(ctx, "player-panel", false, RAIL_W + PANEL_W, BG_B1(), egui::Margin::ZERO, float, |ui| {
                let rect = ui.max_rect();
                let rail = Rect::from_min_size(rect.min, vec2(RAIL_W, rect.height()));
                ui.painter().rect_filled(rail, CornerRadius::ZERO, BG_A4());
                let mut y = rail.top() + 24.0;
                let mut pick: Option<Page> = None;
                for page in Page::ALL {
                    let r = Rect::from_center_size(pos2(rail.center().x, y), vec2(34.0, 34.0));
                    let resp = ui.interact(r, ui.id().with(("rail", page)), Sense::click());
                    let sel = self.ui.loc.page == page;
                    if resp.hovered() {
                        ui.painter().rect_filled(r, CornerRadius::same(4), BG_A1());
                    }
                    let (ic, act) = page.icons();
                    // browsing a folder fills the icon grey; other pages use the accent
                    let browsing = self.ui.loc.folder.is_some() && matches!(page, Page::Videos | Page::Music);
                    let name = if sel && browsing {
                        match page {
                            Page::Videos => "videos-selected",
                            _ => "songs-selected",
                        }
                    } else if sel {
                        act
                    } else {
                        ic
                    };
                    d::icon(ui, r, name, 24.0, if resp.hovered() { FG_1() } else { FG_A2() });
                    if resp.on_hover_text(crate::i18n::trs(page.label())).clicked() {
                        pick = Some(page);
                    }
                    y += 46.0;
                }
                let r = Rect::from_center_size(pos2(rail.center().x, y), vec2(34.0, 34.0));
                if d::icon_at(ui, r, "rail-add", "add", "Add item").clicked() {
                    self.open_dialog();
                }
                if let Some(p) = pick {
                    self.ui.loc = Location { page: p, folder: None };
                }

                // panel
                let panel = Rect::from_min_max(pos2(rail.right(), rect.top()), rect.max);
                let left = panel.left() + 20.0;
                let right = panel.right() - 20.0;
                let hy = panel.top() + 32.0;
                let back = Rect::from_center_size(pos2(left + 12.0, hy), vec2(28.0, 28.0));
                if d::icon_at(ui, back, "panel-back", "arrow-left", "Back to the library").clicked() {
                    self.ui.in_player = false;
                }
                d::icon(ui, Rect::from_center_size(pos2(left + 48.0, hy), Vec2::splat(24.0)), "arrow-right", 24.0, FG_A4());
                let browsing = self.ui.loc.folder.is_some() && matches!(self.ui.loc.page, Page::Videos | Page::Music);
                if let (true, Some(folder)) = (browsing, self.ui.loc.folder.clone()) {
                    // "… ▶ parent ▶ folder" (16 pt, 8-pt FG/A4 separators, 6 apart)
                    let name = |p: &Path| p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                    let mut segs = vec![("\u{2026}".to_string(), None)];
                    if let Some(parent) = folder.parent() {
                        segs.push((name(parent), Some(parent.to_path_buf())));
                    }
                    segs.push((name(&folder), None));
                    let mut x = left + 70.0;
                    let n = segs.len();
                    for (i, (label, target)) in segs.into_iter().enumerate() {
                        let last = i + 1 == n;
                        let c = if last { Color32::from_rgb(0x8f, 0x8f, 0x8f) } else { FG_A2() };
                        let w = d::text_width(ui, &label, regular(16.0));
                        let r = Rect::from_min_size(pos2(x, hy - 10.0), vec2(w, 20.0));
                        let resp = ui.interact(r, ui.id().with(("crumb", i)), if last { Sense::hover() } else { Sense::click() });
                        ui.painter().text(pos2(x, hy), Align2::LEFT_CENTER, crate::i18n::trs(&label), regular(16.0), if resp.hovered() && !last { FG_1() } else { c });
                        if resp.clicked() {
                            self.ui.in_player = false;
                            if let Some(t) = target {
                                self.ui.loc.folder = Some(t);
                            }
                        }
                        x += w + 6.0;
                        if !last {
                            ui.painter().text(pos2(x + 4.0, hy), Align2::CENTER_CENTER, crate::i18n::trs("\u{25B6}"), regular(8.0), FG_A4());
                            x += 8.0 + 6.0;
                        }
                    }
                } else {
                    ui.painter().text(pos2(left + 70.0, hy), Align2::LEFT_CENTER, crate::i18n::trs(self.ui.loc.page.label()), regular(16.0), FG_A1());
                }
                let pop = Rect::from_center_size(pos2(right - 12.0, hy), vec2(28.0, 28.0));
                if d::icon_at(ui, pop, "panel-open", "open", "Open in the library").clicked() {
                    self.ui.in_player = false;
                }
                let more = Rect::from_center_size(pos2(right - 48.0, hy), vec2(28.0, 28.0));
                let mresp = d::icon_at(ui, more, "panel-more", "more", "More");
                self.force_popup(ui, "playlist", "panel-playlist-menu");
                self.playlist_menu(ui, &mresp, "panel-playlist-menu");

                let iy = panel.top() + 76.0;
                let items: Vec<usize> = match self.ui.loc.page {
                    Page::Recent => self
                        .recent
                        .iter()
                        .filter_map(|p| self.playlist.iter().position(|it| &it.path == p))
                        .collect(),
                    _ => self.page_items(),
                };
                ui.painter().text(pos2(left, iy), Align2::LEFT_CENTER, super::library::count_label(items.len()), regular(14.0), FG_A3());
                let search = Rect::from_center_size(pos2(right - 12.0, iy), vec2(28.0, 28.0));
                if d::icon_at(ui, search, "panel-search", "search", "Search").clicked() {
                    self.ui.in_player = false;
                    ui.memory_mut(|m| m.request_focus(egui::Id::new("library-search")));
                }
                let view = Rect::from_center_size(pos2(right - 48.0, iy), vec2(28.0, 28.0));
                let vresp = d::icon_at(ui, view, "panel-view", "list", "View Options");
                self.view_menu(ui, &vresp, "panel-view-menu");
                let sort = Rect::from_center_size(pos2(right - 84.0, iy), vec2(28.0, 28.0));
                let sresp = d::icon_at(ui, sort, "panel-sort", "sort", "Sorting Options");
                self.sort_menu(ui, &sresp, "panel-sort-menu");
                let dy = panel.top() + 105.0;
                ui.painter().hline(left..=right, dy, Stroke::new(1.0_f32, DIVIDER_DIM()));

                let body = Rect::from_min_max(pos2(left, dy + if browsing { 20.0 } else { 16.0 }), pos2(right, panel.bottom()));
                // video thumbnails for the folder rows
                let thumbs: HashMap<usize, egui::TextureHandle> = if browsing {
                    items.iter().filter_map(|&i| self.thumb(ui.ctx(), i).map(|t| (i, t))).collect()
                } else {
                    HashMap::new()
                };
                let mut add = false;
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
                let mut play: Option<usize> = None;
                let mut create = false;
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut child, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let w = ui.available_width();
                    if self.ui.loc.page == Page::Playlists {
                        let (r, resp) = ui.allocate_exact_size(vec2(w, 42.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(r, CornerRadius::same(4), BG_A4());
                        }
                        d::icon(ui, Rect::from_min_size(r.min + vec2(4.0, 5.0), vec2(24.0, 32.0)), "add", 24.0, FG_A3());
                        ui.painter().text(pos2(r.left() + 42.0, r.center().y), Align2::LEFT_CENTER, crate::i18n::trs("Create playlist"), regular(14.0), FG_A3());
                        if resp.clicked() {
                            create = true;
                        }
                    }
                    if browsing {
                        // Figma folder rows: 32-pt thumbnail, 10 gap, Regular 14; rows 10 apart
                        if self.ui.loc.page == Page::Music {
                            let (r, resp) = ui.allocate_exact_size(vec2(w, 42.0), Sense::click());
                            let c = if resp.hovered() { FG_1() } else { FG_A3() };
                            d::icon(ui, Rect::from_center_size(pos2(r.left() + 16.0, r.top() + 16.0), Vec2::splat(24.0)), "add", 24.0, c);
                            ui.painter().text(pos2(r.left() + 42.0, r.top() + 16.0), Align2::LEFT_CENTER, crate::i18n::trs("Add"), regular(14.0), c);
                            add |= resp.clicked();
                        }
                        for &idx in &items {
                            let (r, resp) = ui.allocate_exact_size(vec2(w, 42.0), Sense::click());
                            let it = &self.playlist[idx];
                            let th = Rect::from_min_size(r.min, vec2(32.0, 32.0));
                            let prog = self.progress_of(idx);
                            if it.kind == MediaKind::Audio {
                                if self.current == Some(idx) {
                                    // the current song's cover in miniature
                                    ui.painter().rect_filled(th, CornerRadius::same(2), Color32::BLACK);
                                    ui.painter().circle_stroke(th.center(), 9.0, Stroke::new(1.0_f32, Color32::from_rgb(0x55, 0x55, 0x55)));
                                } else {
                                    music_tile(ui, th, false);
                                }
                            } else {
                                ui.painter().rect_filled(th, CornerRadius::same(2), Color32::from_rgb(0x30, 0x30, 0x30));
                                if let Some(t) = thumbs.get(&idx) {
                                    d::paint_texture_rounded(ui, th, t, 2, true);
                                }
                                if prog > 0.0 {
                                    let bar = Rect::from_min_max(pos2(th.left(), th.bottom() - 3.0), pos2(th.left() + (th.width() - 4.0) * prog.min(1.0), th.bottom()));
                                    ui.painter().rect_filled(bar, CornerRadius::ZERO, accent_raw());
                                }
                            }
                            let label = if it.kind == MediaKind::Audio {
                                let artist = if it.artist.is_empty() { artist_of(&it.path) } else { it.artist.clone() };
                                if artist.is_empty() { it.title.clone() } else { format!("{} - {}", it.title, artist) }
                            } else {
                                it.title.clone()
                            };
                            let watched = it.kind == MediaKind::Audio || prog > 0.0;
                            let c = if resp.hovered() { FG_1() } else if watched { FG_A3() } else { FG_A1() };
                            d::text_clipped(ui, pos2(r.left() + 42.0, r.top() + 16.0), Align2::LEFT_CENTER, &label, regular(14.0), c, w - 48.0);
                            if resp.clicked() {
                                play = Some(idx);
                            }
                            self.item_context_menu(&resp, idx);
                        }
                        return;
                    }
                    // Settings › Interface › Show the playlist as a tree: folder headings
                    // when the queue spans more than one folder
                    let parents: HashMap<usize, PathBuf> = items.iter().map(|&i| (i, self.playlist[i].path.parent().map(|p| p.to_path_buf()).unwrap_or_default())).collect();
                    let folder_of = |i: usize| parents.get(&i).cloned().unwrap_or_default();
                    let mut folders: Vec<PathBuf> = Vec::new();
                    for &i in &items {
                        let f = folder_of(i);
                        if !folders.contains(&f) {
                            folders.push(f);
                        }
                    }
                    let tree = self.ui.settings.flag("interface.tree") && folders.len() > 1 && self.ui.lib.queue.is_empty();
                    let mut remove = None;
                    let mut moved: Option<(usize, usize)> = None;
                    let mut rows: Vec<Rect> = Vec::with_capacity(items.len());
                    let count = items.len();
                    let searching = !self.ui.lib_search.is_empty();
                    let mut last_folder: Option<PathBuf> = None;
                    let mut drag_y = 0.0;
                    for idx in items {
                        if tree {
                            let f = folder_of(idx);
                            if last_folder.as_ref() != Some(&f) {
                                let (hr, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
                                d::icon(ui, Rect::from_min_size(hr.min + vec2(4.0, 5.0), vec2(20.0, 20.0)), "folder", 20.0, FG_A3());
                                let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| f.display().to_string());
                                d::text_clipped(ui, pos2(hr.left() + 32.0, hr.center().y), Align2::LEFT_CENTER, &name, medium(13.0), FG_A3(), w - 40.0);
                                last_folder = Some(f);
                            }
                        }
                        let (r, resp) = ui.allocate_exact_size(vec2(w, 42.0), if searching { Sense::click() } else { Sense::click_and_drag() });
                        rows.push(r);
                        let cur = self.current == Some(idx);
                        if resp.contains_pointer() || resp.dragged() {
                            ui.painter().rect_filled(r, CornerRadius::same(4), BG_A4());
                        }
                        let it = &self.playlist[idx];
                        let ic = if cur { if self.playing { "pause" } else { "play" } } else if it.kind == MediaKind::Audio { "music" } else { "video" };
                        d::icon(ui, Rect::from_min_size(r.min + vec2(4.0, 5.0), vec2(24.0, 32.0)), ic, 24.0, if cur { accent() } else { FG_A2() });
                        d::text_clipped(ui, pos2(r.left() + 42.0, r.center().y), Align2::LEFT_CENTER, &it.title, regular(14.0), if cur { accent() } else { FG_A1() }, w - 110.0);
                        let x = Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), Vec2::splat(28.0));
                        if resp.contains_pointer() && !resp.dragged() {
                            if d::icon_at(ui, x, ("queue-x", idx), "close", "Remove from the queue").clicked() {
                                remove = Some(idx);
                            }
                        } else if let Some(dur) = it.duration {
                            ui.painter().text(pos2(r.right() - 4.0, r.center().y), Align2::RIGHT_CENTER, crate::i18n::trs(theme::fmt_time(dur)), regular(12.0), FG_A3());
                        }
                        if resp.clicked() {
                            play = Some(idx);
                        }
                        if resp.dragged() || resp.drag_stopped() {
                            if let Some(at) = resp.interact_pointer_pos() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                                moved = Some((idx, resp.drag_stopped() as usize));
                                drag_y = at.y;
                            }
                        }
                        self.item_context_menu(&resp, idx);
                    }
                    if let Some((idx, dropped)) = moved {
                        let place = rows.iter().filter(|r| r.center().y < drag_y).count().min(count);
                        let y = if place < rows.len() { rows[place].top() } else { rows.last().map_or(0.0, |r| r.bottom()) };
                        ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(2.0_f32, accent()));
                        if dropped == 1 {
                            self.queue_insert(idx, place);
                        }
                    }
                    if let Some(idx) = remove {
                        self.queue_remove(idx);
                    }
                });
                if create {
                    self.ui.new_playlist = Some(Default::default());
                }
                if add {
                    self.open_dialog();
                }
                if let Some(i) = play {
                    self.open_item(i);
                }
            });
    }

    /// The video / music stage between the top bar and the Controls bar.
    pub(super) fn draw_stage(&mut self, ctx: &egui::Context) {
        let is_music = self.current_is_audio();
        let hidden = self.chrome_hidden();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(if is_music { Color32::from_rgb(0x01, 0x01, 0x01) } else { BG_A3() }))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let resp = ui.interact(rect, ui.id().with("stage"), Sense::click());
                // what lies on the picture keeps clear of the full-screen bars,
                // whether they are showing or not, so that nothing jumps
                let clear = if self.floating() {
                    Rect::from_min_max(rect.min + vec2(0.0, TOPBAR_H), rect.max - vec2(0.0, self.bar_clearance()))
                } else {
                    rect
                };
                self.ui.rt.glass_src = None;
                if is_music {
                    self.music_stage(ui, clear);
                } else {
                    // 10-pt BG/A3 frame around a rounded video well
                    // Figma: the well spans x 10…1910 and y 41…1026 (1 pt under the top bar).
                    // With the side panel open (187:328) the well butts against the
                    // panel: square left corners, no left inset.
                    let panel_open = self.ui.player_panel;
                    // "Player - hide UI" (3328:11554): the bars gone, a 10-pt inset well
                    let well = if self.fullscreen {
                        rect
                    } else if hidden {
                        rect.shrink(10.0)
                    } else if panel_open {
                        Rect::from_min_max(rect.min, rect.max - vec2(10.0, 0.0))
                    } else {
                        Rect::from_min_max(rect.min + vec2(10.0, 1.0), rect.max - vec2(10.0, 0.0))
                    };
                    let radius = if self.fullscreen {
                        CornerRadius::ZERO
                    } else if hidden {
                        CornerRadius::same(9)
                    } else if panel_open {
                        CornerRadius { nw: 0, sw: 0, ne: 9, se: 9 }
                    } else {
                        CornerRadius::same(9)
                    };
                    ui.painter().rect_filled(well, radius, Color32::BLACK);
                    let elsewhere = self.video_elsewhere();
                    if let (Some(_), Some(what)) = (&self.preview, elsewhere) {
                        d::icon(ui, Rect::from_center_size(well.center() - vec2(0.0, 30.0), Vec2::splat(48.0)), "video", 48.0, d::STAGE_2);
                        ui.painter().text(well.center() + vec2(0.0, 24.0), Align2::CENTER_CENTER, crate::i18n::trs(what), regular(16.0), d::STAGE_1);
                    } else if self.preview.is_some() {
                        self.ui.rt.well_px = well.height() * ui.ctx().pixels_per_point();
                        self.ui.rt.glass_src = self.paint_video(ui, well, radius);
                    } else if self.current.is_none() {
                        ui.painter().rect_filled(well, radius, BG_B1());
                        d::icon(ui, Rect::from_center_size(well.center() - vec2(0.0, 30.0), Vec2::splat(48.0)), "open", 48.0, FG_A3());
                        ui.painter().text(well.center() + vec2(0.0, 24.0), Align2::CENTER_CENTER, crate::platform::keys_in(crate::i18n::tr("Drop media here or press \u{2318}O")), regular(16.0), FG_A1());
                    } else if self.has_video() || self.ui.rt.opening.is_some() {
                        ui.painter().text(well.center(), Align2::CENTER_CENTER, crate::i18n::trs("Loading\u{2026}"), regular(14.0), d::STAGE_2);
                    } else if self.streams.is_none() && !self.playing && !is_music {
                        ui.painter().text(well.center(), Align2::CENTER_CENTER, crate::i18n::trs("This couldn't be opened"), regular(16.0), d::STAGE_1);
                    }
                    self.draw_subtitles(ui, well);
                    let well = if self.floating() { clear } else { well };
                    self.draw_sub_timeline(ui, well);
                    self.draw_metadata(ui, well);
                    self.draw_snap_preview(ui, well);
                    if self.visualizer_kind() > 0 && self.current.is_some() {
                        let band = Rect::from_min_max(pos2(well.left() + 40.0, well.bottom() - well.height() * 0.28), pos2(well.right() - 40.0, well.bottom() - 24.0));
                        self.draw_visualizer(ui, band);
                    }
                }
                self.draw_osd(ui, clear.shrink(10.0));
                let menu_open = self.ui.x.ctx_menu.is_some();
                if resp.secondary_clicked() {
                    if let Some(p) = resp.interact_pointer_pos() {
                        self.open_video_menu(p);
                    }
                } else if menu_open {
                    // the click that closes the right-click menu does nothing else
                } else if resp.double_clicked() {
                    if self.ui.settings.index("controls.dclick") == 0 {
                        // its first click paused the video: carry on
                        if self.current.is_some() && self.ui.settings.index("controls.click") == 0 {
                            self.toggle_play();
                        }
                        self.toggle_fullscreen(ui.ctx());
                    }
                } else if resp.clicked() && self.current.is_some() {
                    if self.ui.settings.index("controls.click") == 0 {
                        self.toggle_play();
                    }
                } else if resp.clicked() {
                    self.open_dialog();
                }
                if resp.hovered() && self.current.is_some() {
                    self.stage_gestures(ui.ctx());
                }
                self.draw_dev_overlay(ui, clear.shrink(10.0));
                if ui.ctx().input(|i| !i.raw.hovered_files.is_empty()) {
                    d::border(ui, rect.shrink(10.0), 9, 2.0, accent());
                }
            });
    }

    /// "Player - Music": blurred cover glow, a centred 737-pt cover and the title.
    fn music_stage(&mut self, ui: &mut Ui, rect: Rect) {
        let Some(item) = self.current.and_then(|i| self.playlist.get(i)).cloned() else { return };
        let p = ui.painter();
        // soft glow behind the cover
        let c = rect.center() - vec2(0.0, 40.0);
        for k in (0..18).rev() {
            let r = 300.0 + k as f32 * 26.0;
            p.circle_filled(c, r, Color32::from_rgba_unmultiplied(0x2a, 0x2a, 0x2a, 4));
        }
        let side = (rect.height() - 73.0 - 176.0).min(737.0).min(rect.width() - 80.0).max(120.0);
        let cover = Rect::from_min_size(pos2(rect.center().x - side / 2.0, rect.top() + 73.0), vec2(side, side));
        p.rect_filled(cover, CornerRadius::same(12), Color32::BLACK);
        let art = self.ui.cover.as_ref().filter(|(f, _)| *f == item.path).and_then(|(_, t)| t.clone());
        if let Some(tex) = art {
            p.image(tex.id(), cover.shrink(1.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        } else {
            // a quiet record/soundhole motif in place of missing artwork
            let cc = cover.center();
            p.circle_stroke(cc, side * 0.22, Stroke::new(2.0_f32, Color32::from_rgb(0x3a, 0x3a, 0x44)));
            p.circle_stroke(cc, side * 0.20, Stroke::new(1.0_f32, Color32::from_rgb(0x22, 0x22, 0x28)));
            for k in 0..5 {
                let yy = cc.y - side * 0.12 + k as f32 * side * 0.06;
                p.hline(cover.left()..=cover.right(), yy, Stroke::new(0.8_f32, Color32::from_rgb(0x2a, 0x2a, 0x2a)));
            }
        }
        if self.visualizer_kind() > 0 {
            let band = Rect::from_min_max(pos2(cover.left(), cover.bottom() - side * 0.38), cover.max);
            ui.painter().rect_filled(band, CornerRadius { nw: 0, ne: 0, sw: 12, se: 12 }, Color32::from_black_alpha(150));
            self.draw_visualizer(ui, band.shrink2(vec2(20.0, 16.0)));
        }
        let artist = item.artist.clone();
        let title = if artist.is_empty() { item.title.clone() } else { format!("{} - {}", item.title, artist) };
        d::text_clipped(ui, pos2(rect.center().x, cover.bottom() + 88.0), Align2::CENTER_CENTER, &title, regular(24.0), Color32::from_rgb(0xc6, 0xc6, 0xc6), rect.width() - 80.0); // the stage stays dark in both themes
    }
}

// ---------------------------------------------------------------- helpers

/// The parent folder stands in for the artist when no tags are read.
pub fn artist_of(path: &Path) -> String {
    path.parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string()
}

pub(super) fn hash_path_pub(p: &Path) -> u64 {
    hash_path(p)
}

fn hash_path(p: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    p.hash(&mut h);
    h.finish()
}

/// The play mark that fades and grows in over a hovered card.
fn play_badge(ui: &Ui, r: Rect, t: f32) {
    if t > 0.0 {
        d::icon(ui, r, "play", 34.0 + 6.0 * t, Color32::WHITE.gamma_multiply(t));
    }
}

/// Accent outline around the item that has keyboard focus.
fn focus_ring(ui: &Ui, resp: &egui::Response, r: Rect, radius: u8) {
    if resp.has_focus() {
        ui.painter().rect_stroke(r, CornerRadius::same(radius), Stroke::new(2.0_f32, accent()), egui::StrokeKind::Inside);
    }
}

/// "Listen Again" tile: #303D34 with a green pixel note.
pub fn music_tile(ui: &Ui, tile: Rect, hovered: bool) {
    let p = ui.painter();
    p.rect_filled(tile, CornerRadius::same(6), MUSIC_TILE);
    // Figma's pixel-outline double note, traced on the 200-pt tile: (x0, y0, x1, y1)
    const STEMS: &[(f32, f32, f32, f32)] = &[
        (60.0, 30.0, 164.0, 34.0),  // outer beam
        (60.0, 30.0, 64.0, 120.0),  // outer left stem
        (160.0, 30.0, 164.0, 152.0), // outer right stem
        (82.0, 50.0, 140.0, 54.0),  // inner beam
        (82.0, 50.0, 86.0, 152.0),  // inner left stem
        (138.0, 50.0, 142.0, 120.0), // inner right stem
    ];
    // one note head, left one; the right one sits 78 pt further
    const HEAD: &[(f32, f32, f32, f32)] = &[
        (52.0, 120.0, 60.0, 124.0),
        (44.0, 124.0, 52.0, 128.0),
        (40.0, 128.0, 44.0, 132.0),
        (36.0, 132.0, 40.0, 140.0),
        (32.0, 140.0, 36.0, 160.0),
        (36.0, 160.0, 40.0, 164.0),
        (40.0, 164.0, 48.0, 168.0),
        (48.0, 168.0, 62.0, 172.0),
        (62.0, 164.0, 74.0, 168.0),
        (74.0, 160.0, 78.0, 164.0),
        (78.0, 152.0, 82.0, 160.0),
    ];
    let k = tile.width() / 200.0;
    let col = if hovered { d::lerp(MUSIC_NOTE, Color32::WHITE, 0.25) } else { MUSIC_NOTE };
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| {
        Rect::from_min_max(tile.min + vec2(x0 * k, y0 * k), tile.min + vec2(x1 * k, y1 * k))
    };
    for &(x0, y0, x1, y1) in STEMS {
        p.rect_filled(r(x0, y0, x1, y1), CornerRadius::ZERO, col);
    }
    for dx in [0.0, 78.0] {
        for &(x0, y0, x1, y1) in HEAD {
            p.rect_filled(r(x0 + dx, y0, x1 + dx, y1), CornerRadius::ZERO, col);
        }
    }
}
