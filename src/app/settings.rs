//! The Settings window (Figma frames "Settings - …", 1048×865): a category
//! sidebar and a page of titled sections with toggles, dropdowns, segmented
//! values, sliders, fields and buttons. Every row of the Figma pages is here;
//! the rows the player supports are wired to it in `apply_settings`.

use super::*;
use crate::design::{self as d, *};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui, Vec2};
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub enum Ctl {
    Toggle(bool),
    Drop(&'static [&'static str], usize),
    Seg(&'static [&'static str], usize),
    /// min, max, step, default, three labels (min / mid / max)
    Slider(f32, f32, f32, f32, [&'static str; 3]),
    Field(&'static str),
    Browse,
    Button(&'static str),
    Swatches,
    StartupVolume,
    /// an effect group from `effects` (Expand / Collapse Settings)
    Effect(u8),
    /// a plain ticked range (min, max, default, tick intervals), no labels
    Bare(f32, f32, f32, u8),
    /// a range that snaps to labelled stops (stored as the stop index)
    Steps(&'static [&'static str], usize),
    /// a 32-pt text field in a 42-pt row
    Field32(&'static str),
    /// 210-pt field + Browse button, 32 pt tall
    Browse32,
    /// a 320-pt wide flat button
    WideButton(&'static str),
    /// a ticked range with min / mid / max labels under it (67-pt row)
    Range(f32, f32, f32, u8, [&'static str; 3]),
    /// a colour value: hex text and a swatch in a 320×32 well (click cycles)
    Color(&'static [&'static str], usize),
    /// a section title inside the Advanced Options rows
    Heading,
    /// the add-on list with its search field and buttons
    Addons,
}

/// Rows whose key ends in `~N` mirror the setting before the `~`
/// (the Figma pages repeat a few rows).
pub fn base_key(key: &'static str) -> &'static str {
    match key.find('~') {
        Some(i) => &key[..i],
        None => key,
    }
}

// Field rows the Figma pages draw 46 pt tall (the rest are 48).
thread_local! {
    /// Reset all settings asks twice: the first click arms it for a few seconds.
    static RESET_ARMED: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
}
fn reset_armed() -> bool {
    RESET_ARMED.with(|c| c.get().is_some_and(|t| t.elapsed().as_secs_f32() < 5.0))
}

const SHORT_FIELDS: [&str; 5] = ["privacy.filter", "privacy.lastfm_user", "privacy.lastfm_token", "privacy.lastfm_url", "playback.sub_track"];

pub struct Row {
    pub key: &'static str,
    pub label: &'static str,
    pub info: bool,
    pub ctl: Ctl,
}

pub struct Section {
    pub title: &'static str,
    pub rows: Vec<Row>,
}

pub struct PageDef {
    pub name: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub group: &'static str,
    pub sections: Vec<Section>,
}

#[derive(Clone, Debug)]
pub enum Val {
    B(bool),
    I(usize),
    F(f32),
    S(String),
}

#[derive(Default)]
pub struct SettingsState {
    pub page: usize,
    pub search: String,
    pub values: HashMap<&'static str, Val>,
    pub advanced: bool,
    /// a one-shot scroll offset (screenshots)
    pub scroll_to: Option<f32>,
    /// the add-on list's search text
    pub addon_search: String,
    /// options read from the system for some dropdowns (devices, drives …)
    pub dyn_opts: HashMap<&'static str, Vec<String>>,
}

fn r(key: &'static str, label: &'static str, ctl: Ctl) -> Row {
    Row { key, label, info: true, ctl }
}
fn rn(key: &'static str, label: &'static str, ctl: Ctl) -> Row {
    Row { key, label, info: false, ctl }
}
fn s(title: &'static str, rows: Vec<Row>) -> Section {
    Section { title, rows }
}

const ON: Ctl = Ctl::Toggle(true);
const OFF: Ctl = Ctl::Toggle(false);

pub fn pages() -> &'static [PageDef] {
    static PAGES: std::sync::OnceLock<Vec<PageDef>> = std::sync::OnceLock::new();
    PAGES.get_or_init(|| {
        let mut all = vec![
            PageDef { name: "General", title: "Global Settings", icon: "preferences", group: "App", sections: vec![
                s("Appearance", vec![
                    rn("general.language", "Interface language", Ctl::Drop(&["English", "Deutsch", "Español", "Français", "Italiano", "日本語", "Português", "Русский", "中文"], 0)),
                    rn("general.theme", "Theme", Ctl::Seg(&["Dark", "Light", "System"], 0)),
                    rn("general.accent", "Accent color", Ctl::Swatches),
                ]),
                s("Startup", vec![
                    r("general.confirm", "Show confirmation and error dialogs", OFF),
                    r("general.updates", "Check for updates automatically", ON),
                ]),
                s("Default Player", vec![
                    rn("general.default_video", "Open videos with Velic", Ctl::Button("Set as default")),
                    rn("general.default_audio", "Open music with Velic", Ctl::Button("Set as default")),
                ]),
                s("Diagnostics", vec![
                    r("general.devmode", "Developer mode", OFF),
                    r("general.savelog", "Save a log", OFF),
                    r("general.logfile", "Log file", Ctl::Browse),
                    r("general.logdetails", "Log details", Ctl::Drop(&["Errors only", "Errors and warnings", "Everything (debug)"], 0)),
                ]),
                s("", vec![
                    r("general.minorwarn", "Show minor warnings", OFF),
                    r("general.cmdline", "Additional command line options", Ctl::Field("")),
                    r("general.logformat", "Log format", Ctl::Drop(&["Plain text", "HTML"], 0)),
                    r("general.stats", "Collect playback statistics", ON),
                    r("general.openconfig", "Open configurations folder", Ctl::Button("Open")),
                    r("general.reset", "Reset all settings", Ctl::Button("Reset")),
                    rn("general.devheading", "Developer Options", Ctl::Heading),
                    r("general.syslog", "Write to the system log", OFF),
                    r("general.syslogdebug", "Include debug messages in the system log", OFF),
                    r("general.syslogid", "System log identity", Ctl::Field32("")),
                    r("general.syslogfacility", "System log facility", Ctl::Drop(&["User", "Daemon", "Local0", "Local1", "Local2", "Local3", "Local4", "Local5", "Local6", "Local7"], 0)),
                ]),
            ]},
            PageDef { name: "Interface", title: "Interface Settings", icon: "interface", group: "App", sections: vec![
                s("Skin", vec![
                    r("interface.customskin", "Use a custom skin", OFF),
                    r("interface.skinfile", "Skin file", Ctl::Browse),
                ]),
                s("Window", vec![
                    r("interface.embed", "Play video inside main window", ON),
                    r("interface.resize", "Resize window to fit video", Ctl::Drop(&["Never", "When the video is larger", "Always"], 0)),
                    rn("interface.remember", "Remember window size and position", ON),
                    r("interface.ontop", "Keep window above other windows", OFF),
                    r("interface.decorations", "Show window decorations", ON),
                    r("interface.title_filename", "Show the file name in the title bar", ON),
                    r("interface.fs_screen", "Open fullscreen on", Ctl::Drop(&["Current screen", "Primary screen"], 0)),
                ]),
                s("Playback Controls", vec![
                    r("interface.compact", "Start in compact mode", OFF),
                    r("interface.autohide", "Auto-hide the controls", Ctl::Drop(&["Never", "Always", "In fullscreen only"], 2)),
                    rn("interface.hide_after", "Hide after", Ctl::Slider(0.0, 10.0, 0.5, 0.5, ["0 s", "5 s", "10s"])),
                    r("interface.fs_controls", "Show controls in fullscreen", ON),
                ]),
                s("Notifications and System Tray", vec![
                    r("interface.tray", "Show a system tray icon", ON),
                    r("interface.tray_min", "Start minimized to the tray", OFF),
                    r("interface.popup", "Show a popup when the track changes", Ctl::Drop(&["Never", "When minimized", "Always"], 1)),
                    rn("interface.popup_secs", "Popup duration", Ctl::Slider(0.0, 10.0, 0.5, 5.0, ["0 s", "5 s", "10s"])),
                ]),
                s("Playlist", vec![
                    r("interface.tree", "Show the playlist as a tree", ON),
                ]),
                s("", vec![]),
            ]},
            PageDef { name: "Privacy", title: "Privacy Settings", icon: "privacy", group: "App", sections: vec![
                s("History", vec![
                    r("privacy.recent", "Save recently played items", ON),
                    r("privacy.position", "Remember the playback position", ON),
                    r("privacy.filter", "Never remember items matching", Ctl::Field("")),
                    r("privacy.clear", "Clear history now", Ctl::Button("Clear")),
                ]),
                s("Network", vec![
                    r("privacy.fetch", "Fetch titles and cover art from the internet", OFF),
                    r("privacy.lastfm", "Submit played tracks to last.fm", OFF),
                    r("privacy.lastfm_user", "Last.fm username", Ctl::Field("")),
                    r("privacy.lastfm_token", "Access token", Ctl::Field("")),
                    r("privacy.lastfm_url", "Last.fm submission URL", Ctl::Field("")),
                ]),
            ]},
            PageDef { name: "Controls", title: "Mouse, Keyboard & Remote Controls", icon: "hotkeys", group: "App", sections: vec![
                s("Keyboard Shortcuts", vec![
                    rn("controls.keys", "Shortcut set", Ctl::Drop(&["Velic", "IINA"], 0)),
                    rn("controls.mediakeys", "Media keys and Now Playing", ON),
                    rn("controls.edit", "Defaults", Ctl::WideButton("Edit Keyboard Shortcuts")),
                    rn("controls.reset", "Reset all shortcuts", Ctl::WideButton("Reset")),
                ]),
                s("Skip Amounts", vec![
                    rn("controls.vshort", "Very short skip", Ctl::Field("3 s")),
                    rn("controls.short", "Short skip", Ctl::Field("10 s")),
                    rn("controls.medium", "Medium skip", Ctl::Field("60 s")),
                    rn("controls.long", "Long skip", Ctl::Field("300 s")),
                ]),
                s("Mouse", vec![
                    rn("controls.click", "Single click on the video", Ctl::Drop(&["Play / Pause", "Nothing"], 0)),
                    rn("controls.dclick", "Double click on the video", Ctl::Drop(&["Toggle fullscreen", "Nothing"], 0)),
                    rn("controls.wheel", "Scroll wheel", Ctl::Drop(&["Volume", "Seek", "Nothing"], 0)),
                    rn("controls.hwheel", "Horizontal scroll", Ctl::Drop(&["Seek", "Volume", "Nothing"], 0)),
                    rn("controls.reverse", "Reverse scroll direction", OFF),
                ]),
                s("Remotes", vec![
                    rn("controls.web", "Web remote control", OFF),
                    rn("controls.port", "Port", Ctl::Field("")),
                    // the live address, so a phone can open it (it was only in a 4-second message)
                    rn("controls.web_addr", "Address", Ctl::Button("Open")),
                ]),
                s("", vec![]),
            ]},
            PageDef { name: "Playback", title: "Playback Preferences", icon: "playback", group: "Media", sections: vec![
                s("Startup", vec![
                    r("playback.resume", "Continue where you left off", Ctl::Drop(&["Always", "Ask", "Never"], 0)),
                    r("playback.autostart", "Start playing as soon as a file opens", ON),
                    rn("playback.speed", "Default playback speed", Ctl::Steps(&["0.25", "0.5", "0.75", "1", "1.25", "1.5", "1.75", "2"], 3)),
                    r("playback.pause_other", "Pause when another app uses audio", OFF),
                ]),
                s("Tracks", vec![
                    r("playback.quality", "Preferred video quality", Ctl::Drop(&["Best available", "1080p", "720p", "480p"], 0)),
                    r("playback.menu_lang", "Preferred menu language", Ctl::Drop(&["English", "System language"], 0)),
                    r("playback.audio_track", "Default audio track", Ctl::Field("1")),
                    r("playback.sub_track", "Default subtitle track", Ctl::Field("1")),
                ]),
                s("Order", vec![
                    r("playback.repeat", "Repeat", Ctl::Drop(&["Off", "All", "One"], 0)),
                    r("playback.shuffle", "Shuffle", OFF),
                    r("playback.stop_each", "Stop after each item", OFF),
                    r("playback.finish", "When playback finishes", Ctl::Drop(&["Stop", "Quit"], 0)),
                ]),
                s("Seeking", vec![
                    r("playback.precise", "Seek precisely", OFF),
                    r("playback.scrub_thumbs", "Show thumbnail while scrubbing", ON),
                ]),
                s("Files & Discs", vec![
                    r("playback.drive", "Default optical drive", Ctl::Drop(&["-"], 0)),
                    r("playback.avi", "Repair damaged AVI files", Ctl::Drop(&["Ask", "Always", "Never"], 0)),
                    r("playback.mkv", "Load matching .mkv files from the same folder", ON),
                ]),
                s("", vec![
                    r("playback.timeshift_dir", "Time-shift buffer folder", Ctl::Browse32),
                    r("playback.timeshift_size", "Time-shift buffer size", Ctl::Drop(&["Small", "Medium", "Large"], 1)),
                ]),
            ]},
            PageDef { name: "Video", title: "Video Defaults", icon: "video", group: "Media", sections: vec![
                s("Output", vec![
                    r("video.enable", "Enable video", ON),
                    r("video.fullscreen", "Start videos in fullscreen", OFF),
                    r("video.screensaver", "Stop the screensaver during playback", ON),
                    r("video.wallpaper", "Play video as desktop wallpaper", OFF),
                ]),
                s("Picture", vec![
                    rn("video.hue", "Hue", Ctl::Bare(-180.0, 180.0, 0.0, 2)),
                    rn("video.brightness", "Brightness", Ctl::Bare(0.0, 2.0, 1.0, 2)),
                    rn("video.contrast", "Contrast", Ctl::Bare(0.0, 2.0, 1.0, 2)),
                    rn("video.saturation", "Saturation", Ctl::Bare(0.0, 3.0, 1.0, 3)),
                    rn("video.gamma", "Gamma", Ctl::Bare(0.01, 10.0, 1.0, 10)),
                    rn("video.reset", "Reset picture", Ctl::Button("Reset")),
                ]),
                s("Deinterlacing", vec![
                    r("video.deint", "Deinterlacing", Ctl::Drop(&["Automatic", "On", "Off"], 0)),
                    r("video.deint_method", "Method", Ctl::Drop(&["Automatic", "Blend", "Bob", "Linear", "Yadif"], 0)),
                ]),
                s("Framing", vec![
                    r("video.aspect", "Aspect ratio", Ctl::Drop(&["Automatic", "16:9", "4:3", "1:1", "21:9"], 0)),
                    r("video.crop", "Crop", Ctl::Drop(&["None", "16:9", "4:3", "1:1"], 0)),
                    r("video.scale", "Scale video to the window", ON),
                    r("video.zoom", "Zoom", Ctl::Drop(&["Fit", "1:4", "1:2", "1:1", "2:1"], 0)),
                    r("video.position", "Position in the window", Ctl::Drop(&["Center", "Top", "Bottom"], 0)),
                ]),
                s("Snapshots", vec![
                    r("video.snap_dir", "Save to", Ctl::Browse32),
                    r("video.snap_prefix", "File name prefix", Ctl::Field32("velic-")),
                    r("video.snap_format", "Format", Ctl::Drop(&["PNG", "JPG"], 0)),
                    r("video.snap_size", "Size", Ctl::Drop(&["Same as video", "Custom"], 0)),
                    r("video.snap_seq", "Number files sequentially", ON),
                    rn("video.snap_subs", "Include the subtitles", OFF),
                    r("video.snap_preview", "Show a preview after capture", ON),
                ]),
                s("", vec![
                    r("video.custom_aspects", "Custom aspect ratios", Ctl::Field32("")),
                    r("video.custom_crops", "Custom crop ratios", Ctl::Field32("")),
                    r("video.monitor_par", "Monitor pixel aspect ratio", Ctl::Field32("1:1")),
                    rn("video.fx_essential", "Essential", Ctl::Effect(super::effects::ESSENTIAL)),
                    rn("video.colors", "Colors", Ctl::Effect(super::effects::COLORS)),
                    rn("video.fx_crop", "Crop", Ctl::Effect(super::effects::CROP)),
                ]),
            ]},
            PageDef { name: "Audio", title: "Audio Defaults", icon: "audio", group: "Media", sections: vec![
                s("Output", vec![
                    r("audio.enable", "Enable audio", ON),
                    r("audio.device", "Output device", Ctl::Drop(&["System default"], 0)),
                    r("audio.speakers", "Speaker setup", Ctl::Drop(&["Automatic", "Stereo", "5.1", "7.1"], 0)),
                ]),
                s("Volume", vec![
                    rn("audio.max_volume", "Maximum volume", Ctl::Range(100.0, 300.0, 200.0, 8, ["100%", "200%", "300%"])),
                    r("audio.startup_volume", "Startup volume", Ctl::StartupVolume),
                    r("audio.volume_step", "Volume step", Ctl::Field("4.88 %")),
                ]),
                s("Loudness", vec![
                    r("audio.normalize", "Normalize loudness", OFF),
                    r("audio.target", "Target level", Ctl::Field("Automatic")),
                    r("audio.night", "Night mode", OFF),
                    r("audio.replay_gain", "Replay gain", Ctl::Drop(&["Off", "Track", "Album"], 0)),
                    r("audio.preamp", "Replay gain preamp", Ctl::Field("0.0")),
                ]),
                s("Effects", vec![
                    r("audio.eq", "Equalizer", OFF),
                    r("audio.eq_preset", "Equalizer preset", Ctl::Drop(&["None", "Flat", "Classical", "Club", "Dance", "Full bass", "Full bass and treble", "Full treble", "Headphones", "Large hall", "Live", "Party", "Pop", "Reggae", "Rock", "Ska", "Soft", "Soft rock", "Techno"], 0)),
                    rn("audio.fx_eq", "Equalizer bands", Ctl::Effect(super::effects::EQUALIZER)),
                    r("audio.two_pass", "Two-pass", OFF),
                    r("audio.spatial", "Spatial audio", OFF),
                    r("audio.spatial_mode", "Spatial audio mode", Ctl::Drop(&["Headphone virtualization", "Stereo widening"], 0)),
                    r("audio.stereo", "Stereo widening", OFF),
                    r("audio.compressor", "Compressor", OFF),
                    r("audio.pitch", "Pitch shift", Ctl::Field("0.00")),
                    r("audio.chorus", "Chorus/flanger", OFF),
                    r("audio.karaoke", "Karaoke", OFF),
                ]),
                s("Tracks", vec![
                    rn("audio.lang", "Preferred audio language", Ctl::Drop(&["System language", "English", "Original"], 0)),
                    rn("audio.delay", "Audio delay", Ctl::Field("0.00")),
                ]),
                s("Visualization", vec![
                    rn("audio.visualizer", "Visualizer", Ctl::Drop(&["None", "Spectrum", "Scope", "VU meter"], 0)),
                ]),
                s("", vec![
                    rn("audio.fx_spatial", "Spatializer", Ctl::Effect(super::effects::SPATIALIZER)),
                    rn("audio.fx_stereo", "Stereo widener", Ctl::Effect(super::effects::STEREO)),
                    rn("audio.fx_comp", "Compressor", Ctl::Effect(super::effects::COMPRESSOR)),
                ]),
            ]},
            PageDef { name: "Subtitles", title: "Subtitle Defaults", icon: "subtitles", group: "Media", sections: vec![
                s("Tracks & Languages", vec![
                    r("subs.enable", "Enable subtitles", ON),
                    r("subs.lang", "Preferred language", Ctl::Drop(&["System language", "English"], 0)),
                    r("subs.encoding", "Text encoding", Ctl::Drop(&["Automatic", "UTF-8", "Windows-1252", "ISO-8859-1", "Central European", "Cyrillic", "Cyrillic (KOI8-R)", "Greek", "Turkish", "Hebrew", "Arabic", "Baltic", "Vietnamese", "Thai", "Japanese", "Simplified Chinese", "Traditional Chinese", "Korean"], 0)),
                ]),
                s("Loading Subtitles", vec![
                    r("subs.autoload", "Load subtitle files automatically", ON),
                    r("subs.matching", "File name matching", Ctl::Drop(&["Title with extra characters", "Exact title", "Any file in the folder"], 0)),
                ]),
                s("Appearance", vec![
                    r("subs.font", "Font", Ctl::Field("System, sans-serif")),
                    r("subs.size_values", "Size values", Ctl::Seg(&["Relative", "Pixels"], 0)),
                    rn("subs.size", "Font size", Ctl::Drop(&["Automatic", "Small", "Normal", "Large", "Larger"], 0)),
                    rn("subs.bold", "Bold", OFF),
                    rn("subs.color", "Text color", Ctl::Color(&["#FFFFFF", "#FFE040", "#40E0FF"], 0)),
                    rn("subs.opacity", "Text opacity", Ctl::Range(0.0, 100.0, 100.0, 10, ["0%", "50%", "100%"])),
                    rn("subs.outline", "Outline thickness", Ctl::Drop(&["None", "Thin", "Normal", "Thick"], 2)),
                    rn("subs.outline_color", "Outline color", Ctl::Color(&["#000000", "#404040"], 0)),
                    rn("subs.shadow", "Shadow", ON),
                    rn("subs.shadow_color", "Shadow color", Ctl::Color(&["#000000", "#404040"], 0)),
                    rn("subs.shadow_dist", "Shadow distance", Ctl::Drop(&["Small", "Medium", "Large"], 0)),
                    rn("subs.bg", "Background", Ctl::Drop(&["None", "Box", "Line"], 0)),
                    rn("subs.bg_color", "Background color", Ctl::Color(&["#000000", "#404040"], 0)),
                    rn("subs.bg_opacity", "Background opacity", Ctl::Slider(0.0, 100.0, 1.0, 50.0, ["0%", "50%", "100%"])),
                    rn("subs.vpos", "Vertical position", Ctl::Drop(&["Bottom", "Top"], 0)),
                ]),
                s("Timing", vec![
                    rn("subs.delay", "Subtitle delay", Ctl::Slider(-5.0, 5.0, 0.1, 0.0, ["-5 s", "0 s", "+5 s"])),
                ]),
                s("On-Screen Messages", vec![
                    r("subs.osd_feedback", "Show feedback for shortcuts", ON),
                    rn("subs.osd_secs", "Show feedback for", Ctl::Slider(0.5, 5.0, 0.5, 1.5, ["0.5 s", "", "5 s"])),
                    r("subs.osd_filename", "Show filename when a video starts", ON),
                    rn("subs.osd_name_secs", "Show filename for", Ctl::Slider(1.0, 10.0, 0.5, 3.0, ["1 s", "", "10 s"])),
                ]),
                s("", vec![]),
            ]},
            PageDef { name: "Library", title: "Playlists, Folders & Files", icon: "folder", group: "Media", sections: vec![
                s("Opening Files", vec![
                    r("library.one_window", "Only allow one Velic window", Ctl::Toggle(!crate::platform::MAC)),
                    r("library.fm", "Apply to files opened from the file manager", ON),
                    r("library.enqueue", "Add to the playlist instead of replacing it", OFF),
                    r("library.folder", "When opening a folder", Ctl::Drop(&["Include subfolders", "Only this folder"], 0)),
                    rn("library.siblings", "Queue the rest of the folder when a file is opened", ON),
                    r("library.hidden", "Show hidden files", OFF),
                ]),
                s("Metadata & Artwork", vec![
                    r("library.fetch", "Fetch titles and artwork", Ctl::Drop(&["From the file only", "From the internet too"], 0)),
                    r("library.medialib", "Use the media library", ON),
                ]),
                s("", vec![]),
            ]},
            PageDef { name: "Network", title: "Network Connections & Security", icon: "streaming", group: "System", sections: vec![
                s("Buffering", vec![
                    r("network.buffering", "Buffering", Ctl::Drop(&["Lowest latency", "Low", "Normal", "High", "Highest", "Custom"], 2)),
                    rn("network.local", "Local files", Ctl::Field("300 ms")),
                    rn("network.discs", "Discs", Ctl::Field("300 ms")),
                    rn("network.streams", "Network streams", Ctl::Field("1000 ms")),
                    rn("network.live", "Live capture", Ctl::Field("300 ms")),
                ]),
                s("Proxy", vec![
                    r("network.proxy", "HTTP proxy", Ctl::Field("System proxy")),
                    r("network.proxy_pw", "HTTP proxy password", Ctl::Field("")),
                ]),
                s("Security", vec![
                    r("network.verify", "Verify certificates against the system trust store", ON),
                    r("network.cipher", "Cipher preference", Ctl::Drop(&["Balanced", "Most secure", "Most compatible"], 0)),
                ]),
                s("", vec![]),
            ]},
            PageDef { name: "Performance", title: "Performance Settings", icon: "preferences", group: "System", sections: vec![
                s("Decoding", vec![
                    r("perf.hw", "Hardware-accelerated decoding", Ctl::Drop(&["Automatic", "VideoToolbox", "Disabled"], 0)),
                    r("perf.post", "Video post-processing", Ctl::Drop(&["Off", "Low", "Medium", "High"], 0)),
                    r("perf.loopfilter", "Skip the H.264 loop filter", Ctl::Drop(&["Never", "Non-reference frames", "Always"], 0)),
                    r("perf.threads", "Decoding threads", Ctl::Field("Automatic")),
                ]),
                s("Smooth Playback", vec![
                    rn("perf.drop", "Drop frames when the system can't keep up", ON),
                    rn("perf.rt", "Give Velic real-time priority", OFF),
                    r("perf.priority", "Process priority", Ctl::Field("0")),
                    rn("perf.rescan", "Rescan plugins", Ctl::WideButton("Rescan")),
                ]),
                s("", vec![
                    rn("perf.dev_heading", "Developer", Ctl::Heading),
                    r("perf.encoder", "Encoder", Ctl::Drop(&["Automatic"], 0)),
                    r("perf.decoder", "Decoder", Ctl::Drop(&["Automatic"], 0)),
                    r("perf.clock_sync", "Clock synchronisation", Ctl::Drop(&["Default", "Disable", "Enable"], 0)),
                    r("perf.clock_jitter", "Clock jitter", Ctl::Field("5000 ms")),
                    r("perf.clock_avg", "Clock reference averaging", Ctl::Field("40")),
                ]),
            ]},
            PageDef { name: "Recording", title: "Recording, Casting & Streaming Out", icon: "record", group: "System", sections: vec![
                s("Recording", vec![
                    r("rec.dir", "Save recordings to", Ctl::Browse),
                    rn("rec.remux", "Record without re-encoding when possible", ON),
                ]),
                s("Casting", vec![
                    rn("rec.discover", "Discover cast devices", ON),
                    r("rec.quality", "Cast quality", Ctl::Drop(&["Automatic", "High", "Medium", "Low"], 0)),
                ]),
                s("Streaming", vec![
                    rn("rec.local", "Play locally while streaming", ON),
                    rn("rec.audio", "Include audio", ON),
                    rn("rec.video", "Include video", ON),
                    rn("rec.subs", "Include subtitles", ON),
                    r("rec.preset", "Encoding preset", Ctl::Drop(&["Ultrafast", "Fast", "Medium", "Slow"], 2)),
                    r("rec.tuning", "Tuning", Ctl::Drop(&["None", "Film", "Animation", "Grain"], 0)),
                ]),
                s("", vec![]),
            ]},
            PageDef { name: "Extensions", title: "Add-ons & Scripts", icon: "plugins", group: "System", sections: vec![
                s("Add-ons", vec![
                    rn("ext.list", "", Ctl::Addons),
                    rn("ext.load", "Load add-ons on startup", ON),
                ]),
                s("", vec![]),
            ]},
        ];
        // what this system has nothing to offer for
        for s in all.iter_mut().flat_map(|p| p.sections.iter_mut()) {
            s.rows.retain(|r| !crate::platform::hidden_setting(r.key));
        }
        all
    })
}

fn default_of(ctl: &Ctl) -> Val {
    match *ctl {
        Ctl::Toggle(b) => Val::B(b),
        Ctl::Drop(_, i) | Ctl::Seg(_, i) => Val::I(i),
        Ctl::Slider(_, _, _, v, _) | Ctl::Bare(_, _, v, _) | Ctl::Range(_, _, v, _, _) => Val::F(v),
        Ctl::Steps(_, i) | Ctl::Color(_, i) => Val::I(i),
        Ctl::Heading | Ctl::Addons => Val::B(false),
        Ctl::Field(t) | Ctl::Field32(t) => Val::S(t.to_string()),
        Ctl::Browse32 => Val::S(String::new()),
        Ctl::WideButton(_) => Val::B(false),
        Ctl::Swatches | Ctl::StartupVolume => Val::I(0),
        Ctl::Browse => Val::S(String::new()),
        Ctl::Button(_) => Val::B(false),
        Ctl::Effect(_) => Val::I(0),
    }
}

/// The row key as a `'static` str (for keys typed at run time).
pub fn static_key(key: &str) -> Option<&'static str> {
    find_row(key).map(|r| r.key)
}

fn find_row(key: &str) -> Option<&'static Row> {
    pages().iter().flat_map(|p| p.sections.iter()).flat_map(|s| s.rows.iter()).find(|r| r.key == key)
}

impl SettingsState {
    pub fn get(&self, key: &'static str) -> Val {
        let key = base_key(key);
        self.values
            .get(key)
            .cloned()
            .unwrap_or_else(|| find_row(key).map(|r| default_of(&r.ctl)).unwrap_or(Val::B(false)))
    }
    pub fn flag(&self, key: &'static str) -> bool {
        matches!(self.get(key), Val::B(true))
    }
    pub fn index(&self, key: &'static str) -> usize {
        match self.get(key) {
            Val::I(i) => i,
            _ => 0,
        }
    }
    pub fn number(&self, key: &'static str) -> f32 {
        match self.get(key) {
            Val::F(f) => f,
            Val::S(s) => s.trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.').trim().parse().unwrap_or(0.0),
            Val::I(i) => i as f32,
            Val::B(b) => b as u8 as f32,
        }
    }
    pub fn set(&mut self, key: &'static str, v: Val) {
        self.values.insert(base_key(key), v);
    }
    /// A field the user typed into (None while it still shows its placeholder).
    pub fn user_text(&self, key: &'static str) -> Option<String> {
        match self.values.get(base_key(key)) {
            Some(Val::S(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
            _ => None,
        }
    }
    /// The number typed into a field, if the user typed one.
    pub fn user_number(&self, key: &'static str) -> Option<f32> {
        let t = self.user_text(key)?;
        let num: String = t.chars().skip_while(|c| !(c.is_ascii_digit() || *c == '-' || *c == '.')).take_while(|c| c.is_ascii_digit() || *c == '-' || *c == '.').collect();
        num.parse().ok()
    }
}

/// Rows that hold a value (not buttons, headings or panels).
pub fn is_value_row(key: &str) -> bool {
    find_row(key).is_some_and(|r| !matches!(r.ctl, Ctl::Button(_) | Ctl::WideButton(_) | Ctl::Effect(_) | Ctl::Heading | Ctl::Addons))
}

impl SettingsState {
    /// Writes every changed row to `settings.txt` (one `key=T:value` per line).
    pub fn save(&self) {
        if std::env::var_os("VELIC_TEST").is_some() {
            return; // test runs never touch the saved settings
        }
        let Some(dir) = super::onboarding::store_dir() else { return };
        let _ = std::fs::create_dir_all(&dir);
        let mut keys: Vec<_> = self.values.keys().copied().collect();
        keys.sort();
        let mut out = String::new();
        for k in keys {
            if matches!(find_row(k).map(|r| r.ctl), Some(Ctl::Button(_) | Ctl::WideButton(_) | Ctl::Effect(_) | Ctl::Heading | Ctl::Addons)) {
                continue;
            }
            let v = match &self.values[k] {
                Val::B(b) => format!("B:{}", *b as u8),
                Val::I(i) => format!("I:{i}"),
                Val::F(f) => format!("F:{f}"),
                Val::S(t) => format!("S:{}", t.replace('\n', " ")),
            };
            out.push_str(&format!("{k}={v}\n"));
        }
        let _ = std::fs::write(dir.join("settings.txt"), out);
    }

    /// Reads `settings.txt`; returns the keys that were set.
    pub fn load(&mut self) -> Vec<&'static str> {
        let mut keys = Vec::new();
        let Some(dir) = super::onboarding::store_dir() else { return keys };
        let Ok(text) = std::fs::read_to_string(dir.join("settings.txt")) else { return keys };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let Some(row) = find_row(k) else { continue };
            if matches!(row.ctl, Ctl::Button(_) | Ctl::WideButton(_)) {
                continue;
            }
            let val = match v.split_once(':') {
                Some(("B", x)) => Val::B(x == "1"),
                Some(("I", x)) => match x.parse() { Ok(i) => Val::I(i), Err(_) => continue },
                Some(("F", x)) => match x.parse() { Ok(f) => Val::F(f), Err(_) => continue },
                Some(("S", x)) => Val::S(x.to_string()),
                _ => continue,
            };
            self.values.insert(row.key, val);
            keys.push(row.key);
        }
        keys
    }
}

impl VelicApp {
    /// Loads saved settings and applies them (skipped for screenshots).
    pub(super) fn load_settings(&mut self, ctx: &egui::Context) {
        for key in self.ui.settings.load() {
            self.apply_settings(ctx, key);
        }
    }

    pub(super) fn apply_settings_pub(&mut self, ctx: &egui::Context, key: &'static str) {
        self.apply_settings(ctx, key);
    }

    /// Copies live player state into the settings rows before drawing.
    fn sync_settings_in(&mut self) {
        let st = &mut self.ui.settings;
        st.set("interface.ontop", Val::B(self.always_on_top));
        st.set("video.fullscreen", Val::B(self.start_fullscreen));
        st.set("playback.repeat", Val::I(match self.repeat { RepeatMode::Off => 0, RepeatMode::All => 1, RepeatMode::One => 2 }));
        st.set("playback.shuffle", Val::B(self.shuffle));
        st.set("playback.finish", Val::I(self.quit_after as usize));
        // on/off only says Always-or-Ask versus Never: keep "Ask" when it was chosen
        if self.resume_playback != (st.index("playback.resume") != 2) {
            st.set("playback.resume", Val::I(if self.resume_playback { 0 } else { 2 }));
        }
        st.set("audio.max_volume", Val::F(self.max_volume * 100.0));
        st.set("audio.replay_gain", Val::I(self.replay_gain.min(2)));
        st.set("subs.size", Val::I(match self.subtitle_size as i32 { 14 => 1, 22 => 2, 28 => 3, 34 => 4, _ => 0 }));
        st.set("subs.outline", Val::I((self.subtitle_outline as usize).min(3)));
        let color_idx = if self.subtitle_color == Color32::from_rgb(0xff, 0xe0, 0x40) { 1 } else if self.subtitle_color == Color32::from_rgb(0x40, 0xe0, 0xff) { 2 } else { 0 };
        st.set("subs.color", Val::I(color_idx));
        // (network.streams is the user's own value: it used to be overwritten here every frame)
        let accent = d::accent_raw();
        st.set("general.accent", Val::I(ACCENTS.iter().position(|c| *c == accent).unwrap_or(0)));
    }

    /// Applies the rows the player supports.
    fn apply_settings(&mut self, ctx: &egui::Context, key: &'static str) {
        self.apply_settings_inner(ctx, key);
        if self.screenshot_path.is_none() {
            self.ui.settings.save();
        }
    }

    fn apply_settings_inner(&mut self, ctx: &egui::Context, key: &'static str) {
        let st = &self.ui.settings;
        match key {
            "audio.eq_preset" => {
                let i = st.index(key);
                if i > 0 {
                    self.apply_eq_preset(i - 1);
                }
                if self.screenshot_path.is_none() {
                    self.ui.fx.save();
                }
                self.refresh_audio();
            }
            "audio.eq" | "audio.two_pass" | "audio.spatial" | "audio.spatial_mode" | "audio.stereo" | "audio.compressor" | "audio.pitch" | "audio.chorus" | "audio.karaoke"
            | "audio.normalize" | "audio.target" | "audio.night" | "audio.preamp" | "audio.speakers" => self.refresh_audio(),
            "audio.lang" | "playback.audio_track" => {
                self.pick_default_tracks();
                self.refresh_audio();
            }
            "audio.enable" => self.reload_current(),
            "audio.device" => {
                let devs = crate::audio::AudioEngine::devices();
                let name = if st.index(key) == 0 { String::new() } else { devs.get(st.index(key) - 1).cloned().unwrap_or_default() };
                if let Some(e) = &mut self.engine {
                    if !e.set_device(&name) {
                        self.log(format!("Couldn't open the output device {name}"));
                    }
                }
            }
            "video.enable" => {
                if !st.flag(key) {
                    self.video = None;
                    self.preview = None;
                } else {
                    self.refresh_video_preview();
                }
            }
            "video.custom_aspects" => {
                self.ui.settings.dyn_opts.remove("video.aspect");
            }
            "video.deint" | "video.deint_method" | "video.crop" | "video.custom_crops" | "perf.post" | "perf.hw" | "perf.threads" | "perf.loopfilter" | "general.cmdline" => {
                self.refresh_video_preview();
                if key == "general.cmdline" {
                    self.refresh_audio();
                }
                if key == "video.custom_crops" {
                    self.ui.settings.dyn_opts.remove("video.crop");
                }
            }
            "subs.lang" | "playback.sub_track" | "subs.enable" | "subs.encoding" | "subs.autoload" | "subs.matching" => {
                if let Some(p) = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.path.clone()) {
                    self.pick_default_tracks();
                    self.autoload_subtitle(&p);
                }
            }
            "video.hue" | "video.brightness" | "video.contrast" | "video.saturation" | "video.gamma" => self.refresh_video_preview(),
            "interface.ontop" => {
                self.always_on_top = st.flag(key);
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.always_on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal }));
            }
            "video.fullscreen" => self.start_fullscreen = st.flag(key),
            "playback.repeat" => self.repeat = [RepeatMode::Off, RepeatMode::All, RepeatMode::One][st.index(key).min(2)],
            "playback.shuffle" => self.shuffle = st.flag(key),
            "playback.finish" => self.quit_after = st.index(key) == 1,
            "playback.resume" => self.resume_playback = st.index(key) != 2,
            "playback.speed" => {
                let speeds = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
                let r = speeds[st.index(key).min(7)];
                self.set_rate(r);
            }
            "audio.max_volume" => {
                self.max_volume = st.number(key) / 100.0;
                self.set_volume(self.volume.min(self.max_volume));
            }
            "audio.replay_gain" => self.replay_gain = st.index(key),
            "subs.size" => self.subtitle_size = [20.0, 14.0, 22.0, 28.0, 34.0][st.index(key).min(4)],
            "subs.outline" => self.subtitle_outline = st.index(key) as u8,
            "subs.color" => self.subtitle_color = [Color32::WHITE, Color32::from_rgb(0xff, 0xe0, 0x40), Color32::from_rgb(0x40, 0xe0, 0xff)][st.index(key).min(2)],
            "general.theme" => {
                let light = match st.index(key) {
                    1 => true,
                    2 => ctx.system_theme() == Some(egui::Theme::Light),
                    _ => false,
                };
                d::set_light(light);
                crate::theme::install(ctx);
            }
            "general.accent" => {
                d::set_accent(ACCENTS[st.index(key).min(8)]);
                crate::theme::install(ctx);
            }
            "controls.web" | "controls.port" => {
                if st.flag("controls.web") {
                    self.start_remote();
                } else {
                    self.stop_remote();
                }
            }
            "interface.tray" => {
                let on = st.flag(key);
                crate::tray::set_visible(ctx, on);
                self.ui.sys.tray_on = on;
            }
            "perf.priority" | "perf.rt" => self.apply_priority(),
            "perf.rescan" => self.rescan_tools(),
            "interface.customskin" | "interface.skinfile" => self.apply_skin(ctx),
            "general.updates" => {
                if st.flag(key) {
                    self.check_updates(true);
                }
            }
            "general.language" => crate::i18n::set_language(st.index(key)),
            "network.cipher" => media::set_tls_preference(st.index(key)),
            "library.one_window" => {
                if st.flag(key) {
                    self.start_instance_listener();
                }
            }
            "privacy.clear" => {
                self.recent.clear();
                self.ui.progress.clear();
                self.log("History cleared");
            }
            "video.reset" => {
                for k in ["video.hue", "video.brightness", "video.contrast", "video.saturation", "video.gamma"] {
                    self.ui.settings.values.remove(k);
                }
                for k in ["vfx.sharpen", "vfx.banding", "vfx.grain", "color.sepia"] {
                    self.ui.fx.vals.remove(k);
                }
                self.ui.fx.flags.clear();
                self.refresh_video_preview();
            }
            "controls.reset" => {
                for k in ["controls.click", "controls.dclick", "controls.wheel", "controls.hwheel", "controls.reverse"] {
                    self.ui.settings.values.remove(k);
                }
            }
            "controls.edit" => self.show_help = true,
            "controls.web_addr" => {
                if let Some(url) = self.ui.sys.remote.as_ref().map(|r| r.lan_url.clone()) {
                    crate::platform::open(url);
                }
            }
            "general.default_video" | "general.default_audio" => {
                let what = if key.ends_with("video") { crate::defaults::What::Video } else { crate::defaults::What::Audio };
                match crate::defaults::set(what) {
                    Ok(t) => self.log(t),
                    Err(e) => self.log(e),
                }
            }
            "general.openconfig" => {
                if let Some(dir) = super::onboarding::store_dir() {
                    let _ = std::fs::create_dir_all(&dir);
                    crate::platform::open(&dir);
                }
            }
            "general.reset" => {
                // confirmed in the row itself (see RESET_ARMED)
                let keys: Vec<&'static str> = self.ui.settings.values.keys().copied().collect();
                self.ui.settings.values.clear();
                for k in keys {
                    if is_value_row(k) {
                        self.apply_settings(ctx, k);
                    }
                }
                self.ui.settings.save();
                self.log("All settings were reset");
            }
            _ => {}
        }
    }

    /// Dropdown rows whose choices come from this Mac or from other rows.
    fn dynamic_options(&mut self, key: &'static str) -> Vec<String> {
        if let Some(v) = self.ui.settings.dyn_opts.get(key) {
            return v.clone();
        }
        let v: Vec<String> = match key {
            "audio.device" => std::iter::once("System default".to_string()).chain(crate::audio::AudioEngine::devices()).collect(),
            "playback.drive" => {
                let mut v = vec!["Automatic".to_string()];
                v.extend(mounted_drives());
                v
            }
            "video.aspect" => {
                let mut v: Vec<String> = ["Automatic", "16:9", "4:3", "1:1", "21:9"].iter().map(|s| s.to_string()).collect();
                if let Some(t) = self.ui.settings.user_text("video.custom_aspects") {
                    v.extend(super::engine::parse_ratios(&t).into_iter().map(|(n, _)| n));
                }
                v
            }
            "video.crop" => self.crop_choices().into_iter().map(|(n, _)| n).collect(),
            "perf.encoder" | "perf.decoder" => {
                let mut v = vec!["Automatic".to_string()];
                v.extend(super::engine::codec_list(key == "perf.encoder"));
                v
            }
            _ => Vec::new(),
        };
        self.ui.settings.dyn_opts.insert(key, v.clone());
        v
    }

    pub(super) fn draw_settings(&mut self, ctx: &egui::Context) {
        if !self.show_prefs {
            self.ui.settings.dyn_opts.clear();
            return;
        }
        self.sync_settings_in();
        let screen = ctx.screen_rect();
        // dim the app behind the modal
        super::raise_scrim(ctx, egui::Id::new("settings-scrim"));
        egui::Area::new(egui::Id::new("settings-scrim"))
            .fixed_pos(screen.min)
            .order(super::SCRIM_ORDER)
            .show(ctx, |ui| {
                let resp = ui.allocate_rect(screen, Sense::click());
                ui.painter().rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(110));
                if resp.clicked() {
                    self.show_prefs = false;
                }
            });
        let size = vec2(1048.0_f32.min(screen.width() - 40.0), 865.0_f32.min(screen.height() - 40.0));
        let rect = Rect::from_center_size(screen.center(), size);
        let mut changed: Vec<&'static str> = Vec::new();
        egui::Area::new(egui::Id::new("settings-window"))
            .fixed_pos(rect.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_clip_rect(rect.expand(30.0));
                let p = ui.painter().clone();
                p.add(egui::epaint::Shadow { offset: [0, 8], blur: 15, spread: 0, color: Color32::from_black_alpha(117) }.as_shape(rect, CornerRadius::same(14)));
                p.rect_filled(rect, CornerRadius::same(14), crate::design::alpha(crate::design::PANEL(), 245));
                let _ = ui.allocate_rect(rect, Sense::click()); // swallow clicks
                // header (50 pt, BG/B2)
                let header = Rect::from_min_size(rect.min, vec2(rect.width(), 50.0));
                p.rect_filled(header, CornerRadius { nw: 14, ne: 14, sw: 0, se: 0 }, BG_B2());
                let search_r = Rect::from_min_size(pos2(header.left() + 8.0, header.center().y - 17.0), vec2(200.0, 34.0));
                let sid = egui::Id::new("settings-search");
                let mut q = std::mem::take(&mut self.ui.settings.search);
                d::search_field(ui, search_r, &mut q, sid);
                self.ui.settings.search = q;
                let page_idx = self.ui.settings.page.min(pages().len() - 1);
                let searching = !self.ui.settings.search.trim().is_empty();
                let title = if searching { "Search Results" } else { pages()[page_idx].title };
                ui.painter().text(pos2(header.left() + 208.0 + 32.0, header.center().y), Align2::LEFT_CENTER, crate::i18n::trs(title), regular(16.0), FG_A1());
                let close = Rect::from_center_size(pos2(header.right() - 14.0 - 16.0, header.center().y), vec2(32.0, 32.0));
                if d::icon_at(ui, close, "settings-close", "close", "Close").clicked() {
                    self.show_prefs = false;
                }

                // category sidebar: 8-pt margin, 200-pt panel
                let side = Rect::from_min_max(pos2(rect.left() + 8.0, header.bottom() + 8.0), pos2(rect.left() + 208.0, rect.bottom() - 8.0));
                ui.painter().rect_filled(side, CornerRadius::same(6), crate::design::alpha(crate::design::POPUP(), 242));
                // the list scrolls when the window is too short to show it all
                let mut side_ui = ui.new_child(egui::UiBuilder::new().max_rect(side.shrink2(vec2(0.0, 2.0))).layout(egui::Layout::top_down(egui::Align::Min)));
                side_ui.set_clip_rect(side);
                let mut pick: Option<usize> = None;
                egui::ScrollArea::vertical().id_salt("settings-cats").auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded).show(&mut side_ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add_space(4.0);
                    let mut last_group = "";
                    for (i, pg) in pages().iter().enumerate() {
                        if pg.group != last_group {
                            let (gr, _) = ui.allocate_exact_size(vec2(side.width(), 40.0), Sense::hover());
                            ui.painter().text(pos2(gr.left() + 16.0, gr.top() + 16.0), Align2::LEFT_CENTER, crate::i18n::trs(pg.group), regular(14.0), FG_A3());
                            last_group = pg.group;
                        }
                        let (slot, _) = ui.allocate_exact_size(vec2(side.width(), 48.0), Sense::hover());
                        let row = Rect::from_min_size(pos2(slot.left() + 6.0, slot.top()), vec2(188.0, 40.0));
                        let resp = ui.interact(row, ui.id().with(("settings-cat", i)), Sense::click());
                        let sel = i == page_idx && !searching;
                        if sel {
                            ui.painter().rect_filled(row, CornerRadius::same(2), BG_A1());
                        } else if resp.hovered() {
                            ui.painter().rect_filled(row, CornerRadius::same(2), crate::design::ROW());
                        }
                        let icon_name = if sel { active_icon(pg.icon) } else { pg.icon.to_string() };
                        d::icon(ui, Rect::from_min_size(pos2(row.left() + 4.0, row.top() + 4.0), vec2(32.0, 32.0)), &icon_name, 24.0, if resp.hovered() { FG_1() } else { FG_A2() });
                        ui.painter().text(pos2(row.left() + 44.0, row.center().y), Align2::LEFT_CENTER, crate::i18n::trs(pg.name), regular(14.0), if sel || resp.hovered() { FG_1() } else { FG_A2() });
                        if resp.clicked() {
                            pick = Some(i);
                        }
                    }
                });
                if let Some(i) = pick {
                    self.ui.settings.page = i;
                    self.ui.settings.search.clear();
                }

                // page body
                let body = Rect::from_min_max(pos2(side.right(), header.bottom()), rect.max - vec2(0.0, 6.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
                let mut sa = egui::ScrollArea::vertical();
                if let Some(off) = self.ui.settings.scroll_to.take() {
                    sa = sa.vertical_scroll_offset(off);
                }
                sa
                    .id_salt(("settings-scroll", page_idx, searching))
                    .auto_shrink([false, false])
                    .show(&mut child, |ui| {
                        ui.add_space(20.0);
                        let inner_w = ui.available_width() - 56.0;
                        ui.horizontal(|ui| {
                            ui.add_space(32.0);
                            ui.vertical(|ui| {
                                ui.set_width(inner_w);
                                ui.spacing_mut().item_spacing.y = 0.0;
                                let q = self.ui.settings.search.trim().to_lowercase();
                                let list: Vec<(usize, &'static Section)> = if searching {
                                    pages().iter().enumerate().flat_map(|(pi, p)| p.sections.iter().map(move |s| (pi, s))).collect()
                                } else {
                                    pages()[page_idx].sections.iter().map(|s| (page_idx, s)).collect()
                                };
                                let mut any = false;
                                for (_pi, sec) in list {
                                    // the untitled section is the page's "Advanced Options"
                                    if sec.title.is_empty() {
                                        // no button when there is nothing behind it
                                        if searching || sec.rows.is_empty() {
                                            continue;
                                        }
                                        let (br, bresp) = ui.allocate_exact_size(vec2(inner_w, 38.0), Sense::click());
                                        ui.painter().rect_filled(br, CornerRadius::same(2), if bresp.hovered() { BG_A1() } else { crate::design::alpha(crate::design::POPUP(), 242) });
                                        let label = "Advanced Options";
                                        let tw = d::text_width(ui, label, regular(14.0));
                                        ui.painter().text(pos2(br.center().x - 17.0, br.center().y), Align2::CENTER_CENTER, crate::i18n::trs(label), regular(14.0), FG_A2());
                                        d::icon(ui, Rect::from_center_size(pos2(br.center().x - 17.0 + tw / 2.0 + 22.0, br.center().y), Vec2::splat(24.0)), if self.ui.settings.advanced { "chevron-down" } else { "chevron-right" }, 24.0, FG_A2());
                                        if bresp.clicked() {
                                            self.ui.settings.advanced = !self.ui.settings.advanced;
                                        }
                                        if self.ui.settings.advanced && !sec.rows.is_empty() {
                                            ui.add_space(20.0);
                                            for row in &sec.rows {
                                                if self.setting_row(ui, row, inner_w) {
                                                    changed.push(base_key(row.key));
                                                }
                                            }
                                        }
                                        continue;
                                    }
                                    let rows: Vec<&Row> = sec.rows.iter().filter(|r| q.is_empty() || r.label.to_lowercase().contains(&q) || sec.title.to_lowercase().contains(&q)).collect();
                                    if rows.is_empty() {
                                        continue;
                                    }
                                    any = true;
                                    let (tr, _) = ui.allocate_exact_size(vec2(inner_w, 39.0), Sense::hover());
                                    ui.painter().text(pos2(tr.left(), tr.center().y), Align2::LEFT_CENTER, crate::i18n::trs(sec.title), medium(16.0), FG_2());
                                    for row in rows {
                                        if self.setting_row(ui, row, inner_w) {
                                            changed.push(base_key(row.key));
                                        }
                                    }
                                    ui.add_space(20.0);
                                }
                                if !any {
                                    ui.label(egui::RichText::new("No settings match the search.").font(regular(14.0)).color(FG_A3()));
                                }
                                ui.add_space(100.0);
                            });
                        });
                    });
            });
        for key in changed {
            self.apply_settings(ctx, key);
        }
    }

    /// One settings row: label (+ info icon) on the left, a 320-pt control on the right.
    /// Rows the Figma pages grey out until the row they depend on is set.
    fn row_enabled(&self, key: &'static str) -> bool {
        let st = &self.ui.settings;
        match base_key(key) {
            "library.fm" | "library.enqueue" => st.flag("library.one_window"),
            "network.local" | "network.discs" | "network.streams" | "network.live" => st.index("network.buffering") == 5,
            _ => true,
        }
    }

    fn setting_row(&mut self, ui: &mut Ui, row: &'static Row, w: f32) -> bool {
        if self.row_enabled(row.key) {
            return self.setting_row_inner(ui, row, w);
        }
        ui.scope(|ui| {
            ui.disable();
            ui.multiply_opacity(0.6);
            self.setting_row_inner(ui, row, w)
        })
        .inner
    }

    fn setting_row_inner(&mut self, ui: &mut Ui, row: &'static Row, w: f32) -> bool {
        if let Ctl::Effect(kind) = row.ctl {
            if kind == super::effects::EQUALIZER {
                return self.eq_panel_row(ui, w);
            }
            if row.label.is_empty() {
                return self.fx_row(ui, kind, w);
            }
            // a labelled group: the label on the left of the component
            let top = ui.cursor().top();
            ui.painter().text(pos2(ui.cursor().left(), top + 5.0 + 24.0), Align2::LEFT_CENTER, crate::i18n::trs(row.label), regular(14.0), FG_A2());
            return self.fx_row(ui, kind, w);
        }
        // 320 as designed; narrower when the window is small, so controls never cover their labels
        let ctl_w = (w * 0.45).clamp(160.0, 320.0);
        let h = match row.ctl {
            Ctl::Slider(..) => 58.0,
            Ctl::Steps(..) => 67.0,
            Ctl::StartupVolume => 99.0,
            Ctl::Toggle(_) | Ctl::Bare(..) | Ctl::Field32(_) | Ctl::Browse32 | Ctl::Button(_) | Ctl::WideButton(_) => 42.0,
            Ctl::Field(_) if SHORT_FIELDS.contains(&row.key) => 46.0,
            Ctl::Field(_) => 48.0,
            Ctl::Range(..) => 67.0,
            Ctl::Color(..) => 42.0,
            Ctl::Heading => 39.0,
            Ctl::Addons => 247.0,
            _ => 46.0,
        };
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        if let Ctl::Heading = row.ctl {
            ui.painter().text(pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, crate::i18n::trs(row.label), medium(16.0), FG_2());
            return false;
        }
        if let Ctl::Addons = row.ctl {
            return self.addons_row(ui, rect);
        }
        let cy = rect.center().y;
        let ctl_space = match row.ctl {
            Ctl::Toggle(_) => 68.0,
            _ => ctl_w,
        };
        let label_max = (w - ctl_space - 16.0 - if row.info { 28.0 } else { 0.0 }).max(40.0);
        let live_label;
        let label: &str = if row.key == "general.reset" && reset_armed() {
            live_label = crate::i18n::tr("Reset every setting? Your library, playlists and shortcuts are kept.").to_string();
            &live_label
        } else if row.key == "controls.web_addr" {
            live_label = match &self.ui.sys.remote {
                Some(r) => r.lan_url.clone(),
                None => crate::i18n::tr("Turn on the web remote to get its address").to_string(),
            };
            &live_label
        } else {
            row.label
        };
        let tw = d::text_width(ui, label, regular(14.0)).min(label_max);
        d::text_clipped(ui, pos2(rect.left(), cy), Align2::LEFT_CENTER, label, regular(14.0), FG_A2(), label_max);
        if row.info {
            let ir = Rect::from_center_size(pos2(rect.left() + tw + 10.0 + 9.0, cy), Vec2::splat(18.0));
            d::icon(ui, ir, "info", 18.0, FG_A3());
            ui.interact(ir, ui.id().with(("info", row.key)), Sense::hover()).on_hover_text(crate::i18n::trs(row.label));
        }
        let right = rect.right();
        let mut changed = false;
        let cui = |ui: &mut Ui, size: Vec2, f: &mut dyn FnMut(&mut Ui)| {
            let r = Rect::from_min_size(pos2(right - size.x, cy - size.y / 2.0), size);
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
            c.spacing_mut().item_spacing = vec2(10.0, 0.0);
            f(&mut c);
        };
        let key = row.key;
        match row.ctl {
            Ctl::Toggle(_) => {
                let mut v = self.ui.settings.flag(key);
                cui(ui, vec2(68.0, 32.0), &mut |ui| {
                    if d::toggle(ui, &mut v).changed() {
                        changed = true;
                    }
                });
                if changed {
                    self.ui.settings.set(key, Val::B(v));
                }
            }
            Ctl::Drop(opts, _) => {
                let mut i = self.ui.settings.index(key);
                let dynamic = self.dynamic_options(key);
                let owned: Vec<&str> = dynamic.iter().map(|s| s.as_str()).collect();
                let opts: &[&str] = if dynamic.is_empty() { opts } else { &owned };
                cui(ui, vec2(ctl_w, 36.0), &mut |ui| {
                    if d::dropdown(ui, key, ctl_w, opts, &mut i) {
                        changed = true;
                    }
                });
                if changed {
                    self.ui.settings.set(key, Val::I(i));
                }
            }
            Ctl::Seg(opts, _) => {
                let mut i = self.ui.settings.index(key);
                cui(ui, vec2(ctl_w, 36.0), &mut |ui| {
                    if d::segmented(ui, ctl_w, opts, &mut i) {
                        changed = true;
                    }
                });
                if changed {
                    self.ui.settings.set(key, Val::I(i));
                }
            }
            Ctl::Swatches => {
                let mut i = self.ui.settings.index(key);
                cui(ui, vec2(ctl_w, 36.0), &mut |ui| {
                    if swatches(ui, ctl_w, &mut i) {
                        changed = true;
                    }
                });
                if changed {
                    self.ui.settings.set(key, Val::I(i));
                }
            }
            Ctl::Slider(min, max, step, _, labels) => {
                let mut v = self.ui.settings.number(key);
                cui(ui, vec2(ctl_w, 44.0), &mut |ui| {
                    if ticked_slider(ui, key, ctl_w, &mut v, min, max, step, labels) {
                        changed = true;
                    }
                });
                if changed {
                    self.ui.settings.set(key, Val::F(v));
                }
            }
            Ctl::Field(_) => {
                // an untouched field shows its default in the interface language
                let untouched = !self.ui.settings.values.contains_key(base_key(key));
                let mut t = match self.ui.settings.get(key) {
                    Val::S(s) if untouched => crate::i18n::tr(&s).to_string(),
                    Val::S(s) => s,
                    other => format!("{other:?}"),
                };
                let shown = t.clone();
                if !ui.is_enabled() {
                    let r = Rect::from_min_size(pos2(right - ctl_w, cy - 18.0), vec2(ctl_w, 36.0));
                    ui.painter().rect_filled(r, CornerRadius::same(6), BG_B2());
                    d::border(ui, r, 6, 2.0, BG_A4());
                    // greyed, but still saying what is in effect (a buffering
                    // preset uses one value for every kind of source)
                    let preset = ["0 ms", "150 ms", "1000 ms", "3000 ms", "6000 ms"];
                    let shown = if key.starts_with("network.") && key != "network.proxy" && key != "network.proxy_pw" {
                        preset.get(self.ui.settings.index("network.buffering")).map(|s| s.to_string()).unwrap_or(t)
                    } else {
                        t
                    };
                    d::text_clipped(ui, pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, &shown, regular(14.0), FG_A3(), ctl_w - 24.0);
                    return false;
                }
                cui(ui, vec2(ctl_w, 36.0), &mut |ui| {
                    if text_field(ui, key, ctl_w, &mut t).lost_focus() && !(untouched && t == shown) {
                        changed = true;
                    }
                });
                if changed {
                    self.ui.settings.set(key, Val::S(t));
                }
            }
            Ctl::Browse => {
                let current = match self.ui.settings.get(key) {
                    Val::S(s) => s,
                    _ => String::new(),
                };
                let mut picked: Option<String> = None;
                cui(ui, vec2(ctl_w, 36.0), &mut |ui| {
                    let (fr, _) = ui.allocate_exact_size(vec2((ctl_w - 110.0).max(40.0), 36.0), Sense::hover());
                    ui.painter().rect_filled(fr, CornerRadius::same(6), BG_B2());
                    d::border(ui, fr, 6, 2.0, BG_A4());
                    let default_dir = crate::platform::tilde(&crate::platform::movies_dir());
                    let shown = if current.is_empty() && key == "rec.dir" { default_dir.as_str() } else { current.as_str() };
                    d::text_clipped(ui, pos2(fr.left() + 12.0, fr.center().y), Align2::LEFT_CENTER, shown, regular(13.0), FG_A2(), fr.width() - 24.0);
                    if d::flat_button(ui, "Browse", vec2(100.0, 32.0)).clicked() {
                        let dialog = rfd::FileDialog::new();
                        let res = if key.ends_with("dir") { dialog.pick_folder() } else { dialog.pick_file() };
                        if let Some(p) = res {
                            picked = Some(p.display().to_string());
                        }
                    }
                });
                if let Some(p) = picked {
                    self.ui.settings.set(key, Val::S(p));
                    changed = true;
                }
            }
            Ctl::Button(label) => {
                // wider where the words need it (Japanese, German, Russian)
                let bw = (d::text_width(ui, &crate::i18n::trs(label), semibold(14.0)) + 24.0).ceil().max(100.0);
                cui(ui, vec2(bw, 32.0), &mut |ui| {
                    if key == "general.reset" {
                        // destructive: #1a1111 well, #d33718 label (Figma 3046:9551)
                        // asks in place (a second click within 5 s), not with a
                        // system alert that floats away from the window
                        let armed = reset_armed();
                        let (r, resp) = ui.allocate_exact_size(vec2(bw, 32.0), Sense::click());
                        let bg = if resp.hovered() || armed { d::lerp(BG_A4(), Color32::from_rgb(0xd3, 0x37, 0x18), 0.18) } else { d::lerp(BG_A4(), Color32::from_rgb(0xd3, 0x37, 0x18), 0.08) };
                        ui.painter().rect_filled(r, CornerRadius::same(6), bg);
                        let text = if armed { "Confirm" } else { label };
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, crate::i18n::trs(text), semibold(14.0), Color32::from_rgb(0xd3, 0x37, 0x18));
                        if resp.clicked() {
                            if armed {
                                RESET_ARMED.with(|c| c.set(None));
                                changed = true;
                            } else {
                                RESET_ARMED.with(|c| c.set(Some(std::time::Instant::now())));
                            }
                        }
                        if armed {
                            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                        }
                    } else if d::flat_button(ui, label, vec2(bw, 32.0)).clicked() {
                        changed = true;
                    }
                });
            }
            Ctl::Effect(_) => {}
            Ctl::Bare(min, max, def, ticks) => {
                let mut v = self.ui.settings.number(key);
                let track = Rect::from_min_size(pos2(right - ctl_w, cy - 8.0), vec2(ctl_w, 16.0));
                if super::effects::plain_slider(ui, track, key, &mut v, min, max, def, ticks) {
                    self.ui.settings.set(key, Val::F(v));
                    changed = true;
                }
            }
            Ctl::Steps(stops, _) => {
                let mut i = self.ui.settings.index(key).min(stops.len() - 1);
                let top = rect.top() + 5.0;
                let track = Rect::from_min_size(pos2(right - ctl_w, top + 8.0), vec2(ctl_w, 16.0));
                if super::effects::step_slider(ui, track, key, stops, &mut i) {
                    self.ui.settings.set(key, Val::I(i));
                    changed = true;
                }
            }
            Ctl::Field32(_) => {
                let mut t = match self.ui.settings.get(key) {
                    Val::S(s) => s,
                    other => format!("{other:?}"),
                };
                cui(ui, vec2(ctl_w, 32.0), &mut |ui| {
                    if text_field_h(ui, key, ctl_w, 32.0, &mut t).lost_focus() {
                        changed = true;
                    }
                });
                if changed {
                    self.ui.settings.set(key, Val::S(t));
                }
            }
            Ctl::Browse32 => {
                let current = match self.ui.settings.get(key) {
                    Val::S(s) => s,
                    _ => String::new(),
                };
                let mut picked: Option<String> = None;
                cui(ui, vec2(ctl_w, 32.0), &mut |ui| {
                    let (fr, _) = ui.allocate_exact_size(vec2((ctl_w - 110.0).max(40.0), 32.0), Sense::hover());
                    ui.painter().rect_filled(fr, CornerRadius::same(6), BG_B2());
                    d::border(ui, fr, 6, 2.0, BG_A4());
                    // the folder used when none is chosen
                    let default_dir = crate::platform::tilde(&crate::platform::desktop_dir());
                    let shown = if current.is_empty() && key == "video.snap_dir" { default_dir.as_str() } else { current.as_str() };
                    d::text_clipped(ui, pos2(fr.left() + 14.0, fr.center().y), Align2::LEFT_CENTER, shown, regular(13.0), FG_A2(), fr.width() - 28.0);
                    if d::flat_button(ui, "Browse", vec2(100.0, 32.0)).clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            picked = Some(p.display().to_string());
                        }
                    }
                });
                if let Some(p) = picked {
                    self.ui.settings.set(key, Val::S(p));
                    changed = true;
                }
            }
            Ctl::Range(min, max, def, ticks, labels) => {
                let mut v = self.ui.settings.number(key);
                let track = Rect::from_min_size(pos2(right - ctl_w, rect.top() + 13.0), vec2(ctl_w, 16.0));
                if super::effects::plain_slider(ui, track, key, &mut v, min, max, def, ticks) {
                    self.ui.settings.set(key, Val::F(v));
                    changed = true;
                }
                let y = track.top() + 37.5;
                let p = ui.painter();
                p.text(pos2(track.left() + 2.0, y), Align2::LEFT_CENTER, crate::i18n::trs(labels[0]), regular(12.0), FG_A3());
                p.text(pos2(track.center().x, y), Align2::CENTER_CENTER, crate::i18n::trs(labels[1]), regular(12.0), FG_A3());
                p.text(pos2(track.right() - 2.0, y), Align2::RIGHT_CENTER, crate::i18n::trs(labels[2]), regular(12.0), FG_A3());
            }
            Ctl::Color(opts, _) => {
                let mut i = self.ui.settings.index(key).min(opts.len() - 1);
                let r = Rect::from_min_size(pos2(right - ctl_w, cy - 16.0), vec2(ctl_w, 32.0));
                let resp = ui.interact(r, ui.id().with(("color", key)), Sense::click());
                ui.painter().rect_filled(r, CornerRadius::same(6), if resp.hovered() { BG_A4() } else { BG_B2() });
                ui.painter().text(pos2(r.left() + 11.0, cy), Align2::LEFT_CENTER, crate::i18n::trs(opts[i]), regular(14.0), FG_A2());
                let sw = Rect::from_center_size(pos2(r.right() - 15.0, cy), Vec2::splat(22.0));
                let col = super::effects::parse_hex(opts[i]).unwrap_or(Color32::WHITE);
                ui.painter().rect_filled(sw, CornerRadius::same(2), col);
                ui.painter().rect_stroke(sw, CornerRadius::same(2), Stroke::new(1.0_f32, BG_A1()), egui::StrokeKind::Inside);
                if resp.clicked() {
                    i = (i + 1) % opts.len();
                    self.ui.settings.set(key, Val::I(i));
                    changed = true;
                }
            }
            Ctl::Heading | Ctl::Addons => {}
            Ctl::WideButton(label) => {
                cui(ui, vec2(ctl_w, 32.0), &mut |ui| {
                    if d::flat_button(ui, label, vec2(ctl_w, 32.0)).clicked() {
                        changed = true;
                    }
                });
            }
            Ctl::StartupVolume => {
                let mut mode = self.ui.settings.index(key);
                let mut level = self.ui.settings.number("audio.startup_level").max(0.0);
                if level == 0.0 {
                    level = 100.0; // what start-up uses when no level was typed
                }
                // never show more than the maximum volume allows
                level = level.min(self.ui.settings.number("audio.max_volume").max(100.0));
                let mut level_text = format!("{}%", level as i32);
                let mut level_changed = false;
                cui(ui, vec2(ctl_w, 78.0), &mut |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(ctl_w, 78.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(6), BG_B2());
                    let top = Rect::from_min_size(r.min + vec2(2.0, 2.0), vec2(ctl_w - 4.0, 36.0));
                    let bot = Rect::from_min_size(pos2(r.left() + 2.0, top.bottom() + 2.0), vec2(ctl_w - 4.0, 36.0));
                    let tr = ui.interact(top, ui.id().with("sv-remember"), Sense::click());
                    ui.painter().rect_filled(top, CornerRadius::same(4), if mode == 0 { accent_bg() } else { BG_A4() });
                    ui.painter().text(pos2(top.left() + 12.0, top.center().y), Align2::LEFT_CENTER, crate::i18n::trs("Remember last volume"), regular(14.0), if mode == 0 { accent() } else { FG_A3() });
                    let br = ui.interact(bot, ui.id().with("sv-fixed"), Sense::click());
                    ui.painter().rect_filled(bot, CornerRadius::same(4), if mode == 1 { accent_bg() } else { Color32::TRANSPARENT });
                    ui.painter().text(pos2(bot.left() + 12.0, bot.center().y), Align2::LEFT_CENTER, crate::i18n::trs("Always starts at:"), regular(14.0), if mode == 1 { accent() } else { FG_A3() });
                    let fr = Rect::from_min_max(pos2(bot.left() + 132.0, bot.top()), bot.max);
                    ui.painter().rect_filled(fr, CornerRadius::same(4), BG_B2());
                    d::border(ui, fr, 4, 1.0, BG_A4());
                    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(fr.shrink2(vec2(12.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
                    let resp = c.add(egui::TextEdit::singleline(&mut level_text).frame(false).font(regular(14.0)).text_color(if mode == 1 { FG_A1() } else { FG_A4() }).desired_width(fr.width() - 24.0));
                    if resp.lost_focus() {
                        level_changed = true;
                    }
                    if tr.clicked() && mode != 0 {
                        mode = 0;
                        changed = true;
                    }
                    if br.clicked() && mode != 1 {
                        mode = 1;
                        changed = true;
                    }
                });
                if changed {
                    self.ui.settings.set(key, Val::I(mode));
                }
                if level_changed {
                    let v: f32 = level_text.trim_end_matches('%').trim().parse().unwrap_or(level);
                    self.ui.settings.set("audio.startup_level", Val::F(v.clamp(0.0, 300.0)));
                }
            }
        }
        changed
    }
}

impl VelicApp {
    /// Figma "Add-ons & Scripts": the add-on list well, then a search field
    /// on the left and Open folder / Add / Remove on the right.
    fn addons_row(&mut self, ui: &mut Ui, rect: Rect) -> bool {
        let list = Rect::from_min_size(pos2(rect.left(), rect.top() + 1.0), vec2(rect.width(), 192.0));
        ui.painter().rect_filled(list, CornerRadius::same(6), BG_B2());
        d::border(ui, list, 6, 2.0, BG_A4());
        // the add-on scripts in the Extensions folder
        let q = self.ui.settings.addon_search.to_lowercase();
        let addons: Vec<PathBuf> = Self::addons().into_iter().filter(|p| q.is_empty() || p.to_string_lossy().to_lowercase().contains(&q)).collect();
        if addons.is_empty() {
            let text = crate::i18n::trs("No add-ons. Add a script (.sh or any program) to run on startup and when media starts.");
            let mut job = egui::text::LayoutJob::simple(text.to_string(), regular(13.0), FG_A3(), list.width() - 32.0);
            job.halign = egui::Align::Center;
            let g = ui.painter().layout_job(job);
            ui.painter().galley(pos2(list.center().x, list.center().y - g.size().y / 2.0), g, FG_A3());
        }
        for (i, a) in addons.iter().take(5).enumerate() {
            let r = Rect::from_min_size(pos2(list.left() + 4.0, list.top() + 4.0 + i as f32 * 36.0), vec2(list.width() - 8.0, 34.0));
            let resp = ui.interact(r, ui.id().with(("addon", i)), Sense::click());
            let sel = self.ui.sys.addon_sel.as_ref() == Some(a);
            if sel {
                ui.painter().rect_filled(r, CornerRadius::same(4), accent_bg());
            } else if resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(4), BG_A4());
            }
            let name = a.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            ui.painter().text(pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, crate::i18n::trs(name), regular(14.0), if sel { accent() } else { FG_A2() });
            if resp.clicked() {
                self.ui.sys.addon_sel = Some(a.clone());
            }
        }
        let bar_y = list.bottom() + 8.0;
        // the three buttons and the gaps between them take 350
        let search_w = (rect.width() - 350.0).clamp(96.0, 208.0);
        let search = Rect::from_min_size(pos2(rect.left(), bar_y), vec2(search_w, 34.0));
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(search));
        let mut q = std::mem::take(&mut self.ui.settings.addon_search);
        text_field_h(&mut c, "addon-search", search_w, 34.0, &mut q);
        if q.is_empty() {
            ui.painter().text(pos2(search.left() + 14.0, search.center().y), Align2::LEFT_CENTER, crate::i18n::trs("Search"), regular(14.0), FG_A3());
        }
        self.ui.settings.addon_search = q;
        let mut x = rect.right();
        let mut clicked = None;
        for (label, w) in [("Remove", 100.0), ("Add", 100.0), ("Open folder", 120.0)] {
            x -= w;
            let r = Rect::from_min_size(pos2(x, bar_y + 1.0), vec2(w, 32.0));
            let mut b = ui.new_child(egui::UiBuilder::new().max_rect(r));
            if d::flat_button(&mut b, label, vec2(w, 32.0)).clicked() {
                clicked = Some(label);
            }
            x -= 10.0;
        }
        match clicked {
            Some("Open folder") => {
                if let Some(dir) = Self::addons_dir() {
                    let _ = std::fs::create_dir_all(&dir);
                    crate::platform::open(&dir);
                }
            }
            Some("Add") => {
                if let (Some(f), Some(dir)) = (rfd::FileDialog::new().set_title("Add an add-on script").pick_file(), Self::addons_dir()) {
                    let _ = std::fs::create_dir_all(&dir);
                    let to = dir.join(f.file_name().unwrap_or_default());
                    match std::fs::copy(&f, &to) {
                        Ok(_) => self.log(format!("Added {}", to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())),
                        Err(e) => self.log(format!("Couldn't add the add-on: {e}")),
                    }
                }
            }
            Some("Remove") => {
                if let Some(a) = self.ui.sys.addon_sel.take() {
                    match crate::platform::trash(&a) {
                        Ok(_) => self.log("Add-on moved to the Trash"),
                        Err(e) => self.log(format!("Couldn't remove the add-on: {e}")),
                    }
                } else {
                    self.log("Select an add-on to remove");
                }
            }
            _ => {}
        }
        false
    }
}

fn active_icon(name: &str) -> String {
    let active = format!("{name}-active");
    if crate::icon_data::ICONS.iter().any(|(n, _)| *n == active) {
        active
    } else {
        name.to_string()
    }
}

/// Accent color picker: nine swatches in a 320×36 well.
fn swatches(ui: &mut Ui, width: f32, selected: &mut usize) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 36.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(6), BG_B2());
    let inner = rect.shrink(2.0);
    let n = ACCENTS.len() as f32;
    let w = (inner.width() - 4.0 * (n - 1.0)) / n;
    let mut changed = false;
    for (i, c) in ACCENTS.iter().enumerate() {
        let r = Rect::from_min_size(pos2(inner.left() + i as f32 * (w + 4.0), inner.top()), vec2(w, inner.height()));
        let resp = ui.interact(r, ui.id().with(("swatch", i)), Sense::click());
        let sel = *selected == i;
        if sel {
            ui.painter().rect_filled(r, CornerRadius::same(4), d::lerp(Color32::BLACK, *c, 0.26));
        } else if resp.hovered() {
            ui.painter().rect_filled(r, CornerRadius::same(4), BG_A1());
        }
        let sw = r.shrink(6.0);
        let col = if sel { *c } else { c.gamma_multiply(0.7) };
        ui.painter().rect_filled(sw, CornerRadius::same(1), col);
        if resp.clicked() && !sel {
            *selected = i;
            changed = true;
        }
    }
    changed
}

/// The ticked slider of the settings pages (e.g. "Hide after", "Maximum volume").
#[allow(clippy::too_many_arguments)]
fn ticked_slider(ui: &mut Ui, key: &str, width: f32, v: &mut f32, min: f32, max: f32, step: f32, labels: [&str; 3]) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 44.0), Sense::hover());
    let track = Rect::from_min_size(rect.min + vec2(0.0, 2.0), vec2(width, 16.0));
    let resp = ui.interact(track.expand2(vec2(0.0, 6.0)), ui.id().with(("slider", key)), Sense::click_and_drag());
    let p = ui.painter();
    p.rect_filled(track, CornerRadius::same(4), BG_B2());
    let t = ((*v - min) / (max - min)).clamp(0.0, 1.0);
    let x = track.left() + 4.0 + (track.width() - 8.0) * t;
    p.rect_filled(Rect::from_min_max(track.min + vec2(2.0, 2.0), pos2(x, track.bottom() - 2.0)), CornerRadius::same(3), accent_bg());
    let ticks = 20;
    for k in 1..ticks {
        let tx = track.left() + track.width() * k as f32 / ticks as f32;
        if (tx - x).abs() > 6.0 {
            p.vline(tx, (track.center().y - 3.0)..=(track.center().y + 3.0), Stroke::new(1.0_f32, FG_A4()));
        }
    }
    p.rect_filled(Rect::from_center_size(pos2(x, track.center().y), vec2(8.0, 22.0)), CornerRadius::same(3), accent());
    p.text(pos2(track.left(), track.bottom() + 16.0), Align2::LEFT_CENTER, crate::i18n::trs(labels[0]), regular(12.0), FG_A3());
    p.text(pos2(track.center().x, track.bottom() + 16.0), Align2::CENTER_CENTER, crate::i18n::trs(labels[1]), regular(12.0), FG_A3());
    p.text(pos2(track.right(), track.bottom() + 16.0), Align2::RIGHT_CENTER, crate::i18n::trs(labels[2]), regular(12.0), FG_A3());
    let mut changed = false;
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let nt = ((pos.x - track.left() - 4.0) / (track.width() - 8.0)).clamp(0.0, 1.0);
            let mut nv = min + (max - min) * nt;
            if step > 0.0 {
                nv = (nv / step).round() * step;
            }
            if (nv - *v).abs() > f32::EPSILON {
                *v = nv;
                changed = true;
            }
        }
    }
    let shown = if step >= 1.0 { format!("{}", v.round() as i32) } else { format!("{:.2}", v) };
    resp.on_hover_text(crate::i18n::trs(shown));
    changed
}

/// Number / text field: B2 well with a 2-pt A4 border.
fn text_field(ui: &mut Ui, key: &str, width: f32, text: &mut String) -> egui::Response {
    text_field_h(ui, key, width, 36.0, text)
}

fn text_field_h(ui: &mut Ui, key: &str, width: f32, height: f32, text: &mut String) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(6), BG_B2());
    d::border(ui, rect, 6, 2.0, BG_A4());
    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(14.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    c.add(
        egui::TextEdit::singleline(text)
            .id(egui::Id::new(("field", key)))
            .frame(false)
            .margin(egui::Margin::ZERO)
            .font(regular(14.0))
            .text_color(FG_A2())
            .desired_width(width - 28.0),
    )
}

/// Discs and drives by name. Settings › Playback › Default optical drive and
/// File › Open Disc both index this list.
pub fn mounted_drives() -> Vec<String> {
    crate::platform::drives().into_iter().map(|(n, _)| n).collect()
}
