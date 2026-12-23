//! App-level settings that reach outside the player: log files and the system
//! log, error dialogs, the update check, the menu-bar icon, window size memory,
//! one-window mode, the web remote, process priority, pausing for other apps
//! and add-on scripts.

use super::*;
use std::io::{BufRead, BufReader, Read as _, Write as _};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::path::Path;

/// The window title that marks the wallpaper window.
const WALLPAPER_TITLE: &str = "Velic Wallpaper";

#[derive(Default)]
pub struct SysState {
    pub remote: Option<Remote>,
    pub instance_rx: Option<Receiver<Vec<PathBuf>>>,
    pub window: Option<egui::Rect>,
    pub window_saved: Option<egui::Rect>,
    pub others_at_start: Vec<i32>,
    pub paused_for_other: bool,
    pub other_check: Option<std::time::Instant>,
    pub tray_on: bool,
    pub booted: bool,
    pub addon_sel: Option<PathBuf>,
    /// the separate video window was closed (until the next item)
    pub video_window_closed: bool,
    /// picture-in-picture: a small floating window above other apps
    pub pip: bool,
}

pub struct Remote {
    /// the address to open on another device (this Mac's network address)
    pub lan_url: String,
    pub port: u16,
    pub token: String,
    pub rx: Receiver<String>,
    pub status: Arc<Mutex<String>>,
    pub stop: Arc<std::sync::atomic::AtomicBool>,
    pub status_at: Option<std::time::Instant>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Level {
    Error,
    Warning,
    Info,
}

/// Rough level of a status message from its wording.
pub fn level_of(msg: &str) -> Level {
    let m = msg.to_lowercase();
    let err = ["couldn't", "could not", "can't", "cannot", "failed", "error", "stopped:"];
    let warn = ["isn't", "not found", "no ", "needs ", "unsupported", "aren't"];
    if err.iter().any(|w| m.contains(w)) {
        Level::Error
    } else if warn.iter().any(|w| m.starts_with(w) || m.contains(&format!(" {w}"))) {
        Level::Warning
    } else {
        Level::Info
    }
}

fn store(name: &str) -> Option<PathBuf> {
    super::onboarding::store_dir().map(|d| d.join(name))
}

use crate::platform::{expand, home};

fn now_text() -> String {
    crate::platform::now("%Y-%m-%d %H:%M:%S")
}

/// Process ids currently playing sound (macOS 14+ CoreAudio process list).
#[cfg(target_os = "macos")]
pub fn pids_playing_audio() -> Vec<i32> {
    #[repr(C)]
    struct Addr {
        sel: u32,
        scope: u32,
        elem: u32,
    }
    #[link(name = "CoreAudio", kind = "framework")]
    extern "C" {
        fn AudioObjectGetPropertyDataSize(id: u32, a: *const Addr, qs: u32, q: *const std::ffi::c_void, size: *mut u32) -> i32;
        fn AudioObjectGetPropertyData(id: u32, a: *const Addr, qs: u32, q: *const std::ffi::c_void, size: *mut u32, data: *mut std::ffi::c_void) -> i32;
    }
    const fn cc(s: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*s)
    }
    let mut out = Vec::new();
    unsafe {
        let a = Addr { sel: cc(b"prs#"), scope: cc(b"glob"), elem: 0 };
        let mut size = 0u32;
        if AudioObjectGetPropertyDataSize(1, &a, 0, std::ptr::null(), &mut size) != 0 {
            return out;
        }
        let mut ids = vec![0u32; size as usize / 4];
        if AudioObjectGetPropertyData(1, &a, 0, std::ptr::null(), &mut size, ids.as_mut_ptr() as *mut _) != 0 {
            return out;
        }
        for id in ids {
            let mut run: u32 = 0;
            let mut sz = 4u32;
            let ra = Addr { sel: cc(b"piro"), scope: cc(b"glob"), elem: 0 };
            if AudioObjectGetPropertyData(id, &ra, 0, std::ptr::null(), &mut sz, &mut run as *mut u32 as *mut _) != 0 || run == 0 {
                continue;
            }
            let mut pid: i32 = 0;
            let mut sz = 4u32;
            let pa = Addr { sel: cc(b"ppid"), scope: cc(b"glob"), elem: 0 };
            if AudioObjectGetPropertyData(id, &pa, 0, std::ptr::null(), &mut sz, &mut pid as *mut i32 as *mut _) == 0 {
                out.push(pid);
            }
        }
    }
    out
}

#[cfg(not(target_os = "macos"))]
pub fn pids_playing_audio() -> Vec<i32> {
    Vec::new()
}

/// Settings › General › Write to the system log. Calls syslog(3) directly:
/// the `logger` tool's messages don't reach the macOS system log.
#[cfg(unix)]
fn write_syslog(id: &str, facility: i32, priority: i32, msg: &str) {
    use std::ffi::{c_char, c_int, CString};
    extern "C" {
        fn openlog(ident: *const c_char, option: c_int, facility: c_int);
        fn syslog(priority: c_int, format: *const c_char, ...);
        fn closelog();
    }
    static LOCK: Mutex<()> = Mutex::new(());
    let (Ok(ident), Ok(text)) = (CString::new(id), CString::new(msg.replace('\0', " "))) else { return };
    let _g = LOCK.lock();
    unsafe {
        openlog(ident.as_ptr(), 0, facility);
        syslog(priority, c"%s".as_ptr(), text.as_ptr());
        closelog();
    }
}

#[cfg(not(unix))]
fn write_syslog(_id: &str, _facility: i32, _priority: i32, _msg: &str) {}

// ----------------------------------------------------------- one window

pub fn instance_socket() -> Option<PathBuf> {
    store("instance.sock")
}

/// Settings › Library › Only allow one Velic window, read before the app
/// starts. On by default outside macOS, which reuses the open app by itself.
pub fn one_window_wanted(files: &[String]) -> bool {
    use std::io::IsTerminal;
    let text = store("settings.txt").and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let on = |key: &str, default: bool| match text.lines().find_map(|l| l.trim().strip_prefix(key)) {
        Some(v) => v == "=B:1",
        None => default,
    };
    // a file manager starts Velic without a terminal
    let from_files = !files.is_empty() && !std::io::stdin().is_terminal();
    on("library.one_window", !crate::platform::MAC) && (!from_files || on("library.fm", true))
}

/// Hands `files` to a running copy; true when it took them.
#[cfg(unix)]
pub fn send_to_running(files: &[String]) -> bool {
    let Some(sock) = instance_socket() else { return false };
    let Ok(mut s) = std::os::unix::net::UnixStream::connect(&sock) else { return false };
    s.write_all(running_message(files).as_bytes()).is_ok()
}

/// Windows has no socket files: the running copy leaves its loopback port
/// and a code in the store instead.
#[cfg(not(unix))]
pub fn send_to_running(files: &[String]) -> bool {
    let Some(note) = instance_socket().and_then(|f| std::fs::read_to_string(f).ok()) else { return false };
    let Some((port, code)) = note.trim().split_once(' ') else { return false };
    let Ok(port) = port.parse::<u16>() else { return false };
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(400)) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
    let text = format!("{code}\n{}", running_message(files));
    let mut answer = [0u8; 2];
    // another program may have taken the port since: only our own copy answers
    s.write_all(text.as_bytes()).is_ok() && std::io::Read::read_exact(&mut s, &mut answer).is_ok() && &answer == b"ok"
}

/// The files as full paths, one per line, ended by a dot.
fn running_message(files: &[String]) -> String {
    let cwd = std::env::current_dir().unwrap_or_default();
    let mut text = String::new();
    for f in files {
        let p = PathBuf::from(f);
        let p = if p.is_absolute() || media::is_url(&p) { p } else { cwd.join(p) };
        text.push_str(&format!("{}\n", p.display()));
    }
    text + ".\n"
}

// ----------------------------------------------------------- web remote

const REMOTE_PAGE: &str = r#"<!doctype html><html><head><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Velic Remote</title><style>
body{background:#121212;color:#eee;font:16px -apple-system,Helvetica,sans-serif;margin:0;padding:20px;text-align:center}
h1{font-size:18px;font-weight:500;margin:6px 0 2px}#t{color:#999;font-size:14px;min-height:20px}
.row{display:flex;gap:10px;justify-content:center;margin:14px 0}
button{background:#262626;color:#eee;border:0;border-radius:10px;font-size:18px;padding:14px 0;width:72px}
button:active{background:#ff8800;color:#000}#pad{margin:18px auto;height:120px;max-width:340px;border-radius:12px;background:#1c1c1c;color:#666;line-height:120px;touch-action:none}
input{width:90%}</style></head><body>
<h1 id="n">Velic</h1><div id="t"></div>
<input id="s" type="range" min="0" max="1000" value="0">
<div class="row"><button onclick="c('prev')">&#9198;</button><button onclick="c('back')">-10</button><button onclick="c('play')" id="p">&#9199;</button><button onclick="c('fwd')">+10</button><button onclick="c('next')">&#9197;</button></div>
<div class="row"><button onclick="c('voldown')">&#128265;</button><button onclick="c('mute')">&#128263;</button><button onclick="c('volup')">&#128266;</button><button onclick="c('fullscreen')">&#9974;</button></div>
<div id="pad">scroll / swipe here</div>
<script>
const b=location.pathname.replace(/\/$/,'');
function c(x){fetch(b+'/cmd/'+x)}
let drag=false;const s=document.getElementById('s');
s.oninput=()=>{drag=true};s.onchange=()=>{fetch(b+'/cmd/seek'+(s.value/1000));drag=false};
let acc=0;const pad=document.getElementById('pad');
pad.addEventListener('wheel',e=>{e.preventDefault();acc+=e.deltaY;if(Math.abs(acc)>40){fetch(b+'/cmd/wheel'+(acc>0?'-1':'1'));acc=0}},{passive:false});
let ly=null;pad.ontouchstart=e=>{ly=e.touches[0].clientY};pad.ontouchmove=e=>{const y=e.touches[0].clientY;if(Math.abs(y-ly)>30){fetch(b+'/cmd/wheel'+(y<ly?'1':'-1'));ly=y}};
function f(t){t=Math.max(0,t|0);return Math.floor(t/60)+':'+String(t%60).padStart(2,'0')}
setInterval(async()=>{try{const r=await fetch(b+'/status');const j=await r.json();
document.getElementById('n').textContent=j.title||'Velic';document.getElementById('t').textContent=f(j.pos)+' / '+f(j.dur)+'   '+Math.round(j.vol*100)+'%';
document.getElementById('p').innerHTML=j.playing?'&#10074;&#10074;':'&#9654;';if(!drag&&j.dur>0)s.value=j.pos/j.dur*1000}catch(e){}},700);
</script></body></html>"#;

fn serve_remote(listener: std::net::TcpListener, token: String, tx: Sender<String>, status: Arc<Mutex<String>>, stop: Arc<std::sync::atomic::AtomicBool>) {
    let _ = listener.set_nonblocking(true);
    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
        let Ok((mut s, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(60));
            continue;
        };
        let _ = s.set_nonblocking(false);
        let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
        let mut line = String::new();
        {
            let mut r = BufReader::new(&mut s);
            if r.read_line(&mut line).is_err() {
                continue;
            }
            // drain the headers
            let mut h = String::new();
            while r.read_line(&mut h).is_ok_and(|n| n > 2) {
                h.clear();
            }
        }
        let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
        let prefix = format!("/{token}");
        let (code, ctype, body) = if !path.starts_with(&prefix) {
            ("403 Forbidden", "text/plain", "Open the address shown in Velic (it includes a code).".to_string())
        } else {
            let rest = &path[prefix.len()..];
            if let Some(cmd) = rest.strip_prefix("/cmd/") {
                let _ = tx.send(cmd.to_string());
                ("200 OK", "text/plain", "ok".to_string())
            } else if rest == "/status" {
                ("200 OK", "application/json", status.lock().map(|s| s.clone()).unwrap_or_default())
            } else {
                ("200 OK", "text/html; charset=utf-8", REMOTE_PAGE.to_string())
            }
        };
        let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}", body.len());
        let _ = s.flush();
        let mut sink = [0u8; 64];
        let _ = s.set_read_timeout(Some(Duration::from_millis(5)));
        let _ = s.read(&mut sink);
    }
}

fn token() -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (std::time::SystemTime::now(), std::process::id(), home()).hash(&mut h);
    format!("{:08x}", h.finish() as u32)
}

impl VelicApp {
    /// Status-line messages also go to the log file, the system log and
    /// (for errors) a dialog, as Settings › General asks.
    pub(super) fn after_log(&mut self, msg: &str) {
        let s = &self.ui.settings;
        let level = level_of(msg);
        if level == Level::Warning && !s.flag("general.minorwarn") {
            // minor warnings stay in Messages only
            self.status.clear();
        }
        let real = self.screenshot_path.is_none() || std::env::var_os("VELIC_STORE").is_some();
        if s.flag("general.savelog") && real {
            let detail = s.index("general.logdetails");
            let keep = match level {
                Level::Error => true,
                Level::Warning => detail >= 1,
                Level::Info => detail >= 2,
            };
            if keep {
                let html = s.index("general.logformat") == 1;
                let file = s.user_text("general.logfile").map(|f| expand(&f)).unwrap_or_else(|| crate::platform::log_dir().join(if html { "Velic.html" } else { "Velic.log" }));
                if let Some(dir) = file.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let tag = match level {
                    Level::Error => "error",
                    Level::Warning => "warning",
                    Level::Info => "info",
                };
                let line = if html {
                    let esc = msg.replace('&', "&amp;").replace('<', "&lt;");
                    format!("<p class=\"{tag}\"><b>{}</b> [{tag}] {esc}</p>\n", now_text())
                } else {
                    format!("{} [{tag}] {msg}\n", now_text())
                };
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&file) {
                    let _ = f.write_all(line.as_bytes());
                }
            }
        }
        if s.flag("general.syslog") && (level != Level::Info || s.flag("general.syslogdebug")) {
            let id = s.user_text("general.syslogid").filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "velic".into());
            // LOG_USER, LOG_DAEMON, LOG_LOCAL0..7
            let fac = [8, 24, 128, 136, 144, 152, 160, 168, 176, 184][s.index("general.syslogfacility").min(9)];
            let pri = match level {
                Level::Error => 3,   // LOG_ERR
                Level::Warning => 4, // LOG_WARNING
                Level::Info => 5,    // LOG_NOTICE (kept by the system log; debug level is not)
            };
            write_syslog(&id, fac, pri, msg);
        }
        if level == Level::Error && s.flag("general.confirm") && self.screenshot_path.is_none() {
            crate::platform::alert(msg);
        }
    }

    /// Once, after the saved settings and library are loaded.
    pub(super) fn system_boot(&mut self, ctx: &egui::Context) {
        if self.ui.sys.booted {
            return;
        }
        self.ui.sys.booted = true;
        crate::tray::install_open_handler(Some(ctx));
        let s = &self.ui.settings;
        let fixed_volume = (s.index("audio.startup_volume") == 1).then(|| {
            let l = s.number("audio.startup_level");
            if l <= 0.0 { 100.0 } else { l }
        });
        let (remember, compact, tray, tray_min) = (s.flag("interface.remember"), s.flag("interface.compact"), s.flag("interface.tray"), s.flag("interface.tray_min"));
        let (updates, web, one, addons) = (s.flag("general.updates"), s.flag("controls.web"), s.flag("library.one_window"), s.flag("ext.load"));
        crate::i18n::set_language(s.index("general.language"));
        media::set_tls_preference(s.index("network.cipher"));
        // startup volume: a fixed level, or the last one used
        if let Some(l) = fixed_volume {
            self.set_volume(l / 100.0);
        } else if let Some(v) = store("volume.txt").and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| t.trim().parse::<f32>().ok()) {
            self.set_volume(v);
        }
        // window size and place
        if remember {
            if let Some(t) = store("window.txt").and_then(|f| std::fs::read_to_string(f).ok()) {
                let v: Vec<f32> = t.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if v.len() == 4 && v[2] >= 400.0 && v[3] >= 300.0 {
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(v[0], v[1])));
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(v[2], v[3])));
                    self.ui.sys.window_saved = Some(Rect::from_min_size(pos2(v[0], v[1]), vec2(v[2], v[3])));
                }
            }
        }
        if compact {
            // sized on a later frame: a resize sent while the window is still
            // being set up left it at 0×0 (the app looked like it never opened)
            self.ui.rt.pending_resize_pts = Some(vec2(760.0, 460.0));
            self.sidebar_visible = false;
        }
        if tray {
            crate::tray::set_visible(ctx, true);
            self.ui.sys.tray_on = true;
            if tray_min {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
        }
        // test runs only look for updates when told where
        let real = self.screenshot_path.is_none() && std::env::var_os("VELIC_STORE").is_none();
        if updates && (real || std::env::var_os("VELIC_UPDATE_URL").is_some()) {
            self.check_updates(false);
        }
        if web && self.ui.sys.remote.is_none() {
            self.start_remote();
        }
        if one {
            self.start_instance_listener();
        }
        // priority and skin are applied as their saved settings load (defaults need nothing)
        if addons {
            self.run_addons("startup", None);
        }
    }

    pub(super) fn system_exit(&mut self) {
        if self.screenshot_path.is_some() {
            return;
        }
        if let Some(f) = store("volume.txt") {
            let _ = std::fs::write(f, format!("{}", self.volume));
        }
        if let (Some(r), true) = (self.ui.sys.window, self.ui.settings.flag("interface.remember")) {
            if let Some(f) = store("window.txt") {
                let _ = std::fs::write(f, format!("{} {} {} {}", r.left(), r.top(), r.width(), r.height()));
            }
        }
        if let Some(sock) = instance_socket() {
            if self.ui.sys.instance_rx.is_some() {
                let _ = std::fs::remove_file(sock);
            }
        }
        if let Some(r) = &self.ui.sys.remote {
            r.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub(super) fn start_remote(&mut self) {
        if let Some(r) = self.ui.sys.remote.take() {
            r.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        let port = self.ui.settings.user_number("controls.port").map(|p| p as u16).filter(|p| *p > 0).unwrap_or(8080);
        let listener = match std::net::TcpListener::bind(("0.0.0.0", port)) {
            Ok(l) => l,
            Err(e) => {
                self.log(format!("The web remote couldn't use port {port}: {e}"));
                return;
            }
        };
        let (tx, rx) = channel();
        let status = Arc::new(Mutex::new(String::from("{}")));
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let tok = token();
        let (st2, stop2, tok2) = (status.clone(), stop.clone(), tok.clone());
        std::thread::spawn(move || serve_remote(listener, tok2, tx, st2, stop2));
        let ip = crate::platform::local_ip().unwrap_or_else(|| "127.0.0.1".into());
        self.log(format!("Web remote: http://{ip}:{port}/{tok}/"));
        let lan_url = format!("http://{ip}:{port}/{tok}/");
        self.ui.sys.remote = Some(Remote { lan_url, port, token: tok, rx, status, stop, status_at: None });
    }

    pub(super) fn stop_remote(&mut self) {
        if let Some(r) = self.ui.sys.remote.take() {
            r.stop.store(true, std::sync::atomic::Ordering::Relaxed);
            self.log("Web remote stopped");
        }
    }

    pub(super) fn remote_url(&self) -> Option<String> {
        let r = self.ui.sys.remote.as_ref()?;
        Some(format!("http://127.0.0.1:{}/{}/", r.port, r.token))
    }

    #[cfg(unix)]
    pub(super) fn start_instance_listener(&mut self) {
        if self.ui.sys.instance_rx.is_some() || self.screenshot_path.is_some() {
            return;
        }
        let Some(sock) = instance_socket() else { return };
        let _ = std::fs::remove_file(&sock);
        let Ok(listener) = std::os::unix::net::UnixListener::bind(&sock) else { return };
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for conn in listener.incoming().flatten() {
                let mut files = Vec::new();
                for line in BufReader::new(conn).lines().map_while(Result::ok) {
                    if line == "." {
                        break;
                    }
                    files.push(PathBuf::from(line));
                }
                if tx.send(files).is_err() {
                    break;
                }
            }
        });
        self.ui.sys.instance_rx = Some(rx);
    }

    #[cfg(not(unix))]
    pub(super) fn start_instance_listener(&mut self) {
        if self.ui.sys.instance_rx.is_some() || self.screenshot_path.is_some() {
            return;
        }
        let Some(note) = instance_socket() else { return };
        let Ok(listener) = std::net::TcpListener::bind(("127.0.0.1", 0)) else { return };
        let Ok(port) = listener.local_addr().map(|a| a.port()) else { return };
        let code = token();
        if std::fs::write(&note, format!("{port} {code}")).is_err() {
            return;
        }
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for mut conn in listener.incoming().flatten() {
                let _ = conn.set_read_timeout(Some(Duration::from_secs(1)));
                let Ok(reader) = conn.try_clone() else { continue };
                let mut lines = BufReader::new(reader).lines().map_while(Result::ok);
                if lines.next().as_deref() != Some(code.as_str()) {
                    continue;
                }
                let files: Vec<PathBuf> = lines.take_while(|l| l != ".").map(PathBuf::from).collect();
                let _ = conn.write_all(b"ok");
                if tx.send(files).is_err() {
                    break;
                }
            }
        });
        self.ui.sys.instance_rx = Some(rx);
    }

    /// Settings › Performance › process priority (nice) and real-time QoS.
    pub(super) fn apply_priority(&mut self) {
        let prio = self.ui.settings.user_number("perf.priority").unwrap_or(0.0).clamp(-20.0, 20.0) as i32;
        // an exact value (renice -n would add to the current one)
        if !crate::platform::set_priority(prio) {
            self.log(format!("Couldn't set priority {prio}: raising priority above normal needs administrator rights"));
        }
        media::set_high_qos(self.ui.settings.flag("perf.rt"));
    }

    /// Settings › Interface › custom skin: a text file of `accent=#RRGGBB`
    /// (the colour the interface is drawn with).
    pub(super) fn apply_skin(&mut self, ctx: &egui::Context) {
        let s = &self.ui.settings;
        if !s.flag("interface.customskin") {
            return;
        }
        let Some(f) = s.user_text("interface.skinfile") else { return };
        let Ok(text) = std::fs::read_to_string(expand(&f)) else {
            self.log(format!("Couldn't read the skin file {f}"));
            return;
        };
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim().eq_ignore_ascii_case("accent") {
                    if let Some(c) = super::effects::parse_hex(v.trim()) {
                        crate::design::set_accent(c);
                        crate::theme::install(ctx);
                    }
                }
            }
        }
    }

    /// Re-detects ffmpeg, capture devices and the encoder / decoder lists.
    pub(super) fn rescan_tools(&mut self) {
        self.ui.settings.dyn_opts.clear();
        self.ui.st.capture = None;
        let ff = media::ffmpeg();
        let filters = ff
            .as_ref()
            .and_then(|f| crate::platform::command(f).args(["-hide_banner", "-filters"]).output().ok())
            .map(|o| String::from_utf8_lossy(&o.stdout).lines().filter(|l| l.starts_with(' ') && l.len() > 4).count())
            .unwrap_or(0);
        match ff {
            Some(p) => self.log(format!("Rescanned: ffmpeg at {} with {filters} filters", p.display())),
            None => self.log("Rescanned: ffmpeg not found"),
        }
    }

    // ------------------------------------------------------------ add-ons

    pub(super) fn addons_dir() -> Option<PathBuf> {
        store("Extensions")
    }

    /// Add-on scripts (any executable or .sh file in the Extensions folder).
    pub(super) fn addons() -> Vec<PathBuf> {
        let Some(dir) = Self::addons_dir() else { return Vec::new() };
        let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_file() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).collect()).unwrap_or_default();
        v.sort();
        v
    }

    /// Runs every add-on with VELIC_EVENT (startup / media) and VELIC_MEDIA set.
    pub(super) fn run_addons(&mut self, event: &str, media: Option<&Path>) {
        if self.screenshot_path.is_some() {
            return;
        }
        for a in Self::addons() {
            let mut c = if a.extension().is_some_and(|e| e == "sh") {
                let mut c = crate::platform::command(if crate::platform::WINDOWS { "sh" } else { "/bin/sh" });
                c.arg(&a);
                c
            } else if a.extension().is_some_and(|e| e == "ps1") {
                let mut c = crate::platform::command("powershell");
                c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(&a);
                c
            } else if crate::platform::WINDOWS && a.extension().is_some_and(|e| e == "bat" || e == "cmd") {
                let mut c = crate::platform::command("cmd");
                c.arg("/C").arg(&a);
                c
            } else {
                crate::platform::command(&a)
            };
            c.env("VELIC_EVENT", event).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            if let Some(m) = media {
                c.env("VELIC_MEDIA", m);
            }
            if let Ok(mut child) = c.spawn() {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
        }
    }

    // --------------------------------------------------------------- tick

    pub(super) fn system_tick(&mut self, ctx: &egui::Context) {
        // test runs: VELIC_QUIT_AFTER=secs closes the window the normal way
        if let Some(secs) = std::env::var("VELIC_QUIT_AFTER").ok().and_then(|v| v.parse::<f64>().ok()) {
            static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
            if START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() > secs {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        // window place for next launch
        if let Some(r) = ctx.input(|i| i.viewport().outer_rect) {
            let inner = ctx.input(|i| i.viewport().inner_rect).unwrap_or(r);
            if !self.fullscreen && !self.maximized {
                self.ui.sys.window = Some(Rect::from_min_size(r.min, inner.size()));
            }
        }
        // files macOS asked us to open (after the saved settings have loaded)
        if self.ui.sys.booted {
            let files = crate::tray::take_open_files();
            if !files.is_empty() {
                let enqueue = self.ui.settings.flag("library.enqueue");
                self.play_or_enqueue(files, enqueue);
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
        // menu-bar icon
        for ev in crate::tray::take_events() {
            match ev {
                crate::tray::SHOW => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                crate::tray::PLAY => self.toggle_play(),
                crate::tray::NEXT => {
                    if let Some(n) = self.next_index(self.repeat != RepeatMode::Off) {
                        self.play_index(n);
                    }
                }
                crate::tray::PREV => {
                    self.go_previous();
                }
                crate::tray::QUIT => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                _ => {}
            }
        }
        // files from a second copy of the app
        let incoming: Vec<Vec<PathBuf>> = self.ui.sys.instance_rx.as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();
        for files in incoming {
            let enqueue = self.ui.settings.flag("library.enqueue");
            self.play_or_enqueue(files, enqueue);
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if self.ui.sys.instance_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        self.remote_tick(ctx);
        self.pause_other_tick(ctx);
    }

    fn remote_tick(&mut self, ctx: &egui::Context) {
        let Some(r) = &mut self.ui.sys.remote else { return };
        let cmds: Vec<String> = r.rx.try_iter().collect();
        if r.status_at.is_none_or(|t| t.elapsed() > Duration::from_millis(400)) {
            r.status_at = Some(std::time::Instant::now());
            let title = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.title.clone()).unwrap_or_default();
            let j = format!(
                "{{\"title\":{},\"pos\":{:.2},\"dur\":{:.2},\"playing\":{},\"vol\":{:.3}}}",
                super::services::json_str(&title),
                self.position.as_secs_f64(),
                self.duration.map(|d| d.as_secs_f64()).unwrap_or(0.0),
                self.playing,
                self.volume
            );
            if let Ok(mut g) = r.status.lock() {
                *g = j;
            }
        }
        ctx.request_repaint_after(Duration::from_millis(300));
        let step = self.volume_step();
        for c in cmds {
            match c.as_str() {
                "play" => self.toggle_play(),
                "next" => {
                    if let Some(n) = self.next_index(self.repeat != RepeatMode::Off) {
                        self.play_index(n);
                    }
                }
                "prev" => {
                    self.go_previous();
                }
                "back" => self.seek_rel(-self.skip_secs("controls.short", 10.0)),
                "fwd" => self.seek_rel(self.skip_secs("controls.short", 10.0)),
                "volup" => self.set_volume(self.volume + step),
                "voldown" => self.set_volume(self.volume - step),
                "mute" => self.toggle_mute(),
                "fullscreen" => self.toggle_fullscreen(ctx),
                other => {
                    if let Some(f) = other.strip_prefix("seek").and_then(|v| v.parse::<f64>().ok()) {
                        if let Some(d) = self.duration {
                            self.seek_to(Duration::from_secs_f64(d.as_secs_f64() * f.clamp(0.0, 1.0)));
                        }
                    } else if let Some(n) = other.strip_prefix("wheel").and_then(|v| v.parse::<f32>().ok()) {
                        self.wheel_action(n, true);
                    }
                }
            }
        }
    }

    /// Settings › Playback › Pause when another app uses audio.
    fn pause_other_tick(&mut self, ctx: &egui::Context) {
        let real = self.screenshot_path.is_none() || std::env::var_os("VELIC_STORE").is_some();
        if !self.ui.settings.flag("playback.pause_other") || !real {
            return;
        }
        if self.ui.sys.other_check.is_some_and(|t| t.elapsed() < Duration::from_millis(1000)) {
            ctx.request_repaint_after(Duration::from_millis(1000));
            return;
        }
        let first = self.ui.sys.other_check.is_none();
        self.ui.sys.other_check = Some(std::time::Instant::now());
        let me = std::process::id() as i32;
        let others: Vec<i32> = pids_playing_audio().into_iter().filter(|p| *p != me).collect();
        if first {
            // sound that was already playing when the app started doesn't count
            self.ui.sys.others_at_start = others.clone();
        } else if self.playing {
            // anything that started making sound after we did
            let new = others.iter().any(|p| !self.ui.sys.others_at_start.contains(p));
            if new {
                self.toggle_play();
                self.ui.sys.paused_for_other = true;
                self.osd("Paused: another app is playing sound");
            }
        } else if self.ui.sys.paused_for_other && others.iter().all(|p| self.ui.sys.others_at_start.contains(p)) {
            self.ui.sys.paused_for_other = false;
            self.toggle_play();
        }
        if !self.ui.sys.paused_for_other {
            self.ui.sys.others_at_start = others;
        }
        ctx.request_repaint_after(Duration::from_millis(1000));
    }

    // ------------------------------------------------------------ controls

    /// A skip length from Settings › Controls ("10 s" → 10).
    pub(super) fn skip_secs(&self, key: &'static str, default: f64) -> f64 {
        self.ui.settings.user_number(key).map(|v| v as f64).filter(|v| *v > 0.0).unwrap_or(default)
    }

    /// Settings › Audio › Volume step, in percent.
    pub(super) fn volume_step(&self) -> f32 {
        self.ui.settings.user_number("audio.volume_step").filter(|v| *v > 0.0).map(|v| v / 100.0).unwrap_or(VOLUME_STEP)
    }

    /// Two fingers or the wheel over the picture. A wheel moves in notches; a
    /// trackpad by as much as the fingers do, along the axis it began on.
    /// Pinching resizes the window with the picture in it.
    pub(super) fn stage_gestures(&mut self, ctx: &egui::Context) {
        let (mut notch, mut slide) = (egui::Vec2::ZERO, egui::Vec2::ZERO);
        let zoom = ctx.input(|i| {
            for e in &i.events {
                if let egui::Event::MouseWheel { unit, delta, modifiers } = e {
                    if modifiers.command || modifiers.ctrl {
                        continue;
                    }
                    if *unit == egui::MouseWheelUnit::Point { slide += *delta } else { notch += *delta }
                }
            }
            i.zoom_delta()
        });
        if zoom != 1.0 && !self.fullscreen {
            if let (Some(r), Some(screen)) = ctx.input(|i| (i.viewport().inner_rect, i.viewport().monitor_size)) {
                let k = zoom.clamp(0.8, 1.25).min(screen.x / r.width()).min(screen.y / r.height());
                self.maximized = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize((r.size() * k).max(vec2(720.0, 420.0))));
            }
            return;
        }
        // "natural" scrolling moves the page with the fingers: up is still louder
        let (sx, sy) = if crate::platform::natural_scrolling() { (1.0, -1.0) } else if crate::platform::MAC { (-1.0, 1.0) } else { (1.0, 1.0) };
        if notch.y != 0.0 && notch.y.abs() >= notch.x.abs() {
            self.wheel_action(notch.y * sy, false);
        } else if notch.x != 0.0 {
            self.hwheel_action(notch.x * sx);
        }
        if slide == egui::Vec2::ZERO {
            return;
        }
        let now = std::time::Instant::now();
        let across = match self.ui.rt.slide {
            Some((t, across)) if now.duration_since(t).as_millis() < 160 => across,
            _ => slide.x.abs() > slide.y.abs(),
        };
        self.ui.rt.slide = Some((now, across));
        let s = &self.ui.settings;
        let turn = if s.flag("controls.reverse") { -1.0 } else { 1.0 };
        let (by, act) = if across { (slide.x * sx * turn, s.index("controls.hwheel")) } else { (slide.y * sy * turn, 1 - s.index("controls.wheel").min(1) + 2 * (s.index("controls.wheel") / 2)) };
        match act {
            // seek: a quarter of a second for each point
            0 => {
                let at = (self.position.as_secs_f64() + by as f64 * 0.25).max(0.0);
                if self.current.is_some() {
                    self.seek_with(Duration::from_secs_f64(at), false);
                    self.osd_time();
                }
            }
            1 => {
                self.set_volume(self.volume + by * 0.0075);
                self.osd(format!("Volume {:.0}%", self.volume * 100.0));
            }
            _ => {}
        }
    }

    /// The scroll wheel over the video: volume or seek, as set in Controls.
    pub(super) fn wheel_action(&mut self, dy: f32, remote: bool) {
        let s = &self.ui.settings;
        // the web remote's wheel follows the same Mouse settings
        let _ = remote;
        let (wheel_key, rev_key) = ("controls.wheel", "controls.reverse");
        let dy = if s.flag(rev_key) { -dy } else { dy };
        match s.index(wheel_key) {
            0 => {
                let step = self.volume_step();
                self.set_volume(self.volume + step * dy.signum());
                self.osd(format!("Volume {:.0}%", self.volume * 100.0));
            }
            1 => {
                let secs = self.skip_secs("controls.vshort", 3.0);
                self.seek_rel(secs * dy.signum() as f64);
            }
            _ => {}
        }
    }

    pub(super) fn hwheel_action(&mut self, dx: f32) {
        let s = &self.ui.settings;
        let dx = if s.flag("controls.reverse") { -dx } else { dx };
        match s.index("controls.hwheel") {
            0 => {
                let secs = self.skip_secs("controls.vshort", 3.0);
                self.seek_rel(secs * dx.signum() as f64);
            }
            1 => {
                let step = self.volume_step();
                self.set_volume(self.volume + step * dx.signum());
                self.osd(format!("Volume {:.0}%", self.volume * 100.0));
            }
            _ => {}
        }
    }

    /// Where the picture plays when not in the main window (Settings ›
    /// Interface › Play video inside main window, Video › wallpaper).
    pub(super) fn video_elsewhere(&self) -> Option<&'static str> {
        let has_video = self.preview.is_some() && !self.current_is_audio();
        if !has_video || self.screenshot_path.is_some() {
            return None;
        }
        if self.ui.sys.pip {
            Some("Playing in picture-in-picture")
        } else if self.ui.settings.flag("video.wallpaper") {
            Some("Playing on the desktop")
        } else if !self.ui.settings.flag("interface.embed") && !self.ui.sys.video_window_closed {
            Some("Playing in its own window")
        } else {
            None
        }
    }

    /// The separate video window or the desktop wallpaper window.
    #[allow(clippy::too_many_lines)]
    pub(super) fn draw_video_window(&mut self, ctx: &egui::Context) {
        let Some(what) = self.video_elsewhere() else { return };
        let wallpaper = what == "Playing on the desktop";
        let pip = what == "Playing in picture-in-picture";
        let title = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.title.clone()).unwrap_or_else(|| "Velic".into());
        let mut builder = egui::ViewportBuilder::default().with_title(if wallpaper { WALLPAPER_TITLE.to_string() } else { title });
        if wallpaper {
            let screen = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
            builder = builder
                .with_decorations(false)
                .with_position(pos2(0.0, 0.0))
                .with_inner_size(screen)
                .with_window_level(egui::WindowLevel::AlwaysOnBottom)
                .with_mouse_passthrough(true)
                .with_taskbar(false);
        } else if pip {
            let screen = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
            let [w, h] = self.frame_size.unwrap_or([16, 9]);
            let size = vec2(400.0, 400.0 * h as f32 / w.max(1) as f32);
            builder = builder
                .with_inner_size(size)
                .with_position(pos2(screen.x - size.x - 24.0, screen.y - size.y - 80.0))
                .with_window_level(egui::WindowLevel::AlwaysOnTop)
                .with_min_inner_size(vec2(200.0, 112.0));
        } else {
            let [w, h] = self.frame_size.unwrap_or([960, 540]);
            let scale = (960.0 / w as f32).min(1.0);
            builder = builder.with_inner_size(vec2(w as f32 * scale, h as f32 * scale)).with_min_inner_size(vec2(320.0, 180.0));
        }
        let id = egui::ViewportId::from_hash_of(if wallpaper { "velic-wallpaper" } else if pip { "velic-pip" } else { "velic-video-window" });
        let mut closed = false;
        let mut toggle = false;
        let app = self as &Self;
        let mut draw = |ctx: &egui::Context| {
            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(Color32::BLACK)).show(ctx, |ui| {
                let well = ui.max_rect();
                app.paint_video(ui, well, CornerRadius::ZERO);
                if !wallpaper {
                    let r = ui.interact(well, ui.id().with("vw"), Sense::click());
                    if r.double_clicked() {
                        toggle = true;
                    }
                }
            });
            if ctx.input(|i| i.viewport().close_requested()) {
                closed = true;
            }
        };
        ctx.show_viewport_immediate(id, builder, |ctx, _| draw(ctx));
        if wallpaper {
            crate::tray::pin_to_desktop(WALLPAPER_TITLE);
        }
        if toggle {
            ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Fullscreen(!ctx.input(|i| i.raw.viewports.get(&id).and_then(|v| v.fullscreen).unwrap_or(false))));
        }
        if closed {
            if pip {
                self.ui.sys.pip = false;
            } else {
                self.ui.sys.video_window_closed = true;
            }
        }
    }

    pub(super) fn draw_dev_overlay(&self, ui: &Ui, well: Rect) {
        if !self.ui.settings.flag("general.devmode") {
            return;
        }
        let mut lines = vec![format!("clock {:.3} s   media {:.3} s", self.position.as_secs_f64(), self.media_time())];
        if let Some(v) = &self.video {
            lines.push(format!("frames decoded {}  shown {}  dropped {}", v.decoded.load(std::sync::atomic::Ordering::Relaxed), v.shown, v.dropped));
        }
        if let Some(m) = self.mpv() {
            let s = m.state();
            let how = if s.hwdec.is_empty() || s.hwdec == "no" { "software".to_string() } else { s.hwdec.clone() };
            lines.push(format!("libmpv   decoding: {how}   dropped {:.0}   {:.3} fps", s.dropped, s.fps));
            if s.buffering {
                lines.push(format!("buffering {:.0}%", s.cache_percent));
            }
        }
        if let Some([w, h]) = self.frame_size {
            lines.push(format!("picture {w}\u{00d7}{h}   speed {:.2}\u{00d7}", self.rate));
        }
        if let Some(st) = &self.streams {
            lines.push(format!("{} audio, {} video, {} subtitle tracks   {:.3} fps", st.audio.len(), st.video.len(), st.subs.len(), st.fps));
        }
        lines.push(format!("ui {:.0} fps", 1.0 / ui.input(|i| i.unstable_dt).max(0.001)));
        let font = crate::design::regular(12.0);
        let x = well.right() - 12.0;
        let mut y = well.top() + 12.0;
        let h = 16.0 * lines.len() as f32 + 12.0;
        let w = lines.iter().map(|l| crate::design::text_width(ui, l, font.clone())).fold(0.0, f32::max) + 20.0;
        ui.painter().rect_filled(Rect::from_min_size(pos2(x - w + 8.0, y - 6.0), vec2(w, h)), CornerRadius::same(6), Color32::from_black_alpha(170));
        for l in lines {
            ui.painter().text(pos2(x, y), Align2::RIGHT_TOP, crate::i18n::trs(l), font.clone(), Color32::from_gray(220));
            y += 16.0;
        }
    }
}
