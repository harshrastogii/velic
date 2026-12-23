//! libmpv, the playback engine: it decodes on the graphics hardware, keeps
//! sound and picture together, draws subtitles, and paints straight into an
//! OpenGL texture that egui shows, so no picture ever travels through a pipe.
//!
//! The library is opened at run time. Where it's missing, `Mpv::start` gives
//! None and the ffmpeg pipelines in `audio` and `video` do the work instead.
//!
//! libmpv's rule for its render API: the thread that draws must not wait for
//! the player core. So a worker thread owns every ordinary libmpv call. The
//! window only queues commands, reads the shared `State` and draws.

use eframe::{egui, glow};
use glow::HasContext;
use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

type Handle = *mut c_void;

#[repr(C)]
struct Event {
    id: c_int,
    error: c_int,
    reply: u64,
    data: *mut c_void,
}
#[repr(C)]
struct EventProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}
#[repr(C)]
struct EventEndFile {
    reason: c_int,
    error: c_int,
}
#[repr(C)]
struct EventLog {
    prefix: *const c_char,
    level: *const c_char,
    text: *const c_char,
    num: c_int,
}
#[repr(C)]
struct RenderParam {
    kind: c_int,
    data: *mut c_void,
}
#[repr(C)]
struct GlInit {
    get_proc: extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    ctx: *mut c_void,
}
/// `mpv_opengl_drm_params_v2`
#[cfg(target_os = "linux")]
#[repr(C)]
struct DrmParams {
    fd: c_int,
    crtc: c_int,
    connector: c_int,
    atomic: *mut *mut c_void,
    render_fd: c_int,
}

#[repr(C)]
struct GlFbo {
    fbo: c_int,
    w: c_int,
    h: c_int,
    format: c_int,
}

const FMT_STRING: c_int = 1;
const FMT_FLAG: c_int = 3;
const FMT_DOUBLE: c_int = 5;
const EV_NONE: c_int = 0;
const EV_SHUTDOWN: c_int = 1;
const EV_LOG: c_int = 2;
const EV_START_FILE: c_int = 6;
const EV_END_FILE: c_int = 7;
const EV_FILE_LOADED: c_int = 8;
const EV_VIDEO_RECONFIG: c_int = 17;
const EV_SEEK: c_int = 20;
const EV_RESTART: c_int = 21;
const EV_PROPERTY: c_int = 22;

macro_rules! api {
    ($($name:ident: fn($($a:ty),*) $(-> $r:ty)?;)*) => {
        /// The libmpv functions used here.
        struct Api { $($name: unsafe extern "C" fn($($a),*) $(-> $r)?,)* }
        impl Api {
            unsafe fn load(lib: &'static libloading::Library) -> Option<Self> {
                Some(Self { $($name: *lib.get(concat!("mpv_", stringify!($name), "\0").as_bytes()).ok()?,)* })
            }
        }
    };
}
api! {
    client_api_version: fn() -> u64;
    create: fn() -> Handle;
    initialize: fn(Handle) -> c_int;
    terminate_destroy: fn(Handle);
    set_option_string: fn(Handle, *const c_char, *const c_char) -> c_int;
    set_property_string: fn(Handle, *const c_char, *const c_char) -> c_int;
    get_property_string: fn(Handle, *const c_char) -> *mut c_char;
    free: fn(*mut c_void);
    command: fn(Handle, *mut *const c_char) -> c_int;
    observe_property: fn(Handle, u64, *const c_char, c_int) -> c_int;
    wait_event: fn(Handle, f64) -> *const Event;
    wakeup: fn(Handle);
    request_log_messages: fn(Handle, *const c_char) -> c_int;
    error_string: fn(c_int) -> *const c_char;
    render_context_create: fn(*mut *mut c_void, Handle, *mut RenderParam) -> c_int;
    render_context_set_update_callback: fn(*mut c_void, Option<extern "C" fn(*mut c_void)>, *mut c_void);
    render_context_set_parameter: fn(*mut c_void, RenderParam) -> c_int;
    render_context_update: fn(*mut c_void) -> u64;
    render_context_render: fn(*mut c_void, *mut RenderParam) -> c_int;
    render_context_report_swap: fn(*mut c_void);
    render_context_free: fn(*mut c_void);
}

/// The folder Velic itself is in.
fn app_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    // behind a link on macOS and Linux; Windows would only add a `\\?\` prefix
    let exe = if cfg!(windows) { exe } else { std::fs::canonicalize(exe).ok()? };
    exe.parent().map(Path::to_path_buf)
}

/// Where the library may be: next to the app, then the system's own.
fn candidates() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    // for tests: another copy, or "none" for the ffmpeg engine
    if let Some(p) = std::env::var_os("VELIC_MPV") {
        return vec![PathBuf::from(p)];
    }
    let dir = app_dir();
    let names: &[&str] = if cfg!(target_os = "macos") {
        &["libmpv.2.dylib"]
    } else if cfg!(target_os = "windows") {
        &["libmpv-2.dll"]
    } else {
        &["libmpv.so.2"]
    };
    for n in names {
        if let Some(d) = &dir {
            v.push(d.join("../Frameworks").join(n));
            v.push(d.join(n));
        }
        if cfg!(target_os = "macos") {
            v.push(Path::new("/opt/homebrew/lib").join(n));
            v.push(Path::new("/usr/local/lib").join(n));
        } else if cfg!(target_os = "linux") {
            v.push(PathBuf::from(n)); // the loader's own search
        }
    }
    v
}

/// The AppImage carries spare copies of libraries most Linux desktops have.
/// The system's own come first, since they fit its drivers and sound server.
#[cfg(target_os = "linux")]
fn load_spares() {
    use libloading::os::unix::{Library, RTLD_GLOBAL, RTLD_NOW};
    let Some(dir) = app_dir().map(|d| d.join("spare")) else { return };
    let Ok(list) = std::fs::read_to_string(dir.join("needed")) else { return };
    for name in list.lines().filter(|l| !l.is_empty()) {
        // SAFETY: ordinary system libraries; kept loaded for libmpv to find
        unsafe {
            if let Ok(l) = Library::open(Some(name), RTLD_NOW | RTLD_GLOBAL).or_else(|_| Library::open(Some(dir.join(name)), RTLD_NOW | RTLD_GLOBAL)) {
                std::mem::forget(l);
            }
        }
    }
}

/// libmpv asks for Vulkan's loader, which comes with graphics drivers and not
/// with Windows. Where there is none, Velic's copy is loaded first, and
/// Windows then gives libmpv that one.
#[cfg(windows)]
fn load_spares() {
    let name = "vulkan-1.dll";
    // SAFETY: Vulkan's own loader; kept loaded for libmpv to find
    unsafe {
        let lib = libloading::Library::new(name).or_else(|e| match app_dir() {
            Some(d) => libloading::Library::new(d.join("spare").join(name)),
            None => Err(e),
        });
        match lib {
            Ok(l) => std::mem::forget(l),
            Err(e) => explain(&format!("{name}: {e}")),
        }
    }
}

/// Why libmpv isn't used, for `VELIC_DEBUG`.
fn explain(why: &str) {
    if std::env::var_os("VELIC_DEBUG").is_some() {
        eprintln!("libmpv: {why}");
    }
}

fn open_library() -> Option<&'static Api> {
    #[cfg(any(target_os = "linux", windows))]
    load_spares();
    for p in candidates() {
        if p.components().count() > 1 && !p.is_file() {
            continue;
        }
        // SAFETY: loading libmpv runs only its own start-up code. It stays
        // loaded for good, so the function pointers never dangle.
        unsafe {
            let lib = match libloading::Library::new(&p) {
                Ok(l) => l,
                Err(e) => {
                    explain(&format!("{}: {e}", p.display()));
                    continue;
                }
            };
            let lib: &'static libloading::Library = Box::leak(Box::new(lib));
            match Api::load(lib) {
                Some(api) if (api.client_api_version)() >> 16 == 2 => return Some(Box::leak(Box::new(api))),
                _ => explain(&format!("{} is another version", p.display())),
            }
        }
    }
    explain("not found");
    None
}

/// What the player core last reported.
#[derive(Clone, Default, Debug)]
pub struct State {
    /// files asked for but not started yet
    pending: u32,
    /// the current file is open and playing (or paused)
    pub loaded: bool,
    pub time: f64,
    pub duration: Option<f64>,
    pub eof: bool,
    /// why the file couldn't be played
    pub failed: Option<String>,
    /// a seek that hasn't landed: the clock shows its target meanwhile
    seek_to: Option<f64>,
    seeks: u32,
    pub buffering: bool,
    pub cache_percent: f64,
    /// size of the picture as shown, after its aspect ratio
    pub size: Option<[usize; 2]>,
    /// the picture has been set up since the file was opened
    pub has_picture: bool,
    pub hwdec: String,
    pub dropped: f64,
    pub fps: f64,
    /// the core went on to the queued next file by itself
    pub advanced: bool,
    /// when `time` was reported, while the clock runs
    time_at: Option<Instant>,
    pub log: Vec<String>,
}

enum Msg {
    Set(String, String),
    Run(Vec<String>),
    Load(Vec<String>),
    /// when the file is open (now, if it already is)
    WhenLoaded(Vec<String>),
    /// the output device with this description ("" = the system's choice)
    Device(String),
    /// a subtitle file shown as well as the main one
    Second(String),
    Quit,
}

#[derive(Clone, Copy)]
struct SendPtr(*mut c_void);
// SAFETY: libmpv handles may be used from any thread.
unsafe impl Send for SendPtr {}

struct Target {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    id: egui::TextureId,
    size: [usize; 2],
}

pub struct Mpv {
    api: &'static Api,
    handle: Handle,
    render: Cell<*mut c_void>,
    tx: Sender<Msg>,
    state: Arc<Mutex<State>>,
    worker: RefCell<Option<std::thread::JoinHandle<()>>>,
    gl: Arc<glow::Context>,
    target: RefCell<Option<Target>>,
    /// this pass of the window has already dealt with the due frame
    drawn: Cell<bool>,
    /// properties already set, so an unchanged value isn't sent again
    sent: RefCell<std::collections::HashMap<String, String>>,
    /// the display's colour profile libmpv was given
    icc: RefCell<Vec<u8>>,
    /// a new file, size or setting: draw even when no new frame is due
    redraw: Cell<bool>,
    /// whether a picture has been drawn yet
    shown: Cell<bool>,
}

fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

fn argv(args: &[String]) -> (Vec<CString>, Vec<*const c_char>) {
    let own: Vec<CString> = args.iter().map(|a| c(a)).collect();
    let mut ptrs: Vec<*const c_char> = own.iter().map(|a| a.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    (own, ptrs)
}

fn lock(s: &Mutex<State>) -> MutexGuard<'_, State> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

type GetProc<'a> = &'a dyn Fn(&CStr) -> *const c_void;

extern "C" fn get_proc(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: ctx points at the `GetProc` that lives in `Mpv::start` while the
    // render context is created, the only time libmpv looks functions up.
    unsafe {
        let f = &*(ctx as *const GetProc);
        f(CStr::from_ptr(name)) as *mut c_void
    }
}

extern "C" fn wants_drawing(ctx: *mut c_void) {
    // SAFETY: a leaked egui context, valid as long as the program runs
    let ctx = unsafe { &*(ctx as *const egui::Context) };
    repaint_once(ctx);
}

/// egui paints twice for a plain `request_repaint`; a delay makes it once.
fn repaint_once(ctx: &egui::Context) {
    ctx.request_repaint_after(Duration::from_nanos(1));
}

const OBSERVED: [(&str, c_int); 13] = [
    ("time-pos", FMT_DOUBLE),
    ("duration", FMT_DOUBLE),
    ("eof-reached", FMT_FLAG),
    ("paused-for-cache", FMT_FLAG),
    ("cache-buffering-state", FMT_DOUBLE),
    ("dwidth", FMT_DOUBLE),
    ("dheight", FMT_DOUBLE),
    ("video-params/rotate", FMT_DOUBLE),
    ("hwdec-current", FMT_STRING),
    ("frame-drop-count", FMT_DOUBLE),
    ("decoder-frame-drop-count", FMT_DOUBLE),
    ("container-fps", FMT_DOUBLE),
    ("seeking", FMT_FLAG),
];

impl Mpv {
    /// Starts the player core and ties it to the window's OpenGL context.
    pub fn start(cc: &eframe::CreationContext<'_>) -> Option<Self> {
        let (gl, get) = (cc.gl.as_ref()?, cc.get_proc_address?);
        if !raw_writes(gl) {
            explain("this OpenGL can't write colours as they are");
            return None;
        }
        let api = open_library()?;
        // SAFETY: plain libmpv calls in the order its headers ask for.
        unsafe {
            let handle = (api.create)();
            if handle.is_null() {
                return None;
            }
            for (k, v) in [
                ("config", "no"),
                ("terminal", "no"),
                ("idle", "yes"),
                ("vo", "libmpv"),
                ("hwdec", "auto-safe"),
                // ready before the first file: decoded frames stay on the graphics card
                ("gpu-hwdec-interop", "all"),
                ("osc", "no"),
                ("osd-level", "0"),
                ("load-scripts", "no"),
                ("ytdl", "no"),
                ("input-default-bindings", "no"),
                ("input-vo-keyboard", "no"),
                ("input-media-keys", "no"),
                ("stop-screensaver", "no"),
                ("resume-playback", "no"),
                ("save-position-on-quit", "no"),
                // the last picture stays, and the app decides what comes next
                ("keep-open", "yes"),
                ("keep-open-pause", "no"),
                ("audio-display", "no"),
                ("audio-client-name", "Velic"),
                ("audio-fallback-to-null", "yes"),
                ("gapless-audio", "weak"),
                ("volume-max", "400"),
                // Velic looks for subtitles and covers itself
                ("sub-auto", "no"),
                ("audio-file-auto", "no"),
                ("cover-art-auto", "no"),
                // drawing happens on the window's own thread: never wait there
                ("video-timing-offset", "0"),
                // colours as the display shows them (`set_icc`)
                ("icc-profile-auto", "yes"),
                ("sub-use-margins", "yes"),
                ("sub-ass-force-margins", "yes"),
                ("demuxer-max-bytes", "150MiB"),
                ("demuxer-max-back-bytes", "50MiB"),
                ("screenshot-high-bit-depth", "no"),
            ] {
                (api.set_option_string)(handle, c(k).as_ptr(), c(v).as_ptr());
            }
            if std::env::var_os("VELIC_NO_SOUND").is_some() {
                (api.set_option_string)(handle, c("ao").as_ptr(), c("null").as_ptr());
            }
            if let Some(f) = std::env::var_os("VELIC_DEBUG").and_then(|_| crate::media::cache_file("mpv.log")) {
                (api.set_option_string)(handle, c("log-file").as_ptr(), c(&f.to_string_lossy()).as_ptr());
            }
            (api.request_log_messages)(handle, c("error").as_ptr());
            for (i, (name, fmt)) in OBSERVED.iter().enumerate() {
                (api.observe_property)(handle, i as u64 + 1, c(name).as_ptr(), *fmt);
            }
            if (api.initialize)(handle) < 0 {
                explain("it doesn't start");
                (api.terminate_destroy)(handle);
                return None;
            }

            // the picture: libmpv draws with the window's own OpenGL context
            let mut init = GlInit { get_proc, ctx: &get as *const GetProc as *mut c_void };
            let mut params = vec![
                RenderParam { kind: 1, data: c"opengl".as_ptr() as *mut c_void },
                RenderParam { kind: 2, data: &mut init as *mut GlInit as *mut c_void },
            ];
            #[cfg(target_os = "linux")]
            {
                // lets the Intel and AMD video decoders share pictures with OpenGL
                use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
                match cc.display_handle().map(|h| h.as_raw()) {
                    Ok(RawDisplayHandle::Xlib(h)) => {
                        if let Some(d) = h.display {
                            params.push(RenderParam { kind: 8, data: d.as_ptr() });
                        }
                    }
                    Ok(RawDisplayHandle::Wayland(h)) => params.push(RenderParam { kind: 9, data: h.display.as_ptr() }),
                    _ => {}
                }
                // the graphics card itself, which is all VA-API needs
                if let Some(f) = (128..136).find_map(|n| std::fs::File::options().read(true).write(true).open(format!("/dev/dri/renderD{n}")).ok()) {
                    use std::os::fd::IntoRawFd;
                    // open and kept for as long as the player runs
                    let card = Box::leak(Box::new(DrmParams { fd: -1, crtc: -1, connector: -1, atomic: std::ptr::null_mut(), render_fd: f.into_raw_fd() }));
                    params.push(RenderParam { kind: 16, data: card as *mut DrmParams as *mut c_void });
                }
            }
            params.push(RenderParam { kind: 0, data: std::ptr::null_mut() });
            reset_gl(gl);
            let mut render = std::ptr::null_mut();
            let rc = (api.render_context_create)(&mut render, handle, params.as_mut_ptr());
            restore_gl(gl);
            if rc < 0 {
                eprintln!("libmpv can't draw here: {}", CStr::from_ptr((api.error_string)(rc)).to_string_lossy());
                (api.terminate_destroy)(handle);
                return None;
            }
            let ctx: &'static egui::Context = Box::leak(Box::new(cc.egui_ctx.clone()));
            (api.render_context_set_update_callback)(render, Some(wants_drawing), ctx as *const egui::Context as *mut c_void);

            let state = Arc::new(Mutex::new(State::default()));
            let (tx, rx) = channel();
            let (st, h) = (state.clone(), SendPtr(handle));
            let worker = std::thread::Builder::new().name("mpv".into()).spawn(move || work(api, h, rx, &st, ctx)).ok()?;
            Some(Self {
                api,
                handle,
                render: Cell::new(render),
                tx,
                state,
                worker: RefCell::new(Some(worker)),
                gl: gl.clone(),
                target: RefCell::new(None),
                drawn: Cell::new(false),
                sent: RefCell::default(),
                icc: RefCell::default(),
                redraw: Cell::new(false),
                shown: Cell::new(false),
            })
        }
    }

    fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // SAFETY: mpv_wakeup is one of the calls allowed on the drawing thread
        unsafe { (self.api.wakeup)(self.handle) };
    }

    /// Sets a property unless it already has this value.
    pub fn set(&self, name: &str, value: impl ToString) {
        let v = value.to_string();
        let mut sent = self.sent.borrow_mut();
        if sent.get(name) != Some(&v) {
            sent.insert(name.to_string(), v.clone());
            drop(sent);
            self.send(Msg::Set(name.to_string(), v));
            self.redraw.set(true);
        }
    }

    /// Forgets that a property was set (the core changed it by itself).
    pub fn forget(&self, name: &str) {
        self.sent.borrow_mut().remove(name);
    }

    pub fn run(&self, args: &[&str]) {
        self.send(Msg::Run(args.iter().map(|s| s.to_string()).collect()));
        self.redraw.set(true);
    }

    /// Runs a command once the file is open.
    pub fn when_loaded(&self, args: &[&str]) {
        self.send(Msg::WhenLoaded(args.iter().map(|s| s.to_string()).collect()));
    }

    /// Opens `path`; `opts` hold for this file only.
    pub fn load(&self, path: &Path, opts: &[(&str, String)], at: f64) {
        {
            let mut s = lock(&self.state);
            *s = State { pending: s.pending + 1, seek_to: Some(at), ..Default::default() };
        }
        self.send(Msg::Load(load_args(path, opts, "replace")));
        self.redraw.set(true);
    }

    /// Puts a file after the current one; the core goes on to it without a gap.
    pub fn queue_next(&self, path: &Path, opts: &[(&str, String)]) {
        self.send(Msg::Run(load_args(path, opts, "append")));
    }

    pub fn clear_next(&self) {
        self.send(Msg::Run(vec!["playlist-clear".into()]));
    }

    pub fn stop(&self) {
        {
            let mut s = lock(&self.state);
            let pending = s.pending;
            *s = State { pending, ..Default::default() };
        }
        self.send(Msg::Run(vec!["stop".into()]));
    }

    pub fn seek(&self, to: f64, exact: bool) {
        {
            let mut s = lock(&self.state);
            s.seek_to = Some(to);
            s.seeks += 1;
            s.eof = false;
        }
        self.send(Msg::Run(vec!["seek".into(), format!("{to:.4}"), if exact { "absolute+exact" } else { "absolute+keyframes" }.into()]));
    }

    pub fn set_device(&self, name: &str) {
        self.send(Msg::Device(name.to_string()));
    }

    pub fn second_subtitle(&self, file: &Path) {
        self.send(Msg::Second(file.to_string_lossy().into_owned()));
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    /// The position to show: where a running seek is going, else the clock.
    /// Without a picture libmpv reports it only now and then, so while it
    /// plays (at `speed`) the time since the last report is added.
    pub fn position(&self, speed: Option<f32>) -> f64 {
        let s = self.state();
        let since = match (speed, s.time_at) {
            (Some(v), Some(t)) if s.loaded && !s.buffering && !s.eof => t.elapsed().as_secs_f64().min(0.5) * v as f64,
            _ => 0.0,
        };
        s.seek_to.unwrap_or(s.time + since)
    }

    pub fn finished(&self) -> bool {
        let s = self.state();
        s.pending == 0 && ((s.eof && s.seek_to.is_none()) || s.failed.is_some())
    }

    /// Call first in every pass: makes the texture the picture is drawn into.
    pub fn begin(&self, frame: &mut eframe::Frame) {
        self.drawn.set(false);
        if self.target.borrow().is_some() {
            return;
        }
        // SAFETY: the window's OpenGL context is current while egui runs the app
        unsafe {
            let (Ok(tex), Ok(fbo)) = (self.gl.create_texture(), self.gl.create_framebuffer()) else { return };
            let id = frame.register_native_glow_texture(tex);
            *self.target.borrow_mut() = Some(Target { fbo, tex, id, size: [0, 0] });
        }
    }

    /// Draws the due frame at `size` pixels when there is one. Gives the
    /// texture once the current file has a picture.
    pub fn draw(&self, size: [usize; 2]) -> Option<egui::TextureId> {
        let render = self.render.get();
        if render.is_null() {
            return None;
        }
        let gl = &self.gl;
        // SAFETY: as in `begin`
        unsafe {
            let new_frame = (self.api.render_context_update)(render) & 1 != 0;
            self.drawn.set(true);
            let has = self.state().has_picture;
            let size = [size[0].clamp(16, 8192), size[1].clamp(16, 8192)];
            let mut t = self.target.borrow_mut();
            let t = t.as_mut()?;
            let resized = t.size != size;
            if resized {
                gl.bind_texture(glow::TEXTURE_2D, Some(t.tex));
                gl.tex_image_2d(glow::TEXTURE_2D, 0, texture_format(gl) as i32, size[0] as i32, size[1] as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
                for (k, v) in [
                    (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                    (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                    (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                    (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                ] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
                }
                gl.bind_texture(glow::TEXTURE_2D, None);
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(t.fbo));
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(t.tex), 0);
                gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                t.size = size;
            }
            if new_frame || resized || self.redraw.take() {
                self.render_into(render, t.fbo, size);
                (self.api.render_context_report_swap)(render);
            }
            if has && !self.shown.replace(true) && std::env::var_os("VELIC_DEBUG").is_some() {
                eprintln!("libmpv shows the picture"); // packaging/smoke.sh looks for this
            }
            has.then_some(t.id)
        }
    }

    /// The picture on screen as libmpv draws it, at `size` pixels, RGBA:
    /// effects, colours and subtitles included.
    pub fn grab(&self, size: [usize; 2]) -> Option<Vec<u8>> {
        let render = self.render.get();
        if render.is_null() || !self.state().has_picture || size[0] == 0 || size[1] == 0 || size[0].max(size[1]) > 16384 {
            return None;
        }
        // saved pictures are seen on other displays: without this one's profile
        let profile = self.icc.borrow().clone();
        self.set_icc(Vec::new());
        let gl = &self.gl;
        let mut px = vec![0u8; size[0] * size[1] * 4];
        // SAFETY: as in `draw`; the texture and framebuffer live only here
        unsafe {
            let (tex, fbo) = (gl.create_texture().ok()?, gl.create_framebuffer().ok()?);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, size[0] as i32, size[1] as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
            let ok = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
            if ok {
                self.render_into(render, fbo, size);
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
                gl.read_pixels(0, 0, size[0] as i32, size[1] as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
                gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.delete_framebuffer(fbo);
            gl.delete_texture(tex);
            restore_gl(gl);
            self.set_icc(profile);
            self.redraw.set(true);
            for p in px.chunks_exact_mut(4) {
                p[3] = 255;
            }
            ok.then_some(px)
        }
    }

    /// Draws the current frame into a framebuffer.
    unsafe fn render_into(&self, render: *mut c_void, fbo: glow::Framebuffer, size: [usize; 2]) {
        reset_gl(&self.gl);
        let mut fbo = GlFbo { fbo: fbo.0.get() as c_int, w: size[0] as c_int, h: size[1] as c_int, format: glow::RGBA8 as c_int };
        let (mut flip, mut depth, mut block): (c_int, c_int, c_int) = (0, 8, 0);
        let mut params = [
            RenderParam { kind: 3, data: &mut fbo as *mut GlFbo as *mut c_void },
            RenderParam { kind: 4, data: &mut flip as *mut c_int as *mut c_void },
            RenderParam { kind: 5, data: &mut depth as *mut c_int as *mut c_void },
            RenderParam { kind: 12, data: &mut block as *mut c_int as *mut c_void },
            RenderParam { kind: 0, data: std::ptr::null_mut() },
        ];
        (self.api.render_context_render)(render, params.as_mut_ptr());
        restore_gl(&self.gl);
    }

    /// The colour profile of the display the window is on.
    pub fn set_icc(&self, profile: Vec<u8>) {
        let render = self.render.get();
        if render.is_null() || *self.icc.borrow() == profile {
            return;
        }
        #[repr(C)]
        struct Bytes {
            data: *mut c_void,
            len: usize,
        }
        // SAFETY: libmpv copies the bytes before it returns
        unsafe {
            let mut b = Bytes { data: profile.as_ptr() as *mut c_void, len: profile.len() };
            (self.api.render_context_set_parameter)(render, RenderParam { kind: 6, data: &mut b as *mut Bytes as *mut c_void });
        }
        *self.icc.borrow_mut() = profile;
        self.redraw.set(true);
    }

    /// Call last in every pass: throws a due frame away when nothing on
    /// screen shows the picture, so the core never waits for the window.
    pub fn end(&self) {
        let render = self.render.get();
        if render.is_null() || self.drawn.get() {
            return;
        }
        // SAFETY: as in `draw`
        unsafe {
            if (self.api.render_context_update)(render) & 1 != 0 {
                let (mut skip, mut block): (c_int, c_int) = (1, 0);
                let mut params = [
                    RenderParam { kind: 13, data: &mut skip as *mut c_int as *mut c_void },
                    RenderParam { kind: 12, data: &mut block as *mut c_int as *mut c_void },
                    RenderParam { kind: 0, data: std::ptr::null_mut() },
                ];
                (self.api.render_context_render)(render, params.as_mut_ptr());
            }
        }
    }

    /// Lets go of the picture and ends the core. Needs the OpenGL context.
    pub fn shut_down(&self) {
        let render = self.render.replace(std::ptr::null_mut());
        if render.is_null() {
            return;
        }
        // SAFETY: the callback is cleared first, and nothing draws after this
        unsafe {
            (self.api.render_context_set_update_callback)(render, None, std::ptr::null_mut());
            (self.api.render_context_free)(render);
        }
        self.send(Msg::Quit);
        if let Some(w) = self.worker.borrow_mut().take() {
            let t = Instant::now();
            while !w.is_finished() && t.elapsed() < Duration::from_secs(2) {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

fn load_args(path: &Path, opts: &[(&str, String)], how: &str) -> Vec<String> {
    // %n% gives the length, so any character is safe in a value
    let o: Vec<String> = opts.iter().map(|(k, v)| format!("{k}=%{}%{v}", v.len())).collect();
    vec!["loadfile".into(), path.to_string_lossy().into_owned(), how.into(), "-1".into(), o.join(",")]
}

/// egui reads textures as sRGB wherever OpenGL can, so libmpv's has to be of
/// that kind as well, or the picture comes out too bright.
fn texture_format(gl: &glow::Context) -> u32 {
    if gl.supported_extensions().iter().any(|e| e.contains("sRGB")) || gl.version().is_embedded { glow::SRGB8_ALPHA8 } else { glow::RGBA8 }
}

/// Whether OpenGL can be told to store libmpv's colours just as they are.
/// Only some OpenGL ES drivers can't.
fn raw_writes(gl: &glow::Context) -> bool {
    !gl.version().is_embedded || gl.supported_extensions().contains("GL_EXT_sRGB_write_control")
}

/// libmpv expects OpenGL's starting state; egui leaves its own behind.
unsafe fn reset_gl(gl: &glow::Context) {
    for cap in [glow::BLEND, glow::SCISSOR_TEST, glow::CULL_FACE, glow::DEPTH_TEST, glow::STENCIL_TEST] {
        gl.disable(cap);
    }
    if raw_writes(gl) {
        gl.disable(glow::FRAMEBUFFER_SRGB);
    }
    gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
    gl.use_program(None);
    gl.bind_buffer(glow::ARRAY_BUFFER, None);
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, None);
}

/// Hands the context back the way egui expects it.
unsafe fn restore_gl(gl: &glow::Context) {
    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
    gl.use_program(None);
    gl.active_texture(glow::TEXTURE0);
    gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
    while gl.get_error() != glow::NO_ERROR {}
}

/// The worker: runs queued commands and keeps `State` up to date.
fn work(api: &'static Api, h: SendPtr, rx: Receiver<Msg>, state: &Mutex<State>, ctx: &egui::Context) {
    let h = h.0;
    let mut later: Vec<Vec<String>> = Vec::new();
    let mut second: Option<String> = None;
    let mut dims = [0.0f64; 2];
    let mut rotate = 0.0f64;
    let mut drops = [0.0f64; 2];
    // SAFETY: `h` is valid until `terminate_destroy`, which only runs here
    unsafe {
        let run = |a: &[String]| {
            let (_own, mut p) = argv(a);
            (api.command)(h, p.as_mut_ptr())
        };
        let get = |k: &str| {
            let p = (api.get_property_string)(h, c(k).as_ptr());
            let v = (!p.is_null()).then(|| CStr::from_ptr(p).to_string_lossy().into_owned());
            if !p.is_null() {
                (api.free)(p as *mut c_void);
            }
            v
        };
        loop {
            while let Ok(m) = rx.try_recv() {
                match m {
                    Msg::Set(k, v) => {
                        let rc = (api.set_property_string)(h, c(&k).as_ptr(), c(&v).as_ptr());
                        if rc < 0 && std::env::var_os("VELIC_DEBUG").is_some() {
                            eprintln!("mpv: {k}={v}: {}", CStr::from_ptr((api.error_string)(rc)).to_string_lossy());
                        }
                    }
                    Msg::Run(a) => {
                        if run(&a) < 0 && a[0] == "seek" {
                            let mut s = lock(state);
                            s.seeks = 0;
                            s.seek_to = None;
                        }
                    }
                    Msg::Load(a) => {
                        later.clear();
                        second = None;
                        if run(&a) < 0 {
                            let mut s = lock(state);
                            s.pending = s.pending.saturating_sub(1);
                            s.failed = Some("the file couldn't be opened".into());
                        }
                    }
                    Msg::WhenLoaded(a) => {
                        let now = {
                            let s = lock(state);
                            s.loaded && s.pending == 0
                        };
                        if now {
                            run(&a);
                        } else {
                            later.push(a);
                        }
                    }
                    Msg::Device(want) => {
                        let list = get("audio-device-list").and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
                        let id = device_id(list.as_ref(), &want);
                        (api.set_property_string)(h, c("audio-device").as_ptr(), c(&id).as_ptr());
                    }
                    Msg::Second(file) => {
                        if !lock(state).loaded {
                            second = Some(file);
                        } else {
                            add_second(&run, &get, &file);
                        }
                    }
                    Msg::Quit => {
                        (api.terminate_destroy)(h);
                        return;
                    }
                }
            }
            let ev = &*(api.wait_event)(h, 10.0);
            let mut repaint = true;
            match ev.id {
                EV_NONE => repaint = false,
                EV_SHUTDOWN => return,
                EV_LOG => {
                    let l = &*(ev.data as *const EventLog);
                    let text = CStr::from_ptr(l.text).to_string_lossy().trim().to_string();
                    let mut s = lock(state);
                    if s.log.len() < 50 && !text.is_empty() {
                        s.log.push(format!("{}: {text}", CStr::from_ptr(l.prefix).to_string_lossy()));
                    }
                    repaint = false;
                }
                EV_START_FILE => {
                    let mut s = lock(state);
                    if s.pending > 0 {
                        s.pending -= 1;
                    } else {
                        // on to the queued file
                        *s = State { advanced: true, ..Default::default() };
                    }
                    s.loaded = false;
                    s.has_picture = false;
                    s.eof = false;
                }
                EV_FILE_LOADED => {
                    let ready = {
                        let mut s = lock(state);
                        if s.pending == 0 {
                            s.loaded = true;
                        }
                        s.pending == 0
                    };
                    if ready {
                        for a in later.drain(..) {
                            run(&a);
                        }
                        if let Some(f) = second.take() {
                            add_second(&run, &get, &f);
                        }
                    }
                }
                EV_END_FILE => {
                    let e = &*(ev.data as *const EventEndFile);
                    let mut s = lock(state);
                    if s.pending == 0 && e.reason == 4 {
                        s.failed = Some(CStr::from_ptr((api.error_string)(e.error)).to_string_lossy().into_owned());
                    }
                }
                EV_VIDEO_RECONFIG => {}
                EV_SEEK => repaint = false,
                EV_RESTART => {
                    let mut s = lock(state);
                    if s.pending == 0 {
                        s.seeks = 0;
                        s.seek_to = None;
                        // the first frame is ready to draw
                        s.has_picture = s.size.is_some();
                    }
                }
                EV_PROPERTY => {
                    let p = &*(ev.data as *const EventProperty);
                    let num = (p.format == FMT_DOUBLE).then(|| *(p.data as *const f64));
                    let flag = p.format == FMT_FLAG && *(p.data as *const c_int) != 0;
                    let name = OBSERVED.get((ev.reply as usize).wrapping_sub(1)).map_or("", |o| o.0);
                    let mut s = lock(state);
                    if s.pending > 0 {
                        // still about the file before
                        continue;
                    }
                    match name {
                        "time-pos" => {
                            if let Some(t) = num {
                                s.time = t.max(0.0);
                                s.time_at = Some(Instant::now());
                            }
                            repaint = false;
                        }
                        "duration" => s.duration = num.filter(|d| *d > 0.0),
                        "eof-reached" => s.eof = flag,
                        "paused-for-cache" => s.buffering = flag,
                        "cache-buffering-state" => s.cache_percent = num.unwrap_or(0.0),
                        "dwidth" | "dheight" | "video-params/rotate" => {
                            match name {
                                "dwidth" => dims[0] = num.unwrap_or(0.0),
                                "dheight" => dims[1] = num.unwrap_or(0.0),
                                _ => rotate = num.unwrap_or(0.0),
                            }
                            let [mut w, mut h] = dims;
                            if (rotate as i64 / 90) % 2 != 0 {
                                std::mem::swap(&mut w, &mut h);
                            }
                            s.size = (w > 0.0 && h > 0.0).then_some([w as usize, h as usize]);
                            if s.size.is_none() {
                                s.has_picture = false;
                            } else if s.loaded && s.seek_to.is_none() {
                                s.has_picture = true;
                            }
                        }
                        "hwdec-current" => {
                            s.hwdec = if p.format == FMT_STRING { CStr::from_ptr(*(p.data as *const *const c_char)).to_string_lossy().into_owned() } else { String::new() };
                        }
                        "frame-drop-count" | "decoder-frame-drop-count" => {
                            drops[usize::from(name != "frame-drop-count")] = num.unwrap_or(0.0);
                            s.dropped = drops[0] + drops[1];
                            repaint = false;
                        }
                        "container-fps" => s.fps = num.unwrap_or(0.0),
                        "seeking" => {
                            // a seek that changed nothing has no restart event
                            if !flag && s.loaded && s.seeks > 0 {
                                s.seeks = 0;
                                s.seek_to = None;
                            }
                        }
                        _ => repaint = false,
                    }
                }
                _ => repaint = false,
            }
            if repaint {
                repaint_once(ctx);
            }
        }
    }
}

/// Adds a subtitle file and shows it as the second one.
fn add_second(run: &dyn Fn(&[String]) -> c_int, get: &dyn Fn(&str) -> Option<String>, file: &str) {
    let find = || -> Option<i64> {
        let list: serde_json::Value = serde_json::from_str(&get("track-list")?).ok()?;
        let t = list.as_array()?.iter().find(|t| t["type"] == "sub" && t["external-filename"] == file)?;
        t["id"].as_i64()
    };
    if find().is_none() {
        run(&["sub-add".into(), file.into(), "auto".into()]);
    }
    if let Some(id) = find() {
        run(&["set".into(), "secondary-sid".into(), id.to_string()]);
    }
}

/// libmpv's name for the output device people know as `want`.
fn device_id(list: Option<&serde_json::Value>, want: &str) -> String {
    let all = list.and_then(|l| l.as_array()).map(Vec::as_slice).unwrap_or_default();
    let named = |d: &&serde_json::Value| d["description"].as_str().is_some_and(|x| x == want);
    all.iter().find(named).filter(|_| !want.is_empty()).and_then(|d| d["name"].as_str()).unwrap_or("auto").to_string()
}

/// An ffmpeg filter graph as an mpv filter (`%n%` keeps its commas whole).
pub fn lavfi(graph: &str) -> String {
    if graph.is_empty() {
        String::new()
    } else {
        format!("lavfi=graph=%{}%{graph}", graph.len())
    }
}

/// A volume where 1.0 is the file's own level. mpv's scale is cubic.
pub fn volume(v: f32) -> String {
    format!("{:.3}", 100.0 * v.max(0.0).cbrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_keep_any_character() {
        let a = load_args(Path::new("/a, b.mkv"), &[("start", "1.5".into()), ("http-proxy", "http://u:p,w@h".into())], "replace");
        assert_eq!(a, ["loadfile", "/a, b.mkv", "replace", "-1", "start=%3%1.5,http-proxy=%14%http://u:p,w@h"]);
        assert_eq!(lavfi("a=1,b=2"), "lavfi=graph=%7%a=1,b=2");
        assert_eq!(lavfi(""), "");
    }

    #[test]
    fn volume_keeps_its_loudness() {
        assert_eq!(volume(1.0), "100.000");
        // mpv plays (v / 100)³
        let v: f32 = volume(0.5).parse().unwrap();
        assert!(((v / 100.0).powi(3) - 0.5).abs() < 0.001);
        assert_eq!(volume(0.0), "0.000");
    }
}
