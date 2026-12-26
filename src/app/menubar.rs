//! What the Mac menu bar shows and does. Every item calls a feature the app
//! already has (the same code as its buttons and panels), so the menu bar
//! and the window always agree.

use super::*;
use crate::i18n::tr;
use crate::macmenu::{self as mm, Entry, Menu, Role, CMD, CTRL, OPT, SHIFT};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct MenuBarState {
    /// A→B loop points in seconds
    pub ab: (Option<f64>, Option<f64>),
    /// capture devices, read once in the background
    capture_job: Option<Arc<Mutex<Option<(Vec<(String, String)>, Vec<(String, String)>)>>>>,
    capture: Option<Vec<(String, PathBuf)>>,
}

fn item(id: impl Into<String>, title: &str, key: &str, mods: u32, checked: bool, enabled: bool) -> Entry {
    Entry::Item { id: id.into(), title: tr(title).to_string(), key: key.to_string(), mods, checked, enabled }
}
fn plain(id: impl Into<String>, title: impl Into<String>, checked: bool) -> Entry {
    Entry::Item { id: id.into(), title: title.into(), key: String::new(), mods: 0, checked, enabled: true }
}
fn sub(title: &str, items: Vec<Entry>) -> Entry {
    Entry::Sub { title: tr(title).to_string(), items }
}

const SIZES: [(&str, f32); 3] = [("Half Size", 0.5), ("Normal Size", 1.0), ("Double Size", 2.0)];

impl VelicApp {
    fn menubar_capture(&mut self) -> Vec<(String, PathBuf)> {
        if let Some(c) = &self.ui.mb.capture {
            return c.clone();
        }
        match &self.ui.mb.capture_job {
            None => {
                let slot = Arc::new(Mutex::new(None));
                let s2 = slot.clone();
                std::thread::spawn(move || {
                    let devs = media::capture_devices();
                    if let Ok(mut g) = s2.lock() {
                        *g = Some(devs);
                    }
                });
                self.ui.mb.capture_job = Some(slot);
            }
            Some(slot) => {
                let done = slot.lock().ok().and_then(|mut g| g.take());
                if let Some(devs) = done {
                    self.ui.mb.capture_job = None;
                    // the same rows as the main menu's submenu (cameras with the default microphone, then sound only)
                    self.ui.st.capture = Some(devs);
                    let rows = self.capture_rows();
                    self.ui.mb.capture = Some(rows.clone());
                    return rows;
                }
            }
        }
        Vec::new()
    }

    fn menubar_model(&mut self) -> Vec<Menu> {
        let has = self.has_media();
        let playing = self.playing;
        let cur_path = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.path.clone());

        // ---- Velic
        let app = Menu {
            title: "Velic".into(),
            role: Role::App,
            items: vec![
                item("about", "About Velic", "", 0, false, true),
                item("updates", "Check for Updates\u{2026}", "", 0, false, true),
                Entry::Sep,
                item("settings", "Settings\u{2026}", ",", CMD, false, true),
                item("profiles", "Profiles\u{2026}", "", 0, false, true),
                Entry::Sep,
                Entry::Services,
                Entry::Sep,
                Entry::Std { title: tr("Hide Velic").into(), sel: "hide:", key: "h".into(), mods: CMD },
                Entry::Std { title: tr("Hide Others").into(), sel: "hideOtherApplications:", key: "h".into(), mods: CMD | OPT },
                Entry::Std { title: tr("Show All").into(), sel: "unhideAllApplications:", key: String::new(), mods: 0 },
                Entry::Sep,
                item("quit", "Quit Velic", "q", CMD, false, true),
            ],
        };

        // ---- File
        let mut recent: Vec<Entry> = self.recent.iter().take(10).enumerate().map(|(i, p)| plain(format!("recent:{i}"), p.file_name().and_then(|n| n.to_str()).unwrap_or("item"), false)).collect();
        if !recent.is_empty() {
            recent.push(Entry::Sep);
            recent.push(item("recent-clear", "Clear Menu", "", 0, false, true));
        }
        let mut capture: Vec<Entry> = self.menubar_capture().iter().enumerate().map(|(i, (n, _))| plain(format!("capture:{i}"), n.clone(), false)).collect();
        if capture.is_empty() {
            capture.push(item("none", "Looking for cameras\u{2026}", "", 0, false, false));
        }
        let file = Menu {
            title: tr("File").into(),
            role: Role::Normal,
            items: vec![
                item("open", "Open File\u{2026}", "o", CMD, false, true),
                item("folder", "Open Folder\u{2026}", "o", CMD | SHIFT, false, true),
                item("network", "Open Network Stream\u{2026}", "n", CMD, false, true),
                item("disc", "Open Disc\u{2026}", "d", CMD, false, true),
                sub("Open Capture Device", capture),
                sub("Open Recent", recent),
                Entry::Sep,
                item("convert", "Convert / Save\u{2026}", "s", CMD | SHIFT, false, true),
                item("stream", "Stream & Cast\u{2026}", "", 0, false, has),
                item("record", if self.is_recording() { "Stop Recording" } else { "Record" }, "r", CMD | OPT, self.is_recording(), has),
                Entry::Sep,
                item("info", "Media Information\u{2026}", "i", CMD, false, self.current.is_some() || self.selected.is_some()),
                item("reveal", crate::platform::reveal_label(), "r", CMD | SHIFT, false, cur_path.as_ref().is_some_and(|p| !media::is_url(p))),
                item("save-playlist", "Save Playlist\u{2026}", "s", CMD, false, !self.playlist.is_empty()),
                Entry::Sep,
                item("close", "Close Window", "w", CMD, false, true),
            ],
        };

        // ---- Playback
        let speeds: Vec<Entry> = [0.25_f32, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0].iter().map(|r| plain(format!("rate:{r}"), format!("{r}\u{00d7}"), (self.rate - r).abs() < 0.01)).collect();
        let mut speed_menu = vec![
            item("faster", "Faster", "=", CMD, false, has),
            item("slower", "Slower", "-", CMD, false, has),
            item("rate-normal", "Normal Speed", "", 0, false, has),
            Entry::Sep,
        ];
        speed_menu.extend(speeds);
        let chapters: Vec<Entry> = match &cur_path {
            Some(p) if !media::is_url(p) => self.chapters_of_pub(p).iter().enumerate().map(|(k, (at, n))| {
                let name = if n.is_empty() { format!("{} {}", tr("Chapter"), k + 1) } else { n.clone() };
                plain(format!("chapter:{at}"), format!("{name}  \u{00b7}  {}", theme::fmt_time(Duration::from_secs_f64(*at))), false)
            }).collect(),
            _ => Vec::new(),
        };
        let marks: Vec<Entry> = cur_path.as_ref().and_then(|p| self.ui.side.bookmarks.get(p)).map(|v| v.iter().map(|(at, n)| plain(format!("chapter:{at}"), format!("{n}  \u{00b7}  {}", theme::fmt_time(Duration::from_secs_f64(*at))), false)).collect()).unwrap_or_default();
        let mut bookmarks = vec![item("bookmark", "Add Bookmark", "b", CMD, false, has)];
        if !marks.is_empty() {
            bookmarks.push(Entry::Sep);
            bookmarks.extend(marks);
        }
        let ab_title = match self.ui.mb.ab {
            (None, _) => "A\u{2192}B Loop: Set Start",
            (Some(_), None) => "A\u{2192}B Loop: Set End",
            _ => "A\u{2192}B Loop: Turn Off",
        };
        let sleep: Vec<Entry> = super::side::SLEEP.iter().enumerate().map(|(k, (n, _))| Entry::Item { id: format!("sleep:{k}"), title: tr(n).to_string(), key: String::new(), mods: 0, checked: self.ui.side.sleep == k, enabled: true }).collect();
        let playback = Menu {
            title: tr("Playback").into(),
            role: Role::Normal,
            items: vec![
                item("play", if playing { "Pause" } else { "Play" }, "", 0, false, has || !self.playlist.is_empty()),
                item("stop", "Stop", ".", CMD, false, has),
                item("prev", "Previous", mm::LEFT, CMD, false, has),
                item("next", "Next", mm::RIGHT, CMD, false, has),
                Entry::Sep,
                item("back", "Jump Backward", mm::LEFT, CMD | OPT, false, has),
                item("fwd", "Jump Forward", mm::RIGHT, CMD | OPT, false, has),
                item("frame:1", "Next Frame", mm::RIGHT, OPT, false, has && !self.current_is_audio()),
                item("frame:-1", "Previous Frame", mm::LEFT, OPT, false, has && !self.current_is_audio()),
                item("jump", "Jump to Time\u{2026}", "j", CMD, false, has),
                sub("Playback Speed", speed_menu),
                item("reverse", "Play in Reverse", "", 0, self.engine.as_ref().is_some_and(|e| e.reverse()), has && self.duration.is_some()),
                Entry::Sep,
                item("shuffle", "Shuffle", "", 0, self.shuffle, true),
                item("repeat-one", "Repeat One", "", 0, self.repeat == RepeatMode::One, true),
                item("repeat-all", "Repeat All", "", 0, self.repeat == RepeatMode::All, true),
                item("ab", ab_title, "l", CMD, self.ui.mb.ab.1.is_some(), has),
                Entry::Sep,
                sub("Chapters", chapters),
                sub("Bookmarks", bookmarks),
                sub("Sleep Timer", sleep),
                item("quit-after", "Quit after Playback", "", 0, self.quit_after, true),
            ],
        };

        // ---- Audio
        let arows = self.audio_rows();
        let asel = self.audio_row_selected(&arows);
        let tracks: Vec<Entry> = arows.iter().enumerate().map(|(i, (n, _, _))| plain(format!("atrack:{i}"), n.clone(), asel == Some(i))).collect();
        let devs = self.output_devices();
        let cur_dev = self.current_device();
        let mut devices = vec![Entry::Item { id: "adev:".into(), title: tr("System default").into(), key: String::new(), mods: 0, checked: !devs.contains(&cur_dev), enabled: true }];
        devices.extend(devs.iter().map(|d| plain(format!("adev:{d}"), d.clone(), *d == cur_dev)));
        let vis: Vec<Entry> = super::side::VISUALIZERS.iter().enumerate().map(|(i, (_, n))| Entry::Item { id: format!("vis:{i}"), title: tr(n).to_string(), key: String::new(), mods: 0, checked: self.ui.side.st.visualizer == i, enabled: true }).collect();
        let audio = Menu {
            title: tr("Audio").into(),
            role: Role::Normal,
            items: vec![
                item("vol-up", "Increase Volume", mm::UP, CMD, false, true),
                item("vol-down", "Decrease Volume", mm::DOWN, CMD, false, true),
                item("mute", "Mute", mm::DOWN, CMD | OPT, self.muted, true),
                Entry::Sep,
                sub("Audio Track", tracks),
                sub("Audio Device", devices),
                sub("Visualizer", vis),
                Entry::Sep,
                item("audio-fx", "Equalizer & Effects\u{2026}", "e", CMD, false, true),
            ],
        };

        // ---- Video
        let aspects: Vec<Entry> = super::side::ASPECTS.iter().enumerate().map(|(i, (n, _))| Entry::Item { id: format!("aspect:{i}"), title: tr(n).to_string(), key: String::new(), mods: 0, checked: self.ui.side.st.aspect == i, enabled: true }).collect();
        let crop_sel = self.ui.settings.index("video.crop");
        let crops: Vec<Entry> = self.crop_choices().iter().enumerate().map(|(i, (n, _))| Entry::Item { id: format!("crop:{i}"), title: tr(n).to_string(), key: String::new(), mods: 0, checked: crop_sel == i, enabled: true }).collect();
        let rot: Vec<Entry> = super::side::ROTATIONS.iter().enumerate().map(|(i, n)| plain(format!("rotate:{i}"), *n, self.ui.side.st.rotate == i)).collect();
        let deint_sel = self.ui.settings.index("video.deint");
        let deint: Vec<Entry> = ["Automatic", "On", "Off"].iter().enumerate().map(|(i, n)| Entry::Item { id: format!("deint:{i}"), title: tr(n).to_string(), key: String::new(), mods: 0, checked: deint_sel == i, enabled: true }).collect();
        let vrows = self.video_rows();
        let vtracks: Vec<Entry> = vrows.iter().enumerate().map(|(i, n)| plain(format!("vtrack:{i}"), n.clone(), self.video_track == Some(i))).collect();
        let video = Menu {
            title: tr("Video").into(),
            role: Role::Normal,
            items: vec![
                item("size:0", SIZES[0].0, "0", CMD, false, true),
                item("size:1", SIZES[1].0, "1", CMD, false, true),
                item("size:2", SIZES[2].0, "2", CMD, false, true),
                item("fit", "Fit to Screen", "3", CMD, self.maximized, true),
                item("fullscreen", if self.fullscreen { "Exit Fullscreen" } else { "Enter Fullscreen" }, "f", CMD, false, true),
                item("ontop", "Float on Top", "", 0, self.ui.settings.flag("interface.ontop"), true),
                item("pip", "Picture in Picture", "p", CMD | SHIFT, self.ui.sys.pip, has),
                Entry::Sep,
                sub("Video Track", vtracks),
                sub("Aspect Ratio", aspects),
                sub("Crop", crops),
                sub("Rotate", rot),
                sub("Deinterlace", deint),
                Entry::Sep,
                item("snapshot", "Snapshot", "s", CMD | OPT, false, has && !self.current_is_audio()),
                item("video-fx", "Video Effects\u{2026}", "e", CMD | SHIFT, false, true),
            ],
        };

        // ---- Subtitles
        let srows = self.subtitle_rows();
        let cur_sub = self.ui.trk.sub_choice.clone();
        let mut stracks = vec![Entry::Item { id: "strack:off".into(), title: tr("Disabled").into(), key: String::new(), mods: 0, checked: cur_sub.is_none(), enabled: true }];
        stracks.extend(srows.iter().enumerate().map(|(i, (n, c))| plain(format!("strack:{i}"), n.clone(), cur_sub.as_ref() == Some(c))));
        let cur_sub2 = self.ui.trk.sub2.clone();
        let mut stracks2 = Vec::new();
        if self.mpv().is_some() {
            stracks2.push(Entry::Item { id: "strack2:off".into(), title: tr("Disabled").into(), key: String::new(), mods: 0, checked: cur_sub2.is_none(), enabled: true });
            stracks2.extend(srows.iter().enumerate().map(|(i, (n, c))| plain(format!("strack2:{i}"), n.clone(), cur_sub2.as_ref() == Some(c))));
        }
        let st = &self.ui.side.st;
        let sizes: Vec<Entry> = super::side::REL_SIZES.iter().enumerate().map(|(i, (n, _))| Entry::Item { id: format!("ssize:{i}"), title: tr(n).to_string(), key: String::new(), mods: 0, checked: !st.sub_precise && st.sub_rel == i, enabled: true }).collect();
        let colors: Vec<Entry> = super::side::SUB_COLORS.iter().enumerate().map(|(i, (n, _))| Entry::Item { id: format!("scolor:{i}"), title: tr(n).to_string(), key: String::new(), mods: 0, checked: st.sub_color == i, enabled: true }).collect();
        let outlines: Vec<Entry> = super::side::OUTLINES.iter().enumerate().map(|(i, (n, _))| Entry::Item { id: format!("soutline:{i}"), title: tr(n).to_string(), key: String::new(), mods: 0, checked: st.sub_outline == i, enabled: true }).collect();
        let bg_sel = self.ui.settings.index("subs.bg");
        let bgs: Vec<Entry> = ["None", "Box", "Line"].iter().enumerate().map(|(i, n)| Entry::Item { id: format!("sbg:{i}"), title: tr(n).to_string(), key: String::new(), mods: 0, checked: bg_sel == i, enabled: true }).collect();
        let subtitles = Menu {
            title: tr("Subtitles").into(),
            role: Role::Normal,
            items: vec![
                item("sub-open", "Add Subtitle File\u{2026}", "", 0, false, has),
                item("sub-online", "Find Subtitles Online\u{2026}", "", 0, false, has && crate::opensubtitles::api().is_some()),
                sub("Subtitle Track", stracks),
                sub("Second Subtitles", stracks2),
                item("sub-toggle", "Hide Subtitles", "", 0, self.ui.rt.subs_hidden, has),
                item("subseek:1", "Next Subtitle", mm::RIGHT, SHIFT, false, has && cur_sub.is_some()),
                item("subseek:-1", "Previous Subtitle", mm::LEFT, SHIFT, false, has && cur_sub.is_some()),
                Entry::Sep,
                sub("Text Size", sizes),
                sub("Text Color", colors),
                sub("Outline", outlines),
                sub("Background", bgs),
                Entry::Sep,
                item("sub-later", "Delay Subtitles", "", 0, false, has),
                item("sub-sooner", "Show Subtitles Sooner", "", 0, false, has),
                item("sub-settings", "Subtitle Settings\u{2026}", "", 0, false, true),
            ],
        };

        // ---- Window
        let window = Menu {
            title: tr("Window").into(),
            role: Role::Window,
            items: vec![
                item("minimize", "Minimize", "m", CMD, false, true),
                item("zoom", "Zoom", "", 0, false, true),
                Entry::Sep,
                item("library", "Media Library", "l", CMD | SHIFT, !self.ui.in_player, true),
                item("player", "Player", "", 0, self.ui.in_player, self.current.is_some()),
                item("playlist", "Playlist", "p", CMD | OPT, self.ui.player_panel && self.ui.in_player, true),
                item("panel", "Player Settings", "", 0, self.ui.side.open, self.ui.in_player),
                Entry::Sep,
                item("customize", "Customize Player\u{2026}", "", 0, false, true),
                item("shortcuts", "Keyboard Shortcuts\u{2026}", "k", CMD | OPT, false, true),
                item("messages", "Messages\u{2026}", "m", CMD | SHIFT, false, true),
                Entry::Sep,
                Entry::Std { title: tr("Bring All to Front").into(), sel: "arrangeInFront:", key: String::new(), mods: 0 },
            ],
        };

        // ---- Help
        let help = Menu {
            title: tr("Help").into(),
            role: Role::Help,
            items: vec![
                item("shortcuts", "Keyboard Shortcuts", "", 0, false, true),
                item("soon", "Coming soon", "", 0, false, true),
                item("licence", "Licence", "", 0, false, true),
                Entry::Sep,
                item("url:https://github.com/harshrastogii/velic#readme", "Online Documentation\u{2026}", "", 0, false, true),
                item("url:https://github.com/harshrastogii/velic/issues", "Report a Problem\u{2026}", "", 0, false, true),
            ],
        };
        let _ = CTRL;
        vec![app, file, playback, audio, video, subtitles, window, help]
    }

    /// Rebuilds the menu bar when it changed and runs chosen items.
    pub(super) fn menubar_tick(&mut self, ctx: &egui::Context) {
        if self.screenshot_path.is_some() {
            return;
        }
        let mut model = self.menubar_model();
        if self.iina_keys() {
            super::keys::retune(&mut model);
        }
        mm::set(ctx, &model);
        for id in mm::take_actions() {
            self.menubar_action(ctx, &id);
        }
        // A→B loop
        if let (Some(a), Some(b)) = self.ui.mb.ab {
            if self.mpv().is_none() && self.playing && self.position.as_secs_f64() >= b {
                self.seek_to(Duration::from_secs_f64(a));
            }
            if self.mpv().is_none() {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }
    }

    pub(super) fn side_change(&mut self, f: impl FnOnce(&mut super::side::SideState)) {
        let before = self.ui.side.st.clone();
        f(&mut self.ui.side.st);
        self.apply_side_pub(&before);
        self.save_side();
    }

    fn setting_change(&mut self, ctx: &egui::Context, key: &'static str, i: usize) {
        self.ui.settings.set(key, super::settings::Val::I(i));
        self.apply_settings_pub(ctx, key);
        self.ui.settings.save();
    }

    pub(super) fn menubar_action(&mut self, ctx: &egui::Context, id: &str) {
        // a menu choice is activity: bring auto-hidden controls back, so a
        // panel opened from the menu bar (Window › Playlist) is actually seen
        self.ui.last_pointer_move = std::time::Instant::now();
        self.ui.force_hide = false;
        let (head, arg) = id.split_once(':').unwrap_or((id, ""));
        let n: usize = arg.parse().unwrap_or(0);
        match head {
            "about" => self.show_about = true,
            "updates" => {
                self.check_updates(true);
            }
            "settings" => self.show_prefs = true,
            "profiles" => {
                self.ui.in_player = false;
                self.ui.open_popup = Some("profiles".into());
            }
            "quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            "open" => self.open_dialog(),
            "folder" | "network" | "disc" | "convert" | "stream" | "record" | "recent-clear" => {
                let a = if head == "recent-clear" { "recent-clear" } else { head };
                self.run_menu_action(ctx, a);
            }
            "recent" => {
                if let Some(p) = self.recent.get(n).cloned() {
                    self.add_paths(vec![p], true);
                }
            }
            "capture" => {
                if let Some((_, p)) = self.ui.mb.capture.as_ref().and_then(|v| v.get(n)).cloned() {
                    self.add_paths(vec![p], true);
                }
            }
            "info" => self.show_media_info = true,
            "reveal" => {
                if let Some(p) = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.path.clone()) {
                    reveal_in_finder(&p);
                }
            }
            "save-playlist" => self.save_playlist_dialog(),
            "close" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            "play" => self.toggle_play(),
            "stop" => self.stop_playback(false),
            "prev" => self.go_previous(),
            "next" => {
                if let Some(i) = self.next_index(self.repeat != RepeatMode::Off) {
                    self.play_index(i);
                }
            }
            "back" => self.seek_rel(-SHORT_JUMP),
            "fwd" => self.seek_rel(SHORT_JUMP),
            "jump" => {
                self.jump_text = theme::fmt_time(self.position);
                self.show_jump = true;
            }
            "faster" => self.step_rate(true),
            "slower" => self.step_rate(false),
            "rate-normal" => self.set_rate(1.0),
            "rate" => self.set_rate(arg.parse().unwrap_or(1.0)),
            "reverse" => {
                let on = !self.engine.as_ref().is_some_and(|e| e.reverse());
                self.set_reverse(on);
            }
            "shuffle" => self.shuffle = !self.shuffle,
            "repeat-one" => self.repeat = if self.repeat == RepeatMode::One { RepeatMode::Off } else { RepeatMode::One },
            "repeat-all" => self.repeat = if self.repeat == RepeatMode::All { RepeatMode::Off } else { RepeatMode::All },
            "ab" => {
                let now = self.position.as_secs_f64();
                self.ui.mb.ab = match self.ui.mb.ab {
                    (None, _) => {
                        self.osd(format!("Loop start: {}", theme::fmt_time(self.position)));
                        (Some(now), None)
                    }
                    (Some(a), None) if now > a + 0.5 => {
                        self.osd(format!("Looping {} \u{2192} {}", theme::fmt_time(Duration::from_secs_f64(a)), theme::fmt_time(self.position)));
                        (Some(a), Some(now))
                    }
                    (Some(a), None) => (Some(a), None),
                    _ => {
                        self.osd("Loop off");
                        (None, None)
                    }
                };
            }
            "chapter" => self.seek_to(Duration::from_secs_f64(arg.parse().unwrap_or(0.0))),
            "bookmark" => self.add_bookmark(),
            "sleep" => self.set_sleep_pub(n),
            "quit-after" => self.quit_after = !self.quit_after,
            "vol-up" => self.set_volume(self.volume + self.volume_step()),
            "vol-down" => self.set_volume(self.volume - self.volume_step()),
            "mute" => self.toggle_mute(),
            "atrack" => {
                if let Some((_, t, f)) = self.audio_rows().get(n).cloned() {
                    self.set_audio_track(t, f);
                }
            }
            "adev" => self.choose_device(arg),
            "vis" => self.side_change(|s| s.visualizer = n),
            "audio-fx" => self.open_side(super::side::SideTab::Audio),
            "size" => {
                let scale = SIZES.get(n).map(|s| s.1).unwrap_or(1.0);
                let [w, h] = self.frame_size.unwrap_or([1280, 720]);
                let ppp = ctx.pixels_per_point();
                let size = vec2(w as f32 / ppp * scale, h as f32 / ppp * scale + if self.ui.in_player { self.controls_height() } else { 0.0 });
                let size = size.max(vec2(720.0, 420.0));
                if self.fullscreen {
                    self.toggle_fullscreen(ctx);
                }
                self.maximized = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            }
            "fit" => self.toggle_maximized(ctx),
            "fullscreen" => self.toggle_fullscreen(ctx),
            "ontop" => {
                let on = !self.ui.settings.flag("interface.ontop");
                self.ui.settings.set("interface.ontop", super::settings::Val::B(on));
                self.apply_settings_pub(ctx, "interface.ontop");
                self.ui.settings.save();
            }
            "pip" => {
                if self.preview.is_some() && !self.current_is_audio() {
                    self.ui.sys.pip = !self.ui.sys.pip;
                } else {
                    self.ui.in_player = false;
                }
            }
            "vtrack" => self.set_video_track(n),
            "aspect" => self.side_change(|s| s.aspect = n),
            "crop" => self.setting_change(ctx, "video.crop", n),
            "rotate" => self.side_change(|s| s.rotate = n),
            "deint" => self.setting_change(ctx, "video.deint", n),
            "snapshot" => self.snapshot(),
            "video-fx" => self.open_side(super::side::SideTab::Video),
            "sub-open" => self.open_subtitle_dialog(),
            "sub-online" => self.find_subtitles(),
            "strack" => {
                if arg == "off" {
                    self.choose_subtitle(None);
                } else if let Some((_, c)) = self.subtitle_rows().get(n).cloned() {
                    self.choose_subtitle(Some(c));
                }
            }
            "ssize" => self.side_change(|s| {
                s.sub_precise = false;
                s.sub_rel = n;
            }),
            "scolor" => self.side_change(|s| s.sub_color = n),
            "soutline" => self.side_change(|s| s.sub_outline = n),
            "sbg" => self.setting_change(ctx, "subs.bg", n),
            "sub-later" | "sub-sooner" => {
                let d = if head == "sub-later" { 0.1 } else { -0.1 };
                self.side_change(|s| s.sub_delay = ((s.sub_delay + d) * 10.0).round() / 10.0);
                let v = self.ui.side.st.sub_delay;
                self.osd(format!("Subtitle delay {v:+.1} s"));
            }
            "sub-settings" => self.open_side(super::side::SideTab::Subtitles),
            "minimize" => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
            "zoom" => self.toggle_maximized(ctx),
            "library" => self.ui.in_player = false,
            "player" => self.ui.in_player = true,
            "playlist" => {
                if self.ui.in_player {
                    self.ui.player_panel = !self.ui.player_panel;
                } else {
                    self.ui.in_player = true;
                    self.ui.player_panel = true;
                }
            }
            "panel" => {
                if self.ui.side.open {
                    self.ui.side.open = false;
                } else {
                    self.open_side(self.ui.side.tab);
                }
            }
            "customize" => self.open_customize(),
            "shortcuts" => self.open_shortcuts(),
            "messages" => self.show_messages = true,
            "licence" => self.show_license = true,
            "soon" => self.ui.update.show_soon = true,
            "url" => {
                crate::platform::open(arg);
            }
            _ => {
                self.fine_action(ctx, head, arg);
            }
        }
    }
}
