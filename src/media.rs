//! Media items, format detection, metadata probing and playlist files.

use std::path::{Path, PathBuf};
use std::time::Duration;

pub const AUDIO_EXTS: &[&str] = &[
    "mp3", "wav", "flac", "ogg", "oga", "opus", "m4a", "m4b", "aac", "aiff", "aif", "wma", "mka", "ac3", "eac3", "aa3", "acm", "amr", "ape", "au",
    "caf", "dff", "dsf", "dts", "mp2", "mpc", "pcm", "ra", "spx", "tak", "thd", "tta", "voc", "vox", "w64", "wv",
];
pub const VIDEO_EXTS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "m4v", "webm", "flv", "wmv", "mpg", "mpeg", "ts", "m2ts", "3gp", "ogv", "vob", "divx", "mts", "3g2", "amv", "asf",
    "dat", "dv", "f4v", "gif", "h264", "h265", "hevc", "m2v", "m4p", "mk3d", "mpe", "mxf", "ogm", "qt", "rm", "rmvb", "swf", "trp", "vc1", "xvid", "y4m", "yuv",
];
pub const PLAYLIST_EXTS: &[&str] = &["m3u", "m3u8", "pls", "xspf"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MediaKind {
    Audio,
    Video,
}

#[derive(Clone, Debug)]
pub struct MediaItem {
    pub path: PathBuf,
    pub title: String,
    pub duration: Option<Duration>,
    pub kind: MediaKind,
    /// tags read in the background (artist, album, genre, title …)
    pub artist: String,
    pub album: String,
    pub genre: String,
    /// queued because it lies next to an opened file; not in the library
    pub guest: bool,
}

/// True for `http://…`, `rtsp://…` and other stream addresses kept in a PathBuf.
pub fn is_url(p: &Path) -> bool {
    p.to_str().is_some_and(|s| {
        let s = s.trim();
        s.find("://").is_some_and(|i| i > 1 && s[..i].chars().all(|c| c.is_ascii_alphanumeric() || c == '+'))
    })
}

/// `velic://open?url=…` (links on web pages, bookmarklets) → the address in it.
/// Only addresses pass: a page can't make Velic open a file on this computer.
pub fn unwrap_link(p: PathBuf) -> PathBuf {
    let Some(rest) = p.to_str().and_then(|s| s.strip_prefix("velic:")) else { return p };
    let value = rest.split_once('?').map_or("", |x| x.1).split('&').find_map(|kv| kv.strip_prefix("url=")).unwrap_or("");
    let (mut out, b) = (Vec::new(), value.as_bytes());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| value.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    let url = String::from_utf8_lossy(&out).into_owned();
    let ok = ["http://", "https://", "rtsp://", "rtmp://", "rtmps://", "mms://", "ftp://", "srt://", "udp://"].iter().any(|s| url.to_lowercase().starts_with(s));
    PathBuf::from(if ok { url } else { String::new() })
}

impl MediaItem {
    pub fn extension(&self) -> String {
        self.path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase()
    }

    /// A neighbour of an opened file; its running time is read later.
    pub fn neighbour(path: PathBuf, kind: MediaKind) -> Self {
        let title = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        Self { path, title, duration: None, kind, artist: String::new(), album: String::new(), genre: String::new(), guest: true }
    }

    pub fn probe(path: PathBuf) -> Self {
        if let Some((v, a, name)) = capture_parts(&path) {
            let _ = (v, a);
            return Self { path, title: name, duration: None, kind: MediaKind::Video, artist: String::new(), album: String::new(), genre: String::new(), guest: false };
        }
        if is_url(&path) {
            let s = path.to_string_lossy().to_string();
            let title = s.trim_end_matches('/').rsplit('/').next().filter(|t| !t.is_empty()).unwrap_or(&s).to_string();
            return Self { path, title, duration: None, kind: MediaKind::Video, artist: String::new(), album: String::new(), genre: String::new(), guest: false };
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let kind = if VIDEO_EXTS.contains(&ext.as_str()) {
            MediaKind::Video
        } else {
            MediaKind::Audio
        };
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled")
            .to_string();
        Self {
            path,
            title,
            duration: None, // read in the background with the tags
            kind,
            artist: String::new(),
            album: String::new(),
            genre: String::new(),
            guest: false,
        }
    }
}

pub fn find_tool(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    // the copy that ships next to the app comes first (Linux packages keep it
    // in lib/velic, so it never clashes with the system's own ffmpeg)
    if let Some(p) = std::env::current_exe().ok().and_then(|e| std::fs::canonicalize(e).ok()).and_then(|e| e.parent().map(|d| d.join(&file))) {
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let p = dir.join(&file);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    #[cfg(unix)]
    for dir in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"] {
        let p = Path::new(dir).join(&file);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub fn ffmpeg() -> Option<PathBuf> {
    find_tool("ffmpeg")
}

/// A file in the cache folder (which is created).
pub fn cache_file(name: &str) -> Option<std::path::PathBuf> {
    let d = crate::platform::cache_dir()?;
    std::fs::create_dir_all(&d).ok()?;
    Some(d.join(name))
}

/// Runs a helper program in the background and collects it when it ends
/// (so no finished process is left behind).
pub fn spawn_detached(mut cmd: std::process::Command) {
    if let Ok(mut child) = cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

static HIGH_QOS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Settings › Performance › real-time priority: decoders run at the best
/// latency / throughput QoS tier.
pub fn set_high_qos(on: bool) {
    HIGH_QOS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// A decoding command for `prog` (wrapped in `taskpolicy` for real-time playback).
pub fn decoder_command(prog: &Path) -> std::process::Command {
    if HIGH_QOS.load(std::sync::atomic::Ordering::Relaxed) && Path::new("/usr/sbin/taskpolicy").exists() {
        let mut c = crate::platform::command("/usr/sbin/taskpolicy");
        c.args(["-t", "0", "-l", "0"]).arg(prog);
        c
    } else {
        crate::platform::command(prog)
    }
}

static TLS_PREF: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Settings › Network › Cipher preference (0 balanced, 1 most secure, 2 most compatible).
pub fn set_tls_preference(i: usize) {
    TLS_PREF.store(i, std::sync::atomic::Ordering::Relaxed);
}

/// `curl` for devices on the local network.
pub fn curl_plain() -> std::process::Command {
    let tool = find_tool("curl").unwrap_or_else(|| "curl".into());
    #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
    let mut c = crate::platform::command(&tool);
    // the curl inside the AppImage looks for certificates where the system it
    // was built on keeps them; every distribution has its own place
    #[cfg(target_os = "linux")]
    if tool.with_file_name("velic").is_file() {
        let bundles = ["/etc/ssl/certs/ca-certificates.crt", "/etc/pki/tls/certs/ca-bundle.crt", "/etc/ssl/ca-bundle.pem", "/etc/ssl/cert.pem"];
        if let Some(ca) = bundles.iter().find(|p| std::path::Path::new(p).is_file()) {
            c.args(["--cacert", ca]);
        }
    }
    c
}

/// `curl` with the TLS versions the cipher preference allows.
pub fn curl() -> std::process::Command {
    let mut c = curl_plain();
    match TLS_PREF.load(std::sync::atomic::Ordering::Relaxed) {
        1 => {
            c.arg("--tlsv1.3");
        }
        2 => {
            c.args(["--tlsv1.0", "--ciphers", "DEFAULT@SECLEVEL=0"]);
        }
        _ => {
            c.arg("--tlsv1.2");
        }
    }
    c
}

pub fn ffprobe() -> Option<PathBuf> {
    find_tool("ffprobe")
}

/// Extract one frame of a video as an RGBA image.
pub fn extract_frame(path: &Path, at_secs: f64, width: u32) -> Result<(u32, u32, Vec<u8>), String> {
    extract_frame_vf(path, at_secs, width, "")
}

/// A frame with an extra ffmpeg filter chain (picture settings) applied.
pub fn extract_frame_vf(path: &Path, at_secs: f64, width: u32, vf: &str) -> Result<(u32, u32, Vec<u8>), String> {
    let chain = if vf.is_empty() { format!("scale={width}:-2") } else { format!("scale={width}:-2,{vf}") };
    let ff = ffmpeg().ok_or("ffmpeg is not installed")?;
    let out = crate::platform::command(ff)
        .args(["-v", "error", "-ss", &format!("{at_secs:.3}"), "-i"])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &chain,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "pipe:1",
        ])
        .output()
        .map_err(|e| format!("ffmpeg failed: {e}"))?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err("Could not read a video frame".into());
    }
    // Height is whatever keeps the aspect ratio; query it with ffprobe-free math:
    // ffmpeg gave us exactly width*height*4 bytes, but height is unknown here, so
    // probe the display dimensions.
    let (w, h) = probe_dimensions(path, width)?;
    if out.stdout.len() < (w * h * 4) as usize {
        return Err("Incomplete video frame".into());
    }
    Ok((w, h, out.stdout[..(w * h * 4) as usize].to_vec()))
}

fn probe_dimensions(path: &Path, width: u32) -> Result<(u32, u32), String> {
    let ff = ffmpeg().ok_or("ffmpeg is not installed")?;
    // scale=width:-2 keeps the aspect ratio and rounds to an even height.
    let out = crate::platform::command(ff)
        .args(["-v", "error", "-i"])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &format!("scale={width}:-2"),
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "pipe:1",
        ])
        .output()
        .map_err(|e| format!("ffmpeg failed: {e}"))?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err("Could not read a video frame".into());
    }
    // Derive height from the byte count and the known width by finding the
    // aspect ratio via ffprobe when available.
    let probe = ffprobe().ok_or("ffprobe is not installed")?;
    let meta = crate::platform::command(probe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()
        .map_err(|e| format!("ffprobe failed: {e}"))?;
    let text = String::from_utf8_lossy(&meta.stdout);
    let mut it = text.trim().split(',');
    let ow: f64 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let oh: f64 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    if ow <= 0.0 || oh <= 0.0 {
        return Err("Unknown video size".into());
    }
    let h = ((width as f64) * oh / ow / 2.0).round() * 2.0;
    Ok((width, h.max(2.0) as u32))
}

pub fn parse_m3u(text: &str, base: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut pending_title: Option<String> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            if let Some((_, title)) = rest.split_once(',') {
                pending_title = Some(title.trim().to_string());
            }
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let mut p = PathBuf::from(line);
        if p.is_relative() && !is_url(&p) {
            p = base.join(p);
        }
        let _ = &pending_title;
        pending_title = None;
        out.push(p);
    }
    out
}

pub fn save_m3u(items: &[MediaItem], path: &Path) -> std::io::Result<()> {
    use std::fmt::Write as _;
    let mut text = String::from("#EXTM3U\n");
    for it in items {
        let secs = it.duration.map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(text, "#EXTINF:{secs},{}", it.title);
        let _ = writeln!(text, "{}", it.path.display());
    }
    std::fs::write(path, text)
}

pub fn kind_of_ext(ext: &str) -> Option<MediaKind> {
    if VIDEO_EXTS.contains(&ext) {
        Some(MediaKind::Video)
    } else if AUDIO_EXTS.contains(&ext) {
        Some(MediaKind::Audio)
    } else {
        None
    }
}

pub fn is_playlist(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| PLAYLIST_EXTS.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false)
}

// ------------------------------------------------------------------ streams

#[derive(Clone, Debug, Default)]
pub struct Track {
    /// the stream's position among streams of its type (for `-map 0:a:N`)
    pub nth: usize,
    pub codec: String,
    pub lang: String,
    pub title: String,
}

impl Track {
    pub fn label(&self) -> String {
        let mut s = if self.title.is_empty() { format!("Track {}", self.nth + 1) } else { self.title.clone() };
        if !self.lang.is_empty() && self.lang != "und" {
            s.push_str(&format!(" [{}]", self.lang));
        }
        s
    }
}

#[derive(Clone, Debug, Default)]
pub struct Streams {
    pub audio: Vec<Track>,
    pub video: Vec<Track>,
    pub subs: Vec<Track>,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub duration: Option<f64>,
    pub hdr: bool,
    /// width of a pixel compared to its height (DVDs aren't square)
    pub par: f32,
    pub interlaced: bool,
    pub tags: std::collections::HashMap<String, String>,
}

/// Every stream of a file or URL, from `ffprobe -of flat`.
pub fn probe_streams(path: &Path) -> Option<Streams> {
    let probe = ffprobe()?;
    let mut cmd = crate::platform::command(probe);
    cmd.args(["-v", "error", "-show_streams", "-show_format", "-of", "flat=s=_"]);
    if is_url(path) {
        cmd.args(["-rw_timeout", "8000000"]);
    }
    let out = cmd.arg(path).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut kv: std::collections::BTreeMap<usize, std::collections::HashMap<String, String>> = Default::default();
    let mut st = Streams::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let v = v.trim().trim_matches('"').to_string();
        if let Some(rest) = k.strip_prefix("streams_stream_") {
            if let Some((n, key)) = rest.split_once('_') {
                if let Ok(n) = n.parse::<usize>() {
                    kv.entry(n).or_default().insert(key.to_string(), v);
                }
            }
        } else if let Some(tag) = k.strip_prefix("format_tags_") {
            st.tags.insert(tag.to_lowercase(), v);
        } else if k == "format_duration" {
            st.duration = v.parse::<f64>().ok().filter(|d| d.is_finite() && *d > 0.0);
        }
    }
    for (_, m) in kv {
        let get = |k: &str| m.get(k).cloned().unwrap_or_default();
        let kind = get("codec_type");
        let mut t = Track { nth: 0, codec: get("codec_name"), lang: get("tags_language"), title: get("tags_title") };
        match kind.as_str() {
            "audio" => {
                t.nth = st.audio.len();
                st.audio.push(t);
            }
            "video" => {
                if get("disposition_attached_pic") == "1" {
                    continue;
                }
                if st.video.is_empty() {
                    st.width = get("width").parse().unwrap_or(0);
                    st.height = get("height").parse().unwrap_or(0);
                    let fr = get("avg_frame_rate");
                    let fr = if fr.is_empty() || fr == "0/0" { get("r_frame_rate") } else { fr };
                    if let Some((a, b)) = fr.split_once('/') {
                        let (a, b): (f64, f64) = (a.parse().unwrap_or(0.0), b.parse().unwrap_or(1.0));
                        if b > 0.0 {
                            st.fps = a / b;
                        }
                    }
                    st.par = get("sample_aspect_ratio").split_once(':').and_then(|(a, b)| Some(a.parse::<f32>().ok()? / b.parse::<f32>().ok()?)).filter(|p| p.is_finite() && *p > 0.0).unwrap_or(1.0);
                    let trc = get("color_transfer");
                    st.hdr = trc == "smpte2084" || trc == "arib-std-b67";
                    let fo = get("field_order");
                    st.interlaced = !fo.is_empty() && fo != "progressive" && fo != "unknown";
                }
                t.nth = st.video.len();
                st.video.push(t);
            }
            "subtitle" => {
                t.nth = st.subs.len();
                st.subs.push(t);
            }
            _ => {}
        }
    }
    if !(st.fps > 0.0 && st.fps < 241.0) {
        st.fps = 25.0;
    }
    Some(st)
}

/// Reads an embedded subtitle stream as SRT text.
pub fn extract_subtitle(path: &Path, nth: usize) -> Option<String> {
    let ff = ffmpeg()?;
    let out = crate::platform::command(ff)
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(path)
        .args(["-map", &format!("0:s:{nth}"), "-f", "srt", "-"])
        .output()
        .ok()?;
    if out.status.success() && !out.stdout.is_empty() {
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        None
    }
}

/// Peak levels of the whole file, `bins` values in 0..1 (for the seek-bar waveform).
pub fn waveform_peaks(path: &Path, bins: usize) -> Option<Vec<f32>> {
    let ff = ffmpeg()?;
    let out = crate::platform::command(ff)
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(path)
        .args(["-vn", "-ac", "1", "-ar", "2000", "-f", "s16le", "-"])
        .output()
        .ok()?;
    let n = out.stdout.len() / 2;
    if n == 0 {
        return None;
    }
    let per = (n / bins).max(1);
    let mut v = Vec::with_capacity(bins);
    for b in 0..bins {
        let lo = b * per;
        if lo >= n {
            v.push(0.0);
            continue;
        }
        let hi = ((b + 1) * per).min(n);
        let mut peak = 0i32;
        for i in lo..hi {
            let s = i16::from_le_bytes([out.stdout[2 * i], out.stdout[2 * i + 1]]) as i32;
            peak = peak.max(s.abs());
        }
        v.push(peak as f32 / 32768.0);
    }
    let max = v.iter().cloned().fold(0.0001_f32, f32::max);
    Some(v.into_iter().map(|x| (x / max).clamp(0.0, 1.0)).collect())
}

/// Decodes the first picture of a file (an image, or a song's cover) to
/// RGBA, at most `max_w` wide.
pub fn decode_picture(path: &Path, max_w: u32) -> Option<(u32, u32, Vec<u8>)> {
    let ff = ffmpeg()?;
    let out = crate::platform::command(ff)
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(path)
        .args(["-map", "0:v:0", "-frames:v", "1", "-vf", &format!("scale='min({max_w},iw)':-2"), "-f", "image2pipe", "-vcodec", "ppm", "-"])
        .output()
        .ok()?;
    let d = out.stdout;
    // P6 header
    let mut fields = Vec::new();
    let mut i = 0;
    let mut cur = String::new();
    while fields.len() < 4 && i < d.len() {
        let c = d[i] as char;
        if c.is_ascii_whitespace() {
            if !cur.is_empty() {
                fields.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
        i += 1;
    }
    if fields.len() < 4 || fields[0] != "P6" {
        return None;
    }
    let (w, h): (u32, u32) = (fields[1].parse().ok()?, fields[2].parse().ok()?);
    let rgb = d.get(i..i + (w * h * 3) as usize)?;
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for px in rgb.chunks_exact(3) {
        rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
    }
    Some((w, h, rgba))
}

// ------------------------------------------------------------------ capture

/// `capture://<video>:<audio>#<name>` → ("0", "1", "FaceTime HD Camera").
/// The device ids are percent-encoded: on Windows they are names.
pub fn capture_parts(p: &Path) -> Option<(String, String, String)> {
    let s = p.to_str()?.strip_prefix("capture://")?;
    let (spec, name) = s.split_once('#').unwrap_or((s, "Capture device"));
    let (v, a) = spec.split_once(':').unwrap_or((spec, "none"));
    Some((decode_id(v), decode_id(a), name.to_string()))
}

/// The address of a capture device (see `capture_parts`).
pub fn capture_url(video: &str, audio: &str, name: &str) -> PathBuf {
    PathBuf::from(format!("capture://{}:{}#{name}", encode_id(video), encode_id(audio)))
}

fn encode_id(s: &str) -> String {
    s.chars().map(|c| if "%:#/\\".contains(c) { format!("%{:02X}", c as u32) } else { c.to_string() }).collect()
}

fn decode_id(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        match rest.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(b) => {
                out.push(b as char);
                rest = &rest[i + 3..];
            }
            None => {
                out.push('%');
                rest = &rest[i + 1..];
            }
        }
    }
    out + rest
}

/// Streams of a capture device (it can't be probed without opening it).
pub fn capture_streams(p: &Path) -> Option<Streams> {
    let (v, a, _) = capture_parts(p)?;
    let mut st = Streams { fps: 30.0, ..Default::default() };
    if v != "none" {
        st.video.push(Track { nth: 0, codec: "camera".into(), ..Default::default() });
    }
    if a != "none" {
        st.audio.push(Track { nth: 0, codec: "microphone".into(), ..Default::default() });
    }
    Some(st)
}

/// What goes before and after `-i` for a source: `role` 'a' = sound only,
/// 'v' = picture only, 'b' = both (only capture devices differ).
pub fn input_for(p: &Path, role: char) -> (Vec<String>, std::ffi::OsString) {
    let Some((v, a, _)) = capture_parts(p) else { return (Vec::new(), p.as_os_str().to_owned()) };
    let v = if role == 'a' { "none".to_string() } else { v };
    let a = if role == 'v' { "none".to_string() } else { a };
    let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    if cfg!(target_os = "macos") {
        let mut pre = args(&["-f", "avfoundation"]);
        if v != "none" {
            pre.extend(args(&["-framerate", "30", "-capture_cursor", "1"]));
        }
        (pre, format!("{v}:{a}").into())
    } else if cfg!(target_os = "windows") {
        if v == SCREEN {
            return (args(&["-f", "gdigrab", "-framerate", "30"]), "desktop".into());
        }
        let spec: Vec<String> = [("video", &v), ("audio", &a)].iter().filter(|(_, d)| *d != "none").map(|(k, d)| format!("{k}={d}")).collect();
        (args(&["-f", "dshow", "-rtbufsize", "128M"]), spec.join(":").into())
    } else if v == SCREEN {
        (args(&["-f", "x11grab", "-framerate", "30"]), std::env::var("DISPLAY").unwrap_or_else(|_| ":0".into()).into())
    } else if v != "none" {
        // one V4L2 input has no sound; recording takes the picture
        (args(&["-f", "v4l2"]), v.into())
    } else {
        (args(&["-f", "pulse"]), a.into())
    }
}

/// The id of "the whole screen" where it isn't a camera of its own.
const SCREEN: &str = "screen";

/// Capture devices: (video devices, audio devices) as (id, name).
pub fn capture_devices() -> (Vec<(String, String)>, Vec<(String, String)>) {
    let Some(ff) = ffmpeg() else { return (Vec::new(), Vec::new()) };
    let list = |format: &str, input: &str| {
        let out = crate::platform::command(&ff).args(["-hide_banner", "-f", format, "-list_devices", "true", "-i", input]).output();
        out.map(|o| String::from_utf8_lossy(&o.stderr).to_string()).unwrap_or_default()
    };
    if cfg!(target_os = "macos") {
        parse_avfoundation(&list("avfoundation", ""))
    } else if cfg!(target_os = "windows") {
        let (mut v, a) = parse_dshow(&list("dshow", "dummy"));
        v.push((SCREEN.into(), "Screen".into()));
        (v, a)
    } else {
        linux_devices()
    }
}

type Devices = Vec<(String, String)>;

fn parse_avfoundation(text: &str) -> (Devices, Devices) {
    let (mut v, mut a) = (Vec::new(), Vec::new());
    let mut audio = false;
    for line in text.lines() {
        if line.contains("AVFoundation video devices") {
            audio = false;
            continue;
        }
        if line.contains("AVFoundation audio devices") {
            audio = true;
            continue;
        }
        // "[AVFoundation indev @ 0x…] [0] FaceTime HD Camera"
        let Some(rest) = line.rsplit_once("] [").map(|(_, r)| r) else { continue };
        let Some((idx, name)) = rest.split_once("] ") else { continue };
        if idx.chars().all(|c| c.is_ascii_digit()) {
            let to = if audio { &mut a } else { &mut v };
            to.push((idx.to_string(), name.trim().to_string()));
        }
    }
    (v, a)
}

fn parse_dshow(text: &str) -> (Devices, Devices) {
    let (mut v, mut a) = (Vec::new(), Vec::new());
    for line in text.lines() {
        // `[dshow @ 0x…] "USB Camera" (video)`
        let Some((_, rest)) = line.split_once("] \"") else { continue };
        let Some((name, kind)) = rest.rsplit_once("\" (") else { continue };
        let dev = (name.to_string(), name.to_string());
        match kind.trim_end().trim_end_matches(')') {
            "audio" => a.push(dev),
            k if k.contains("video") => v.push(dev),
            _ => {}
        }
    }
    (v, a)
}

fn linux_devices() -> (Devices, Devices) {
    let mut v = Vec::new();
    for e in std::fs::read_dir("/sys/class/video4linux").into_iter().flatten().flatten() {
        // a camera's second node carries only metadata
        if std::fs::read_to_string(e.path().join("index")).is_ok_and(|i| i.trim() != "0") {
            continue;
        }
        let name = std::fs::read_to_string(e.path().join("name")).unwrap_or_default();
        v.push((format!("/dev/{}", e.file_name().to_string_lossy()), name.trim().to_string()));
    }
    v.sort();
    // a Wayland session only lets X11 capture see other X11 windows
    if std::env::var_os("DISPLAY").is_some() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        v.push((SCREEN.into(), "Screen".into()));
    }
    (v, vec![("default".into(), "Microphone".into())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_addresses() {
        let id = "Cam #2: 100% (\\\\?\\usb)";
        let u = capture_url(id, "none", "Cam");
        assert_eq!(capture_parts(&u), Some((id.into(), "none".into(), "Cam".into())));
    }

    #[test]
    fn device_lists() {
        let (v, a) = parse_dshow("[dshow @ 000001] \"USB Camera\" (video)\n[dshow @ 000001]   Alternative name \"@device_pnp_x\"\n[in#0 @ 01] \"Microphone (Realtek)\" (audio)\n");
        assert_eq!(v, vec![("USB Camera".to_string(), "USB Camera".to_string())]);
        assert_eq!(a, vec![("Microphone (Realtek)".to_string(), "Microphone (Realtek)".to_string())]);
        let (v, a) = parse_avfoundation("[AVFoundation indev @ 0x1] AVFoundation video devices:\n[AVFoundation indev @ 0x1] [0] FaceTime HD Camera\n[AVFoundation indev @ 0x1] AVFoundation audio devices:\n[AVFoundation indev @ 0x1] [0] Built-in\n");
        assert_eq!((v.len(), a.len()), (1, 1));
    }
}
