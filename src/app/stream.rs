//! Recording what plays, streaming it to the local network (an HTTP
//! address any player can open) or to a DLNA / UPnP TV found on the
//! network, and the capture-device list.

use super::extras::{fig_option, fig_sep, Tail};
use super::*;
use crate::design::{self as d, *};
use std::io::Write;

pub struct Recording {
    child: std::process::Child,
    pub file: PathBuf,
    pub started: std::time::Instant,
}

pub struct Streaming {
    child: std::process::Child,
    pub url: String,
    pub renderer: Option<String>,
    /// the TV's AVTransport control address, told to stop when streaming stops
    control: Option<String>,
    hub: Arc<Hub>,
}

/// The app's own stream server: ffmpeg writes MPEG-TS to a pipe, and every
/// connected viewer gets a copy (any number of players or TVs at once).
pub struct Hub {
    clients: Mutex<Vec<std::sync::mpsc::SyncSender<Arc<Vec<u8>>>>>,
    stop: std::sync::atomic::AtomicBool,
    pub viewers: std::sync::atomic::AtomicUsize,
}

const TS_HEADERS: &str = "Content-Type: video/mp2t\r\nCache-Control: no-cache\r\nConnection: close\r\nAccept-Ranges: none\r\ntransferMode.dlna.org: Streaming\r\ncontentFeatures.dlna.org: DLNA.ORG_OP=00;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000\r\n";

impl Hub {
    /// Serves `/stream.ts` on `listener` and copies `source` to every viewer.
    fn start(listener: std::net::TcpListener, mut source: std::process::ChildStdout) -> Arc<Hub> {
        use std::io::Read;
        let hub = Arc::new(Hub { clients: Mutex::new(Vec::new()), stop: Default::default(), viewers: Default::default() });
        // pipe → viewers
        let h = hub.clone();
        std::thread::spawn(move || {
            let mut buf = vec![0u8; 188 * 350];
            loop {
                let n = match source.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                let chunk = Arc::new(buf[..n].to_vec());
                if let Ok(mut c) = h.clients.lock() {
                    // a viewer that can't keep up (or left) is dropped
                    c.retain(|tx| tx.try_send(chunk.clone()).is_ok());
                }
            }
            if let Ok(mut c) = h.clients.lock() {
                c.clear();
            }
        });
        // viewers
        let h = hub.clone();
        let _ = listener.set_nonblocking(true);
        std::thread::spawn(move || loop {
            if h.stop.load(std::sync::atomic::Ordering::Relaxed) {
                if let Ok(mut c) = h.clients.lock() {
                    c.clear();
                }
                break;
            }
            match listener.accept() {
                Ok((conn, _)) => {
                    let h = h.clone();
                    std::thread::spawn(move || serve_viewer(conn, &h));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        });
        hub
    }
}

fn serve_viewer(mut conn: std::net::TcpStream, hub: &Hub) {
    use std::io::{BufRead, BufReader};
    let _ = conn.set_nonblocking(false);
    let _ = conn.set_read_timeout(Some(Duration::from_secs(5)));
    let Ok(clone) = conn.try_clone() else { return };
    let mut reader = BufReader::new(clone);
    let mut first = String::new();
    if reader.read_line(&mut first).is_err() {
        return;
    }
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) if line.trim().is_empty() => break,
            _ => {}
        }
    }
    let mut parts = first.split_whitespace();
    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if path.split('?').next() != Some("/stream.ts") {
        let _ = conn.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    }
    if method == "HEAD" {
        let _ = conn.write_all(format!("HTTP/1.1 200 OK\r\n{TS_HEADERS}\r\n").as_bytes());
        return;
    }
    if method != "GET" {
        let _ = conn.write_all(b"HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    }
    if conn.write_all(format!("HTTP/1.1 200 OK\r\n{TS_HEADERS}\r\n").as_bytes()).is_err() {
        return;
    }
    let (tx, rx) = std::sync::mpsc::sync_channel::<Arc<Vec<u8>>>(600);
    if let Ok(mut c) = hub.clients.lock() {
        c.push(tx);
    }
    hub.viewers.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let _ = conn.set_write_timeout(Some(Duration::from_secs(10)));
    for chunk in rx {
        if conn.write_all(&chunk).is_err() {
            break;
        }
    }
    hub.viewers.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
}

/// DIDL-Lite description of the stream (many TVs refuse a cast without one).
fn didl(title: &str, url: &str, audio_only: bool) -> String {
    let x = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let class = if audio_only { "object.item.audioItem.musicTrack" } else { "object.item.videoItem" };
    let inner = format!(
        "<DIDL-Lite xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\"><item id=\"0\" parentID=\"-1\" restricted=\"1\"><dc:title>{}</dc:title><upnp:class>{class}</upnp:class><res protocolInfo=\"http-get:*:video/mp2t:DLNA.ORG_OP=00;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000\">{}</res></item></DIDL-Lite>",
        x(title),
        x(url)
    );
    x(&inner)
}

#[derive(Clone, Debug)]
pub struct Renderer {
    pub name: String,
    pub control: String,
}

#[derive(Default)]
pub struct StreamState {
    pub recording: Option<Recording>,
    pub streaming: Option<Streaming>,
    pub renderers: Vec<Renderer>,
    pub discover_job: Option<Arc<Mutex<Option<Vec<Renderer>>>>>,
    pub dialog: bool,
    pub capture: Option<(Vec<(String, String)>, Vec<(String, String)>)>,
    /// what the TV answered to a cast
    pub cast_result: Arc<Mutex<Option<String>>>,
}

impl StreamState {
    /// Ends recording and streaming and waits (briefly) for the files to close.
    pub fn finish_all(&mut self) {
        if let Some(st) = &self.streaming {
            st.hub.stop.store(true, std::sync::atomic::Ordering::Relaxed);
            if let Some(ctrl) = st.control.clone() {
                soap(&ctrl, "Stop", "");
            }
        }
        let kids = self.recording.take().map(|r| r.child).into_iter().chain(self.streaming.take().map(|s| s.child));
        for mut c in kids {
            if let Some(stdin) = c.stdin.as_mut() {
                let _ = stdin.write_all(b"q\n");
                let _ = stdin.flush();
            }
            for _ in 0..30 {
                if let Ok(Some(_)) = c.try_wait() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

fn stop_child(mut c: std::process::Child) {
    std::thread::spawn(move || {
        if let Some(stdin) = c.stdin.as_mut() {
            let _ = stdin.write_all(b"q\n");
            let _ = stdin.flush();
        }
        for _ in 0..50 {
            if let Ok(Some(_)) = c.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = c.kill();
        let _ = c.wait();
    });
}

/// ffmpeg's error output goes to <cache folder>/<name>.log.
fn err_log(name: &str) -> std::process::Stdio {
    super::services::dirs_cache()
        .and_then(|d| {
            let _ = std::fs::create_dir_all(&d);
            std::fs::File::create(d.join(format!("{name}.log"))).ok()
        })
        .map(std::process::Stdio::from)
        .unwrap_or_else(std::process::Stdio::null)
}

fn last_error(name: &str) -> String {
    super::services::dirs_cache()
        .and_then(|d| std::fs::read_to_string(d.join(format!("{name}.log"))).ok())
        .and_then(|t| t.lines().rev().find(|l| !l.trim().is_empty()).map(|l| l.trim().to_string()))
        .unwrap_or_default()
}

fn local_ip() -> String {
    crate::platform::local_ip().unwrap_or_else(|| "127.0.0.1".into())
}

fn now_stamp() -> String {
    crate::platform::now("%Y-%m-%d %H.%M.%S")
}

/// Finds DLNA / UPnP media renderers (smart TVs, speakers) with SSDP.
/// Set when the last search could not reach the network at all (macOS
/// blocks it until "Local Network" access is allowed for the app).
pub static NETWORK_BLOCKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn discover_renderers() -> Vec<Renderer> {
    let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") else { return Vec::new() };
    let mut sent = 0;
    let _ = sock.set_read_timeout(Some(Duration::from_millis(400)));
    // TVs answer to one or the other (and Wi-Fi drops the odd packet, so twice)
    for _ in 0..2 {
        for st in ["urn:schemas-upnp-org:service:AVTransport:1", "urn:schemas-upnp-org:device:MediaRenderer:1"] {
            let msg = format!("M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: {st}\r\n\r\n");
            if sock.send_to(msg.as_bytes(), "239.255.255.250:1900").is_ok() {
                sent += 1;
            }
        }
    }
    NETWORK_BLOCKED.store(sent == 0, std::sync::atomic::Ordering::Relaxed);
    if sent == 0 {
        return Vec::new();
    }
    let mut locations: Vec<String> = Vec::new();
    let until = std::time::Instant::now() + Duration::from_secs(3);
    let mut buf = [0u8; 2048];
    while std::time::Instant::now() < until {
        if let Ok((n, _)) = sock.recv_from(&mut buf) {
            let text = String::from_utf8_lossy(&buf[..n]).to_string();
            for line in text.lines() {
                if let Some((k, v)) = line.split_once(':') {
                    if k.trim().eq_ignore_ascii_case("location") {
                        let v = v.trim().to_string();
                        if !locations.contains(&v) {
                            locations.push(v);
                        }
                    }
                }
            }
        }
    }
    let mut out: Vec<Renderer> = Vec::new();
    for r in locations.iter().filter_map(|l| renderer_at(l)) {
        // one TV can answer from several addresses
        if !out.iter().any(|o| o.control == r.control) {
            out.push(r);
        }
    }
    out
}

/// Reads a renderer's description (the LOCATION a discovery answer gave).
pub fn renderer_at(loc: &str) -> Option<Renderer> {
    {
        let o = media::curl_plain().args(["-s", "-m", "4", loc]).output().ok()?;
        let xml = String::from_utf8_lossy(&o.stdout).to_string();
        let tag = |s: &str, t: &str| -> Option<String> {
            let a = s.find(&format!("<{t}>"))? + t.len() + 2;
            let b = s[a..].find(&format!("</{t}>"))? + a;
            Some(s[a..b].trim().to_string())
        };
        let name = tag(&xml, "friendlyName").unwrap_or_else(|| "Media renderer".into());
        // the AVTransport service block
        let i = xml.find("AVTransport:1</serviceType>")?;
        let ctrl = tag(&xml[i..], "controlURL")?;
        let origin = {
            let after = loc.find("://").map(|k| k + 3).unwrap_or(0);
            let end = loc[after..].find('/').map(|k| k + after).unwrap_or(loc.len());
            loc[..end].to_string()
        };
        let base = tag(&xml, "URLBase").unwrap_or(origin);
        let control = if ctrl.starts_with("http") { ctrl } else { format!("{}/{}", base.trim_end_matches('/'), ctrl.trim_start_matches('/')) };
        Some(Renderer { name, control })
    }
}

fn soap(control: &str, action: &str, body: &str) -> bool {
    let env = format!(
        "<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"urn:schemas-upnp-org:service:AVTransport:1\"><InstanceID>0</InstanceID>{body}</u:{action}></s:Body></s:Envelope>"
    );
    media::curl_plain()
        .args(["-s", "-m", "6", "-f", "-X", "POST", "-H", "Content-Type: text/xml; charset=\"utf-8\"", "-H"])
        .arg(format!("SOAPACTION: \"urn:schemas-upnp-org:service:AVTransport:1#{action}\""))
        .arg("--data-binary")
        .arg(env)
        .arg(control)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

impl VelicApp {
    fn source_args(&self, realtime: bool) -> Option<(Vec<String>, PathBuf)> {
        let item = self.current.and_then(|i| self.playlist.get(i))?;
        let path = self.variant_of(&item.path);
        let mut a: Vec<String> = Vec::new();
        let live = media::capture_parts(&path).is_some();
        a.extend(self.input_args(&path));
        if !live {
            if realtime {
                a.push("-re".into());
            }
            a.extend(["-ss".into(), format!("{:.3}", self.position.as_secs_f64())]);
        }
        let (pre, inp) = media::input_for(&path, 'b');
        a.extend(pre);
        a.push("-i".into());
        a.push(inp.to_string_lossy().to_string());
        let s = &self.ui.settings;
        if s.flag("rec.video") && self.video_track.is_some() {
            a.extend(["-map".into(), format!("0:v:{}?", self.video_track.unwrap_or(0))]);
        }
        if s.flag("rec.audio") && self.audio_track.is_some() {
            a.extend(["-map".into(), format!("0:a:{}?", self.audio_track.unwrap_or(0))]);
        }
        Some((a, path))
    }

    pub(super) fn is_recording(&self) -> bool {
        self.ui.st.recording.is_some()
    }

    /// Starts or stops recording what plays (from the current position, in
    /// real time) into Settings › Recording's folder.
    pub(super) fn toggle_record(&mut self) {
        if let Some(r) = self.ui.st.recording.take() {
            let secs = r.started.elapsed().as_secs();
            stop_child(r.child);
            self.log(format!("Recording saved to {} ({}:{:02})", r.file.display(), secs / 60, secs % 60));
            self.osd("Recording stopped");
            return;
        }
        let Some(ff) = media::ffmpeg() else {
            self.log("Recording needs ffmpeg");
            return;
        };
        let Some((mut args, path)) = self.source_args(true) else {
            self.log("Open something to record first");
            return;
        };
        let s = &self.ui.settings;
        let live = media::capture_parts(&path).is_some();
        if s.flag("rec.subs") && !live {
            args.extend(["-map".into(), "0:s?".into(), "-c:s".into(), "copy".into()]);
        }
        if s.flag("rec.remux") && !live {
            args.extend(["-c:v".into(), "copy".into(), "-c:a".into(), "copy".into()]);
        } else {
            let enc = super::engine::codec_at(true, s.index("perf.encoder"));
            let v = if enc.is_empty() { "libx264".to_string() } else { enc };
            args.extend(["-c:v".into(), v.clone()]);
            if v.starts_with("libx26") {
                args.extend(["-preset".into(), ["ultrafast", "fast", "medium", "slow"][s.index("rec.preset").min(3)].into(), "-crf".into(), "20".into()]);
                let tune = ["", "film", "animation", "grain"][s.index("rec.tuning").min(3)];
                if !tune.is_empty() {
                    args.extend(["-tune".into(), tune.into()]);
                }
            }
            args.extend(["-pix_fmt".into(), "yuv420p".into(), "-c:a".into(), "aac".into(), "-b:a".into(), "192k".into()]);
        }
        let dir = s.user_text("rec.dir").map(|d| crate::platform::expand(&d)).unwrap_or_else(crate::platform::movies_dir);
        let _ = std::fs::create_dir_all(&dir);
        let title = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.title.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "-")).unwrap_or_else(|| "Recording".into());
        let file = dir.join(format!("{title} {}.mkv", now_stamp()));
        let child = crate::platform::command(ff)
            .args(["-v", "error", "-y"])
            .args(&args)
            .arg(&file)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(err_log("record"))
            .spawn();
        match child {
            Ok(child) => {
                self.ui.st.recording = Some(Recording { child, file, started: std::time::Instant::now() });
                if !self.playing {
                    self.toggle_play();
                }
                self.osd_key("R", "Recording");
            }
            Err(e) => self.log(format!("Recording couldn't start: {e}")),
        }
    }

    pub(super) fn open_stream_dialog(&mut self) {
        self.ui.st.dialog = true;
        if self.ui.settings.flag("rec.discover") && self.ui.st.discover_job.is_none() {
            let slot = Arc::new(Mutex::new(None));
            let s2 = slot.clone();
            std::thread::spawn(move || {
                let r = discover_renderers();
                if let Ok(mut g) = s2.lock() {
                    *g = Some(r);
                }
            });
            self.ui.st.discover_job = Some(slot);
        }
    }

    /// Streams what plays as MPEG-TS over HTTP; with a renderer, tells it to play.
    pub(super) fn start_stream(&mut self, renderer: Option<Renderer>) {
        self.stop_stream();
        let Some(ff) = media::ffmpeg() else { return };
        let Some((mut args, _)) = self.source_args(true) else {
            self.log("Open something to stream first");
            return;
        };
        let s = &self.ui.settings;
        // Settings › Recording › Cast quality: Automatic, High, Medium, Low
        let (vb, h) = match s.index("rec.quality") {
            1 => ("8M", 2160),
            2 => ("3M", 720),
            3 => ("1200k", 480),
            _ => ("5M", 1080),
        };
        if s.flag("rec.video") && self.video_track.is_some() {
            args.extend(["-vf".into(), format!("scale=-2:'min({h},ih)'"), "-c:v".into(), "libx264".into(), "-preset".into(), "veryfast".into(), "-tune".into(), "zerolatency".into(), "-b:v".into(), vb.into(), "-pix_fmt".into(), "yuv420p".into()]);
        }
        if s.flag("rec.audio") {
            args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "160k".into()]);
        }
        if self.video_track.is_some() && s.flag("rec.video") {
            // a key frame every 2 s, so viewers that join late see a picture quickly
            args.extend(["-force_key_frames".into(), "expr:gte(t,n_forced*2)".into()]);
        }
        let (port, listener) = match (8090..8140).find_map(|p| std::net::TcpListener::bind(("0.0.0.0", p)).ok().map(|l| (p, l))) {
            Some(x) => x,
            None => {
                self.log("Streaming couldn't find a free network port");
                return;
            }
        };
        let url = format!("http://{}:{port}/stream.ts", local_ip());
        let child = crate::platform::command(ff)
            .args(["-v", "error"])
            .args(&args)
            .args(["-f", "mpegts", "-pat_period", "0.2", "pipe:1"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(err_log("stream"))
            .spawn();
        let Ok(mut child) = child else {
            self.log("Streaming couldn't start");
            return;
        };
        let Some(out) = child.stdout.take() else { return };
        let hub = Hub::start(listener, out);
        if let Some(r) = &renderer {
            let (ctrl, u, name) = (r.control.clone(), url.clone(), r.name.clone());
            let title = self.current.and_then(|i| self.playlist.get(i)).map(|it| it.title.clone()).unwrap_or_else(|| "Velic".into());
            let meta = didl(&title, &url, self.video_track.is_none());
            let tx = self.ui.st.cast_result.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(600));
                let ok = soap(&ctrl, "SetAVTransportURI", &format!("<CurrentURI>{u}</CurrentURI><CurrentURIMetaData>{meta}</CurrentURIMetaData>")) && soap(&ctrl, "Play", "<Speed>1</Speed>");
                if let Ok(mut g) = tx.lock() {
                    *g = Some(if ok { format!("Playing on {name}") } else { format!("{name} didn't accept the stream") });
                }
            });
        }
        if !self.ui.settings.flag("rec.local") && self.playing {
            self.toggle_play();
        }
        self.log(format!("Streaming at {url}"));
        let control = renderer.as_ref().map(|r| r.control.clone());
        self.ui.st.streaming = Some(Streaming { child, url, renderer: renderer.map(|r| r.name), control, hub });
    }

    pub(super) fn stop_stream(&mut self) {
        if let Some(st) = self.ui.st.streaming.take() {
            st.hub.stop.store(true, std::sync::atomic::Ordering::Relaxed);
            if let Some(ctrl) = st.control {
                std::thread::spawn(move || {
                    soap(&ctrl, "Stop", "");
                });
            }
            stop_child(st.child);
            self.osd("Streaming stopped");
        }
    }

    /// People watching the network stream right now.
    pub(super) fn stream_viewers(&self) -> usize {
        self.ui.st.streaming.as_ref().map_or(0, |s| s.hub.viewers.load(std::sync::atomic::Ordering::Relaxed))
    }

    pub(super) fn stream_tick(&mut self, ctx: &egui::Context) {
        if let Some(slot) = &self.ui.st.discover_job {
            let done = slot.lock().ok().and_then(|mut g| g.take());
            if let Some(r) = done {
                self.ui.st.renderers = r;
                self.ui.st.discover_job = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(300));
            }
        }
        let cast = self.ui.st.cast_result.lock().ok().and_then(|mut g| g.take());
        if let Some(note) = cast {
            self.log(note);
        }
        // the source ended (or ffmpeg failed)
        if let Some(st) = &mut self.ui.st.streaming {
            if let Ok(Some(status)) = st.child.try_wait() {
                st.hub.stop.store(true, std::sync::atomic::Ordering::Relaxed);
                self.ui.st.streaming = None;
                let e = last_error("stream");
                if status.success() || e.is_empty() {
                    self.log("The stream ended");
                } else {
                    self.log(format!("The stream stopped: {e}"));
                }
            }
        }
        if let Some(r) = &mut self.ui.st.recording {
            if let Ok(Some(status)) = r.child.try_wait() {
                let f = r.file.clone();
                self.ui.st.recording = None;
                let e = last_error("record");
                if status.success() || e.is_empty() {
                    self.log(format!("Recording saved to {}", f.display()));
                } else {
                    self.log(format!("Recording stopped: {e}"));
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(500));
            }
        }
    }

    /// The Stream panel: a Figma-style menu card in the middle of the window.
    pub(super) fn draw_stream_dialog(&mut self, ctx: &egui::Context) {
        if !self.ui.st.dialog {
            return;
        }
        let screen = ctx.screen_rect();
        let mut close = false;
        let mut start: Option<Option<Renderer>> = None;
        let mut stop = false;
        let mut search = false;
        super::raise_scrim(ctx, egui::Id::new("stream-scrim"));
        egui::Area::new(egui::Id::new("stream-scrim")).fixed_pos(screen.min).order(super::SCRIM_ORDER).show(ctx, |ui| {
            ui.painter().rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(110));
            if ui.allocate_rect(screen, Sense::click()).clicked() {
                close = true;
            }
        });
        egui::Area::new(egui::Id::new("stream-card")).order(egui::Order::Foreground).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            egui::Frame::NONE.fill(crate::design::alpha(crate::design::POPUP(), 242)).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
                ui.set_width(420.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                let (hr, _) = ui.allocate_exact_size(vec2(420.0, 44.0), Sense::hover());
                ui.painter().text(pos2(hr.left() + 14.0, hr.center().y), Align2::LEFT_CENTER, crate::i18n::trs("Stream & Cast"), d::medium(16.0), FG_1());
                let viewers = self.stream_viewers();
                if let Some(st) = &self.ui.st.streaming {
                    ui.ctx().request_repaint_after(Duration::from_secs(1));
                    let (r, _) = ui.allocate_exact_size(vec2(420.0, 52.0), Sense::hover());
                    let watching = match viewers {
                        0 => String::new(),
                        1 => " \u{00b7} 1 watching".into(),
                        n => format!(" \u{00b7} {n} watching"),
                    };
                    let to = st.renderer.clone().map(|n| format!("{} {n}{watching}", crate::i18n::tr("Playing on"))).unwrap_or_else(|| format!("{}{watching}", crate::i18n::tr("Open this address in any player on your network")));
                    ui.painter().text(pos2(r.left() + 14.0, r.top() + 14.0), Align2::LEFT_CENTER, crate::i18n::trs(to), d::regular(13.0), FG_A3());
                    ui.painter().text(pos2(r.left() + 14.0, r.top() + 36.0), Align2::LEFT_CENTER, crate::i18n::trs(&st.url), d::regular(14.0), accent());
                    if fig_option(ui, "copy", "Copy address", Tail::Nothing, false, true).clicked() {
                        ui.ctx().copy_text(st.url.clone());
                    }
                    if fig_option(ui, "stop-tt", "Stop streaming", Tail::Nothing, false, true).clicked() {
                        stop = true;
                    }
                } else {
                    if fig_option(ui, "streaming-tt", "Stream to this network", Tail::Nothing, false, self.has_media()).clicked() {
                        start = Some(None);
                    }
                    fig_sep(ui);
                    let (hr, _) = ui.allocate_exact_size(vec2(420.0, 30.0), Sense::hover());
                    ui.painter().text(pos2(hr.left() + 14.0, hr.center().y), Align2::LEFT_CENTER, crate::i18n::trs("TVs and speakers (DLNA)"), d::regular(12.0), FG_A3());
                    // found TVs first, then one status row (the rows never move
                    // under the pointer while a search finishes)
                    for r in self.ui.st.renderers.clone() {
                        if fig_option(ui, "screen-tt", &r.name, Tail::Nothing, false, self.has_media()).clicked() {
                            start = Some(Some(r));
                        }
                    }
                    let found = !self.ui.st.renderers.is_empty();
                    if !self.ui.settings.flag("rec.discover") {
                        fig_option(ui, "", "Turn on \u{201c}Discover cast devices\u{201d} in Settings", Tail::Nothing, false, false);
                    } else if self.ui.st.discover_job.is_some() {
                        fig_option(ui, "", "Searching\u{2026}", Tail::Nothing, false, false);
                    } else if crate::platform::MAC && !found && NETWORK_BLOCKED.load(std::sync::atomic::Ordering::Relaxed) {
                        if fig_option(ui, "settings", "Allow Velic under Local Network to find TVs\u{2026}", Tail::Nothing, false, true).clicked() {
                            crate::platform::open("x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork");
                        }
                    } else if fig_option(ui, "", if found { "Search again" } else { "No TV found \u{00b7} Search again" }, Tail::Nothing, false, true).clicked() {
                        search = true;
                    }
                }
                fig_sep(ui);
                if fig_option(ui, "", "Close", Tail::Nothing, false, true).clicked() {
                    close = true;
                }
            });
        });
        if stop {
            self.stop_stream();
        }
        if search {
            self.open_stream_dialog();
        }
        if let Some(r) = start {
            self.start_stream(r);
        }
        if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.ui.st.dialog = false;
        }
    }

    /// Capture devices for the main menu's submenu (read once per opening).
    pub(super) fn capture_rows(&mut self) -> Vec<(String, PathBuf)> {
        if self.ui.st.capture.is_none() {
            self.ui.st.capture = Some(media::capture_devices());
        }
        let (v, a) = self.ui.st.capture.clone().unwrap_or_default();
        // cameras record with the Mac's default input (not a virtual device that happens to be first)
        let default_in = {
            use rodio::cpal::traits::{DeviceTrait, HostTrait};
            rodio::cpal::default_host().default_input_device().and_then(|d| d.name().ok())
        };
        let mic = default_in
            .and_then(|n| a.iter().find(|x| x.1 == n))
            .or_else(|| a.iter().find(|x| x.1.contains("Microphone") || x.1.contains("Built-in")))
            .or(a.first())
            .map(|x| x.0.clone())
            .unwrap_or_else(|| "none".into());
        let mut rows = Vec::new();
        for (i, name) in &v {
            rows.push((name.clone(), media::capture_url(i, &mic, name)));
        }
        for (i, name) in &a {
            rows.push((format!("{name} (sound only)"), media::capture_url("none", i, name)));
        }
        rows
    }
}
