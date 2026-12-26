//! Playing from web pages (YouTube, Vimeo and some thousand others) through
//! yt-dlp, which finds the video behind a page's address. Velic uses the copy
//! on the computer, or fetches the official one when asked to.

use super::*;
use crate::design::{self as d, *};
use crate::update::{Download, UpdateFile};
use std::path::Path;

/// What is behind a web page.
#[derive(Clone, Default)]
pub struct Found {
    pub video: PathBuf,
    /// sites keep the good pictures apart from the sound
    pub audio: Option<PathBuf>,
    pub title: String,
    pub agent: String,
    pub referer: String,
}

/// What looking at an address in the background came to.
#[derive(Default)]
pub struct Opened {
    /// the chosen quality of a stream, and a note about it
    pub variant: Option<(PathBuf, String)>,
    pub streams: Option<media::Streams>,
    pub found: Option<Found>,
    /// a page yt-dlp may know what to do with, but it isn't here
    pub needs_tool: bool,
}

/// The card that offers to fetch yt-dlp.
pub struct Offer {
    page: PathBuf,
    size: Arc<Mutex<Option<Result<UpdateFile, String>>>>,
    loading: Option<Download>,
}

fn own_copy() -> Option<PathBuf> {
    crate::platform::data_dir().map(|d| d.join("bin").join(format!("yt-dlp{}", std::env::consts::EXE_SUFFIX)))
}

fn tool() -> Option<PathBuf> {
    media::find_tool("yt-dlp").or_else(|| own_copy().filter(|p| p.is_file()))
}

/// Sites whose pages are never media themselves: no need to look first.
fn known_site(url: &str) -> bool {
    let host = url.split("://").nth(1).unwrap_or("").split(['/', '?']).next().unwrap_or("").to_lowercase();
    ["youtube.com", "youtu.be", "vimeo.com", "twitch.tv", "dailymotion.com", "soundcloud.com"].iter().any(|s| host == *s || host.ends_with(&format!(".{s}")))
}

/// Looks at `path` (on a background thread).
pub fn look(path: &Path, limit: u32) -> Opened {
    let url = path.to_string_lossy().to_string();
    let web = url.starts_with("http://") || url.starts_with("https://");
    let mut o = Opened::default();
    if !(web && known_site(&url)) {
        o.variant = super::engine::pick_hls_variant(path, limit);
        o.streams = media::probe_streams(o.variant.as_ref().map_or(path, |(v, _)| v));
    }
    let nothing = o.streams.as_ref().is_none_or(|s| s.audio.is_empty() && s.video.is_empty());
    if !(web && nothing) {
        return o;
    }
    let Some(tool) = tool() else {
        o.needs_tool = true;
        return o;
    };
    if let Some(f) = ask(&tool, &url, limit) {
        o.streams = media::probe_streams(&f.video);
        if let (Some(a), Some(st)) = (&f.audio, &mut o.streams) {
            if let Some(sound) = media::probe_streams(a) {
                st.audio = sound.audio;
            }
        }
        o.found = Some(f);
    }
    keep_fresh(&tool);
    o
}

fn ask(tool: &Path, url: &str, limit: u32) -> Option<Found> {
    let height = if limit == u32::MAX { 2160 } else { limit };
    let out = crate::platform::command(tool)
        .args(["-J", "--no-warnings", "--no-playlist", "--playlist-items", "1", "-f", "bv*+ba/b"])
        // no codec newer than VP9: graphics hardware may not know it
        .args(["-S", &format!("res:{height},fps,vcodec:vp9"), "--", url])
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    read_answer(&out.stdout)
}

fn read_answer(json: &[u8]) -> Option<Found> {
    let mut v: serde_json::Value = serde_json::from_slice(json).ok()?;
    if let Some(first) = v.get_mut("entries").and_then(|e| e.get_mut(0)) {
        v = first.take();
    }
    // only addresses: an answer must not make Velic open a local file
    let url = |f: &serde_json::Value| f["url"].as_str().filter(|u| u.starts_with("http://") || u.starts_with("https://")).map(PathBuf::from);
    let none = |f: &serde_json::Value, k: &str| f[k].as_str() == Some("none");
    let (mut video, mut audio, mut from) = (None, None, &v);
    if let Some(parts) = v["requested_formats"].as_array() {
        for f in parts {
            if none(f, "vcodec") {
                audio = url(f);
            } else {
                video = url(f);
                from = f;
            }
        }
    }
    let video = video.or_else(|| url(&v)).or_else(|| audio.take())?;
    let head = |k: &str| from["http_headers"][k].as_str().unwrap_or("").replace(['\r', '\n'], "");
    Some(Found { video, audio, title: v["title"].as_str().unwrap_or("").to_string(), agent: head("User-Agent"), referer: head("Referer") })
}

/// Sites change; Velic's own copy updates itself every two weeks.
fn keep_fresh(used: &Path) {
    let Some(own) = own_copy().filter(|p| p == used) else { return };
    let old = std::fs::metadata(&own).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e.as_secs() > 14 * 86400);
    if old {
        if let Ok(f) = std::fs::File::options().append(true).open(&own) {
            let _ = f.set_modified(std::time::SystemTime::now());
        }
        let mut c = crate::platform::command(&own);
        c.arg("-U");
        media::spawn_detached(c);
    }
}

/// The newest official build for this computer, with its size and checksum.
fn newest() -> Result<UpdateFile, String> {
    let name = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", _) => "yt-dlp_macos",
        ("windows", _) => "yt-dlp.exe",
        (_, "aarch64") => "yt-dlp_linux_aarch64",
        _ => "yt-dlp_linux",
    };
    let raw = crate::update::fetch("https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest")?;
    let v: serde_json::Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let a = v["assets"].as_array().and_then(|l| l.iter().find(|a| a["name"] == name)).ok_or("yt-dlp has no build for this computer")?;
    let url = a["browser_download_url"].as_str().filter(|u| u.starts_with("https://github.com/yt-dlp/yt-dlp/")).ok_or("yt-dlp couldn't be found")?;
    let sha = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|d| d.len() == 64).ok_or("yt-dlp couldn't be checked")?;
    Ok(UpdateFile { url: url.into(), size: a["size"].as_u64().unwrap_or(0), sha256: sha.into() })
}

fn put_in_place(file: &Path) -> Result<(), String> {
    let to = own_copy().ok_or("There is no data folder")?;
    std::fs::create_dir_all(to.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    std::fs::copy(file, &to).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(file);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

impl VelicApp {
    pub(super) fn offer_web_tool(&mut self, page: PathBuf, ctx: &egui::Context) {
        let slot = Arc::new(Mutex::new(None));
        let (s2, c) = (slot.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = newest();
            if let Ok(mut g) = s2.lock() {
                *g = Some(r);
            }
            c.request_repaint();
        });
        self.ui.rt.web_offer = Some(Offer { page, size: slot, loading: None });
    }

    pub(super) fn draw_web_offer(&mut self, ctx: &egui::Context) {
        let up = self.bar_clearance().max(96.0);
        let Some(o) = &mut self.ui.rt.web_offer else { return };
        let done = o.loading.as_ref().and_then(|d| d.take());
        if let Some(r) = done {
            let page = o.page.clone();
            self.ui.rt.web_offer = None;
            match r.and_then(|f| put_in_place(&f)) {
                Ok(()) => {
                    if let Some(i) = self.playlist.iter().position(|it| it.path == page) {
                        self.play_index(i);
                    }
                }
                Err(e) => self.log(e),
            }
            return;
        }
        let known = o.size.lock().ok().and_then(|g| g.clone());
        let failed = matches!(known, Some(Err(_)));
        let button = match (&known, &o.loading) {
            (_, Some(d)) => format!("{:.0}%", d.progress() * 100.0),
            (Some(Ok(f)), _) => format!("{} \u{00b7} {:.0} MB", crate::i18n::tr("Get it"), f.size as f64 / 1e6),
            (Some(Err(_)), _) => crate::i18n::tr("Try again").to_string(),
            _ => "\u{2026}".into(),
        };
        let mut act = 0;
        egui::Area::new(egui::Id::new("web-offer")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -up)).order(egui::Order::Foreground).show(ctx, |ui| {
            let text = crate::i18n::trs(if failed { "yt-dlp couldn't be reached" } else { "Playing from web pages needs the free helper yt-dlp" });
            let tw = d::text_width(ui, &text, regular(14.0));
            let (rect, _) = ui.allocate_exact_size(vec2(tw + 200.0, 48.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(8), crate::design::alpha(crate::design::POPUP(), 240));
            p.text(pos2(rect.left() + 16.0, rect.center().y), Align2::LEFT_CENTER, &text, regular(14.0), FG_1());
            let go = Rect::from_min_size(pos2(rect.left() + tw + 30.0, rect.top() + 9.0), vec2(120.0, 30.0));
            let r = ui.interact(go, ui.id().with("web-go"), Sense::click());
            p.rect_filled(go, CornerRadius::same(6), if r.hovered() { accent_dim() } else { accent() });
            p.text(go.center(), Align2::CENTER_CENTER, &button, medium(14.0), Color32::BLACK);
            let x = Rect::from_center_size(pos2(rect.right() - 24.0, rect.center().y), vec2(28.0, 28.0));
            let rx = ui.interact(x, ui.id().with("web-x"), Sense::click());
            d::icon(ui, x, "close", 20.0, if rx.hovered() { FG_1() } else { FG_A2() });
            act = if r.clicked() { 1 } else if rx.clicked() { 2 } else { 0 };
        });
        match (act, known) {
            (1, Some(Ok(f))) if o.loading.is_none() => o.loading = Some(crate::update::download_to(&f, "yt-dlp", ctx.clone())),
            (1, Some(Err(_))) => {
                let page = o.page.clone();
                self.offer_web_tool(page, ctx);
            }
            (2, _) => self.ui.rt.web_offer = None,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers() {
        let j = br#"{"title":"T","requested_formats":[
            {"url":"https://a/v","vcodec":"vp9","http_headers":{"User-Agent":"UA"}},
            {"url":"https://a/s","vcodec":"none"}]}"#;
        let f = read_answer(j).unwrap();
        assert_eq!((f.video.to_str(), f.audio.as_deref().and_then(|p| p.to_str()), f.title.as_str(), f.agent.as_str()), (Some("https://a/v"), Some("https://a/s"), "T", "UA"));
        assert_eq!(read_answer(br#"{"url":"https://a/one","title":"x"}"#).unwrap().video, PathBuf::from("https://a/one"));
        assert_eq!(read_answer(br#"{"entries":[{"url":"https://a/e"}]}"#).unwrap().video, PathBuf::from("https://a/e"));
        assert!(read_answer(br#"{"url":"file:///etc/passwd"}"#).is_none());
        assert!(read_answer(b"").is_none());
    }

    #[test]
    fn sites() {
        assert!(known_site("https://www.youtube.com/watch?v=1") && known_site("https://youtu.be/x"));
        assert!(!known_site("https://notyoutube.com/x") && !known_site("https://example.com/youtube.com"));
    }
}
