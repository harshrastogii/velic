//! The Figma menus (265 wide, rgba(25,25,25,.95), 10-pt corners, 4-pt
//! padding, 48-pt rows): Sorting Options, View Options and the file, folder
//! and playlist context menus.

use super::*;
use crate::design::{self as d};
use egui::Ui;
use super::views::{artist_of, Page};

pub const SORTS: [&str; 16] = [
    "Unwatched First",
    "Watched First",
    "Newest First",
    "Oldest First",
    "Title A-Z",
    "Title Z-A",
    "Artist A-Z",
    "Artist Z-A",
    "Album A-Z",
    "Album Z-A",
    "Track Number Ascending",
    "Track Number Descending",
    "URI Ascending",
    "URI Descending",
    "Disc Number Ascending",
    "Disc Number Descending",
];
pub const SORT_TITLE_AZ: usize = 4;

/// What a context menu asked for; handled after the menu closes so the
/// playlist can change safely.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ItemAction {
    Play,
    MarkWatched,
    Favorite,
    Stream,
    Convert,
    Queue,
    AddToPlaylist,
    Reveal,
    GoToSource,
    AddSubtitles,
    AddAudio,
    Properties,
    Remove,
}

/// A popup below `anchor` with the Figma menu frame.
pub fn popup_menu(ui: &mut Ui, anchor: &egui::Response, id: egui::Id, add: impl FnOnce(&mut Ui)) {
    if anchor.clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    egui::popup::popup_below_widget(ui, id, anchor, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        ui.set_min_width(257.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui);
    });
}

fn track_number(title: &str) -> u32 {
    // the last run of digits ("…S01E04" → 4, "03 - song" → 3)
    let digits: String = title
        .chars()
        .rev()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse().unwrap_or(0)
}

impl VelicApp {
    /// Orders library items by the chosen Sorting Option.
    pub(super) fn sort_items(&self, v: &mut [usize]) {
        let title = |i: usize| self.playlist[i].title.to_lowercase();
        let path = |i: usize| self.playlist[i].path.clone();
        let mtime = |i: usize| std::fs::metadata(&self.playlist[i].path).and_then(|m| m.modified()).ok();
        let album = |i: usize| {
            let it = &self.playlist[i];
            if !it.album.is_empty() {
                return it.album.to_lowercase();
            }
            it.path.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
        };
        let artist = |i: usize| {
            let it = &self.playlist[i];
            if it.artist.is_empty() { artist_of(&it.path).to_lowercase() } else { it.artist.to_lowercase() }
        };
        let s = self.ui.sort;
        v.sort_by(|&a, &b| {
            use std::cmp::Ordering;
            let o: Ordering = match s {
                0 => self.progress_of(a).partial_cmp(&self.progress_of(b)).unwrap_or(Ordering::Equal),
                1 => self.progress_of(b).partial_cmp(&self.progress_of(a)).unwrap_or(Ordering::Equal),
                2 => mtime(b).cmp(&mtime(a)),
                3 => mtime(a).cmp(&mtime(b)),
                5 => title(b).cmp(&title(a)),
                6 => artist(a).cmp(&artist(b)),
                7 => artist(b).cmp(&artist(a)),
                8 => album(a).cmp(&album(b)),
                9 => album(b).cmp(&album(a)),
                10 | 14 => track_number(&self.playlist[a].title).cmp(&track_number(&self.playlist[b].title)),
                11 | 15 => track_number(&self.playlist[b].title).cmp(&track_number(&self.playlist[a].title)),
                12 => path(a).cmp(&path(b)),
                13 => path(b).cmp(&path(a)),
                _ => Ordering::Equal,
            };
            o.then_with(|| title(a).cmp(&title(b)))
        });
    }

    pub(super) fn sort_menu(&mut self, ui: &mut Ui, anchor: &egui::Response, id: &str) {
        let mut pick = None;
        popup_menu(ui, anchor, ui.id().with(id), |ui| {
            let h = (ui.ctx().screen_rect().height() - anchor.rect.bottom() - 24.0).clamp(96.0, 768.0);
            egui::ScrollArea::vertical().max_height(h).min_scrolled_height(h).show(ui, |ui| {
                for (i, label) in SORTS.iter().enumerate() {
                    if d::menu_item(ui, None, label, self.ui.sort == i).clicked() {
                        pick = Some(i);
                        ui.memory_mut(|m| m.close_popup());
                    }
                }
            });
        });
        if let Some(i) = pick {
            self.ui.sort = i;
        }
    }

    pub(super) fn view_menu(&mut self, ui: &mut Ui, anchor: &egui::Response, id: &str) {
        let mut pick = None;
        popup_menu(ui, anchor, ui.id().with(id), |ui| {
            if d::menu_item(ui, Some("grid"), "Grid View", self.ui.grid).clicked() {
                pick = Some(true);
                ui.memory_mut(|m| m.close_popup());
            }
            if d::menu_item(ui, Some("list"), "List View", !self.ui.grid).clicked() {
                pick = Some(false);
                ui.memory_mut(|m| m.close_popup());
            }
        });
        if let Some(g) = pick {
            self.ui.grid = g;
        }
    }

    /// Folder context menu (2139:8935), on the library header's "…".
    pub(super) fn folder_menu(&mut self, ui: &mut Ui, anchor: &egui::Response, id: &str) {
        let mut act = None;
        popup_menu(ui, anchor, ui.id().with(id), |ui| {
            for (i, (icon, label)) in [
                ("add", "Add File"),
                ("new_folder-tt", "Add Folder"),
                ("subtitles-tt", "Edit Subtitle Tracks"),
                ("audio-tt", "Edit Audio Tracks"),
                ("refresh-tt", "Resync"),
                ("info-tt", "Info"),
            ]
            .iter()
            .enumerate()
            {
                if d::menu_item(ui, Some(icon), label, false).clicked() {
                    act = Some(i);
                    ui.memory_mut(|m| m.close_popup());
                }
            }
        });
        match act {
            Some(0) => self.open_dialog(),
            Some(1) => {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.add_paths(vec![dir], false);
                }
            }
            Some(2) => self.ui.add_tracks = Some(super::dialogs::TrackKind::Subtitles),
            Some(3) => self.ui.add_tracks = Some(super::dialogs::TrackKind::Audio),
            Some(4) => {
                // forget cached thumbnails and re-read the folders on disk
                self.ui.thumbs.clear();
                let dirs: Vec<PathBuf> = {
                    let mut v: Vec<PathBuf> = self.playlist.iter().filter(|it| !it.guest).filter_map(|it| it.path.parent().map(|p| p.to_path_buf())).collect();
                    v.sort();
                    v.dedup();
                    v
                };
                let known: std::collections::HashSet<PathBuf> = self.playlist.iter().map(|it| it.path.clone()).collect();
                let mut fresh = Vec::new();
                for dir in dirs {
                    if let Ok(rd) = std::fs::read_dir(&dir) {
                        for e in rd.flatten() {
                            let p = e.path();
                            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                            if p.is_file() && media::kind_of_ext(&ext).is_some() && !known.contains(&p) {
                                fresh.push(p);
                            }
                        }
                    }
                }
                let n = fresh.len();
                if n > 0 {
                    self.add_paths(fresh, false);
                }
                self.log(&format!("Library resynced \u{00b7} {}", super::library::count_label(n)));
            }
            Some(5) => {
                if let Some(cur) = self.current {
                    self.selected = Some(cur);
                    self.show_media_info = true;
                }
            }
            _ => {}
        }
    }

    /// Playlist context menu (2459:9389), on the side panel's "…".
    pub(super) fn playlist_menu(&mut self, ui: &mut Ui, anchor: &egui::Response, id: &str) {
        let mut act = None;
        popup_menu(ui, anchor, ui.id().with(id), |ui| {
            for (i, (icon, label)) in [
                ("playback-tt", "Play"),
                ("favorite-tt", "Favorite"),
                ("shuffle-right-tt", "Shuffle"),
                ("save-tt", "Export Playlist"),
                ("queue-tt", "Add to Queue"),
                ("subtitles-tt", "Add Subtitle Tracks"),
                ("audio-tt", "Add Audio Tracks"),
                ("info-tt", "Properties & Metadata"),
            ]
            .iter()
            .enumerate()
            {
                let checked = (i == 2 && self.shuffle) || false;
                if d::menu_item(ui, Some(icon), label, checked).clicked() {
                    act = Some(i);
                    ui.memory_mut(|m| m.close_popup());
                }
            }
        });
        match act {
            Some(0) => {
                if let (None, Some(&first)) = (self.current, self.play_order().first()) {
                    self.play_index(first);
                } else if !self.playing {
                    self.toggle_play();
                }
                self.ui.in_player = true;
            }
            Some(1) => {
                let all: Vec<PathBuf> = self.play_order().into_iter().map(|i| self.playlist[i].path.clone()).collect();
                let all_fav = all.iter().all(|p| self.ui.favorites.contains(p));
                for p in all {
                    if all_fav {
                        self.ui.favorites.remove(&p);
                    } else {
                        self.ui.favorites.insert(p);
                    }
                }
            }
            Some(2) => self.shuffle = !self.shuffle,
            Some(3) => self.save_playlist_dialog(),
            Some(4) => {
                // add more files to the end of the queue without interrupting playback
                if let Some(files) = rfd::FileDialog::new().set_title("Add to Queue").pick_files() {
                    self.play_or_enqueue(files, true);
                }
            }
            Some(5) => self.ui.add_tracks = Some(super::dialogs::TrackKind::Subtitles),
            Some(6) => self.ui.add_tracks = Some(super::dialogs::TrackKind::Audio),
            Some(7) => {
                if let Some(cur) = self.current {
                    self.selected = Some(cur);
                    self.show_media_info = true;
                }
            }
            _ => {}
        }
    }

    /// File context menu (2404:13340) on library items and panel rows.
    pub(super) fn item_menu_contents(&mut self, ui: &mut Ui, idx: usize) -> Option<ItemAction> {
        ui.set_min_width(257.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        let fav = self.playlist.get(idx).map(|it| self.ui.favorites.contains(&it.path)).unwrap_or(false);
        let watched = self.progress_of(idx) >= 0.95;
        let rows: [(&str, &str, ItemAction, bool); 13] = [
            ("playback-tt", "Play", ItemAction::Play, false),
            ("check-selected-tt", if watched { "Mark as Unwatched" } else { "Mark as Watched" }, ItemAction::MarkWatched, false),
            ("favorite-tt", if fav { "Remove from Favorites" } else { "Favorite" }, ItemAction::Favorite, false),
            ("streaming-tt", "Stream", ItemAction::Stream, false),
            ("swap-tt", "Convert", ItemAction::Convert, false),
            ("queue-tt", "Add to Queue", ItemAction::Queue, false),
            ("playlist-tt", "Add to Playlist", ItemAction::AddToPlaylist, false),
            ("folder-tt", crate::platform::reveal_label(), ItemAction::Reveal, false),
            ("arrow-right-tt", "Go to Source", ItemAction::GoToSource, false),
            ("subtitles-tt", "Add Subtitle Tracks", ItemAction::AddSubtitles, false),
            ("audio-tt", "Add Audio Tracks", ItemAction::AddAudio, false),
            ("info-tt", "Properties & Metadata", ItemAction::Properties, false),
            ("remove", "Remove from Library", ItemAction::Remove, false),
        ];
        let mut out = None;
        for (icon, label, act, checked) in rows {
            if d::menu_item(ui, Some(icon), label, checked).clicked() {
                out = Some(act);
                ui.close_menu();
            }
        }
        out
    }

    pub(super) fn run_item_action(&mut self, idx: usize, act: ItemAction) {
        if idx >= self.playlist.len() {
            return;
        }
        let path = self.playlist[idx].path.clone();
        match act {
            ItemAction::Play => self.open_item(idx),
            ItemAction::MarkWatched => {
                if self.progress_of(idx) >= 0.95 {
                    self.ui.progress.remove(&path);
                } else {
                    self.ui.progress.insert(path, 1.0);
                }
            }
            ItemAction::Favorite => {
                if !self.ui.favorites.remove(&path) {
                    self.ui.favorites.insert(path);
                }
            }
            ItemAction::Stream => {
                if self.current != Some(idx) {
                    self.open_item(idx);
                }
                self.open_stream_dialog();
            }
            ItemAction::Convert => self.convert_file(Some(path)),
            ItemAction::Queue => {
                // play next: right after the current item
                match self.current {
                    Some(cur) if cur != idx => {
                        let place = self.play_order().iter().position(|&i| i == cur).map_or(0, |p| p + 1);
                        self.queue_insert(idx, place);
                        self.log("Added to the queue");
                    }
                    Some(_) => {}
                    None => self.play_index(idx),
                }
            }
            ItemAction::AddToPlaylist => self.ui.lib.add_to = Some(path),
            ItemAction::Reveal => reveal_in_finder(&path),
            ItemAction::GoToSource => {
                let page = if self.playlist[idx].kind == MediaKind::Audio { Page::Music } else { Page::Videos };
                self.navigate(page, path.parent().map(|p| p.to_path_buf()));
            }
            ItemAction::AddSubtitles => {
                self.ui.tracks_target = Some(path);
                self.ui.add_tracks = Some(super::dialogs::TrackKind::Subtitles);
            }
            ItemAction::AddAudio => {
                self.ui.tracks_target = Some(path);
                self.ui.add_tracks = Some(super::dialogs::TrackKind::Audio);
            }
            ItemAction::Remove => self.remove_item(idx),
            ItemAction::Properties => {
                self.selected = Some(idx);
                self.show_media_info = true;
            }
        }
    }
}

impl VelicApp {
    /// Opens a menu named by `--start menu:NAME` once its anchor is drawn.
    pub(super) fn force_popup(&mut self, ui: &mut Ui, key: &str, id: &str) {
        if self.ui.open_popup.as_deref() == Some(key) {
            self.ui.open_popup = None;
            let pid = ui.id().with(id);
            ui.memory_mut(|m| m.open_popup(pid));
        }
    }

    pub(super) fn tracks_dir_pub(&self) -> PathBuf {
        self.ui.loc.folder.clone()
            .or_else(|| self.playlist.first().and_then(|it| it.path.parent().map(|p| p.to_path_buf())))
            .or_else(|| Some(crate::platform::home()))
            .unwrap_or_default()
    }
}
