//! The media library across launches: the items, recent list, favourites
//! and watch progress are saved to the store folder (respecting the Privacy
//! settings); music tags are read in the background for the Songs / Albums /
//! Artists / Genres tabs; saved playlists and streams are listed again.

use super::*;
use crate::design::{self as d, *};
use std::collections::HashSet;
use std::path::Path;

pub const MUSIC_TABS: [&str; 5] = ["Songs", "Albums", "Artists", "Genres", "Favourites"];
pub const VIDEO_TABS: [&str; 2] = ["All", "Favourites"];

/// A playlist kept by the app: its name, file, item count and picture.
#[derive(Clone)]
pub struct SavedPlaylist {
    pub name: String,
    pub path: PathBuf,
    pub count: usize,
    pub picture: Option<PathBuf>,
}

type TagResult = (PathBuf, Tags);

#[derive(Default)]
pub struct LibState {
    pub music_tab: usize,
    pub video_tab: usize,
    /// album / artist / genre picked on a grouped tab
    pub group: Option<String>,
    tag_job: Option<Arc<Mutex<Vec<TagResult>>>>,
    tag_running: Option<Arc<std::sync::atomic::AtomicBool>>,
    tagged: HashSet<PathBuf>,
    last_saved: String,
    last_check: Option<std::time::Instant>,
    pub playlists: Vec<SavedPlaylist>,
    /// the file waiting in the "Add to Playlist" card
    pub add_to: Option<PathBuf>,
    /// what plays after what; empty = the whole library in its sorted order
    pub queue: Vec<PathBuf>,
    playlists_at: Option<std::time::Instant>,
    /// Settings › Playback › Continue where you left off = Ask: (item, seconds, shown at)
    pub(super) resume_offer: Option<(usize, f32, std::time::Instant)>,
}

fn store(name: &str) -> Option<PathBuf> {
    super::onboarding::store_dir().map(|d| d.join(name))
}

fn esc(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

#[derive(Default)]
pub struct Tags {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub duration: Option<Duration>,
}

/// Reads title / artist / album / genre tags and the running time with ffprobe.
pub fn read_tags(path: &Path) -> Option<Tags> {
    let probe = media::ffprobe()?;
    let out = crate::platform::command(probe)
        .args(["-v", "error", "-show_entries", "format=duration:format_tags=title,artist,album,genre,album_artist", "-of", "flat=s=_"])
        .arg(path)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let get = |k: &str| -> String {
        text.lines()
            .find_map(|l| {
                let (key, v) = l.split_once('=')?;
                key.to_lowercase().ends_with(&format!("tags_{k}")).then(|| v.trim().trim_matches('"').replace("\\\"", "\"").to_string())
            })
            .unwrap_or_default()
    };
    let title = get("title");
    let mut artist = get("artist");
    if artist.is_empty() {
        artist = get("album_artist");
    }
    let duration = text
        .lines()
        .find_map(|l| l.strip_prefix("format_duration=")?.trim_matches('"').parse::<f64>().ok())
        .filter(|d| d.is_finite() && *d > 0.0)
        .map(Duration::from_secs_f64);
    Some(Tags { title, artist, album: get("album"), genre: get("genre"), duration })
}

/// Picture types a playlist can have beside its file.
const PICTURES: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// "1 item", "12 items".
pub(super) fn count_label(n: usize) -> String {
    format!("{n} {}", crate::i18n::tr(if n == 1 { "item" } else { "items" }))
}

/// A row for one playlist: its picture or an icon, the name and the item count.
pub(super) fn playlist_row(ui: &mut Ui, icon: &str, picture: Option<&Path>, name: &str, count: Option<usize>) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 42.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), BG_A1());
    }
    let ic = Rect::from_min_size(rect.min + vec2(4.0, 5.0), vec2(32.0, 32.0));
    match picture {
        Some(p) => egui::Image::new(format!("file://{}", p.display())).corner_radius(4).paint_at(ui, ic),
        None => d::icon(ui, ic, icon, 24.0, FG_A2()),
    }
    d::text_clipped(ui, pos2(rect.left() + 46.0, rect.center().y), Align2::LEFT_CENTER, name, regular(14.0), if resp.hovered() { FG_1() } else { FG_A2() }, w - 130.0);
    if let Some(n) = count {
        ui.painter().text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, count_label(n), regular(13.0), FG_A3());
    }
    resp.clicked()
}

impl VelicApp {
    /// May this path be written to history (Privacy › never remember items matching)?
    pub(super) fn may_remember(&self, p: &Path) -> bool {
        let Some(f) = self.ui.settings.user_text("privacy.filter") else { return true };
        let s = p.to_string_lossy().to_lowercase();
        !f.split([',', ';']).map(|w| w.trim().to_lowercase()).any(|w| !w.is_empty() && s.contains(&w))
    }

    /// Media files in `dir`; Settings › Library decides about subfolders and hidden files.
    pub(super) fn collect_dir(&self, dir: &Path) -> Vec<PathBuf> {
        let recurse = self.ui.settings.index("library.folder") == 0;
        let hidden = self.ui.settings.flag("library.hidden");
        let mut out = Vec::new();
        let mut stack = vec![(dir.to_path_buf(), 0)];
        while let Some((d, depth)) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            let mut subdirs = Vec::new();
            for e in rd.flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') && !hidden {
                    continue;
                }
                if p.is_dir() {
                    if recurse && depth < 8 {
                        subdirs.push(p);
                    }
                } else if media::kind_of_ext(&p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()).is_some() {
                    out.push(p);
                }
            }
            subdirs.sort();
            for s in subdirs.into_iter().rev() {
                stack.push((s, depth + 1));
            }
        }
        out.sort();
        out
    }

    fn library_text(&self) -> String {
        let s = &self.ui.settings;
        let mut out = String::from("# Velic library\n");
        if s.flag("library.medialib") {
            for it in &self.playlist {
                if it.guest || !self.may_remember(&it.path) {
                    continue;
                }
                let kind = if it.kind == MediaKind::Audio { "a" } else { "v" };
                let dur = it.duration.map(|d| format!("{:.3}", d.as_secs_f64())).unwrap_or_default();
                out.push_str(&format!(
                    "item\t{}\t{kind}\t{dur}\t{}\t{}\t{}\t{}\n",
                    it.path.display(),
                    esc(&it.title),
                    esc(&it.artist),
                    esc(&it.album),
                    esc(&it.genre)
                ));
            }
        }
        if s.flag("privacy.recent") {
            for p in &self.recent {
                if self.may_remember(p) {
                    out.push_str(&format!("recent\t{}\n", p.display()));
                }
            }
        }
        let mut favs: Vec<_> = self.ui.favorites.iter().collect();
        favs.sort();
        for p in favs {
            out.push_str(&format!("fav\t{}\n", p.display()));
        }
        if s.flag("privacy.position") {
            let mut prog: Vec<_> = self.ui.progress.iter().collect();
            prog.sort_by(|a, b| a.0.cmp(b.0));
            for (p, f) in prog {
                if self.may_remember(p) {
                    out.push_str(&format!("prog\t{}\t{f:.4}\n", p.display()));
                }
            }
        }
        for (m, links) in &self.ui.track_links {
            let _ = (m, links); // saved separately in tracks.txt
        }
        out
    }

    pub(super) fn save_library(&mut self) {
        let test_store = std::env::var_os("VELIC_STORE").is_some();
        if !test_store && (self.screenshot_path.is_some() || std::env::var_os("VELIC_TEST").is_some()) {
            return;
        }
        let text = self.library_text();
        if text == self.ui.lib.last_saved {
            return;
        }
        if let Some(f) = store("library.txt") {
            if let Some(dir) = f.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if std::fs::write(&f, &text).is_ok() {
                self.ui.lib.last_saved = text;
            }
        }
    }

    pub(super) fn load_library(&mut self) {
        let Some(text) = store("library.txt").and_then(|f| std::fs::read_to_string(f).ok()) else { return };
        self.ui.lib.last_saved = text.clone();
        let have: HashSet<PathBuf> = self.playlist.iter().map(|i| i.path.clone()).collect();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f.as_slice() {
                ["item", path, kind, dur, title, artist, album, genre] => {
                    let p = PathBuf::from(path);
                    if have.contains(&p) || !(p.exists() || media::is_url(&p)) {
                        continue;
                    }
                    let kind = if *kind == "a" { MediaKind::Audio } else { MediaKind::Video };
                    let duration = dur.parse::<f64>().ok().map(Duration::from_secs_f64);
                    if !artist.is_empty() || !album.is_empty() || !genre.is_empty() {
                        self.ui.lib.tagged.insert(p.clone());
                    }
                    self.playlist.push(MediaItem {
                        path: p,
                        title: title.to_string(),
                        duration,
                        kind,
                        artist: artist.to_string(),
                        album: album.to_string(),
                        genre: genre.to_string(),
                        guest: false,
                    });
                }
                ["recent", path] => {
                    let p = PathBuf::from(path);
                    if !self.recent.contains(&p) {
                        self.recent.push(p);
                    }
                }
                ["fav", path] => {
                    self.ui.favorites.insert(PathBuf::from(path));
                }
                ["prog", path, f] => {
                    if let Ok(v) = f.parse::<f32>() {
                        self.ui.progress.insert(PathBuf::from(path), v);
                    }
                }
                _ => {}
            }
        }
    }

    /// Background tag reading and saving the library every few seconds.
    pub(super) fn library_tick(&mut self, ctx: &egui::Context) {
        // finished tags
        if let Some(job) = &self.ui.lib.tag_job {
            let done: Vec<TagResult> = job.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default();
            for (p, tags) in done {
                if let Some(it) = self.playlist.iter_mut().find(|i| i.path == p) {
                    it.duration = it.duration.or(tags.duration);
                    if it.kind != MediaKind::Audio {
                        continue;
                    }
                    if !tags.title.is_empty() {
                        it.title = tags.title;
                    }
                    it.artist = tags.artist;
                    it.album = tags.album;
                    it.genre = tags.genre;
                }
            }
            let running = self.ui.lib.tag_running.as_ref().is_some_and(|r| r.load(std::sync::atomic::Ordering::Relaxed));
            if !running {
                self.ui.lib.tag_job = None;
                self.ui.lib.tag_running = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(500));
            }
        }
        if self.ui.lib.tag_job.is_none() {
            let todo: Vec<PathBuf> = self
                .playlist
                .iter()
                .filter(|i| (i.kind == MediaKind::Audio || i.duration.is_none()) && !media::is_url(&i.path) && !self.ui.lib.tagged.contains(&i.path))
                .map(|i| i.path.clone())
                .take(200)
                .collect();
            if !todo.is_empty() {
                for p in &todo {
                    self.ui.lib.tagged.insert(p.clone());
                }
                let job = Arc::new(Mutex::new(Vec::new()));
                let running = Arc::new(std::sync::atomic::AtomicBool::new(true));
                let (j2, r2) = (job.clone(), running.clone());
                std::thread::spawn(move || {
                    for p in todo {
                        if let Some(tags) = read_tags(&p) {
                            if let Ok(mut v) = j2.lock() {
                                v.push((p, tags));
                            }
                        }
                    }
                    r2.store(false, std::sync::atomic::Ordering::Relaxed);
                });
                self.ui.lib.tag_job = Some(job);
                self.ui.lib.tag_running = Some(running);
                ctx.request_repaint_after(Duration::from_millis(300));
            }
        }
        // save now and then
        let due = self.ui.lib.last_check.is_none_or(|t| t.elapsed() > Duration::from_secs(5));
        if due && self.ui.booted {
            self.ui.lib.last_check = Some(std::time::Instant::now());
            self.save_library();
        }
    }

    // ------------------------------------------------------------- tabs

    /// The chips above the Music and Videos pages.
    pub(super) fn library_tabs(&mut self, ui: &mut Ui) {
        let music = self.ui.loc.page == super::views::Page::Music;
        let tabs: &[&str] = if music { &MUSIC_TABS } else { &VIDEO_TABS };
        let cur = if music { self.ui.lib.music_tab } else { self.ui.lib.video_tab };
        let mut pick = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (i, t) in tabs.iter().enumerate() {
                let font = regular(14.0);
                let t = crate::i18n::tr(t);
                let w = d::text_width(ui, t, font.clone()) + 28.0;
                let (r, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
                let on = i == cur;
                let fill = if on { accent_bg() } else if resp.hovered() { BG_A3() } else { BG_A4() };
                ui.painter().rect_filled(r, CornerRadius::same(16), fill);
                ui.painter().text(r.center(), Align2::CENTER_CENTER, crate::i18n::trs(t), font, if on { accent() } else { FG_A2() });
                if resp.clicked() {
                    pick = Some(i);
                }
            }
            if let Some(g) = self.ui.lib.group.clone() {
                ui.add_space(12.0);
                let label = format!("{g}  \u{00d7}");
                let w = d::text_width(ui, &label, regular(14.0)) + 28.0;
                let (r, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
                ui.painter().rect_filled(r, CornerRadius::same(16), if resp.hovered() { BG_A3() } else { BG_A4() });
                ui.painter().text(r.center(), Align2::CENTER_CENTER, crate::i18n::trs(label), regular(14.0), FG_A1());
                if resp.clicked() {
                    self.ui.lib.group = None;
                }
            }
        });
        if let Some(i) = pick {
            if music {
                self.ui.lib.music_tab = i;
            } else {
                self.ui.lib.video_tab = i;
            }
            self.ui.lib.group = None;
        }
        ui.add_space(20.0);
    }

    /// The tag a grouped tab uses (album / artist / genre).
    fn group_key(&self, it: &MediaItem) -> String {
        let v = match self.ui.lib.music_tab {
            1 => it.album.clone(),
            2 => it.artist.clone(),
            3 => it.genre.clone(),
            _ => String::new(),
        };
        if v.trim().is_empty() {
            "Unknown".into()
        } else {
            v.trim().to_string()
        }
    }

    /// Whether the item passes the tab filter of the Music / Videos pages.
    pub(super) fn tab_allows(&self, it: &MediaItem) -> bool {
        use super::views::Page;
        match self.ui.loc.page {
            Page::Music => match self.ui.lib.music_tab {
                4 => self.ui.favorites.contains(&it.path),
                1..=3 => self.ui.lib.group.as_ref().is_none_or(|g| *g == self.group_key(it)),
                _ => true,
            },
            Page::Videos => self.ui.lib.video_tab == 0 || self.ui.favorites.contains(&it.path),
            _ => true,
        }
    }

    /// True when the Music page shows album / artist / genre cards.
    pub(super) fn showing_groups(&self) -> bool {
        self.ui.loc.page == super::views::Page::Music && (1..=3).contains(&self.ui.lib.music_tab) && self.ui.lib.group.is_none()
    }

    /// Album / artist / genre cards.
    pub(super) fn groups_page(&mut self, ui: &mut Ui, items: &[usize]) {
        let mut groups: Vec<(String, usize)> = Vec::new();
        for &i in items {
            let k = self.group_key(&self.playlist[i]);
            match groups.iter_mut().find(|g| g.0 == k) {
                Some(g) => g.1 += 1,
                None => groups.push((k, 1)),
            }
        }
        groups.sort_by_key(|g| g.0.to_lowercase());
        let (cols, w) = Self::card_width_pub(ui.available_width(), 200.0, 20.0);
        let side = w.min(200.0);
        let icon = ["", "album", "artist", "genre"][self.ui.lib.music_tab];
        let mut open = None;
        for chunk in groups.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                for (name, n) in chunk {
                    let (rect, resp) = ui.allocate_exact_size(vec2(w, side + 20.0 + 19.0 + 10.0 + 19.0), Sense::click());
                    let tile = Rect::from_min_size(rect.min, vec2(side, side));
                    super::views::music_tile(ui, tile, resp.hovered());
                    let _ = icon;
                    d::text_clipped(ui, pos2(rect.left(), tile.bottom() + 20.0), Align2::LEFT_TOP, name, regular(16.0), FG_A1(), side);
                    let count = format!("{n} song{}", if *n == 1 { "" } else { "s" });
                    ui.painter().text(pos2(rect.left(), tile.bottom() + 49.0), Align2::LEFT_TOP, crate::i18n::trs(count), regular(16.0), FG_A3());
                    if resp.clicked() {
                        open = Some(name.clone());
                    }
                }
            });
            ui.add_space(40.0);
        }
        if let Some(g) = open {
            self.ui.lib.group = Some(g);
        }
    }

    // --------------------------------------------------------- playlists

    pub(super) fn saved_playlists(&mut self) -> Vec<SavedPlaylist> {
        let stale = self.ui.lib.playlists_at.is_none_or(|t| t.elapsed() > Duration::from_secs(2));
        if stale {
            self.ui.lib.playlists_at = Some(std::time::Instant::now());
            let mut v = Vec::new();
            if let Some(dir) = store("Playlists") {
                if let Ok(rd) = std::fs::read_dir(&dir) {
                    for e in rd.flatten() {
                        let p = e.path();
                        if p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("m3u")) {
                            let n = std::fs::read_to_string(&p).map(|t| t.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).count()).unwrap_or(0);
                            let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Playlist").to_string();
                            let picture = PICTURES.iter().map(|x| p.with_extension(x)).find(|f| f.is_file());
                            v.push(SavedPlaylist { name, path: p, count: n, picture });
                        }
                    }
                }
            }
            v.sort_by_key(|x| x.name.to_lowercase());
            self.ui.lib.playlists = v;
        }
        self.ui.lib.playlists.clone()
    }

    pub(super) fn open_saved_playlist(&mut self, p: &Path) {
        let keep = self.ui.settings.flag("library.enqueue");
        self.play_or_enqueue(vec![p.to_path_buf()], keep);
        self.ui.in_player = self.current.is_some();
    }

    /// The items in playing order: the queue, or the whole library as sorted
    /// (folder by folder when the playlist shows as a tree).
    pub(super) fn play_order(&self) -> Vec<usize> {
        if self.ui.lib.queue.is_empty() {
            let mut v: Vec<usize> = (0..self.playlist.len()).filter(|&i| !self.playlist[i].guest).collect();
            self.sort_items(&mut v);
            if self.ui.settings.flag("interface.tree") {
                let mut folders: Vec<Option<&Path>> = Vec::new();
                let mut rank = std::collections::HashMap::new();
                for &i in &v {
                    let f = self.playlist[i].path.parent();
                    if !folders.contains(&f) {
                        rank.insert(f, folders.len());
                        folders.push(f);
                    }
                }
                v.sort_by_key(|&i| rank[&self.playlist[i].path.parent()]);
            }
            return v;
        }
        let at: std::collections::HashMap<&Path, usize> = self.playlist.iter().enumerate().map(|(i, it)| (it.path.as_path(), i)).collect();
        self.ui.lib.queue.iter().filter_map(|p| at.get(p.as_path()).copied()).collect()
    }

    /// Settings › Library › "Add the rest of the folder": queues the media of
    /// the same kind next to an opened file, in natural order. They join the
    /// library only when they are played. False when there is nothing to add.
    pub(super) fn queue_folder(&mut self, idx: usize) -> bool {
        let (path, kind) = (self.playlist[idx].path.clone(), self.playlist[idx].kind);
        if !self.ui.settings.flag("library.siblings") || media::is_url(&path) {
            return false;
        }
        let Some(dir) = path.parent() else { return false };
        let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.path())
                    .filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
                    .filter(|p| media::kind_of_ext(&p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()) == Some(kind))
                    .collect()
            })
            .unwrap_or_default();
        if v.len() < 2 || !v.contains(&path) {
            return false;
        }
        crate::matching::sort_paths(&mut v);
        let known: HashSet<PathBuf> = self.playlist.iter().map(|it| it.path.clone()).collect();
        for p in v.iter().filter(|p| !known.contains(*p)) {
            self.playlist.push(MediaItem::neighbour(p.clone(), kind));
        }
        self.ui.lib.queue = v;
        true
    }

    /// Queues everything of the item's kind, in the library's order.
    pub(super) fn queue_like(&mut self, idx: usize) {
        let kind = self.playlist[idx].kind;
        let mut v: Vec<usize> = (0..self.playlist.len()).filter(|&i| self.playlist[i].kind == kind && !self.playlist[i].guest).collect();
        self.sort_items(&mut v);
        self.set_queue(&v);
    }

    pub(super) fn set_queue(&mut self, items: &[usize]) {
        self.ui.lib.queue = items.iter().map(|&i| self.playlist[i].path.clone()).collect();
    }

    /// Moves or inserts an item in the queue.
    pub(super) fn queue_insert(&mut self, idx: usize, place: usize) {
        let mut v = self.play_order();
        let place = place - v.iter().take(place).filter(|&&i| i == idx).count();
        v.retain(|&i| i != idx);
        v.insert(place.min(v.len()), idx);
        self.set_queue(&v);
    }

    /// Takes an item out of the queue; it stays in the library.
    pub(super) fn queue_remove(&mut self, idx: usize) {
        let mut v = self.play_order();
        v.retain(|&i| i != idx);
        self.set_queue(&v);
    }

    /// Takes an item out of the library. The file stays where it is.
    pub(super) fn remove_item(&mut self, idx: usize) {
        if self.current == Some(idx) {
            self.stop_playback(false);
            self.current = None;
            self.ui.in_player = false;
        }
        let item = self.playlist.remove(idx);
        self.ui.lib.queue.retain(|p| *p != item.path);
        self.recent.retain(|p| *p != item.path);
        let shift = |i: Option<usize>| i.filter(|&i| i != idx).map(|i| if i > idx { i - 1 } else { i });
        self.current = shift(self.current);
        self.selected = shift(self.selected);
        self.log(format!("Removed \u{201c}{}\u{201d} from the library", item.title));
    }

    /// Moves a saved playlist to the Trash.
    pub(super) fn delete_saved_playlist(&mut self, p: &Path) {
        match crate::platform::trash(p) {
            Ok(_) => self.log(format!("Moved \u{201c}{}\u{201d} to the Trash", p.file_stem().and_then(|s| s.to_str()).unwrap_or(""))),
            Err(e) => self.log(format!("Couldn't remove the playlist: {e}")),
        }
        for picture in PICTURES.iter().map(|x| p.with_extension(x)).filter(|f| f.is_file()) {
            let _ = crate::platform::trash(&picture);
        }
        self.ui.lib.playlists_at = None;
    }

    /// Adds one file to the end of a saved playlist.
    fn append_to_playlist(&mut self, list: &SavedPlaylist, file: &Path) {
        use std::io::Write as _;
        let done = std::fs::OpenOptions::new().append(true).open(&list.path).and_then(|mut f| writeln!(f, "{}", file.display()));
        match done {
            Ok(()) => self.log(format!("Added to \u{201c}{}\u{201d}", list.name)),
            Err(e) => self.log(format!("Could not save playlist: {e}")),
        }
        self.ui.lib.playlists_at = None;
    }

    /// The "Add to Playlist" card: a new playlist, or one of the saved ones.
    pub(super) fn draw_add_to_playlist(&mut self, ctx: &egui::Context) {
        let Some(file) = self.ui.lib.add_to.clone() else { return };
        let lists = self.saved_playlists();
        let mut chosen: Option<Option<usize>> = None;
        let h = 110.0 + 46.0 * (lists.len() as f32 + 1.0).min(7.0);
        let open = super::cards::card(ctx, "add-to-playlist", "Add to Playlist", vec2(420.0, h), |ui, _| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                if playlist_row(ui, "add", None, crate::i18n::tr("New Playlist"), None) {
                    chosen = Some(None);
                }
                for (i, l) in lists.iter().enumerate() {
                    if playlist_row(ui, "playlist", l.picture.as_deref(), &l.name, Some(l.count)) {
                        chosen = Some(Some(i));
                    }
                }
            });
        });
        match chosen {
            Some(None) => self.ui.new_playlist = Some(super::dialogs::PlaylistDialog { files: vec![file], ..Default::default() }),
            Some(Some(i)) => self.append_to_playlist(&lists[i], &file),
            None if open => return,
            None => {}
        }
        self.ui.lib.add_to = None;
    }

    /// Saved network streams: the address lines of saved playlists.
    pub(super) fn saved_streams(&mut self) -> Vec<(String, PathBuf)> {
        let mut out = Vec::new();
        for SavedPlaylist { name, path: p, .. } in self.saved_playlists() {
            if let Ok(t) = std::fs::read_to_string(&p) {
                for l in t.lines() {
                    let l = l.trim();
                    if media::is_url(Path::new(l)) && media::capture_parts(Path::new(l)).is_none() {
                        out.push((format!("{name}  \u{00b7}  {l}"), PathBuf::from(l)));
                    }
                }
            }
        }
        for it in &self.playlist {
            if media::is_url(&it.path) && !out.iter().any(|o| o.1 == it.path) {
                out.push((it.path.display().to_string(), it.path.clone()));
            }
        }
        out
    }

    /// After an item starts: continue from its saved place (Always), or offer
    /// to (Ask). Applies however the item was opened.
    pub(super) fn offer_resume(&mut self, idx: usize) {
        self.ui.lib.resume_offer = None;
        let mode = self.ui.settings.index("playback.resume"); // 0 always, 1 ask, 2 never
        if mode == 2 {
            return;
        }
        let (Some(it), Some(d)) = (self.playlist.get(idx), self.duration) else { return };
        let Some(f) = self.ui.progress.get(&it.path).copied() else { return };
        if !(0.01..0.95).contains(&f) {
            return;
        }
        let at = d.as_secs_f32() * f;
        if mode == 0 {
            self.seek_to(Duration::from_secs_f32(at));
            self.osd(format!("Continuing from {}", crate::theme::fmt_time(Duration::from_secs_f32(at))));
        } else {
            self.ui.lib.resume_offer = Some((idx, at, std::time::Instant::now()));
        }
    }

    /// The "Continue from 12:34?" card shown for ten seconds (Ask mode).
    pub(super) fn draw_resume_offer(&mut self, ctx: &egui::Context) {
        let Some((idx, at, shown)) = self.ui.lib.resume_offer else { return };
        if self.current != Some(idx) || shown.elapsed().as_secs_f32() > 10.0 || !self.ui.in_player {
            self.ui.lib.resume_offer = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(250));
        let mut act = 0;
        egui::Area::new(egui::Id::new("resume-offer"))
            .anchor(Align2::LEFT_BOTTOM, vec2(20.0, -self.bar_clearance().max(96.0)))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let text = format!("{} {}?", crate::i18n::tr("Continue from"), crate::theme::fmt_time(Duration::from_secs_f32(at)));
                let tw = d::text_width(ui, &text, regular(14.0));
                let (rect, _) = ui.allocate_exact_size(vec2(tw + 170.0, 48.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(rect, CornerRadius::same(8), crate::design::alpha(crate::design::POPUP(), 240));
                p.text(pos2(rect.left() + 16.0, rect.center().y), Align2::LEFT_CENTER, crate::i18n::trs(&text), regular(14.0), FG_1());
                let go = Rect::from_min_size(pos2(rect.left() + tw + 30.0, rect.top() + 9.0), vec2(90.0, 30.0));
                let r = ui.interact(go, ui.id().with("resume-go"), Sense::click());
                p.rect_filled(go, CornerRadius::same(6), if r.hovered() { accent_dim() } else { accent() });
                p.text(go.center(), Align2::CENTER_CENTER, crate::i18n::trs("Continue"), medium(14.0), Color32::BLACK);
                let x = Rect::from_center_size(pos2(rect.right() - 24.0, rect.center().y), vec2(28.0, 28.0));
                let rx = ui.interact(x, ui.id().with("resume-x"), Sense::click());
                d::icon(ui, x, "close", 20.0, if rx.hovered() { FG_1() } else { FG_A2() });
                if r.clicked() {
                    act = 1;
                } else if rx.clicked() {
                    act = 2;
                }
            });
        if act == 1 {
            self.seek_to(Duration::from_secs_f32(at));
        }
        if act != 0 {
            self.ui.lib.resume_offer = None;
        }
    }
}
