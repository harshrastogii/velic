//! The Figma dialogs: Add Subtitles / Add Audio Tracks (folder, file and
//! OpenSubtitles modes), Open Network Stream, New Playlist and Keyboard
//! Shortcuts. Shell: rgba(25,25,25,.95), 14-pt corners, a B2 header with a
//! Regular 14 title and a 32-pt close button, Cancel / Save in a 20-pt footer.

use super::*;
use crate::design::{self as d, *};
use crate::opensubtitles::{self, LANGUAGES};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Key, Rect, Sense, Stroke, Ui, Vec2};
use std::collections::HashMap;
use std::path::Path;

pub(super) const SHELL: Color32 = Color32::from_rgb(0x19, 0x19, 0x19);
const SHELL_DARK: Color32 = Color32::from_rgb(0x0f, 0x0f, 0x0f);

pub const SUB_EXTS: [&str; 5] = ["srt", "vtt", "sub", "ass", "ssa"];
pub const TRACK_AUDIO_EXTS: [&str; 11] = ["mka", "ac3", "eac3", "dts", "aac", "m4a", "mp3", "flac", "wav", "ogg", "opus"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TrackKind {
    Subtitles,
    Audio,
}

fn ext_of(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

fn name_of(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

fn stem_of(p: &Path) -> String {
    p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

pub fn is_subtitle(p: &Path) -> bool {
    SUB_EXTS.contains(&ext_of(p).as_str())
}

// ------------------------------------------------------------------ tracks

pub struct TracksDialog {
    pub kind: TrackKind,
    /// 0 — To This Folder, 1 — To This File
    pub target_mode: usize,
    /// 0 — From Computer, 1 — From OpenSubtitles
    pub source: usize,
    pub dir: PathBuf,
    pub target: Option<PathBuf>,
    pub query: String,
    pub lang: usize,
    /// what the online search found; there once it has been opened
    pub online: Option<super::online::Online>,
    pub chosen: Vec<PathBuf>,
    /// folder mode: each media file and the track matched to it
    pub rows: Vec<(PathBuf, Option<PathBuf>)>,
    /// track files of the folder (file mode)
    pub files: Vec<PathBuf>,
}

impl TracksDialog {
    pub fn new(kind: TrackKind, target: Option<PathBuf>, dir: PathBuf, links: &HashMap<PathBuf, Vec<PathBuf>>) -> Self {
        let query = target.as_deref().map(super::online::default_words).unwrap_or_default();
        let chosen = target.as_ref().and_then(|t| links.get(t)).cloned().unwrap_or_default();
        let mut d = Self {
            kind,
            target_mode: if target.is_some() { 1 } else { 0 },
            source: 0,
            dir,
            target,
            query,
            lang: 0,
            online: None,
            chosen,
            rows: Vec::new(),
            files: Vec::new(),
        };
        d.scan(links);
        d
    }

    fn is_track(&self, p: &Path) -> bool {
        match self.kind {
            TrackKind::Subtitles => is_subtitle(p),
            TrackKind::Audio => TRACK_AUDIO_EXTS.contains(&ext_of(p).as_str()),
        }
    }

    fn scan(&mut self, links: &HashMap<PathBuf, Vec<PathBuf>>) {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(&self.dir)
            .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect())
            .unwrap_or_default();
        entries.sort_by_key(|p| name_of(p).to_lowercase());
        let tracks: Vec<PathBuf> = entries.iter().filter(|p| self.is_track(p)).cloned().collect();
        self.files = tracks.clone();
        if let Some(t) = &self.target {
            // a file's own tracks: those named after it, when there are any
            let stem = stem_of(t).to_lowercase();
            let own: Vec<PathBuf> = self.files.iter().filter(|p| name_of(p).to_lowercase().starts_with(&stem)).cloned().collect();
            if !own.is_empty() {
                self.files = own;
            }
        }
        self.rows = entries
            .iter()
            .filter(|p| media::kind_of_ext(&ext_of(p)) == Some(MediaKind::Video))
            .map(|m| {
                let linked = links.get(m).and_then(|v| v.iter().find(|t| self.is_track(t)).cloned());
                let stem = stem_of(m).to_lowercase();
                let hit = linked
                    .or_else(|| tracks.iter().find(|t| stem_of(t).to_lowercase() == stem).cloned())
                    .or_else(|| tracks.iter().find(|t| name_of(t).to_lowercase().starts_with(&stem)).cloned());
                (m.clone(), hit)
            })
            .collect();
    }

    fn path_label(&self) -> String {
        let parts: Vec<String> = self.dir.components().map(|c| c.as_os_str().to_string_lossy().to_string()).filter(|s| s != "/").collect();
        let n = parts.len();
        parts[n.saturating_sub(4)..].join(" / ")
    }
}

// ----------------------------------------------------------------- network

#[derive(Default)]
pub struct NetworkDialog {
    pub urls: String,
    pub name: String,
}

// ---------------------------------------------------------------- playlist

#[derive(Default)]
pub struct PlaylistDialog {
    pub name: String,
    pub files: Vec<PathBuf>,
    pub thumb: Option<PathBuf>,
}

// --------------------------------------------------------------- shortcuts

pub struct Hotkey {
    pub id: &'static str,
    pub section: &'static str,
    pub label: &'static str,
    pub default: Key,
    pub editable: bool,
}

pub const HOTKEYS: &[Hotkey] = &[
    Hotkey { id: "fullscreen", section: "Basic", label: "Toggle fullscreen", default: Key::F, editable: true },
    Hotkey { id: "close", section: "Basic", label: "Exit fullscreen / close dialog", default: Key::Escape, editable: false },
    Hotkey { id: "show_time", section: "Basic", label: "Show playback position and time", default: Key::T, editable: true },
    Hotkey { id: "show_controls", section: "Basic", label: "Show interface controls in fullscreen", default: Key::I, editable: true },
    Hotkey { id: "play_pause", section: "Playback", label: "Play / pause", default: Key::Space, editable: true },
    Hotkey { id: "stop", section: "Playback", label: "Stop playback", default: Key::S, editable: true },
    Hotkey { id: "next", section: "Playback", label: "Next track", default: Key::N, editable: true },
    Hotkey { id: "prev", section: "Playback", label: "Previous track", default: Key::P, editable: true },
    Hotkey { id: "record", section: "Playback", label: "Record", default: Key::R, editable: true },
    Hotkey { id: "next_program", section: "Playback", label: "Next program / Service ID", default: Key::X, editable: true },
    Hotkey { id: "faster", section: "Playback", label: "Faster", default: Key::CloseBracket, editable: true },
    Hotkey { id: "slower", section: "Playback", label: "Slower", default: Key::OpenBracket, editable: true },
    Hotkey { id: "jump_fwd", section: "Navigation", label: "Short forward jump", default: Key::ArrowRight, editable: true },
    Hotkey { id: "jump_back", section: "Navigation", label: "Short backward jump", default: Key::ArrowLeft, editable: true },
    Hotkey { id: "frame_fwd", section: "Navigation", label: "Next frame", default: Key::Period, editable: true },
    Hotkey { id: "frame_back", section: "Navigation", label: "Previous frame", default: Key::Comma, editable: true },
    Hotkey { id: "sub_next", section: "Navigation", label: "Next subtitle", default: Key::Quote, editable: true },
    Hotkey { id: "sub_prev", section: "Navigation", label: "Previous subtitle", default: Key::Semicolon, editable: true },
    Hotkey { id: "sub_toggle", section: "Basic", label: "Hide or show subtitles", default: Key::V, editable: true },
    Hotkey { id: "vol_up", section: "Audio", label: "Volume up", default: Key::ArrowUp, editable: true },
    Hotkey { id: "vol_down", section: "Audio", label: "Volume down", default: Key::ArrowDown, editable: true },
    Hotkey { id: "mute", section: "Audio", label: "Mute", default: Key::M, editable: true },
];

pub fn default_hotkeys() -> HashMap<&'static str, Key> {
    HOTKEYS.iter().map(|h| (h.id, h.default)).collect()
}

fn key_label(k: Key) -> String {
    match k {
        Key::Escape => "esc".into(),
        Key::ArrowUp => "\u{2191}".into(),
        Key::ArrowDown => "\u{2193}".into(),
        Key::ArrowLeft => "\u{2190}".into(),
        Key::ArrowRight => "\u{2192}".into(),
        Key::OpenBracket => "[".into(),
        Key::CloseBracket => "]".into(),
        other => other.name().to_string(),
    }
}

pub struct ShortcutsDialog {
    pub keys: HashMap<&'static str, Key>,
    pub search: String,
    pub field: usize,
    pub capturing: Option<&'static str>,
    pub dirty: bool,
}

// ------------------------------------------------------------ shared parts

pub(super) struct Shell {
    pub controls: Rect,
    pub body: Rect,
    pub footer: Rect,
    pub close: bool,
}

pub(super) fn shell(ui: &mut Ui, frame: Rect, title: &str, fill: Color32, with_controls: bool) -> Shell {
    let p = ui.painter().clone();
    // the dialog's layer covers its whole frame (so a click on it never
    // raises the scrim above it), and clicks on the frame stop here
    ui.expand_to_include_rect(frame);
    ui.interact(frame, ui.id().with(("dlg-frame", title)), Sense::click());
    p.add(egui::epaint::Shadow { offset: [0, 8], blur: 15, spread: 0, color: Color32::from_black_alpha(117) }.as_shape(frame, CornerRadius::same(14)));
    // the dark shell colours have light counterparts
    let fill = if fill == SHELL { crate::design::POPUP() } else if fill == SHELL_DARK { crate::design::PANEL() } else { fill };
    p.rect_filled(frame, CornerRadius::same(14), fill);
    let head_h = if with_controls { 96.0 } else { 50.0 };
    let head = Rect::from_min_size(frame.min, vec2(frame.width(), head_h));
    p.rect_filled(head, CornerRadius { nw: 14, ne: 14, sw: 0, se: 0 }, BG_B2());
    p.text(pos2(frame.left() + 19.0, frame.top() + 24.0), Align2::LEFT_CENTER, crate::i18n::trs(title), regular(14.0), FG_A2());
    let close_r = Rect::from_min_size(pos2(frame.right() - 9.0 - 32.0, frame.top() + 9.0), vec2(32.0, 32.0));
    let close = ui.interact(close_r, ui.id().with(("dlg-close", title)), Sense::click());
    if close.hovered() {
        p.rect_filled(close_r, CornerRadius::same(4), BG_A1());
    }
    d::icon(ui, Rect::from_center_size(close_r.center(), Vec2::splat(24.0)), "close", 24.0, if close.hovered() { FG_1() } else { FG_A2() });
    let footer = Rect::from_min_max(pos2(frame.left(), frame.bottom() - 72.0), frame.max);
    Shell {
        controls: Rect::from_min_max(pos2(frame.left() + 9.0, frame.top() + 52.0), pos2(frame.right() - 9.0, frame.top() + 86.0)),
        body: Rect::from_min_max(pos2(frame.left(), head.bottom()), pos2(frame.right(), footer.top())),
        footer,
        close: close.clicked(),
    }
}

/// Cancel (BG/A3) on the left, Save (Accent Bright) on the right; a
/// disabled Save is drawn at half strength in grey.
fn footer(ui: &mut Ui, footer: Rect, save_enabled: bool) -> (bool, bool) {
    footer_with(ui, footer, "Save", save_enabled)
}

fn footer_with(ui: &mut Ui, footer: Rect, action: &str, save_enabled: bool) -> (bool, bool) {
    let cancel_r = Rect::from_min_size(footer.min + vec2(20.0, 20.0), vec2(100.0, 32.0));
    let save_w = (d::text_width(ui, action, semibold(14.0)) + 24.0).ceil().max(100.0);
    let save_r = Rect::from_min_size(pos2(footer.right() - 20.0 - save_w, footer.top() + 20.0), vec2(save_w, 32.0));
    let cancel = ui.interact(cancel_r, ui.id().with("dlg-cancel"), Sense::click());
    let save = ui.interact(save_r, ui.id().with("dlg-save"), if save_enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_filled(cancel_r, CornerRadius::same(6), if cancel.hovered() { BG_A1() } else { BG_A3() });
    p.text(cancel_r.center(), Align2::CENTER_CENTER, crate::i18n::trs("Cancel"), semibold(14.0), if cancel.hovered() { FG_1() } else { FG_A2() });
    if save_enabled {
        let fill = if save.hovered() { d::lerp(accent_bg(), accent(), 0.15) } else { accent_bg() };
        p.rect_filled(save_r, CornerRadius::same(6), fill);
        p.text(save_r.center(), Align2::CENTER_CENTER, crate::i18n::trs(action), semibold(14.0), accent());
    } else {
        p.rect_filled(save_r, CornerRadius::same(6), crate::design::ROW());
        p.text(save_r.center(), Align2::CENTER_CENTER, crate::i18n::trs(action), semibold(14.0), crate::design::OFF());
    }
    (cancel.clicked(), save_enabled && save.clicked())
}

/// Header control: a 200-pt BG/A5 dropdown, Regular 14 FG/A1, chevron.
fn control_dropdown(ui: &mut Ui, rect: Rect, id: &str, options: &[&str], sel: &mut usize) -> bool {
    let resp = ui.interact(rect, ui.id().with(("dlg-dd", id)), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), if resp.hovered() { BG_A3() } else { BG_A5() });
    p.text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, crate::i18n::trs(options.get(*sel).copied().unwrap_or("")), regular(14.0), FG_A1());
    d::icon(ui, Rect::from_min_size(pos2(rect.right() - 8.0 - 24.0, rect.center().y - 12.0), Vec2::splat(24.0)), "chevron-down", 24.0, FG_A2());
    let popup = ui.id().with(("dlg-dd-pop", id));
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    let mut changed = false;
    egui::popup::popup_below_widget(ui, popup, &resp, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        // a long list (the languages) scrolls, and opens at the chosen one
        let opened = resp.clicked();
        egui::ScrollArea::vertical().id_salt(("dlg-dd-list", id)).max_height(48.0 * 8.5).show(ui, |ui| {
            for (i, o) in options.iter().enumerate() {
                let r = d::menu_item(ui, None, o, *sel == i);
                if opened && *sel == i {
                    r.scroll_to_me(Some(egui::Align::Center));
                }
                if r.clicked() {
                    changed = *sel != i;
                    *sel = i;
                    ui.memory_mut(|m| m.close_popup());
                }
            }
        });
    });
    changed
}

/// B2 well with a 2-pt A4 border and 6-pt corners.
pub(super) fn field(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect, CornerRadius::same(6), BG_B2());
    d::border(ui, rect, 6, 2.0, BG_A4());
}

pub(super) fn plain_edit(ui: &mut Ui, rect: Rect, text: &mut String, hint: &str, id: egui::Id, multiline: bool, color: Color32) -> egui::Response {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
    let v = &mut child.style_mut().visuals;
    v.extreme_bg_color = Color32::TRANSPARENT;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.active.bg_stroke = Stroke::NONE;
    v.selection.stroke = Stroke::NONE;
    let hint = egui::RichText::new(crate::i18n::trs(hint)).color(FG_A3()).font(regular(14.0));
    let edit = if multiline { egui::TextEdit::multiline(text) } else { egui::TextEdit::singleline(text) };
    child.add_sized(
        rect.size(),
        edit.id(id).frame(false).font(regular(14.0)).text_color(color).hint_text(hint).margin(egui::Margin::ZERO).desired_width(rect.width()),
    )
}

/// The BG/A5 search box of the dialog headers.
fn search_box(ui: &mut Ui, rect: Rect, text: &mut String, hint: &str, id: egui::Id) -> egui::Response {
    ui.painter().rect_filled(rect, CornerRadius::same(6), BG_A5());
    d::icon(ui, Rect::from_min_size(pos2(rect.left() + 8.0, rect.center().y - 12.0), Vec2::splat(24.0)), "search", 24.0, FG_A2());
    let r = Rect::from_min_max(pos2(rect.left() + 42.0, rect.center().y - 9.0), pos2(rect.right() - 8.0, rect.center().y + 9.0));
    plain_edit(ui, r, text, hint, id, false, FG_A1())
}

fn add_button(ui: &mut Ui, rect: Rect, id: &str) -> egui::Response {
    let resp = ui.interact(rect, ui.id().with(("dlg-add", id)), Sense::click());
    ui.painter().rect_filled(rect, CornerRadius::same(4), if resp.hovered() { BG_A1() } else { crate::design::BUTTON() });
    d::icon(ui, Rect::from_center_size(rect.center(), Vec2::splat(24.0)), "add", 24.0, if resp.hovered() { FG_1() } else { FG_A2() });
    resp
}

fn heading(ui: &Ui, x: f32, top: f32, title: &str, dim: Option<&str>, sub: &str) {
    let p = ui.painter();
    let r = p.text(pos2(x, top + 14.0), Align2::LEFT_CENTER, crate::i18n::trs(title), regular(16.0), FG_2());
    if let Some(dim) = dim {
        p.text(pos2(r.right() + 5.0, top + 14.0), Align2::LEFT_CENTER, crate::i18n::trs(dim), regular(16.0), FG_A3());
    }
    p.text(pos2(x, top + 28.0 + 5.0 + 12.25), Align2::LEFT_CENTER, crate::i18n::trs(sub), regular(14.0), FG_A3());
}

fn store_file(name: &str) -> Option<PathBuf> {
    super::onboarding::store_dir().map(|d| d.join(name))
}

fn safe_name(s: &str) -> String {
    s.trim().chars().map(|c| if c == '/' || c == ':' { '-' } else { c }).collect()
}

// --------------------------------------------------------------- the app

enum Applied {
    Tracks(TracksDialog),
    Network(NetworkDialog),
    Playlist(PlaylistDialog),
    Keys(HashMap<&'static str, Key>),
}

impl VelicApp {
    pub(super) fn dialog_open(&self) -> bool {
        self.ui.tracks.is_some() || self.ui.network.is_some() || self.ui.new_playlist.is_some() || self.ui.shortcuts.is_some()
    }

    /// Called before the app's own shortcuts: while a dialog is open it owns
    /// the keyboard (Esc closes it, or cancels a hotkey being recorded).
    pub(super) fn dialogs_take_keys(&mut self, ctx: &egui::Context) -> bool {
        if self.ui.shortcuts.as_ref().is_some_and(|s| s.capturing.is_some()) {
            return true;
        }
        if self.ui.cust.is_some() && !self.dialog_open() {
            // Customize Player owns the keyboard; Esc cancels it
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
                self.ui.cust = None;
            }
            return true;
        }
        if !self.dialog_open() {
            return false;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            self.ui.tracks = None;
            self.ui.network = None;
            self.ui.new_playlist = None;
            self.ui.shortcuts = None;
        }
        true
    }

    /// Dropped files go into an open New Playlist dialog.
    pub(super) fn dialogs_take_drop(&mut self, files: &[PathBuf]) -> bool {
        if let Some(pl) = &mut self.ui.new_playlist {
            for f in files {
                if !pl.files.contains(f) {
                    pl.files.push(f.clone());
                }
            }
            return true;
        }
        false
    }

    pub(super) fn open_shortcuts(&mut self) {
        self.ui.shortcuts = Some(ShortcutsDialog { keys: self.ui.hotkeys.clone(), search: String::new(), field: 0, capturing: None, dirty: false });
    }

    /// The folder the tracks dialog opens on.
    fn tracks_dir(&self, target: Option<&PathBuf>) -> PathBuf {
        target
            .and_then(|t| t.parent().map(|p| p.to_path_buf()))
            .or_else(|| self.ui.loc.folder.clone())
            .or_else(|| self.current.and_then(|c| self.playlist.get(c)).and_then(|it| it.path.parent().map(|p| p.to_path_buf())))
            .or_else(|| self.playlist.first().and_then(|it| it.path.parent().map(|p| p.to_path_buf())))
            .or_else(|| Some(crate::platform::home()))
            .unwrap_or_default()
    }

    pub(super) fn draw_overlay_dialogs(&mut self, ctx: &egui::Context) {
        if self.show_help {
            self.show_help = false;
            self.open_shortcuts();
        }
        if let Some(kind) = self.ui.add_tracks.take() {
            let target = self.ui.tracks_target.take();
            let dir = self.tracks_dir(target.as_ref());
            let mut dlg = TracksDialog::new(kind, target, dir, &self.ui.track_links);
            dlg.source = std::mem::take(&mut self.ui.tracks_online) as usize;
            self.ui.tracks = Some(dlg);
        }
        if !self.dialog_open() {
            return;
        }
        let screen = ctx.screen_rect();
        let mut dismiss = false;
        super::raise_scrim(ctx, egui::Id::new("dialog-scrim"));
        egui::Area::new(egui::Id::new("dialog-scrim")).fixed_pos(screen.min).order(super::SCRIM_ORDER).show(ctx, |ui| {
            ui.painter().rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(140));
            dismiss = ui.allocate_rect(screen, Sense::click()).clicked();
        });
        let _ = dismiss; // clicks outside do not close a dialog with unsaved input

        let mut applied: Option<Applied> = None;
        if let Some(mut dlg) = self.ui.tracks.take() {
            let mut keep = true;
            let frame = Rect::from_center_size(screen.center(), vec2(1048.0_f32.min(screen.width() - 40.0), 800.0_f32.min(screen.height() - 40.0)));
            egui::Area::new(egui::Id::new("dlg-tracks")).fixed_pos(frame.min).order(egui::Order::Foreground).show(ctx, |ui| {
                let (close, save) = self.tracks_ui(ui, frame, &mut dlg);
                keep = !close && !save;
                if save {
                    applied = Some(Applied::Tracks(std::mem::replace(&mut dlg, TracksDialog::new(TrackKind::Subtitles, None, PathBuf::new(), &HashMap::new()))));
                }
            });
            if keep {
                self.ui.tracks = Some(dlg);
            }
        }
        if let Some(mut dlg) = self.ui.network.take() {
            let mut keep = true;
            let frame = Rect::from_center_size(screen.center(), vec2(1048.0_f32.min(screen.width() - 40.0), 631.0));
            egui::Area::new(egui::Id::new("dlg-network")).fixed_pos(frame.min).order(egui::Order::Foreground).show(ctx, |ui| {
                let (close, save) = network_ui(ui, frame, &mut dlg);
                keep = !close && !save;
                if save {
                    applied = Some(Applied::Network(std::mem::take(&mut dlg)));
                }
            });
            if keep {
                self.ui.network = Some(dlg);
            }
        }
        if let Some(mut dlg) = self.ui.new_playlist.take() {
            let mut keep = true;
            let frame = Rect::from_center_size(screen.center(), vec2(713.0, 588.0));
            egui::Area::new(egui::Id::new("dlg-playlist")).fixed_pos(frame.min).order(egui::Order::Foreground).show(ctx, |ui| {
                let (close, save) = playlist_ui(ui, frame, &mut dlg);
                keep = !close && !save;
                if save {
                    applied = Some(Applied::Playlist(std::mem::take(&mut dlg)));
                }
            });
            if keep {
                self.ui.new_playlist = Some(dlg);
            }
        }
        if let Some(mut dlg) = self.ui.shortcuts.take() {
            let mut keep = true;
            let frame = Rect::from_center_size(screen.center(), vec2(1048.0_f32.min(screen.width() - 40.0), 800.0_f32.min(screen.height() - 40.0)));
            egui::Area::new(egui::Id::new("dlg-keys")).fixed_pos(frame.min).order(egui::Order::Foreground).show(ctx, |ui| {
                let (close, save) = shortcuts_ui(ui, frame, &mut dlg);
                keep = !close && !save;
                if save {
                    applied = Some(Applied::Keys(dlg.keys.clone()));
                }
            });
            if keep {
                self.ui.shortcuts = Some(dlg);
            }
        }
        match applied {
            Some(Applied::Tracks(t)) => self.apply_tracks(t),
            Some(Applied::Network(n)) => self.apply_network(n),
            Some(Applied::Playlist(p)) => self.apply_playlist(p),
            Some(Applied::Keys(k)) => {
                self.ui.hotkeys = k;
                self.save_hotkeys();
            }
            None => {}
        }
    }

    // ------------------------------------------------------- Add Subtitles

    fn tracks_ui(&mut self, ui: &mut Ui, frame: Rect, dlg: &mut TracksDialog) -> (bool, bool) {
        let fill = if dlg.kind == TrackKind::Subtitles { SHELL_DARK } else { SHELL_DARK };
        let title = match dlg.kind {
            TrackKind::Subtitles => "Add Subtitles",
            TrackKind::Audio => "Add Audio Tracks",
        };
        let sh = shell(ui, frame, title, fill, true);
        let c = sh.controls;
        // header controls
        let t_r = Rect::from_min_size(c.min, vec2(200.0, 34.0));
        let s_r = t_r.translate(vec2(210.0, 0.0));
        let mut target_mode = dlg.target_mode;
        if control_dropdown(ui, t_r, "target", &["To This Folder", "To This File"], &mut target_mode) {
            if target_mode == 1 && dlg.target.is_none() {
                // choose the file the tracks belong to
                if let Some(f) = rfd::FileDialog::new().set_directory(&dlg.dir).pick_file() {
                    dlg.dir = f.parent().map(|p| p.to_path_buf()).unwrap_or(dlg.dir.clone());
                    dlg.query = super::online::default_words(&f);
                    if let Some(on) = &mut dlg.online {
                        on.reset();
                    }
                    dlg.target = Some(f);
                    dlg.target_mode = 1;
                }
            } else {
                dlg.target_mode = target_mode;
            }
            dlg.scan(&self.ui.track_links);
        }
        let online = dlg.kind == TrackKind::Subtitles && opensubtitles::api().is_some();
        let sources: &[&str] = if online { &["From Computer", "From OpenSubtitles"] } else { &["From Computer"] };
        control_dropdown(ui, s_r, "source", sources, &mut dlg.source);
        if !online {
            dlg.source = 0;
        }
        if dlg.source == 1 && dlg.online.is_none() {
            let (on, lang) = super::online::Online::load();
            dlg.online = Some(on);
            dlg.lang = lang;
            // what is playing is most likely what they are for
            if dlg.target.is_none() {
                if let Some(cur) = self.current.and_then(|c| self.playlist.get(c)).filter(|it| it.kind == MediaKind::Video && it.path.parent() == Some(dlg.dir.as_path())) {
                    dlg.query = super::online::default_words(&cur.path);
                    dlg.chosen = self.ui.track_links.get(&cur.path).cloned().unwrap_or_default();
                    dlg.target = Some(cur.path.clone());
                    dlg.target_mode = 1;
                }
            }
        }
        let mut enter = false;
        let rest = Rect::from_min_max(pos2(s_r.right() + 10.0, c.top()), c.max);
        if dlg.source == 1 {
            let lang_r = Rect::from_min_max(pos2(rest.right() - 200.0, rest.top()), rest.max);
            let search_r = Rect::from_min_max(rest.min, pos2(lang_r.left() - 10.0, rest.bottom()));
            let r = search_box(ui, search_r, &mut dlg.query, "Search OpenSubtitles", ui.id().with("tracks-search"));
            enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let names: Vec<&str> = LANGUAGES.iter().map(|l| l.0).collect();
            control_dropdown(ui, lang_r, "lang", &names, &mut dlg.lang);
        } else {
            let resp = ui.interact(rest, ui.id().with("tracks-path"), Sense::click());
            ui.painter().rect_filled(rest, CornerRadius::same(6), if resp.hovered() { BG_A3() } else { BG_A5() });
            d::icon(ui, Rect::from_min_size(pos2(rest.left() + 8.0, rest.center().y - 12.0), Vec2::splat(24.0)), "folder", 24.0, FG_A2());
            d::text_clipped(ui, pos2(rest.left() + 42.0, rest.center().y), Align2::LEFT_CENTER, &dlg.path_label(), regular(14.0), FG_A1(), rest.width() - 52.0);
            if resp.clicked() {
                if let Some(dir) = rfd::FileDialog::new().set_directory(&dlg.dir).pick_folder() {
                    dlg.dir = dir;
                    dlg.scan(&self.ui.track_links);
                }
            }
        }

        let body = sh.body;
        if dlg.source == 1 {
            if self.online_ui(ui, body, sh.footer, dlg, enter) {
                return (false, true);
            }
            let busy = dlg.online.as_ref().is_some_and(|o| o.downloading());
            let ready = dlg.target_mode == 1 && dlg.online.as_ref().is_some_and(|o| o.ready());
            let (cancel, get) = footer_with(ui, sh.footer, if busy { "Downloading\u{2026}" } else { "Download" }, ready);
            if let (true, Some(t), Some(on)) = (get, dlg.target.clone(), &mut dlg.online) {
                on.download(ui.ctx(), t);
            }
            return (sh.close || cancel, false);
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(body);
        let mut can_save = false;
        egui::ScrollArea::vertical().id_salt("tracks-body").auto_shrink([false, false]).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let w = body.width();
            let track_icon = if dlg.kind == TrackKind::Subtitles { "subtitle" } else { "music" };
            if dlg.target_mode == 0 {
                // folder mode: media on the left, its matched track on the right
                ui.add_space(20.0);
                let col = 520.0;
                let mut pick: Option<usize> = None;
                for (i, (m, t)) in dlg.rows.iter().enumerate() {
                    let (r, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
                    let ly = r.top() + 21.5;
                    d::icon(ui, Rect::from_min_size(pos2(r.left() + 30.0, ly - 12.0), Vec2::splat(24.0)), "video", 24.0, FG_A2());
                    let tr = d::text_clipped(ui, pos2(r.left() + 68.0, ly), Align2::LEFT_CENTER, &name_of(m), regular(14.0), FG_A1(), col - 120.0);
                    let row = Rect::from_min_max(pos2(r.left() + col + 20.0, r.top()), pos2(r.right() - 20.0, r.top() + 36.0));
                    let resp = ui.interact(row, ui.id().with(("tracks-row", i)), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(row, CornerRadius::same(6), BG_A5());
                    }
                    match t {
                        Some(t) => {
                            let a = pos2(tr.right() + 14.0, ly);
                            let b = pos2(r.left() + col - 2.0, ly);
                            if b.x > a.x {
                                ui.painter().extend(egui::Shape::dashed_line(&[a, b], Stroke::new(1.0_f32, crate::design::LINE()), 8.0, 7.5));
                            }
                            d::icon(ui, Rect::from_min_size(pos2(row.left() + 8.0, row.center().y - 12.0), Vec2::splat(24.0)), track_icon, 24.0, FG_A2());
                            d::text_clipped(ui, pos2(row.left() + 46.0, row.center().y), Align2::LEFT_CENTER, &name_of(t), regular(14.0), FG_A1(), row.width() - 56.0);
                        }
                        None => {
                            d::icon(ui, Rect::from_min_size(pos2(row.left() + 8.0, row.center().y - 12.0), Vec2::splat(24.0)), "add", 24.0, FG_A3());
                            ui.painter().text(pos2(row.left() + 46.0, row.center().y), Align2::LEFT_CENTER, crate::i18n::trs("Choose a file"), regular(14.0), FG_A3());
                        }
                    }
                    if resp.clicked() {
                        pick = Some(i);
                    }
                }
                if let Some(i) = pick {
                    let exts: Vec<&str> = if dlg.kind == TrackKind::Subtitles { SUB_EXTS.to_vec() } else { TRACK_AUDIO_EXTS.to_vec() };
                    if let Some(f) = rfd::FileDialog::new().set_directory(&dlg.dir).add_filter(title, &exts).pick_file() {
                        dlg.rows[i].1 = Some(f);
                    }
                }
                if dlg.rows.is_empty() {
                    ui.add_space(40.0);
                    ui.painter().text(pos2(body.center().x, ui.cursor().top()), Align2::CENTER_CENTER, crate::i18n::trs("No videos in this folder."), regular(14.0), FG_A3());
                }
                can_save = dlg.rows.iter().any(|r| r.1.is_some());
            } else {
                // a list of track files with checks
                ui.add_space(22.0);
                let list = dlg.files.clone();
                for (i, f) in list.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(4.0);
                    }
                    let (r, _) = ui.allocate_exact_size(vec2(w, 36.0), Sense::hover());
                    let row = Rect::from_min_max(pos2(r.left() + 20.0, r.top()), pos2(r.right() - 20.0, r.bottom()));
                    let resp = ui.interact(row, ui.id().with(("tracks-file", i)), Sense::click());
                    let on = dlg.chosen.contains(f);
                    if on {
                        ui.painter().rect_filled(row, CornerRadius::same(6), BG_B2());
                    } else if resp.hovered() {
                        ui.painter().rect_filled(row, CornerRadius::same(6), BG_A5());
                    }
                    d::icon(ui, Rect::from_min_size(pos2(row.left() + 8.0, row.center().y - 12.0), Vec2::splat(24.0)), track_icon, 24.0, FG_A2());
                    d::text_clipped(ui, pos2(row.left() + 46.0, row.center().y), Align2::LEFT_CENTER, &name_of(f), regular(14.0), FG_A1(), row.width() - 90.0);
                    if on {
                        d::icon(ui, Rect::from_min_size(pos2(row.right() - 8.0 - 24.0, row.center().y - 12.0), Vec2::splat(24.0)), "check-active", 24.0, accent());
                    }
                    if resp.clicked() {
                        if on {
                            dlg.chosen.retain(|c| c != f);
                        } else {
                            dlg.chosen.push(f.clone());
                        }
                    }
                }
                if list.is_empty() {
                    ui.add_space(40.0);
                    let msg = if dlg.kind == TrackKind::Subtitles {
                        "No subtitle files in this folder."
                    } else {
                        "No audio files in this folder."
                    };
                    let mut job = egui::text::LayoutJob::single_section(crate::i18n::trs(msg), egui::TextFormat { font_id: regular(14.0), color: FG_A3(), ..Default::default() });
                    job.wrap.max_width = 560.0;
                    job.halign = egui::Align::Center;
                    let g = ui.fonts(|f| f.layout_job(job));
                    ui.painter().galley(pos2(body.center().x, ui.cursor().top()), g, FG_A3());
                }
                can_save = dlg.target.is_some() && !dlg.chosen.is_empty();
            }
        });
        let (cancel, save) = footer(ui, sh.footer, can_save);
        (sh.close || cancel, save)
    }

    fn apply_tracks(&mut self, t: TracksDialog) {
        let is_kind = |p: &Path| match t.kind {
            TrackKind::Subtitles => is_subtitle(p),
            TrackKind::Audio => !is_subtitle(p),
        };
        let mut n = 0;
        let mut touched: Vec<PathBuf> = Vec::new();
        if t.target_mode == 0 && t.source == 0 {
            for (m, tr) in &t.rows {
                if let Some(tr) = tr {
                    let v = self.ui.track_links.entry(m.clone()).or_default();
                    v.retain(|p| !is_kind(p));
                    v.push(tr.clone());
                    touched.push(m.clone());
                    n += 1;
                }
            }
        } else if let Some(target) = &t.target {
            let v = self.ui.track_links.entry(target.clone()).or_default();
            v.retain(|p| !is_kind(p));
            v.extend(t.chosen.iter().cloned());
            touched.push(target.clone());
            n = t.chosen.len();
        }
        self.save_track_links();
        let what = if t.kind == TrackKind::Subtitles { "subtitle" } else { "audio" };
        self.log(format!("Added {n} {what} track(s)"));
        if t.kind == TrackKind::Subtitles {
            if let Some(cur) = self.current.and_then(|c| self.playlist.get(c)).map(|it| it.path.clone()) {
                if touched.contains(&cur) {
                    if let Some(first) = self.ui.track_links.get(&cur).and_then(|v| v.iter().find(|p| is_subtitle(p)).cloned()) {
                        self.load_subtitle(&first);
                    }
                }
            }
        } else if n > 0 {
            self.log("Audio tracks are linked to the files; this build plays each file's own audio");
        }
    }

    pub(super) fn linked_subtitle(&self, media: &Path) -> Option<PathBuf> {
        self.ui.track_links.get(media).and_then(|v| v.iter().find(|p| is_subtitle(p) && p.is_file()).cloned())
    }

    fn save_track_links(&self) {
        if self.screenshot_path.is_some() {
            return;
        }
        let Some(f) = store_file("tracks.txt") else { return };
        let mut s = String::new();
        for (m, v) in &self.ui.track_links {
            for t in v {
                s.push_str(&format!("{}\t{}\n", m.display(), t.display()));
            }
        }
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(f, s);
    }

    pub(super) fn load_dialog_state(&mut self) {
        self.ui.fx.load();
        if let Some(text) = store_file("tracks.txt").and_then(|f| std::fs::read_to_string(f).ok()) {
            for line in text.lines() {
                if let Some((m, t)) = line.split_once('\t') {
                    self.ui.track_links.entry(PathBuf::from(m)).or_default().push(PathBuf::from(t));
                }
            }
        }
        if let Some(text) = store_file("hotkeys.txt").and_then(|f| std::fs::read_to_string(f).ok()) {
            for line in text.lines() {
                if let Some((id, k)) = line.split_once('=') {
                    if let (Some(h), Some(key)) = (HOTKEYS.iter().find(|h| h.id == id), Key::from_name(k)) {
                        self.ui.hotkeys.insert(h.id, key);
                    }
                }
            }
        }
    }

    fn save_hotkeys(&self) {
        if self.screenshot_path.is_some() {
            return;
        }
        let Some(f) = store_file("hotkeys.txt") else { return };
        let mut s = String::new();
        for h in HOTKEYS {
            if let Some(k) = self.ui.hotkeys.get(h.id) {
                s.push_str(&format!("{}={}\n", h.id, k.name()));
            }
        }
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(f, s);
    }

    /// Single-key hotkeys from the Keyboard Shortcuts dialog.
    pub(super) fn hotkey_presses(&self, ctx: &egui::Context) -> Vec<&'static str> {
        let mut out = Vec::new();
        ctx.input_mut(|i| {
            for h in HOTKEYS {
                if h.id == "close" {
                    continue;
                }
                if let Some(&k) = self.ui.hotkeys.get(h.id) {
                    if i.consume_key(egui::Modifiers::NONE, k) {
                        out.push(h.id);
                    }
                }
            }
        });
        out
    }

    pub(super) fn run_hotkey(&mut self, ctx: &egui::Context, id: &str) {
        match id {
            "fullscreen" => self.toggle_fullscreen(ctx),
            "show_time" => {
                let total = self.duration.map(theme::fmt_time).unwrap_or_else(|| "--:--".into());
                let msg = format!("{} / {}", theme::fmt_time(self.position), total);
                self.log(msg);
            }
            "show_controls" => self.ui.last_pointer_move = std::time::Instant::now(),
            "play_pause" => self.toggle_play(),
            "stop" => self.stop_playback(false),
            "next" => {
                if let Some(n) = self.next_index(self.repeat != RepeatMode::Off) {
                    self.play_index(n);
                }
            }
            "prev" => {
                self.go_previous();
            }
            "record" => self.toggle_record(),
            "next_program" => self.log("This media has a single program"),
            "faster" => self.step_rate(true),
            "slower" => self.step_rate(false),
            "jump_fwd" => self.seek_rel(self.skip_secs("controls.short", 10.0)),
            "jump_back" => self.seek_rel(-self.skip_secs("controls.short", 10.0)),
            "vol_up" => self.set_volume(self.volume + self.volume_step()),
            "vol_down" => self.set_volume(self.volume - self.volume_step()),
            "mute" => self.toggle_mute(),
            "frame_fwd" => self.menubar_action(ctx, "frame:1"),
            "frame_back" => self.menubar_action(ctx, "frame:-1"),
            "sub_next" => self.menubar_action(ctx, "subseek:1"),
            "sub_prev" => self.menubar_action(ctx, "subseek:-1"),
            "sub_toggle" => self.menubar_action(ctx, "sub-toggle"),
            _ => {}
        }
    }

    fn apply_network(&mut self, n: NetworkDialog) {
        let urls: Vec<String> = n.urls.split_whitespace().map(|s| s.to_string()).collect();
        if urls.is_empty() {
            return;
        }
        let name = if n.name.trim().is_empty() { "Network Stream".to_string() } else { safe_name(&n.name) };
        if let Some(f) = store_file(&format!("Playlists/{name}.m3u")) {
            if let Some(dir) = f.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let mut s = String::from("#EXTM3U\n");
            for u in &urls {
                s.push_str(u);
                s.push('\n');
            }
            if self.screenshot_path.is_none() {
                let _ = std::fs::write(&f, s);
            }
        }
        let paths: Vec<PathBuf> = urls.iter().map(PathBuf::from).collect();
        let keep = self.ui.settings.flag("library.enqueue");
        self.play_or_enqueue(paths, keep);
        self.ui.in_player = true;
    }

    fn apply_playlist(&mut self, p: PlaylistDialog) {
        // a second playlist of the same name gets a number, never replaces the first
        let base = safe_name(&p.name);
        let taken = |n: &str| store_file(&format!("Playlists/{n}.m3u")).is_some_and(|f| f.exists());
        let name = std::iter::once(base.clone()).chain((2..).map(|i| format!("{base} {i}"))).find(|n| !taken(n)).unwrap_or(base);
        if let Some(f) = store_file(&format!("Playlists/{name}.m3u")) {
            if let Some(dir) = f.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let mut s = String::from("#EXTM3U\n");
            for path in &p.files {
                s.push_str(&format!("{}\n", path.display()));
            }
            if self.screenshot_path.is_none() {
                let _ = std::fs::write(&f, s);
                if let Some(img) = &p.thumb {
                    let ext = ext_of(img);
                    let _ = std::fs::copy(img, f.with_extension(ext));
                }
            }
            self.log(format!("Playlist \u{201c}{}\u{201d} saved \u{00b7} {}", p.name.trim(), super::library::count_label(p.files.len())));
        }
        if !p.files.is_empty() {
            self.add_paths(p.files, false);
        }
    }
}

// ---------------------------------------------------- Open Network Stream

fn network_ui(ui: &mut Ui, frame: Rect, dlg: &mut NetworkDialog) -> (bool, bool) {
    let sh = shell(ui, frame, "Open Network Stream", SHELL, false);
    let x = frame.left() + 20.0;
    let w = frame.width() - 40.0;
    let mut y = sh.body.top() + 22.0;
    heading(ui, x, y, "Network URL", None, "You can enter multiple links to load.");
    y += 28.0 + 5.0 + 24.5 + 20.0;
    let area = Rect::from_min_size(pos2(x, y), vec2(w, 194.0));
    field(ui, area);
    let inner = Rect::from_min_max(area.min + vec2(14.0, 10.0), area.max - vec2(14.0, 10.0));
    plain_edit(ui, inner, &mut dlg.urls, "e.g., https://www.example.com/stream.avi", ui.id().with("net-urls"), true, FG_2());
    y += 194.0 + 20.0;
    ui.painter().hline(x..=x + w, y, Stroke::new(1.0_f32, DIVIDER_DIM()));
    y += 20.0;
    heading(ui, x, y, "Playlist Name", Some("(optional)"), "The playlist will be saved and displayed with this title.");
    y += 28.0 + 5.0 + 24.5 + 20.0;
    let name = Rect::from_min_size(pos2(x, y), vec2(w, 41.0));
    field(ui, name);
    let inner = Rect::from_min_max(pos2(name.left() + 14.0, name.center().y - 9.0), pos2(name.right() - 14.0, name.center().y + 9.0));
    plain_edit(ui, inner, &mut dlg.name, "e.g., Favorite TV Channels", ui.id().with("net-name"), false, FG_2());
    let (cancel, save) = footer(ui, sh.footer, !dlg.urls.trim().is_empty());
    (sh.close || cancel, save)
}

// ----------------------------------------------------------- New Playlist

fn playlist_ui(ui: &mut Ui, frame: Rect, dlg: &mut PlaylistDialog) -> (bool, bool) {
    let sh = shell(ui, frame, "New Playlist", SHELL, false);
    let at = |x: f32, y: f32| frame.min + vec2(x, y);
    heading(ui, frame.left() + 20.0, frame.top() + 72.0, "Playlist Details", None, "The playlist will be saved and displayed with this title and thumbnail.");
    let name = Rect::from_min_size(at(20.0, 151.0), vec2(541.0, 37.0));
    field(ui, name);
    let inner = Rect::from_min_max(pos2(name.left() + 14.0, name.center().y - 9.0), pos2(name.right() - 14.0, name.center().y + 9.0));
    plain_edit(ui, inner, &mut dlg.name, "e.g., Favorite Videos", ui.id().with("pl-name"), false, FG_2());
    // thumbnail well with an add button
    let thumb = Rect::from_min_size(at(583.0, 80.0), vec2(108.0, 108.0));
    ui.painter().rect_filled(thumb, CornerRadius::same(4), BG_B2());
    if let Some(img) = &dlg.thumb {
        let uri = format!("file://{}", img.display());
        egui::Image::new(uri).corner_radius(4).paint_at(ui, thumb);
    }
    let add_r = Rect::from_center_size(thumb.center(), vec2(30.0, 30.0));
    if add_button(ui, add_r, "thumb").clicked() {
        if let Some(f) = rfd::FileDialog::new().add_filter("Image", &["png", "jpg", "jpeg", "webp"]).pick_file() {
            dlg.thumb = Some(f);
        }
    }
    ui.painter().hline(frame.left() + 20.0..=frame.right() - 20.0, frame.top() + 210.0, Stroke::new(1.0_f32, DIVIDER_DIM()));
    heading(ui, frame.left() + 20.0, frame.top() + 230.0, "Select Files", None, "These files will be added to the playlist.");
    let drop = Rect::from_min_max(at(20.0, 308.0), at(frame.width() - 20.0, 494.0));
    let p = ui.painter();
    p.rect_filled(drop, CornerRadius::ZERO, BG_B2());
    let o = drop.shrink(0.5);
    p.extend(egui::Shape::dashed_line(&[o.left_top(), o.right_top(), o.right_bottom(), o.left_bottom(), o.left_top()], Stroke::new(1.0_f32, crate::design::LINE()), 4.0, 4.0));
    let zone = ui.interact(drop, ui.id().with("pl-drop"), Sense::click());
    let hovering_files = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    if hovering_files {
        d::border(ui, drop, 0, 1.0, accent());
    }
    let mut pick = zone.clicked();
    if dlg.files.is_empty() {
        ui.painter().text(pos2(drop.center().x, drop.top() + 68.0), Align2::CENTER_CENTER, crate::i18n::trs("Drag files into the box or click here to select files."), regular(14.0), FG_A3());
        let btn = Rect::from_center_size(pos2(drop.center().x, drop.top() + 111.0), vec2(85.0, 31.0));
        if add_button(ui, btn, "files").clicked() {
            pick = true;
        }
    } else {
        let list = Rect::from_min_max(drop.min + vec2(12.0, 10.0), drop.max - vec2(12.0, 48.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list).layout(egui::Layout::top_down(egui::Align::Min)));
        let mut remove = None;
        egui::ScrollArea::vertical().id_salt("pl-files").auto_shrink([false, false]).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            for (i, f) in dlg.files.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(list.width(), 32.0), Sense::hover());
                if resp.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(4), BG_A5());
                }
                let ic = if media::kind_of_ext(&ext_of(f)) == Some(MediaKind::Audio) { "music" } else { "video" };
                d::icon(ui, Rect::from_min_size(pos2(r.left() + 4.0, r.center().y - 12.0), Vec2::splat(24.0)), ic, 24.0, FG_A2());
                d::text_clipped(ui, pos2(r.left() + 38.0, r.center().y), Align2::LEFT_CENTER, &name_of(f), regular(14.0), FG_A1(), r.width() - 80.0);
                let x = Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), vec2(24.0, 24.0));
                if d::icon_at(ui, x, ("pl-rm", i), "close", "Remove").clicked() {
                    remove = Some(i);
                }
            }
        });
        if let Some(i) = remove {
            dlg.files.remove(i);
        }
        let btn = Rect::from_center_size(pos2(drop.center().x, drop.bottom() - 24.0), vec2(85.0, 31.0));
        if add_button(ui, btn, "files").clicked() {
            pick = true;
        }
    }
    if pick {
        if let Some(files) = rfd::FileDialog::new().pick_files() {
            for f in files {
                if !dlg.files.contains(&f) {
                    dlg.files.push(f);
                }
            }
        }
    }
    let (cancel, save) = footer(ui, sh.footer, !dlg.name.trim().is_empty());
    (sh.close || cancel, save)
}

// ------------------------------------------------------- Keyboard Shortcuts

fn shortcuts_ui(ui: &mut Ui, frame: Rect, dlg: &mut ShortcutsDialog) -> (bool, bool) {
    let sh = shell(ui, frame, "Keyboard Shortcuts", SHELL, true);
    let c = sh.controls;
    let field_r = Rect::from_min_max(pos2(c.right() - 200.0, c.top()), c.max);
    let search_r = Rect::from_min_max(c.min, pos2(field_r.left() - 10.0, c.bottom()));
    search_box(ui, search_r, &mut dlg.search, "Search Keyboard Shortcuts...", ui.id().with("keys-search"));
    control_dropdown(ui, field_r, "keys-field", &["All Fields", "Action", "Hotkey"], &mut dlg.field);

    // recording a key
    if let Some(id) = dlg.capturing {
        let pressed = ui.ctx().input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } if modifiers.is_none() => Some(*key),
                _ => None,
            })
        });
        if let Some(k) = pressed {
            if k != Key::Escape {
                // a key can do one thing: take it from any other action
                let taken: Vec<&'static str> = dlg.keys.iter().filter(|(a, v)| **v == k && **a != id).map(|(a, _)| *a).collect();
                for a in taken {
                    dlg.keys.remove(a);
                }
                dlg.keys.insert(id, k);
                dlg.dirty = true;
            }
            dlg.capturing = None;
        }
    }

    let x = sh.body.left() + 20.0;
    let w = sh.body.width() - 40.0;
    let top = sh.body.top() + 20.0;
    let p = ui.painter();
    for (dx, label) in [(0.0, "Action"), (488.0, "Hotkey"), (820.0, "Global Hotkey")] {
        p.text(pos2(x + dx, top + 12.25), Align2::LEFT_CENTER, crate::i18n::trs(label), regular(14.0), FG_A3());
    }
    let div = top + 24.5 + 20.0;
    p.hline(x..=x + w, div, Stroke::new(1.0_f32, DIVIDER_DIM()));

    let q = dlg.search.to_lowercase();
    let shown = |h: &Hotkey, keys: &HashMap<&'static str, Key>| {
        if q.is_empty() {
            return true;
        }
        let key = keys.get(h.id).map(|k| key_label(*k).to_lowercase()).unwrap_or_default();
        match dlg.field {
            1 => h.label.to_lowercase().contains(&q),
            2 => key.contains(&q),
            _ => h.label.to_lowercase().contains(&q) || key.contains(&q) || h.section.to_lowercase().contains(&q),
        }
    };
    let mut sections: Vec<(&str, Vec<&Hotkey>)> = Vec::new();
    for h in HOTKEYS {
        if !shown(h, &dlg.keys) {
            continue;
        }
        match sections.iter_mut().find(|s| s.0 == h.section) {
            Some(s) => s.1.push(h),
            None => sections.push((h.section, vec![h])),
        }
    }

    let list = Rect::from_min_max(pos2(sh.body.left(), div + 1.0), pos2(sh.body.right(), sh.body.bottom()));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list).layout(egui::Layout::top_down(egui::Align::Min)));
    let mut start: Option<&'static str> = None;
    let capturing = dlg.capturing;
    egui::ScrollArea::vertical().id_salt("keys-body").auto_shrink([false, false]).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let full = list.width();
        ui.add_space(19.0);
        let n = sections.len();
        for (si, (name, rows)) in sections.iter().enumerate() {
            let (r, _) = ui.allocate_exact_size(vec2(full, 28.0), Sense::hover());
            ui.painter().text(pos2(r.left() + 20.0, r.center().y), Align2::LEFT_CENTER, crate::i18n::trs(*name), regular(16.0), FG_A1());
            ui.add_space(20.0);
            for (ri, h) in rows.iter().enumerate() {
                if ri > 0 {
                    ui.add_space(14.0);
                }
                let (r, _) = ui.allocate_exact_size(vec2(full, 33.0), Sense::hover());
                let lx = r.left() + 20.0;
                ui.painter().text(pos2(lx, r.center().y), Align2::LEFT_CENTER, crate::i18n::trs(h.label), regular(14.0), FG_2());
                let b1 = Rect::from_min_size(pos2(lx + 379.0, r.top()), vec2(270.0, 33.0));
                let b2 = Rect::from_min_size(pos2(lx + 738.0, r.top()), vec2(270.0, 33.0));
                let resp = ui.interact(b1, ui.id().with(("hk", h.id)), if h.editable { Sense::click() } else { Sense::hover() });
                let rec = capturing == Some(h.id);
                let pnt = ui.painter();
                pnt.rect_filled(b1, CornerRadius::same(6), BG_B2());
                if rec {
                    d::border(ui, b1, 6, 1.0, accent());
                    pnt.text(b1.center(), Align2::CENTER_CENTER, crate::i18n::trs("Press a key\u{2026}"), regular(14.0), FG_A3());
                } else if let Some(k) = dlg.keys.get(h.id) {
                    pnt.text(b1.center(), Align2::CENTER_CENTER, crate::i18n::trs(key_label(*k)), egui::FontId::monospace(14.0), FG_2());
                }
                let pen = if h.editable && resp.hovered() { FG_1() } else { FG_A3() };
                d::icon(ui, Rect::from_min_size(pos2(b1.left() + 241.0, b1.top() + 4.5), Vec2::splat(24.0)), "edit", 24.0, pen);
                ui.painter().rect_filled(b2, CornerRadius::same(6), BG_B2());
                d::icon(ui, Rect::from_min_size(pos2(b2.left() + 241.0, b2.top() + 4.5), Vec2::splat(24.0)), "edit", 24.0, FG_A4());
                if resp.clicked() {
                    start = Some(h.id);
                }
            }
            ui.add_space(5.0);
            if si + 1 < n {
                ui.add_space(20.0);
                let (r, _) = ui.allocate_exact_size(vec2(full, 1.0), Sense::hover());
                ui.painter().hline(r.left() + 20.0..=r.right() - 20.0, r.top(), Stroke::new(1.0_f32, DIVIDER_DIM()));
                ui.add_space(19.0);
            }
        }
        if sections.is_empty() {
            ui.add_space(30.0);
            ui.painter().text(pos2(list.center().x, ui.cursor().top()), Align2::CENTER_CENTER, crate::i18n::trs("No shortcuts match."), regular(14.0), FG_A3());
        }
    });
    if start.is_some() {
        dlg.capturing = start;
    }
    let (cancel, save) = footer(ui, sh.footer, dlg.dirty);
    (sh.close || cancel, save)
}
