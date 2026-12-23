//! Everything that differs between macOS, Windows and Linux: folders, helper
//! programs, opening files, keeping the screen awake, drives, fonts, keys.

use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(unix)]
use std::process::Stdio;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MAC: bool = cfg!(target_os = "macos");
pub const WINDOWS: bool = cfg!(target_os = "windows");

/// A helper program. On Windows it never flashes a console window.
pub fn command(prog: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(prog);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

// ------------------------------------------------------------------ folders

pub fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// Settings, library and playlists. `VELIC_STORE` gives test runs their own.
pub fn data_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("VELIC_STORE") {
        return Some(PathBuf::from(d));
    }
    dirs::data_dir().map(|d| d.join("Velic"))
}

pub fn cache_dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|d| if WINDOWS { d.join("Velic").join("Cache") } else { d.join("Velic") })
}

pub fn log_dir() -> PathBuf {
    if MAC {
        home().join("Library/Logs")
    } else {
        data_dir().unwrap_or_else(home).join("Logs")
    }
}

/// Recordings go here unless Settings says otherwise.
pub fn movies_dir() -> PathBuf {
    dirs::video_dir().unwrap_or_else(|| home().join("Videos"))
}

/// Snapshots go here unless Settings says otherwise.
pub fn desktop_dir() -> PathBuf {
    dirs::desktop_dir().unwrap_or_else(home)
}

/// `~/…` as a full path.
pub fn expand(p: &str) -> PathBuf {
    match p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) {
        Some(rest) => home().join(rest),
        None if p == "~" => home(),
        None => PathBuf::from(p),
    }
}

/// A path as people write it, with the home folder as `~`.
pub fn tilde(p: &Path) -> String {
    match p.strip_prefix(home()) {
        Ok(rest) if !WINDOWS => format!("~/{}", rest.display()),
        _ => p.display().to_string(),
    }
}

// --------------------------------------------------------------- time, place

pub fn now(format: &str) -> String {
    chrono::Local::now().format(format).to_string()
}

/// "8 Dec 2026, 14:05" in local time.
pub fn format_epoch(secs: u64) -> String {
    use chrono::TimeZone;
    chrono::Local.timestamp_opt(secs as i64, 0).single().map(|t| t.format("%-d %b %Y, %H:%M").to_string()).unwrap_or_default()
}

/// "Apple Silicon", "Windows x64", …
pub fn machine() -> String {
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "ARM64",
        a => a,
    };
    match (MAC, WINDOWS) {
        (true, _) => (if arch == "x64" { "Intel" } else { "Apple Silicon" }).into(),
        (_, true) => format!("Windows {arch}"),
        _ => format!("Linux {arch}"),
    }
}

/// "en-AU", "ja-JP", …: the person's first preferred language.
pub fn locale() -> String {
    sys_locale::get_locale().unwrap_or_else(|| "en".into())
}

/// This computer's address on the local network. Nothing is sent: connecting
/// a UDP socket only makes the system pick the interface it would use.
pub fn local_ip() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then(|| ip.to_string())
}

// ------------------------------------------------------- files and the shell

/// Opens a file, folder or web address the way a double-click would.
pub fn open(target: impl AsRef<std::ffi::OsStr>) {
    let mut c = if MAC {
        command("open")
    } else if WINDOWS {
        command("explorer")
    } else {
        command("xdg-open")
    };
    c.arg(target);
    clean_env(&mut c);
    crate::media::spawn_detached(c);
}

/// Shows a file selected in Finder, Explorer or the file manager.
pub fn reveal(path: &Path) {
    if MAC {
        let mut c = command("open");
        c.arg("-R").arg(path);
        crate::media::spawn_detached(c);
        return;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut c = command("explorer");
        // explorer wants the quotes exactly here
        c.raw_arg(format!("/select,\"{}\"", path.display()));
        crate::media::spawn_detached(c);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let uri = format!("file://{}", percent(&path.to_string_lossy()));
        let mut c = command("dbus-send");
        c.args(["--session", "--print-reply", "--dest=org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1.ShowItems"]);
        c.arg(format!("array:string:{uri}")).arg("string:");
        clean_env(&mut c);
        let ok = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        if !ok {
            if let Some(d) = path.parent() {
                open(d);
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn percent(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Programs started from the AppImage must not inherit its library path.
pub fn clean_env(c: &mut Command) {
    if std::env::var_os("APPIMAGE").is_some() {
        c.env_remove("LD_LIBRARY_PATH");
    }
}

/// What the file manager is called here.
pub fn reveal_label() -> &'static str {
    if MAC {
        "Show in Finder"
    } else if WINDOWS {
        "Show in File Explorer"
    } else {
        "Show in Files"
    }
}

/// Moves a file to the Trash / Recycle Bin.
pub fn trash(path: &Path) -> Result<(), String> {
    #[allow(unused_mut)]
    let mut ctx = trash::TrashContext::default();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        // not through Finder: that would ask for permission to control it
        ctx.set_delete_method(DeleteMethod::NsFileManager);
    }
    ctx.delete(path).map_err(|e| e.to_string())
}

/// A problem report in its own window, without holding up the player.
pub fn alert(text: &str) {
    #[cfg(target_os = "macos")]
    {
        let text = text.replace('\\', "\\\\").replace('"', "\\\"");
        let mut c = command("osascript");
        c.args(["-e", &format!("display alert \"Velic\" message \"{text}\" as warning")]);
        crate::media::spawn_detached(c);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let text = text.to_string();
        std::thread::spawn(move || {
            rfd::MessageDialog::new().set_title("Velic").set_description(text).set_level(rfd::MessageLevel::Warning).show();
        });
    }
}

// ------------------------------------------------------------------- drives

/// Discs and drives with media on them: (name, folder), sorted. Leaves out
/// the start-up disk and the system's own volumes.
pub fn drives() -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = Vec::new();
    #[cfg(target_os = "windows")]
    {
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        for l in 'A'..='Z' {
            let (name, root) = (format!("{l}:"), PathBuf::from(format!("{l}:\\")));
            // GetLogicalDrives never touches the drive, so empty readers are quick
            let there = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() } & (1 << (l as u32 - 'A' as u32)) != 0;
            if there && !name.eq_ignore_ascii_case(&system) {
                v.push((name, root));
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    for base in drive_roots() {
        let Ok(rd) = std::fs::read_dir(&base) else { continue };
        for e in rd.flatten() {
            let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
            let system = ["Macintosh HD", "Recovery", "Preboot", "VM", "Update", "Data"].contains(&name.as_str());
            if name.starts_with('.') || system || e.file_type().map_or(true, |t| !t.is_dir()) {
                continue;
            }
            v.push((name, e.path()));
        }
    }
    v.sort();
    v
}

#[cfg(not(target_os = "windows"))]
fn drive_roots() -> Vec<PathBuf> {
    if MAC {
        return vec!["/Volumes".into()];
    }
    let user = std::env::var("USER").unwrap_or_default();
    vec![format!("/media/{user}").into(), format!("/run/media/{user}").into()]
}

/// Is this file on a disc or external drive?
pub fn on_drive(p: &Path) -> bool {
    drives().iter().any(|(_, d)| p.starts_with(d))
}

/// Where "Open Disc" starts looking.
pub fn drives_folder() -> PathBuf {
    if MAC {
        return "/Volumes".into();
    }
    drives().first().and_then(|(_, d)| if WINDOWS { Some(d.clone()) } else { d.parent().map(Path::to_path_buf) }).unwrap_or_else(home)
}

// -------------------------------------------------------------------- fonts

pub fn font_dirs() -> Vec<PathBuf> {
    if MAC {
        vec!["/System/Library/Fonts".into(), "/System/Library/Fonts/Supplemental".into(), "/Library/Fonts".into(), home().join("Library/Fonts")]
    } else if WINDOWS {
        let win = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
        let mut v = vec![win.join("Fonts")];
        v.extend(dirs::data_local_dir().map(|d| d.join("Microsoft\\Windows\\Fonts")));
        v
    } else {
        vec!["/usr/share/fonts".into(), "/usr/local/share/fonts".into(), home().join(".local/share/fonts"), home().join(".fonts")]
    }
}

/// Every font file in the font folders (Linux keeps them in subfolders).
pub fn font_files() -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if depth > 0 {
                    walk(&p, depth - 1, out);
                }
            } else if p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["ttf", "otf", "ttc"].contains(&e.to_lowercase().as_str())) {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    for d in font_dirs() {
        walk(&d, if MAC || WINDOWS { 0 } else { 4 }, &mut out);
    }
    out
}

/// The system's own Chinese / Japanese and Korean fonts, if it has them.
pub fn cjk_fonts() -> Vec<(&'static str, PathBuf)> {
    if MAC {
        return vec![("cjk-sc", "/System/Library/Fonts/Hiragino Sans GB.ttc".into()), ("cjk-ko", "/System/Library/Fonts/AppleSDGothicNeo.ttc".into())];
    }
    let files = font_files();
    let find = |names: &[&str]| names.iter().find_map(|n| files.iter().find(|p| p.file_name().and_then(|f| f.to_str()).is_some_and(|f| f.to_lowercase().starts_with(n))).cloned());
    let mut v = Vec::new();
    if let Some(p) = find(&["msyh.", "notosanscjk-regular", "notosanscjksc-regular", "notosanssc", "wqy-", "droidsansfallback", "simsun."]) {
        v.push(("cjk-sc", p));
    }
    // Windows keeps kana and Korean in fonts of their own
    if let Some(p) = find(&["yugothr.", "yugothm.", "meiryo.", "msgothic."]) {
        v.push(("cjk-ja", p));
    }
    if let Some(p) = find(&["malgun."]) {
        v.push(("cjk-ko", p));
    }
    v
}

// --------------------------------------------------------------------- keys

/// Shortcut text for this system: ⇧⌘O on a Mac, Ctrl+Shift+O elsewhere.
pub fn keys(s: &str) -> std::borrow::Cow<'_, str> {
    const SYMBOLS: [(char, &str); 4] = [('\u{2303}', "Ctrl+"), ('\u{2318}', "Ctrl+"), ('\u{2325}', "Alt+"), ('\u{21e7}', "Shift+")];
    if MAC || !s.contains(|c| SYMBOLS.iter().any(|(k, _)| *k == c)) {
        return s.into();
    }
    // modifiers first in the usual order, then the key itself
    let mut out = String::new();
    let mut seen = [false; 4];
    for (i, (sym, _)) in SYMBOLS.iter().enumerate() {
        seen[i] = s.contains(*sym);
    }
    if seen[0] || seen[1] {
        out.push_str("Ctrl+");
    }
    if seen[2] {
        out.push_str("Alt+");
    }
    if seen[3] {
        out.push_str("Shift+");
    }
    out.extend(s.chars().filter(|c| !SYMBOLS.iter().any(|(k, _)| k == c)));
    out.into()
}

/// The same inside a sentence that names one \u{2318} shortcut.
pub fn keys_in(s: &str) -> String {
    if MAC { s.to_string() } else { s.replace('\u{2318}', "Ctrl+") }
}

// -------------------------------------------------------------- power, speed

/// Keeps the display on for as long as it lives.
pub struct KeepAwake {
    #[cfg(not(target_os = "windows"))]
    child: Option<std::process::Child>,
}

impl KeepAwake {
    pub fn start() -> Self {
        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::System::Power::*;
            unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED) };
            KeepAwake {}
        }
        #[cfg(not(target_os = "windows"))]
        {
            let me = std::process::id().to_string();
            let mut c = if MAC {
                let mut c = command("caffeinate");
                c.args(["-d", "-i", "-w", &me]);
                c
            } else {
                // ends with the player, even if that one crashes
                let mut c = command("systemd-inhibit");
                c.args(["--what=idle:sleep", "--who=Velic", "--why=Playing a video", "tail", "-f", "/dev/null", &format!("--pid={me}")]);
                c
            };
            clean_env(&mut c);
            KeepAwake { child: c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok() }
        }
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        unsafe {
            use windows_sys::Win32::System::Power::*;
            SetThreadExecutionState(ES_CONTINUOUS);
        }
        #[cfg(not(target_os = "windows"))]
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// Sets this process's priority from a nice value (-20 most … 20 least).
/// False when the system refused.
pub fn set_priority(nice: i32) -> bool {
    #[cfg(unix)]
    {
        extern "C" {
            fn getpriority(which: std::ffi::c_int, who: u32) -> std::ffi::c_int;
            fn setpriority(which: std::ffi::c_int, who: u32, prio: std::ffi::c_int) -> std::ffi::c_int;
        }
        // PRIO_PROCESS = 0, this process = 0
        unsafe { getpriority(0, 0) == nice || setpriority(0, 0, nice) == 0 }
    }
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::System::Threading::*;
        let class = match nice {
            i32::MIN..=-11 => HIGH_PRIORITY_CLASS,
            -10..=-1 => ABOVE_NORMAL_PRIORITY_CLASS,
            0 => NORMAL_PRIORITY_CLASS,
            1..=10 => BELOW_NORMAL_PRIORITY_CLASS,
            _ => IDLE_PRIORITY_CLASS,
        };
        SetPriorityClass(GetCurrentProcess(), class) != 0
    }
}

// ------------------------------------------------------------------ window

/// Windows 11 gives a window without a system frame square corners and no
/// shadow unless asked.
pub fn style_window(_cc: &eframe::CreationContext) {
    #[cfg(target_os = "windows")]
    {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(RawWindowHandle::Win32(h)) = _cc.window_handle().map(|h| h.as_raw()) {
            const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
            const DWMWCP_ROUND: u32 = 2;
            let v = DWMWCP_ROUND;
            // older versions of Windows just refuse
            unsafe { windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(h.hwnd.get() as _, DWMWA_WINDOW_CORNER_PREFERENCE, &v as *const u32 as *const _, 4) };
        }
    }
}

/// The window has no system frame, so Windows and Linux need its edges to
/// resize it (macOS does that itself). Call before anything is drawn.
pub fn resize_edges(ctx: &egui::Context, on: bool) {
    use egui::{CursorIcon as C, ResizeDirection as D};
    if MAC || !on {
        return;
    }
    let r = ctx.screen_rect();
    let Some(p) = ctx.input(|i| i.pointer.latest_pos()) else { return };
    let (edge, corner) = (5.0, 14.0);
    let near = |d: f32, by: f32| (0.0..=by).contains(&d);
    let (l, rt, t, b) = (p.x - r.left(), r.right() - p.x, p.y - r.top(), r.bottom() - p.y);
    if !(near(l, edge) || near(rt, edge) || near(t, edge) || near(b, edge)) {
        return;
    }
    let (dir, cursor) = match (near(l, corner), near(rt, corner), near(t, corner), near(b, corner)) {
        (true, _, true, _) => (D::NorthWest, C::ResizeNorthWest),
        (_, true, true, _) => (D::NorthEast, C::ResizeNorthEast),
        (true, _, _, true) => (D::SouthWest, C::ResizeSouthWest),
        (_, true, _, true) => (D::SouthEast, C::ResizeSouthEast),
        _ if near(l, edge) => (D::West, C::ResizeWest),
        _ if near(rt, edge) => (D::East, C::ResizeEast),
        _ if near(t, edge) => (D::North, C::ResizeNorth),
        _ => (D::South, C::ResizeSouth),
    };
    let pressed = ctx.input_mut(|i| {
        let hit = i.pointer.primary_pressed();
        if hit {
            // the press belongs to the edge, not to what is under it
            i.events.retain(|e| !matches!(e, egui::Event::PointerButton { .. }));
            i.pointer = Default::default();
        }
        hit
    });
    ctx.output_mut(|o| o.cursor_icon = cursor);
    if pressed {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
}

/// A shortcut with exactly these modifiers. (egui's own check lets extra
/// Shift and Alt through, so \u{21e7}\u{2318}O would also count as \u{2318}O.)
pub fn pressed(i: &mut egui::InputState, mods: egui::Modifiers, key: egui::Key) -> bool {
    let before = i.events.len();
    i.events.retain(|e| !matches!(e, egui::Event::Key { key: k, pressed: true, modifiers, .. } if *k == key && modifiers.matches_exact(mods)));
    i.events.len() != before
}

/// macOS' "Natural scrolling": the page follows the fingers, so scrolling up
/// arrives as down.
pub fn natural_scrolling() -> bool {
    #[cfg(target_os = "macos")]
    {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| {
            use objc2_foundation::{NSString, NSUserDefaults};
            let (d, k) = (NSUserDefaults::standardUserDefaults(), NSString::from_str("com.apple.swipescrolldirection"));
            d.objectForKey(&k).is_none() || d.boolForKey(&k)
        })
    }
    #[cfg(not(target_os = "macos"))]
    false
}

/// The colour profile of the display the window is on (macOS). Elsewhere the
/// system either converts by itself or has none set: empty.
pub fn display_profile() -> Vec<u8> {
    #[cfg(target_os = "macos")]
    {
        use objc2::{msg_send, rc::Retained, runtime::AnyObject};
        use objc2_app_kit::{NSApplication, NSScreen};
        let Some(mtm) = objc2::MainThreadMarker::new() else { return Vec::new() };
        let app = NSApplication::sharedApplication(mtm);
        let Some(screen) = app.mainWindow().and_then(|w| w.screen()).or_else(|| NSScreen::mainScreen(mtm)) else { return Vec::new() };
        // SAFETY: both messages take nothing and give an object or nil
        unsafe {
            let space: Option<Retained<AnyObject>> = msg_send![&*screen, colorSpace];
            let data: Option<Retained<objc2_foundation::NSData>> = space.and_then(|s| msg_send![&*s, ICCProfileData]);
            data.map(|d| d.to_vec()).unwrap_or_default()
        }
    }
    #[cfg(not(target_os = "macos"))]
    Vec::new()
}

// ------------------------------------------------------------------ settings

/// Settings rows this system has nothing to offer for; they are not shown.
pub fn hidden_setting(key: &str) -> bool {
    let key = key.split('~').next().unwrap_or(key);
    match key {
        // CoreAudio's list of apps playing sound; the desktop-level window
        "playback.pause_other" | "video.wallpaper" => !MAC,
        "interface.tray" | "interface.tray_min" => !MAC,
        "general.syslog" | "general.syslogdebug" | "general.syslogid" | "general.syslogfacility" => WINDOWS,
        "perf.rt" => !MAC,
        _ => false,
    }
}

/// The system's "reduce motion" setting, read once at launch.
pub fn reduce_motion() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        #[cfg(target_os = "macos")]
        {
            use objc2::{class, msg_send, runtime::AnyObject};
            // SAFETY: plain property reads on the shared workspace object
            unsafe {
                let ws: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
                msg_send![ws, accessibilityDisplayShouldReduceMotion]
            }
        }
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};
            let mut on: i32 = 1;
            // SAFETY: the call writes one BOOL into `on`
            unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut on as *mut i32).cast(), 0) };
            on == 0
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        false
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn shortcut_text() {
        let k = super::keys("\u{21e7}\u{2318}O");
        assert_eq!(k, if super::MAC { "\u{21e7}\u{2318}O" } else { "Ctrl+Shift+O" });
        assert_eq!(super::keys("Space"), "Space");
    }

    #[test]
    fn tilde_round_trip() {
        let p = super::home().join("a b");
        assert_eq!(super::expand(&super::tilde(&p)), p);
    }
}
