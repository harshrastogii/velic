//! The IINA set of shortcuts (Settings › Controls › Shortcut set), and the
//! finer playback actions that shortcuts, menus and the remote share: frame
//! by frame, from subtitle to subtitle, chapters, small steps of volume,
//! delay and size.

use super::*;
use crate::macmenu::{self as mm, Entry, Menu};
use egui::{Key, Modifiers};

const N: u8 = 0;
const S: u8 = 1;
const A: u8 = 2;
/// ⌘ on a Mac, Ctrl elsewhere
const M: u8 = 4;
/// ⌃ on a Mac; with M elsewhere: Ctrl+Alt
const C: u8 = 8;

/// IINA's default keys (its iina-default-input.conf) and what each does here.
const IINA: &[(u8, Key, &str)] = &[
    (N, Key::Space, "play"),
    (N, Key::P, "play"),
    (M, Key::Period, "stop"),
    (N, Key::ArrowRight, "seek:5"),
    (N, Key::ArrowLeft, "seek:-5"),
    (S, Key::PageUp, "seek:600"),
    (S, Key::PageDown, "seek:-600"),
    (A, Key::ArrowRight, "frame:1"),
    (A, Key::ArrowLeft, "frame:-1"),
    (N, Key::Period, "frame:1"),
    (N, Key::Comma, "frame:-1"),
    (S, Key::ArrowRight, "subseek:1"),
    (S, Key::ArrowLeft, "subseek:-1"),
    (M, Key::S, "snapshot"),
    (M, Key::L, "ab"),
    (M | S, Key::L, "repeat-one"),
    (M, Key::ArrowRight, "next"),
    (M, Key::ArrowLeft, "prev"),
    (M | S, Key::Period, "chapter-step:1"),
    (M | S, Key::Comma, "chapter-step:-1"),
    (M, Key::OpenBracket, "rate-x:0.5"),
    (M, Key::CloseBracket, "rate-x:2"),
    (M | A, Key::OpenBracket, "rate-x:0.9091"),
    (M | A, Key::CloseBracket, "rate-x:1.1"),
    (M, Key::Backslash, "rate-normal"),
    (M, Key::Num0, "size:0"),
    (M, Key::Num1, "size:1"),
    (M, Key::Num2, "size:2"),
    (M, Key::Num3, "fit"),
    (M | C, Key::F, "fullscreen"),
    (N, Key::F, "fullscreen"),
    (N, Key::Enter, "fs-on"),
    (M | C, Key::T, "ontop"),
    (M | C, Key::P, "pip"),
    (M | A, Key::M, "music-mode"),
    (N, Key::ArrowUp, "vol:5"),
    (N, Key::ArrowDown, "vol:-5"),
    (A, Key::ArrowUp, "vol:1"),
    (A, Key::ArrowDown, "vol:-1"),
    (M, Key::Slash, "mute"),
    (N, Key::M, "mute"),
    (S, Key::Num9, "audio-delay:0.5"),
    (S, Key::Num0, "audio-delay:-0.5"),
    (A | S, Key::Num9, "audio-delay:0.1"),
    (A | S, Key::Num0, "audio-delay:-0.1"),
    (S, Key::Minus, "audio-delay:0"),
    (S, Key::Z, "sub-delay:-0.5"),
    (S, Key::X, "sub-delay:0.5"),
    (A | S, Key::Z, "sub-delay:-0.1"),
    (A | S, Key::X, "sub-delay:0.1"),
    (S, Key::C, "sub-delay:0"),
    (S, Key::G, "sub-size:1"),
    (S, Key::F, "sub-size:-1"),
    (N, Key::R, "sub-move:1"),
    (S, Key::R, "sub-move:-1"),
    (N, Key::T, "sub-move:-1"),
    (N, Key::V, "sub-toggle"),
    (A, Key::V, "sub2-toggle"),
    (N, Key::O, "show-time"),
    (S, Key::P, "show-time"),
    (M | C, Key::V, "cycle:video"),
    (M | C, Key::A, "cycle:audio"),
    (M | C, Key::S, "cycle:sub"),
    (N, Key::Q, "quit"),
];

fn modifiers(m: u8) -> Modifiers {
    let mut v = Modifiers::NONE;
    if m & S != 0 {
        v = v | Modifiers::SHIFT;
    }
    if m & A != 0 {
        v = v | Modifiers::ALT;
    }
    if m & M != 0 {
        v = v | Modifiers::COMMAND;
    }
    if m & C != 0 {
        v = v | if crate::platform::MAC { Modifiers::CTRL } else { Modifiers::ALT };
    }
    v
}

/// The same key as a Mac menu writes it.
fn menu_key(m: u8, k: Key) -> (String, u32) {
    let key = match k {
        Key::ArrowUp => mm::UP.into(),
        Key::ArrowDown => mm::DOWN.into(),
        Key::ArrowLeft => mm::LEFT.into(),
        Key::ArrowRight => mm::RIGHT.into(),
        Key::OpenBracket => "[".into(),
        Key::CloseBracket => "]".into(),
        Key::Period => ".".into(),
        Key::Comma => ",".into(),
        Key::Slash => "/".into(),
        Key::Backslash => "\\".into(),
        other => other.name().to_lowercase(),
    };
    let mut mods = 0;
    for (bit, flag) in [(S, mm::SHIFT), (A, mm::OPT), (M, mm::CMD), (C, mm::CTRL)] {
        if m & bit != 0 {
            mods |= flag;
        }
    }
    (key, mods)
}

/// Rewrites the menus' shortcuts to IINA's: an item IINA has a ⌘ key for
/// gets that one, and no other item keeps a key IINA uses for something else.
pub fn retune(menus: &mut [Menu]) {
    fn walk(items: &mut [Entry]) {
        for e in items {
            match e {
                Entry::Sub { items, .. } => walk(items),
                Entry::Item { id, key, mods, .. } => {
                    if let Some((m, k, _)) = IINA.iter().find(|(m, _, act)| m & M != 0 && act == id) {
                        (*key, *mods) = menu_key(*m, *k);
                    } else if !key.is_empty() && IINA.iter().any(|(m, k, _)| menu_key(*m, *k) == (key.clone(), *mods)) {
                        key.clear();
                        *mods = 0;
                    }
                }
                _ => {}
            }
        }
    }
    for m in menus {
        walk(&mut m.items);
    }
}

impl VelicApp {
    pub(super) fn iina_keys(&self) -> bool {
        self.ui.settings.index("controls.keys") == 1
    }

    /// Takes IINA's keys before Velic's own shortcuts see them.
    pub(super) fn iina_presses(&mut self, ctx: &egui::Context) {
        if !self.iina_keys() {
            return;
        }
        let mut acts: Vec<&'static str> = Vec::new();
        ctx.input_mut(|i| {
            for (m, k, act) in IINA {
                if crate::platform::pressed(i, modifiers(*m), *k) {
                    acts.push(act);
                }
            }
        });
        for act in acts {
            self.menubar_action(ctx, act);
            match act {
                "play" => self.osd(if self.playing { "Play" } else { "Pause" }),
                "mute" => self.osd(if self.muted { "Muted" } else { "Unmuted" }),
                "rate-normal" => self.osd("Speed 1.00\u{00d7}"),
                _ => {}
            }
        }
    }

    /// The actions the menu bar has no code of its own for. True when known.
    pub(super) fn fine_action(&mut self, ctx: &egui::Context, head: &str, arg: &str) -> bool {
        let x: f32 = arg.parse().unwrap_or(0.0);
        match head {
            "seek" => {
                self.seek_rel(x as f64);
                self.osd_time();
            }
            "frame" => self.frame_step(x > 0.0),
            "subseek" => self.sub_seek(x > 0.0),
            "chapter-step" => self.chapter_step(x > 0.0),
            "rate-x" => {
                self.set_rate(self.rate * x);
                self.osd(format!("Speed {:.2}\u{00d7}", self.rate));
            }
            "vol" => {
                self.set_volume(self.volume + x / 100.0);
                self.osd(format!("Volume {:.0}%", self.volume * 100.0));
            }
            "audio-delay" => {
                self.side_change(|s| s.audio_delay = if x == 0.0 { 0.0 } else { ((s.audio_delay + x) * 10.0).round() / 10.0 });
                self.osd(format!("Audio delay {:+.1} s", self.ui.side.st.audio_delay));
            }
            "sub-delay" => {
                self.side_change(|s| s.sub_delay = if x == 0.0 { 0.0 } else { ((s.sub_delay + x) * 10.0).round() / 10.0 });
                self.osd(format!("Subtitle delay {:+.1} s", self.ui.side.st.sub_delay));
            }
            "sub-size" => {
                let now = self.subtitle_size;
                self.side_change(|s| {
                    s.sub_px = if s.sub_precise { s.sub_px } else { now };
                    s.sub_px = (s.sub_px * if x > 0.0 { 1.1 } else { 1.0 / 1.1 }).clamp(10.0, 72.0);
                    s.sub_precise = true;
                });
            }
            "sub-move" => self.side_change(|s| s.sub_position = (s.sub_position + x).clamp(0.0, 100.0)),
            "sub-toggle" => {
                self.ui.rt.subs_hidden = !self.ui.rt.subs_hidden;
                self.osd(if self.ui.rt.subs_hidden { "Subtitles hidden" } else { "Subtitles shown" });
            }
            "sub2-toggle" => self.ui.rt.sub2_hidden = !self.ui.rt.sub2_hidden,
            "show-time" => self.osd_time(),
            "fs-on" => {
                if !self.fullscreen && self.ui.in_player {
                    self.toggle_fullscreen(ctx);
                }
            }
            // the library with the small player in its corner
            "music-mode" => self.ui.in_player = !self.ui.in_player,
            "cycle" => self.cycle_track(arg),
            "strack2" => {
                let c = if arg == "off" { None } else { arg.parse::<usize>().ok().and_then(|n| self.subtitle_rows().get(n).map(|r| r.1.clone())) };
                self.ui.trk.sub2 = c;
            }
            _ => return false,
        }
        true
    }

    pub(super) fn osd_time(&mut self) {
        let total = self.duration.map(theme::fmt_time).unwrap_or_else(|| "--:--".into());
        self.osd(format!("{} / {total}", theme::fmt_time(self.position)));
    }

    /// One picture on or back; playback waits there.
    pub(super) fn frame_step(&mut self, forward: bool) {
        if self.current.is_none() || self.video_track.is_none() {
            return;
        }
        if let Some(e) = &mut self.engine {
            e.pause();
        }
        self.playing = false;
        if let Some(m) = self.mpv() {
            m.run(&[if forward { "frame-step" } else { "frame-back-step" }]);
        } else {
            let fps = self.streams.as_ref().map_or(25.0, |s| if s.fps > 0.0 { s.fps } else { 25.0 });
            self.seek_rel(if forward { 1.0 } else { -1.0 } / fps);
        }
        self.osd(if forward { "Next frame" } else { "Previous frame" });
    }

    /// To the next or previous line of the subtitles.
    pub(super) fn sub_seek(&mut self, forward: bool) {
        if self.ui.trk.sub_choice.is_none() {
            self.osd("No subtitles are on");
            return;
        }
        match self.mpv() {
            Some(m) if !self.draws_subtitles() => m.run(&["sub-seek", if forward { "1" } else { "-1" }]),
            _ => {
                let at = self.position.as_secs_f64();
                let starts = self.subtitle.iter().flat_map(|t| t.cues.iter()).map(|c| c.start);
                let to = if forward { starts.filter(|s| *s > at + 0.05).reduce(f64::min) } else { starts.filter(|s| *s < at - 1.0).reduce(f64::max) };
                if let Some(t) = to {
                    self.seek_to(Duration::from_secs_f64(t));
                }
            }
        }
        self.osd(if forward { "Next subtitle" } else { "Previous subtitle" });
    }

    pub(super) fn chapter_step(&mut self, forward: bool) {
        let Some(p) = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.path.clone()) else { return };
        let list = self.chapters_of_pub(&p);
        let at = self.position.as_secs_f64();
        let to = if forward { list.iter().find(|c| c.0 > at + 0.1) } else { list.iter().rev().find(|c| c.0 < at - 3.0) };
        match to.cloned() {
            Some((t, name)) => {
                self.seek_to(Duration::from_secs_f64(t));
                let n = list.iter().position(|c| c.0 == t).unwrap_or(0) + 1;
                self.osd(if name.is_empty() { format!("{} {n}", crate::i18n::tr("Chapter")) } else { name });
            }
            None => self.osd(if list.is_empty() { "This file has no chapters" } else if forward { "This is the last chapter" } else { "This is the first chapter" }),
        }
    }

    fn cycle_track(&mut self, what: &str) {
        match what {
            "video" => {
                let n = self.video_rows().len();
                if n > 1 {
                    let t = self.video_track.map_or(0, |t| (t + 1) % n);
                    self.set_video_track(t);
                    let name = self.video_rows()[t].clone();
                    self.osd(name);
                }
            }
            "audio" => {
                let rows = self.audio_rows();
                if rows.len() > 1 {
                    let k = self.audio_row_selected(&rows).map_or(0, |k| (k + 1) % rows.len());
                    let (name, t, f) = rows[k].clone();
                    self.set_audio_track(t, f);
                    self.osd(name);
                }
            }
            _ => {
                let rows = self.subtitle_rows();
                let at = self.ui.trk.sub_choice.as_ref().and_then(|c| rows.iter().position(|r| r.1 == *c));
                let next = at.map_or(0, |k| k + 1);
                match rows.get(next).cloned() {
                    Some((name, c)) => {
                        self.choose_subtitle(Some(c));
                        self.osd(name);
                    }
                    None => {
                        self.choose_subtitle(None);
                        self.osd("No subtitles");
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, key: &str, mods: u32) -> Entry {
        Entry::Item { id: id.into(), title: id.into(), key: key.into(), mods, checked: false, enabled: true }
    }

    #[test]
    fn no_key_does_two_things() {
        for (i, a) in IINA.iter().enumerate() {
            assert!(!IINA[i + 1..].iter().any(|b| b.0 == a.0 && b.1 == a.1), "{a:?}");
        }
    }

    #[test]
    fn menus_take_the_iina_keys() {
        // Velic saves the playlist with ⌘S; IINA takes a screenshot with it
        let mut m = vec![Menu { title: "x".into(), role: mm::Role::Normal, items: vec![item("save-playlist", "s", mm::CMD), item("snapshot", "s", mm::CMD | mm::OPT), item("open", "o", mm::CMD)] }];
        retune(&mut m);
        assert_eq!(m[0].items, vec![item("save-playlist", "", 0), item("snapshot", "s", mm::CMD), item("open", "o", mm::CMD)]);
    }
}
