//! "Player - customize" (Figma 2107:5604 … 2160:8732): the title bar and the
//! Controls bar are built from a saved layout of items. Customize mode draws
//! every item in a dashed box, lets items be dragged between zones, and shows
//! the Customize Player palette (drag items in to add, drag them back onto
//! the palette to remove).

use super::*;
use crate::design::{self as d, *};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui, Vec2};

const DASH: Color32 = Color32::from_rgb(0x6b, 0x6b, 0x6b);
const ROW_H: f32 = 54.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum It {
    More,
    Sidebar,
    Divider,
    Folder,
    Title,
    Fullscreen,
    Prev,
    Play,
    Next,
    Seek,
    Volume,
    Audio,
    Subtitles,
    PlaySettings,
    Playlist,
    Spacer,
    Speed,
    Fwd10,
    Back10,
    Fwd15,
    Back15,
    Stop,
    Repeat,
    Shuffle,
    Record,
    Snapshot,
    Pip,
    Hdr,
    Zoom,
    RightSidebar,
    Quit,
    Settings,
    Home,
    Thumbnail,
    Artist,
    PlaylistName,
    Properties,
    Replay,
    Chapters,
    Favorite,
    Bookmark,
    Bookmarks,
    Playlists,
}

/// The palette, in Figma order (9 per row).
pub const PALETTE: [It; 31] = [
    It::Spacer, It::Divider, It::Speed, It::Fwd10, It::Back10, It::Fwd15, It::Back15, It::Stop, It::Repeat,
    It::Shuffle, It::Record, It::Snapshot, It::Pip, It::Hdr, It::Zoom, It::RightSidebar, It::Quit, It::Settings,
    It::Home, It::Thumbnail, It::Title, It::Artist, It::Folder, It::PlaylistName, It::Properties, It::Replay, It::Chapters,
    It::Favorite, It::Bookmark, It::Bookmarks, It::Playlists,
];

const ALL: [It; 43] = [
    It::More, It::Sidebar, It::Divider, It::Folder, It::Title, It::Fullscreen, It::Prev, It::Play, It::Next, It::Seek,
    It::Volume, It::Audio, It::Subtitles, It::PlaySettings, It::Playlist, It::Spacer, It::Speed, It::Fwd10, It::Back10,
    It::Fwd15, It::Back15, It::Stop, It::Repeat, It::Shuffle, It::Record, It::Snapshot, It::Pip, It::Hdr, It::Zoom,
    It::RightSidebar, It::Quit, It::Settings, It::Home, It::Thumbnail, It::Artist, It::PlaylistName, It::Properties,
    It::Replay, It::Chapters, It::Favorite, It::Bookmark, It::Bookmarks, It::Playlists,
];

impl It {
    fn key(self) -> String {
        format!("{self:?}")
    }
    fn parse(s: &str) -> Option<It> {
        ALL.iter().copied().find(|i| i.key() == s)
    }
    /// Palette label (Figma wording).
    pub fn label(self) -> &'static str {
        match self {
            It::Spacer => "Spacer",
            It::Divider => "Divider",
            It::Speed => "Playback Speed",
            It::Fwd10 => "Forward 10s",
            It::Back10 => "Backward 10s",
            It::Fwd15 => "Forward 15s",
            It::Back15 => "Backward 15s",
            It::Stop => "Stop",
            It::Repeat => "Repeat",
            It::Shuffle => "Shuffle",
            It::Record => "Record",
            It::Snapshot => "Snapshot",
            It::Pip => "Picture in Picture",
            It::Hdr => "HDR",
            It::Zoom => "Zoom",
            It::RightSidebar => "Right Sidebar",
            It::Quit => "Quit Velic",
            It::Settings => "Velic Settings",
            It::Home => "Go Home",
            It::Thumbnail => "Thumbnail",
            It::Title => "File Name",
            It::Artist => "Artist Name",
            It::Folder => "Folder Name",
            It::PlaylistName => "Playlist Name",
            It::Properties => "Properties",
            It::Replay => "Replay",
            It::Chapters => "Chapters",
            It::Favorite => "Favorite",
            It::Bookmark => "Bookmark",
            It::Bookmarks => "Bookmarks",
            It::Playlists => "Playlists",
            It::More => "Menu",
            It::Sidebar => "Sidebar",
            It::Fullscreen => "Fullscreen",
            It::Prev => "Previous",
            It::Play => "Play",
            It::Next => "Next",
            It::Seek => "Seek bar",
            It::Volume => "Volume",
            It::Audio => "Audio",
            It::Subtitles => "Subtitles",
            It::PlaySettings => "Playback settings",
            It::Playlist => "Playlist",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            It::More => "more",
            It::Sidebar => "sidebar-left",
            It::Divider => "divider",
            It::Folder | It::Title | It::Artist | It::PlaylistName | It::Properties => "info",
            It::Fullscreen => "fullscreen",
            It::Prev => "previous",
            It::Play => "play",
            It::Next => "next",
            It::Seek => "playback",
            It::Volume => "volume-high",
            It::Audio => "audio",
            It::Subtitles => "subtitles",
            It::PlaySettings => "playback_settings",
            It::Playlist => "lists",
            It::Spacer => "",
            It::Speed => "speed",
            It::Fwd10 => "forward-10-sec",
            It::Back10 => "backward-10-sec",
            It::Fwd15 => "forward-15-sec",
            It::Back15 => "backward-15-sec",
            It::Stop => "stop",
            It::Repeat => "repeat-right",
            It::Shuffle => "shuffle-right",
            It::Record => "record",
            It::Snapshot => "snapshot",
            It::Pip => "PiP",
            It::Hdr => "HDR",
            It::Zoom => "zoom",
            It::RightSidebar => "sidebar-right",
            It::Quit => "quit",
            It::Settings => "settings",
            It::Home => "home",
            It::Thumbnail => "thumbnail",
            It::Replay => "replay",
            It::Chapters => "chapters",
            It::Favorite => "favorite",
            It::Bookmark => "bookmark",
            It::Bookmarks => "bookmarks",
            It::Playlists => "playlist",
        }
    }
    /// Items that may appear more than once.
    fn repeatable(self) -> bool {
        matches!(self, It::Spacer | It::Divider)
    }
    fn transport(self) -> bool {
        matches!(self, It::Prev | It::Play | It::Next | It::Back10 | It::Fwd10 | It::Back15 | It::Fwd15 | It::Stop)
    }
    fn menu(self) -> bool {
        matches!(self, It::Audio | It::Subtitles | It::PlaySettings)
    }
    fn text(self) -> bool {
        matches!(self, It::Title | It::Artist | It::PlaylistName)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    TopLeft,
    TopCenter,
    TopRight,
    Above,
    Left,
    Center,
    Right,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Layout {
    pub zones: [Vec<It>; 7],
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            zones: [
                vec![It::More, It::Sidebar, It::Divider, It::Folder],
                vec![It::Title],
                vec![It::Fullscreen],
                vec![],
                vec![It::Prev, It::Play, It::Next],
                vec![It::Seek],
                vec![It::Volume, It::Audio, It::Subtitles, It::PlaySettings, It::Playlist],
            ],
        }
    }
}

impl Layout {
    pub fn zone(&self, z: Zone) -> &Vec<It> {
        &self.zones[z as usize]
    }
    fn zone_mut(&mut self, z: Zone) -> &mut Vec<It> {
        &mut self.zones[z as usize]
    }
    pub fn contains(&self, it: It) -> bool {
        self.zones.iter().any(|z| z.contains(&it))
    }
    /// The staged layouts of the Figma customize frames 1…8.
    pub fn preset(n: usize) -> Layout {
        let mut l = Layout::default();
        if n >= 2 {
            l.zone_mut(Zone::Center).clear();
            l.zone_mut(Zone::Above).push(It::Seek);
        }
        if n >= 3 {
            l.zone_mut(Zone::Left).clear();
            *l.zone_mut(Zone::Center) = vec![It::Prev, It::Play, It::Next];
        }
        if n >= 4 {
            l.zone_mut(Zone::TopCenter).clear();
            l.zone_mut(Zone::Left).push(It::Title);
        }
        if n >= 5 {
            l.zone_mut(Zone::TopLeft).clear();
            *l.zone_mut(Zone::Left) = vec![It::More, It::Sidebar, It::Divider, It::Folder, It::Title];
        }
        if n >= 6 {
            l.zone_mut(Zone::TopRight).clear();
            l.zone_mut(Zone::Right).push(It::Fullscreen);
        }
        if n >= 7 {
            l.zone_mut(Zone::Left).push(It::Favorite);
        }
        l
    }
    fn to_text(&self) -> String {
        let names = ["top_left", "top_center", "top_right", "above", "left", "center", "right"];
        let mut s = String::new();
        for (i, z) in self.zones.iter().enumerate() {
            s.push_str(names[i]);
            s.push('=');
            s.push_str(&z.iter().map(|it| it.key()).collect::<Vec<_>>().join(","));
            s.push('\n');
        }
        s
    }
    fn from_text(t: &str) -> Option<Layout> {
        let names = ["top_left", "top_center", "top_right", "above", "left", "center", "right"];
        let mut l = Layout { zones: Default::default() };
        let mut seen = 0;
        for line in t.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let Some(i) = names.iter().position(|n| *n == k.trim()) else { continue };
            l.zones[i] = v.split(',').filter_map(|s| It::parse(s.trim())).collect();
            seen += 1;
        }
        (seen == 7 && l.contains(It::Play)).then_some(l)
    }
    /// Moves `it` (from `from`, if it was on a bar) to `zone` at `index`.
    fn place(&mut self, it: It, from: Option<(Zone, usize)>, zone: Zone, mut index: usize) {
        // the seek bar lives on its own row or alone in the centre
        if it == It::Seek && !matches!(zone, Zone::Above | Zone::Center) {
            return;
        }
        if it != It::Seek && zone == Zone::Above {
            return;
        }
        if from.is_none() && !it.repeatable() && self.contains(it) {
            return;
        }
        if let Some((fz, fi)) = from {
            if fz == zone && fi < index {
                index -= 1;
            }
            self.zone_mut(fz).remove(fi);
        }
        if zone == Zone::Center && it == It::Seek {
            // centre items move out to the left zone
            let rest: Vec<It> = self.zone_mut(Zone::Center).drain(..).collect();
            self.zone_mut(Zone::Left).extend(rest);
            self.zone_mut(Zone::Center).push(It::Seek);
            return;
        }
        if zone == Zone::Center && self.zone(Zone::Center).contains(&It::Seek) {
            self.zone_mut(Zone::Center).clear();
            self.zone_mut(Zone::Above).push(It::Seek);
            index = 0;
        }
        let z = self.zone_mut(zone);
        let index = index.min(z.len());
        z.insert(index, it);
    }
    fn remove(&mut self, from: (Zone, usize)) {
        let it = self.zone(from.0)[from.1];
        // play/pause and the seek bar always stay
        if matches!(it, It::Play | It::Seek) {
            return;
        }
        self.zone_mut(from.0).remove(from.1);
    }
}

pub fn layout_file() -> Option<std::path::PathBuf> {
    super::onboarding::store_dir().map(|d| d.join("layout.txt"))
}

pub fn load_layout() -> Layout {
    layout_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|t| Layout::from_text(&t))
        .unwrap_or_default()
}

/// Customize mode: the draft and the drag in progress.
pub struct CustState {
    pub draft: Layout,
    pub saved: Layout,
    drag: Option<(It, Option<(Zone, usize)>)>,
    /// Item rects drawn this frame, for drop targeting.
    rects: Vec<(Zone, usize, Rect)>,
    top: Rect,
    bottom: Rect,
    dialog: Rect,
}

impl CustState {
    pub fn start_drag(&mut self, it: It, from: Option<(Zone, usize)>) {
        self.drag = Some((it, from));
    }
    pub fn new(saved: Layout, draft: Layout) -> Self {
        Self { draft, saved, drag: None, rects: Vec::new(), top: Rect::NOTHING, bottom: Rect::NOTHING, dialog: Rect::NOTHING }
    }
}

/// A 1-pt #6b6b6b dashed outline (4 on / 4 off) on the pixel grid.
pub fn dashed(ui: &Ui, r: Rect) {
    let r = Rect::from_min_max(pos2(r.left().round() + 0.5, r.top().round() + 0.5), pos2(r.right().round() - 0.5, r.bottom().round() - 0.5));
    ui.painter().extend(egui::Shape::dashed_line(
        &[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()],
        Stroke::new(1.0_f32, DASH),
        4.0,
        4.0,
    ));
}

impl VelicApp {
    /// The layout in effect (the draft while customizing).
    pub(super) fn bar_layout(&self) -> Layout {
        match &self.ui.cust {
            Some(c) => c.draft.clone(),
            None => self.ui.layout.clone(),
        }
    }

    pub(super) fn customizing(&self) -> bool {
        self.ui.cust.is_some()
    }

    pub(super) fn open_customize(&mut self) {
        self.ui.in_player = true;
        self.ui.player_panel = false;
        self.ui.cust = Some(CustState::new(self.ui.layout.clone(), self.ui.layout.clone()));
    }

    /// Height of the Controls bar: one 54-pt row, two when the seek bar has
    /// its own row.
    pub(super) fn controls_height(&self) -> f32 {
        if self.bar_layout().zone(Zone::Above).is_empty() {
            ROW_H
        } else {
            ROW_H * 2.0
        }
    }

    // ----------------------------------------------------------------- sizes

    fn item_size(&self, ui: &Ui, it: It) -> Vec2 {
        match it {
            It::More | It::Sidebar => vec2(28.0, 28.0),
            It::Divider => vec2(24.0, 28.0),
            It::Folder => vec2(28.0 + 4.0 + d::text_width(ui, &self.player_folder_label_pub(), regular(14.0)) + 4.0, 28.0),
            It::Title | It::Artist | It::PlaylistName => vec2(d::text_width(ui, &self.item_text(it), regular(14.0)) + 12.0, 25.0),
            It::Prev | It::Next | It::Back10 | It::Fwd10 | It::Back15 | It::Fwd15 | It::Stop => vec2(30.0, 28.0),
            It::Play => vec2(54.0, 32.0),
            It::Seek => vec2(0.0, 36.0),
            It::Volume => vec2(130.0, 36.0),
            It::Favorite => vec2(36.0, 28.0),
            It::Spacer => vec2(24.0, 32.0),
            It::Thumbnail => vec2(32.0, 32.0),
            _ => vec2(30.0, 32.0),
        }
    }

    fn gap(a: It, b: It) -> f32 {
        if a.transport() && b.transport() {
            8.0
        } else if a.menu() && b.menu() {
            12.0
        } else if a == It::More && b == It::Sidebar {
            10.0
        } else if a == It::Divider || b == It::Divider {
            0.0
        } else if a.text() && b == It::Favorite {
            0.0
        } else if b.text() {
            18.0
        } else if matches!(b, It::Playlist | It::Fullscreen) {
            20.0
        } else {
            15.0
        }
    }

    fn item_text(&self, it: It) -> String {
        let cur = self.current.and_then(|i| self.playlist.get(i));
        match it {
            It::Title => match cur {
                Some(c) => c.title.replace('_', " "),
                None => "Velic".into(),
            },
            It::Artist => cur.map(|c| if c.artist.is_empty() { super::views::artist_of(&c.path) } else { c.artist.clone() }).unwrap_or_default(),
            It::PlaylistName => self.player_folder_label_pub(),
            _ => String::new(),
        }
    }

    /// Narrowest a floating Controls bar can be without items overlapping.
    pub(super) fn bar_min_width(&self, ui: &Ui) -> f32 {
        let lay = self.bar_layout();
        let row: f32 = [Zone::Left, Zone::Center, Zone::Right].iter().map(|z| self.row_width(ui, lay.zone(*z))).sum();
        // the seek bar has no width of its own; music adds two buttons
        row + if lay.zone(Zone::Center).contains(&It::Seek) { 420.0 } else { 160.0 }
    }

    fn row_width(&self, ui: &Ui, items: &[It]) -> f32 {
        let mut w = 0.0;
        for (i, it) in items.iter().enumerate() {
            if i > 0 {
                w += Self::gap(items[i - 1], *it);
            }
            w += self.item_size(ui, *it).x;
        }
        w
    }

    /// Lays a zone out from `x` (left to right), drawing every item; returns
    /// the right edge.
    fn draw_zone(&mut self, ui: &mut Ui, zone: Zone, items: &[It], x: f32, cy: f32, editing: bool, out: &mut Vec<(Zone, usize, Rect)>) -> f32 {
        let mut x = x;
        for (i, it) in items.iter().enumerate() {
            if i > 0 {
                x += Self::gap(items[i - 1], *it);
            }
            let s = self.item_size(ui, *it);
            let r = Rect::from_min_size(pos2(x, cy - s.y / 2.0), s);
            self.draw_item(ui, *it, r, editing, (zone, i));
            out.push((zone, i, r));
            x += s.x;
        }
        x
    }

    // ------------------------------------------------------------- top bar

    /// Items after the logo and before the window buttons.
    pub(super) fn draw_top_items(&mut self, ui: &mut Ui, rect: Rect) {
        let lay = self.bar_layout();
        let editing = self.customizing();
        let cy = rect.center().y;
        let mut rects = Vec::new();
        // in the library only the app menu shows up here
        let filter = |its: &[It], in_player: bool| -> Vec<It> {
            its.iter().copied().filter(|it| in_player || matches!(it, It::More | It::Title | It::Fullscreen | It::Settings | It::Quit | It::Home)).collect()
        };
        let tl = filter(lay.zone(Zone::TopLeft), self.ui.in_player);
        self.draw_zone(ui, Zone::TopLeft, &tl, rect.left() + 51.0, cy, editing, &mut rects);
        let tc = filter(lay.zone(Zone::TopCenter), self.ui.in_player);
        let w = self.row_width(ui, &tc);
        self.draw_zone(ui, Zone::TopCenter, &tc, rect.center().x - w / 2.0, cy, editing, &mut rects);
        // top-right items sit left of minimize / maximize / close; a
        // fullscreen item joins the window buttons
        let tr: Vec<It> = filter(lay.zone(Zone::TopRight), self.ui.in_player).into_iter().filter(|it| *it != It::Fullscreen).collect();
        let fs = lay.zone(Zone::TopRight).contains(&It::Fullscreen);
        let buttons = if self.floating() { 1.0 } else { 3.0 } + if fs { 1.0 } else { 0.0 };
        let w = self.row_width(ui, &tr);
        self.draw_zone(ui, Zone::TopRight, &tr, rect.right() - 6.0 - buttons * 36.0 - 15.0 - w, cy, editing, &mut rects);
        if fs {
            let idx = lay.zone(Zone::TopRight).iter().position(|i| *i == It::Fullscreen).unwrap_or(0);
            let r = Rect::from_center_size(pos2(rect.right() - 6.0 - 18.0 - 36.0, cy), vec2(36.0, 28.0));
            rects.push((Zone::TopRight, idx, r));
        }
        if let Some(c) = &mut self.ui.cust {
            c.top = rect;
            c.rects.retain(|(z, _, _)| !matches!(z, Zone::TopLeft | Zone::TopCenter | Zone::TopRight));
            c.rects.extend(rects);
        }
    }

    // ---------------------------------------------------------- controls bar

    pub(super) fn draw_bar_rows(&mut self, ui: &mut Ui, rect: Rect) {
        let lay = self.bar_layout();
        let editing = self.customizing();
        // right-click on an empty part of the bar. Registered before the buttons:
        // egui gives a click to the widget registered last, so a background
        // sensor added after them would take every click meant for the buttons.
        let bg = ui.interact(rect, ui.id().with("bar-bg"), Sense::click());
        bg.context_menu(|ui| {
            let _theme = d::glass(false);
            if d::menu_row(ui, "Customize Player\u{2026}", false, "").clicked() {
                self.open_customize();
                ui.close_menu();
            }
        });
        let p = ui.painter().clone();
        let two = !lay.zone(Zone::Above).is_empty();
        let mut rects = Vec::new();
        let row = if two {
            let above = Rect::from_min_size(rect.min, vec2(rect.width(), ROW_H));
            p.hline(above.x_range(), above.top() + 0.5, Stroke::new(1.0_f32, d::LINE()));
            let seek = Rect::from_min_max(pos2(above.left() + 20.0, above.center().y - 18.0), pos2(above.right() - 20.0, above.center().y + 18.0));
            self.draw_item(ui, It::Seek, seek, editing, (Zone::Above, 0));
            rects.push((Zone::Above, 0, seek));
            Rect::from_min_max(pos2(rect.left(), above.bottom()), rect.max)
        } else {
            rect
        };
        p.hline(row.x_range(), row.top() + 0.5, Stroke::new(1.0_f32, d::LINE()));
        let cy = row.center().y;
        let is_music = self.current_is_audio();
        // music adds ±15 s around play/pause, as in the music player frame
        let expand = |v: &[It]| -> Vec<It> {
            if !is_music || v.contains(&It::Back15) || v.contains(&It::Fwd15) {
                return v.to_vec();
            }
            let mut out = Vec::new();
            for it in v {
                if *it == It::Play {
                    out.extend([It::Back15, It::Play, It::Fwd15]);
                } else {
                    out.push(*it);
                }
            }
            out
        };
        let left = expand(lay.zone(Zone::Left));
        let center = expand(lay.zone(Zone::Center));
        let right = expand(lay.zone(Zone::Right));
        let pad_l = if matches!(left.first(), Some(It::More | It::Sidebar)) { 21.0 } else { 20.0 };
        let lx = row.left() + pad_l;
        let le = self.draw_zone(ui, Zone::Left, &left, lx, cy, editing, &mut rects);
        let rw = self.row_width(ui, &right);
        let rs = row.right() - 20.0 - rw;
        self.draw_zone(ui, Zone::Right, &right, rs, cy, editing, &mut rects);
        let gap_box = |ui: &Ui, a: f32, b: f32| {
            if editing && b - a > 16.0 {
                dashed(ui, Rect::from_min_max(pos2(a + 8.0, cy - 18.0), pos2(b - 8.0, cy + 18.0)));
            }
        };
        if center == [It::Seek] {
            let a = if left.is_empty() { row.left() + 20.0 } else { le + 20.0 };
            let b = if right.is_empty() { row.right() - 20.0 } else { rs - 15.0 };
            let r = Rect::from_min_max(pos2(a, cy - 18.0), pos2(b, cy + 18.0));
            self.draw_item(ui, It::Seek, r, editing, (Zone::Center, 0));
            rects.push((Zone::Center, 0, r));
        } else if center.is_empty() {
            gap_box(ui, if left.is_empty() { row.left() + 12.0 } else { le }, if right.is_empty() { row.right() - 12.0 } else { rs });
        } else {
            let cw = self.row_width(ui, &center);
            let cx = row.center().x - cw / 2.0;
            gap_box(ui, if left.is_empty() { row.left() + 12.0 } else { le }, cx);
            let ce = self.draw_zone(ui, Zone::Center, &center, cx, cy, editing, &mut rects);
            gap_box(ui, ce, if right.is_empty() { row.right() - 12.0 } else { rs });
        }
        if let Some(c) = &mut self.ui.cust {
            c.bottom = rect;
            c.rects.retain(|(z, _, _)| matches!(z, Zone::TopLeft | Zone::TopCenter | Zone::TopRight));
            c.rects.extend(rects);
        }
    }

    /// Draws one item in `r`; while customizing it is a drag handle instead.
    fn draw_item(&mut self, ui: &mut Ui, it: It, r: Rect, editing: bool, at: (Zone, usize)) {
        let id = ui.id().with(("bar-item", at.0 as u8, at.1));
        if editing {
            let dragging_this = self.ui.cust.as_ref().and_then(|c| c.drag).is_some_and(|(_, f)| f == Some(at));
            if !dragging_this {
                self.paint_item(ui, it, r, true);
            }
            // the divider is drawn without a box (Figma)
            if it != It::Divider || dragging_this {
                dashed(ui, r);
            }
            let resp = ui.interact(r, id, Sense::drag());
            if resp.drag_started() {
                if let Some(c) = &mut self.ui.cust {
                    c.drag = Some((it, Some(at)));
                }
            }
            return;
        }
        self.item_ui(ui, it, r, id);
    }

    /// The look of an item without behaviour (customize mode and the drag ghost).
    fn paint_item(&self, ui: &Ui, it: It, r: Rect, editing: bool) {
        let p = ui.painter();
        let cy = r.center().y;
        match it {
            It::Play => {
                let b = if editing { r.shrink2(vec2(3.0, 2.0)) } else { Rect::from_center_size(r.center(), vec2(54.0, 28.0)) };
                p.rect_filled(b, CornerRadius::same(6), accent_raw());
                d::icon(ui, b, if self.playing { "pause" } else { "play" }, 24.0, Color32::from_rgb(0x16, 0x16, 0x16));
            }
            It::Seek => {
                let cur = Rect::from_min_size(pos2(r.left(), cy - 14.0), vec2(76.0, 28.0));
                let dur = Rect::from_min_size(pos2(r.right() - 76.0, cy - 14.0), vec2(76.0, 28.0));
                let f = |s: u64| format!("{:02}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60);
                p.text(cur.center(), Align2::CENTER_CENTER, crate::i18n::trs(f(self.position.as_secs())), regular(15.0), FG_A2());
                p.text(dur.center(), Align2::CENTER_CENTER, crate::i18n::trs(f(self.duration.unwrap_or_default().as_secs())), regular(15.0), FG_A2());
                let bar = Rect::from_min_max(pos2(cur.right() + 8.0, cy - 14.0), pos2(dur.left() - 8.0, cy + 14.0));
                if bar.width() > 10.0 {
                    p.rect_filled(bar, CornerRadius::same(6), BG_B2());
                    let total = self.duration.unwrap_or_default().as_secs_f32();
                    let frac = if total > 0.0 { self.position.as_secs_f32() / total } else { 0.0 };
                    let inner = bar.shrink(2.0);
                    let x = inner.left() + (inner.width() * frac).max(8.0);
                    p.rect_filled(Rect::from_min_max(inner.min, pos2(x, inner.bottom())), CornerRadius::same(4), accent_bg());
                    p.rect_filled(Rect::from_min_max(pos2(x - 8.0, inner.top()), pos2(x, inner.bottom())), CornerRadius::same(4), accent());
                }
            }
            It::Volume => {
                d::icon(ui, Rect::from_min_size(pos2(r.left() + 5.0, cy - 12.0), Vec2::splat(24.0)), "volume-high", 24.0, FG_A2());
                let wedge = Rect::from_min_size(pos2(r.left() + 37.0, cy - 14.0), vec2(88.0, 28.0));
                let max = self.max_volume.max(0.01);
                let frac = if self.muted { 0.0 } else { (self.volume / max).clamp(0.0, 1.0) };
                d::paint_volume_wedge(ui, wedge, frac);
            }
            It::Spacer => {}
            It::Folder => {
                d::icon(ui, Rect::from_min_size(pos2(r.left() + 2.0, cy - 12.0), Vec2::splat(24.0)), "folder", 24.0, FG_A2());
                p.text(pos2(r.left() + 32.0, cy), Align2::LEFT_CENTER, crate::i18n::trs(self.player_folder_label_pub()), regular(14.0), FG_A2());
            }
            It::Title | It::Artist | It::PlaylistName => {
                p.text(pos2(r.left() + 6.0, cy), Align2::LEFT_CENTER, crate::i18n::trs(self.item_text(it)), regular(14.0), FG_A2());
            }
            It::Thumbnail => {
                let t = Rect::from_center_size(r.center(), vec2(24.0, 24.0));
                p.rect_filled(t, CornerRadius::same(2), d::WELL());
                let path = self.current.and_then(|i| self.playlist.get(i)).map(|c| c.path.clone());
                if let Some(super::views::Thumb::Ready(tex)) = path.as_ref().and_then(|p| self.ui.thumbs.get(p)) {
                    d::paint_texture_rounded(ui, t, tex, 2, true);
                }
            }
            It::Favorite => {
                let fav = self.current.and_then(|i| self.playlist.get(i)).is_some_and(|c| self.ui.favorites.contains(&c.path));
                d::icon(ui, Rect::from_center_size(r.center(), Vec2::splat(24.0)), if fav { "favorite-active" } else { "favorite" }, 24.0, FG_A2());
            }
            It::Fullscreen => {
                d::icon(ui, Rect::from_center_size(r.center(), Vec2::splat(24.0)), if self.fullscreen { "fullscreen-active" } else { "fullscreen" }, 24.0, FG_A2());
            }
            _ => d::icon(ui, Rect::from_center_size(r.center(), Vec2::splat(24.0)), it.icon(), 24.0, FG_A2()),
        }
    }

    /// An item with its behaviour.
    fn item_ui(&mut self, ui: &mut Ui, it: It, r: Rect, id: egui::Id) {
        let has = self.has_media();
        match it {
            It::Play => {
                let pr = Rect::from_center_size(r.center(), vec2(54.0, 28.0));
                let presp = ui.interact(pr, id, Sense::click());
                let bg = if presp.is_pointer_button_down_on() { accent_dim() } else if presp.hovered() { d::lerp(accent_raw(), Color32::WHITE, 0.1) } else { accent_raw() };
                ui.painter().rect_filled(pr, CornerRadius::same(6), bg);
                d::icon(ui, pr, if self.playing { "pause" } else { "play" }, 24.0, Color32::from_rgb(0x16, 0x16, 0x16));
                if presp.on_hover_text(crate::i18n::trs("Play / Pause")).clicked() {
                    if !has && !self.playlist.is_empty() {
                        self.open_item(0);
                    } else {
                        self.toggle_play();
                    }
                }
            }
            It::Seek => self.seek_ui(ui, r),
            It::Volume => {
                let cy = r.center().y;
                let wedge = Rect::from_min_size(pos2(r.left() + 37.0, cy - 14.0), vec2(88.0, 28.0));
                let max = self.max_volume.max(0.01);
                let frac = if self.muted { 0.0 } else { self.volume / max };
                if let Some(f) = d::volume_wedge(ui, wedge, frac) {
                    if self.muted {
                        self.toggle_mute();
                    }
                    self.set_volume(f * max);
                }
                let pct = (self.effective_volume() * 100.0).round();
                ui.interact(wedge, id.with("w"), Sense::hover()).on_hover_text(crate::i18n::trs(format!("Volume: {pct} %")));
                let vi = Rect::from_min_size(pos2(r.left() + 5.0, cy - 14.0), vec2(24.0, 28.0));
                let vol_icon = if self.muted || self.volume <= 0.001 {
                    "close-none"
                } else if frac < 0.34 {
                    "close-low"
                } else if frac < 0.67 {
                    "close-medium"
                } else {
                    "volume-high"
                };
                let vresp = ui.interact(vi, id, Sense::click());
                d::icon(ui, vi, vol_icon, 24.0, if vresp.hovered() { FG_1() } else { FG_A2() });
                if vresp.on_hover_text(crate::i18n::trs("Mute")).clicked() {
                    self.toggle_mute();
                }
            }
            It::Spacer => {}
            It::Divider => d::icon(ui, Rect::from_center_size(r.center(), Vec2::splat(24.0)), "divider", 24.0, FG_A2()),
            It::Thumbnail => self.paint_item(ui, it, r, false),
            It::More => {
                let resp = d::icon_at(ui, r, id, "more", "Menu");
                self.main_menu(ui, &resp, "item-more-menu");
            }
            It::Sidebar => {
                let name = if self.ui.player_panel { "sidebar-active" } else { "sidebar-left" };
                let resp = ui.interact(r, id, Sense::click());
                d::paint_icon_button(ui, r, &resp, name, self.ui.player_panel);
                if resp.on_hover_text(crate::i18n::trs("Show / hide the sidebar")).clicked() {
                    self.ui.player_panel = !self.ui.player_panel;
                }
            }
            It::Folder => {
                let resp = ui.interact(r, id, Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(6), BG_A1());
                }
                let c = if resp.hovered() { FG_1() } else { FG_A2() };
                d::icon(ui, Rect::from_min_size(pos2(r.left() + 2.0, r.center().y - 12.0), Vec2::splat(24.0)), "folder", 24.0, c);
                ui.painter().text(pos2(r.left() + 32.0, r.center().y), Align2::LEFT_CENTER, crate::i18n::trs(self.player_folder_label_pub()), regular(14.0), c);
                if resp.on_hover_text(crate::i18n::trs("Back to the library")).clicked() {
                    self.ui.in_player = false;
                }
            }
            It::Title | It::Artist | It::PlaylistName => self.paint_item(ui, it, r, false),
            It::PlaySettings => {
                let resp = ui.interact(r, id, Sense::click());
                d::paint_icon_button(ui, r, &resp, if self.ui.side.open { "playback_settings-active" } else { "playback_settings" }, self.ui.side.open);
                if resp.on_hover_text(crate::i18n::trs("Player settings")).clicked() {
                    self.ui.side.open = !self.ui.side.open;
                }
            }
            It::Audio | It::Subtitles | It::Speed | It::Zoom | It::Chapters | It::Bookmarks => {
                let pid = id.with("popup");
                let open = ui.memory(|m| m.is_popup_open(pid));
                let resp = ui.interact(r, id, Sense::click());
                d::paint_icon_button(ui, r, &resp, it.icon(), open);
                let resp = resp.on_hover_text(crate::i18n::trs(it.label()));
                if resp.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(pid));
                }
                egui::popup::popup_above_or_below_widget(ui, pid, &resp, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                    let _theme = d::glass(false);
                    ui.set_min_width(257.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    match it {
                        It::Audio => self.audio_popup(ui),
                        It::Subtitles => self.subs_popup(ui),
                        It::Bookmarks => self.bookmarks_menu(ui),
                        It::Chapters => self.chapters_menu(ui),
                        It::Speed => {
                            for rate in [0.25_f32, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0] {
                                if d::menu_item(ui, None, &format!("{rate}\u{00d7}"), (self.rate - rate).abs() < 0.01).clicked() {
                                    self.set_rate(rate);
                                    ui.memory_mut(|m| m.close_popup());
                                }
                            }
                        }
                        It::Zoom => self.zoom_popup(ui),
                        _ => {}
                    }
                });
            }
            _ => {
                let (name, active) = match it {
                    It::Fullscreen => (if self.fullscreen { "fullscreen-active" } else { "fullscreen" }, false),
                    It::Favorite => {
                        let fav = self.current.and_then(|i| self.playlist.get(i)).is_some_and(|c| self.ui.favorites.contains(&c.path));
                        (if fav { "favorite-active" } else { "favorite" }, fav)
                    }
                    It::Repeat => ("repeat-right", self.repeat != RepeatMode::Off),
                    It::Shuffle => ("shuffle-right", self.shuffle),
                    It::RightSidebar => ("sidebar-right", self.ui.player_panel),
                    It::Record => (if self.is_recording() { "record-active" } else { "record" }, self.is_recording()),
                    It::Hdr => ("HDR", self.ui.side.st.hdr != 1 && self.ui.side.st.hdr != 0),
                    _ => (it.icon(), false),
                };
                let resp = ui.interact(r, id, Sense::click());
                d::paint_icon_button(ui, r, &resp, name, active);
                if active && matches!(it, It::Repeat | It::Shuffle) {
                    d::icon(ui, Rect::from_center_size(r.center(), Vec2::splat(24.0)), name, 24.0, accent());
                }
                if resp.on_hover_text(crate::i18n::trs(it.label())).clicked() {
                    self.run_item(ui.ctx(), it);
                }
            }
        }
    }

    fn run_item(&mut self, ctx: &egui::Context, it: It) {
        match it {
            It::Prev => {
                if self.has_media() {
                    self.go_previous();
                }
            }
            It::Next => {
                if self.has_media() {
                    if let Some(n) = self.next_index(self.repeat != RepeatMode::Off) {
                        self.play_index(n);
                    }
                }
            }
            It::Back10 => self.seek_rel(-10.0),
            It::Fwd10 => self.seek_rel(10.0),
            It::Back15 => self.seek_rel(-15.0),
            It::Fwd15 => self.seek_rel(15.0),
            It::Stop => self.stop_playback(false),
            It::Replay => self.seek_to(std::time::Duration::ZERO),
            It::Repeat => {
                self.repeat = match self.repeat {
                    RepeatMode::Off => RepeatMode::All,
                    RepeatMode::All => RepeatMode::One,
                    RepeatMode::One => RepeatMode::Off,
                }
            }
            It::Shuffle => self.shuffle = !self.shuffle,
            It::Record => self.toggle_record(),
            It::Hdr => {
                // cycles Auto → Off → tone-mapped, same as the sidebar's HDR row
                let st = &mut self.ui.side.st;
                st.hdr = if st.hdr == 1 { 2 } else { 1 };
                let msg = if st.hdr == 1 { "HDR tone mapping off" } else { "HDR tone mapping on" };
                self.refresh_video_preview();
                self.osd(msg);
            }
            It::Bookmark => self.add_bookmark(),
            It::Snapshot => self.snapshot(),
            It::Pip => {
                // a floating picture over other apps; sound-only media use the mini player
                if self.preview.is_some() && !self.current_is_audio() {
                    self.ui.sys.pip = !self.ui.sys.pip;
                } else {
                    self.ui.in_player = false;
                }
            }
            It::RightSidebar | It::Playlists => {
                self.ui.player_panel = !self.ui.player_panel;
                self.ui.loc.page = super::views::Page::Playlists;
            }
            It::Playlist => {
                if self.ui.in_player {
                    self.ui.player_panel = !self.ui.player_panel;
                } else {
                    self.ui.in_player = true;
                    self.ui.player_panel = true;
                }
                self.ui.loc.page = super::views::Page::Playlists;
            }
            It::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            It::Settings => self.show_prefs = true,
            It::Home => self.ui.in_player = false,
            It::Properties => self.show_media_info = true,
            It::Fullscreen => self.toggle_fullscreen(ctx),
            It::Favorite => {
                if let Some(p) = self.current.and_then(|i| self.playlist.get(i)).map(|c| c.path.clone()) {
                    if !self.ui.favorites.remove(&p) {
                        self.ui.favorites.insert(p);
                    }
                }
            }
            _ => {}
        }
    }

    /// time | seek bar | duration
    fn seek_ui(&mut self, ui: &mut Ui, r: Rect) {
        let has = self.has_media();
        let cy = r.center().y;
        let dur = self.duration.unwrap_or_default();
        let cur_r = Rect::from_min_size(pos2(r.left(), cy - 14.0), vec2(76.0, 28.0));
        let dur_r = Rect::from_min_size(pos2(r.right() - 76.0, cy - 14.0), vec2(76.0, 28.0));
        let seek_r = Rect::from_min_max(pos2(cur_r.right() + 8.0, cy - 14.0), pos2(dur_r.left() - 8.0, cy + 14.0));
        let fmt = |d: std::time::Duration| {
            let s = d.as_secs();
            format!("{:02}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
        };
        let cur_text = if has { fmt(self.position) } else { "--:--:--".into() };
        ui.painter().text(cur_r.center(), Align2::CENTER_CENTER, crate::i18n::trs(cur_text), regular(15.0), FG_A2());
        let dresp = ui.interact(dur_r, ui.id().with("ctl-duration"), Sense::click());
        if dresp.hovered() {
            ui.painter().rect_filled(dur_r, CornerRadius::same(6), BG_A1());
        }
        let dur_text = if !has {
            "--:--:--".to_string()
        } else if self.ui.show_remaining {
            format!("-{}", fmt(dur.saturating_sub(self.position)))
        } else {
            fmt(dur)
        };
        ui.painter().text(dur_r.center(), Align2::CENTER_CENTER, crate::i18n::trs(dur_text), regular(15.0), FG_A2());
        if dresp.on_hover_text(crate::i18n::trs("Show elapsed / remaining")).clicked() {
            self.ui.show_remaining = !self.ui.show_remaining;
        }
        let total = dur.as_secs_f32();
        let f = if total > 0.0 { self.position.as_secs_f32() / total } else { 0.0 };
        if let Some(h) = ui.ctx().pointer_hover_pos().filter(|p| seek_r.contains(*p)) {
            if has && self.ui.cust.is_none() {
                self.seek_thumbnail(ui, seek_r, h.x, total);
            }
        }
        let new_f = if self.current_is_audio() || self.ui.side.st.waveform {
            let seed = self.current.and_then(|i| self.playlist.get(i)).map(|it| super::views::hash_path_pub(&it.path)).unwrap_or(7);
            let cur = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.path.clone());
            let peaks = self.ui.rt.waveform.as_ref().filter(|(p, _)| Some(p) == cur.as_ref()).map(|(_, v)| v.clone());
            d::waveform_bar(ui, seek_r, f, seed, has && total > 0.0, peaks.as_deref())
        } else {
            d::seek_bar(ui, seek_r, f, has && total > 0.0, "main")
        };
        if let Some(nf) = new_f {
            // quick jumps while dragging, the exact place on release
            let held = ui.input(|i| i.pointer.primary_down());
            self.seek_with(std::time::Duration::from_secs_f32(total * nf), !held);
            self.ui.rt.scrub = held.then_some(total * nf);
        } else if let Some(at) = self.ui.rt.scrub.filter(|_| !ui.input(|i| i.pointer.primary_down())) {
            self.ui.rt.scrub = None;
            self.seek_to(std::time::Duration::from_secs_f32(at));
        }
    }

    // ------------------------------------------------------------- dialog

    /// The Customize Player palette and the drag-and-drop between it and the bars.
    pub(super) fn draw_customize(&mut self, ctx: &egui::Context) {
        let Some(mut c) = self.ui.cust.take() else { return };
        let screen = ctx.screen_rect();
        let w = 1048.0_f32.min(screen.width() - 40.0);
        let galley_h = |ui: &Ui, s: &str| ui.fonts(|f| f.layout(crate::i18n::trs(s.to_string()), regular(14.0), FG_A2(), 200.0).size().y);
        let mut close = false;
        let mut save = false;
        egui::Area::new(egui::Id::new("dlg-customize")).fixed_pos(screen.min).order(egui::Order::Foreground).show(ctx, |ui| {
            // grid rows: 32 icon + 16 + label, rows 38 apart
            let cols = 9;
            // one-off items already in the player leave the palette (Figma frame 7)
            let pal: Vec<It> = PALETTE.iter().copied().filter(|it| matches!(it, It::Spacer | It::Divider | It::Title | It::Folder) || !c.draft.contains(*it)).collect();
            let mut row_h = Vec::new();
            for chunk in pal.chunks(cols) {
                row_h.push(chunk.iter().map(|it| palette_box(*it).y + 16.0 + galley_h(ui, palette_label(*it))).fold(0.0, f32::max));
            }
            let grid_h: f32 = row_h.iter().sum::<f32>() + 38.0 * (row_h.len() as f32 - 1.0) + 68.0;
            let h = 94.0 + grid_h + 72.0;
            let frame = Rect::from_center_size(pos2(screen.center().x, screen.center().y - 24.0), vec2(w, h));
            c.dialog = frame;
            let p = ui.painter().clone();
            ui.interact(frame, ui.id().with("cust-frame"), Sense::click());
            p.add(egui::epaint::Shadow { offset: [0, 8], blur: 15, spread: 0, color: Color32::from_black_alpha(117) }.as_shape(frame, CornerRadius::same(14)));
            p.rect_filled(frame, CornerRadius::same(14), crate::design::alpha(crate::design::PANEL(), 242));
            let head = Rect::from_min_size(frame.min, vec2(frame.width(), 94.0));
            p.rect_filled(head, CornerRadius { nw: 14, ne: 14, sw: 0, se: 0 }, d::POPUP());
            p.text(pos2(frame.left() + 19.0, frame.top() + 25.0), Align2::LEFT_CENTER, crate::i18n::trs("Customize Player"), regular(14.0), FG_A2());
            p.text(
                pos2(frame.left() + 19.0, frame.top() + 9.0 + 32.0 + 12.0 + 16.0),
                Align2::LEFT_CENTER,
                crate::i18n::trs("Drag items around and out of the box below to re-order them. Drag items into the box to remove them from the player."),
                regular(14.0),
                FG_A3(),
            );
            let close_r = Rect::from_min_size(pos2(frame.right() - 9.0 - 32.0, frame.top() + 9.0), vec2(32.0, 32.0));
            let cl = ui.interact(close_r, ui.id().with("cust-close"), Sense::click());
            if cl.hovered() {
                p.rect_filled(close_r, CornerRadius::same(4), BG_A1());
            }
            d::icon(ui, Rect::from_center_size(close_r.center(), Vec2::splat(24.0)), "close", 24.0, if cl.hovered() { FG_1() } else { FG_A2() });
            close |= cl.clicked();
            // palette grid
            let mut y = head.bottom() + 34.0;
            for (ri, chunk) in pal.chunks(cols).enumerate() {
                for (ci, it) in chunk.iter().enumerate() {
                    let x = frame.left() + 34.0 + ci as f32 * (86.0 + 24.0);
                    let s = palette_box(*it);
                    let ir = Rect::from_min_size(pos2(x + 43.0 - s.x / 2.0, y), s);
                    match it {
                        It::Thumbnail => {
                            let t = Rect::from_center_size(ir.center(), vec2(24.0, 24.0));
                            p.rect_filled(t, CornerRadius::same(2), d::WELL());
                        }
                        It::Spacer => {}
                        _ => d::icon(ui, Rect::from_center_size(ir.center(), Vec2::splat(24.0)), it.icon(), 24.0, FG_A2()),
                    }
                    dashed(ui, ir);
                    let gal = ui.fonts(|f| f.layout(crate::i18n::trs(palette_label(*it).to_string()), regular(14.0), FG_A2(), 200.0));
                    let gw = gal.size().x;
                    // centre each line of the label
                    let ly = y + s.y + 16.0 + if s.y < 30.0 { 3.0 } else { 4.0 };
                    for row in &gal.rows {
                        let rw = row.rect.width();
                        let _ = gw;
                        let text: String = row.glyphs.iter().map(|g| g.chr).collect();
                        p.text(pos2(x + 43.0 - rw / 2.0, ly + row.rect.top()), Align2::LEFT_TOP, crate::i18n::trs(text.trim_end()), regular(14.0), FG_A2());
                    }
                    let cell = Rect::from_min_size(pos2(x, y), vec2(86.0, row_h[ri]));
                    let resp = ui.interact(cell, ui.id().with(("cust-pal", *it as u8)), Sense::drag());
                    if resp.drag_started() {
                        c.drag = Some((*it, None));
                    }
                }
                y += row_h[ri] + 38.0;
            }
            // footer
            let footer = Rect::from_min_max(pos2(frame.left(), frame.bottom() - 72.0), frame.max);
            let cancel_r = Rect::from_min_size(footer.min + vec2(20.0, 20.0), vec2(100.0, 32.0));
            let save_r = Rect::from_min_size(pos2(footer.right() - 120.0, footer.top() + 20.0), vec2(100.0, 32.0));
            let dirty = c.draft != c.saved;
            let cr = ui.interact(cancel_r, ui.id().with("cust-cancel"), Sense::click());
            let sr = ui.interact(save_r, ui.id().with("cust-save"), if dirty { Sense::click() } else { Sense::hover() });
            p.rect_filled(cancel_r, CornerRadius::same(6), if cr.hovered() { BG_A1() } else { d::BUTTON() });
            p.text(cancel_r.center(), Align2::CENTER_CENTER, crate::i18n::trs("Cancel"), semibold(14.0), if cr.hovered() { FG_1() } else { FG_A2() });
            if dirty {
                let fill = if sr.hovered() { d::lerp(accent_bg(), accent(), 0.15) } else { accent_bg() };
                p.rect_filled(save_r, CornerRadius::same(6), fill);
                p.text(save_r.center(), Align2::CENTER_CENTER, crate::i18n::trs("Save"), semibold(14.0), accent());
            } else {
                // Accent Bright at half strength, luminosity blend
                p.rect_filled(save_r, CornerRadius::same(6), d::BUTTON());
                p.text(save_r.center(), Align2::CENTER_CENTER, crate::i18n::trs("Save"), semibold(14.0), d::OFF());
            }
            close |= cr.clicked();
            save = dirty && sr.clicked();
        });

        // drag in progress: a ghost under the pointer and the drop on release
        if let Some((it, from)) = c.drag {
            let pointer = ctx.pointer_latest_pos();
            if let Some(pos) = pointer {
                egui::Area::new(egui::Id::new("cust-ghost")).fixed_pos(screen.min).order(egui::Order::Tooltip).interactable(false).show(ctx, |ui| {
                    let s = if it == It::Seek { vec2(320.0, 36.0) } else { self.item_size(ui, it) };
                    let r = Rect::from_center_size(pos, s);
                    ui.painter().rect_filled(r.expand(2.0), CornerRadius::same(4), crate::design::alpha(crate::design::POPUP(), 220));
                    self.paint_item(ui, it, r, true);
                    dashed(ui, r);
                    // insertion caret
                    if let Some((zone, idx)) = drop_target(&c, it, pos) {
                        if let Some(x) = caret_x(&c, zone, idx) {
                            let cy = c.rects.iter().find(|(z, _, _)| *z == zone).map(|(_, _, r)| r.center().y).unwrap_or(pos.y);
                            ui.painter().rect_filled(Rect::from_center_size(pos2(x, cy), vec2(2.0, 28.0)), CornerRadius::same(1), accent());
                        }
                    }
                });
            }
            if ctx.input(|i| i.pointer.any_released()) {
                if let Some(pos) = pointer {
                    if c.dialog.contains(pos) {
                        if let Some(f) = from {
                            c.draft.remove(f);
                        }
                    } else if let Some((zone, idx)) = drop_target(&c, it, pos) {
                        c.draft.place(it, from, zone, idx);
                    }
                }
                c.drag = None;
            }
        }

        if save {
            self.ui.layout = c.draft.clone();
            if self.screenshot_path.is_none() {
                if let Some(f) = layout_file() {
                    if let Some(dir) = f.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let _ = std::fs::write(f, c.draft.to_text());
                }
            }
            return;
        }
        if close {
            return;
        }
        self.ui.cust = Some(c);
    }
}

/// Which zone and index a drop at `pos` lands in.
fn drop_target(c: &CustState, it: It, pos: egui::Pos2) -> Option<(Zone, usize)> {
    let zone = if c.top.contains(pos) {
        let t = (pos.x - c.top.left()) / c.top.width();
        if t < 1.0 / 3.0 {
            Zone::TopLeft
        } else if t < 2.0 / 3.0 {
            Zone::TopCenter
        } else {
            Zone::TopRight
        }
    } else {
        let bar = c.bottom;
        // the strip above the bar takes the seek bar onto its own row
        let above = Rect::from_min_max(pos2(bar.left(), bar.top() - ROW_H), pos2(bar.right(), bar.top() + if bar.height() > ROW_H + 1.0 { ROW_H } else { 0.0 }));
        if it == It::Seek && above.contains(pos) {
            return Some((Zone::Above, 0));
        }
        if !bar.contains(pos) && !above.contains(pos) {
            return None;
        }
        if it == It::Seek {
            return Some((Zone::Center, 0));
        }
        let t = (pos.x - bar.left()) / bar.width();
        if t < 1.0 / 3.0 {
            Zone::Left
        } else if t < 2.0 / 3.0 {
            Zone::Center
        } else {
            Zone::Right
        }
    };
    if it == It::Seek && !matches!(zone, Zone::Above | Zone::Center) {
        return None;
    }
    let idx = c.rects.iter().filter(|(z, _, r)| *z == zone && r.center().x < pos.x).count();
    Some((zone, idx))
}

fn caret_x(c: &CustState, zone: Zone, idx: usize) -> Option<f32> {
    let rs: Vec<&Rect> = c.rects.iter().filter(|(z, _, _)| *z == zone).map(|(_, _, r)| r).collect();
    if rs.is_empty() {
        return None;
    }
    Some(if idx < rs.len() { rs[idx].left() - 4.0 } else { rs[rs.len() - 1].right() + 4.0 })
}

/// Palette labels broken where the Figma frame breaks them.
fn palette_label(it: It) -> &'static str {
    match it {
        It::Speed => "Playback\nSpeed",
        It::Fwd10 => "Forward\n10s",
        It::Back10 => "Backward\n10s",
        It::Fwd15 => "Forward\n15s",
        It::Back15 => "Backward\n15s",
        It::Pip => "Picture in\nPicture",
        It::RightSidebar => "Right\nSidebar",
        It::PlaylistName => "Playlist\nName",
        _ => it.label(),
    }
}

/// The dashed icon box of a palette item (Figma sizes).
fn palette_box(it: It) -> Vec2 {
    match it {
        It::Spacer | It::Divider => vec2(24.0, 32.0),
        It::Quit | It::Settings | It::Favorite | It::Bookmarks => vec2(30.0, 28.0),
        It::Home | It::Title | It::Artist | It::Folder | It::PlaylistName | It::Properties | It::Replay | It::Chapters => vec2(30.0, 28.0),
        _ => vec2(30.0, 32.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Replays the Figma customize frames 1→7 as drags.
    #[test]
    fn figma_sequence() {
        let mut l = Layout::default();
        // 2: seek bar onto its own row
        l.place(It::Seek, Some((Zone::Center, 0)), Zone::Above, 0);
        assert_eq!(l, Layout::preset(2));
        // 3: transport to the centre, one item at a time
        for _ in 0..3 {
            let it = l.zone(Zone::Left)[0];
            let n = l.zone(Zone::Center).len();
            l.place(it, Some((Zone::Left, 0)), Zone::Center, n);
        }
        assert_eq!(l, Layout::preset(3));
        // 4: file name from the title bar to the left
        l.place(It::Title, Some((Zone::TopCenter, 0)), Zone::Left, 0);
        assert_eq!(l, Layout::preset(4));
        // 5: menu, sidebar, divider, folder before it
        for k in 0..4 {
            let it = l.zone(Zone::TopLeft)[0];
            l.place(it, Some((Zone::TopLeft, 0)), Zone::Left, k);
        }
        assert_eq!(l, Layout::preset(5));
        // 6: fullscreen to the right end
        let n = l.zone(Zone::Right).len();
        l.place(It::Fullscreen, Some((Zone::TopRight, 0)), Zone::Right, n);
        assert_eq!(l, Layout::preset(6));
        // 7: favorite from the palette
        let n = l.zone(Zone::Left).len();
        l.place(It::Favorite, None, Zone::Left, n);
        assert_eq!(l, Layout::preset(7));
        // a second favorite is refused, a second spacer is not
        l.place(It::Favorite, None, Zone::Left, 0);
        assert_eq!(l.zone(Zone::Left).iter().filter(|i| **i == It::Favorite).count(), 1);
        l.place(It::Spacer, None, Zone::Right, 0);
        l.place(It::Spacer, None, Zone::Right, 0);
        assert_eq!(l.zone(Zone::Right).iter().filter(|i| **i == It::Spacer).count(), 2);
    }

    #[test]
    fn seek_and_play_rules() {
        let mut l = Layout::default();
        // the seek bar never lands in a side zone, play cannot be removed
        l.place(It::Seek, Some((Zone::Center, 0)), Zone::Left, 0);
        assert_eq!(l, Layout::default());
        l.remove((Zone::Left, 1));
        assert!(l.contains(It::Play));
        // an item dropped in the centre pushes an inline seek bar to its own row
        l.place(It::Stop, None, Zone::Center, 0);
        assert_eq!(l.zone(Zone::Above), &vec![It::Seek]);
        assert_eq!(l.zone(Zone::Center), &vec![It::Stop]);
        // and dropping it back in the centre moves centre items left
        l.place(It::Seek, Some((Zone::Above, 0)), Zone::Center, 0);
        assert!(l.zone(Zone::Above).is_empty());
        assert_eq!(l.zone(Zone::Center), &vec![It::Seek]);
        assert!(l.zone(Zone::Left).contains(&It::Stop));
        // save / load round trip
        assert_eq!(Layout::from_text(&Layout::preset(7).to_text()), Some(Layout::preset(7)));
    }
}
