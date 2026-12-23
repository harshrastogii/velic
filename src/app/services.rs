//! Things that talk to other programs or the network: scrobbling, cover art
//! lookups, the system log and the log file.

use super::*;

/// JSON string escaping.
pub fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

impl VelicApp {
    fn scrobble_endpoint(&self) -> Option<(String, String)> {
        // the access token; older setups typed it into the username field
        let token = self.ui.settings.user_text("privacy.lastfm_token").or_else(|| self.ui.settings.user_text("privacy.lastfm_user"))?;
        let url = self.ui.settings.user_text("privacy.lastfm_url").unwrap_or_else(|| "https://api.listenbrainz.org/1/submit-listens".into());
        Some((url, token))
    }

    fn post_listen(&self, kind: &str, item: &media::MediaItem) {
        let Some((url, token)) = self.scrobble_endpoint() else { return };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let artist = if item.artist.is_empty() { "Unknown artist" } else { &item.artist };
        let mut meta = format!("{{\"artist_name\":{},\"track_name\":{}", json_str(artist), json_str(&item.title));
        if !item.album.is_empty() {
            meta.push_str(&format!(",\"release_name\":{}", json_str(&item.album)));
        }
        meta.push('}');
        let listen = if kind == "single" { format!("{{\"listened_at\":{now},\"track_metadata\":{meta}}}") } else { format!("{{\"track_metadata\":{meta}}}") };
        let body = format!("{{\"listen_type\":\"{kind}\",\"payload\":[{listen}]}}");
        std::thread::spawn(move || {
            let _ = media::curl()
                .args(["-s", "-m", "10", "-X", "POST", "-H", "Content-Type: application/json", "-H"])
                .arg(format!("Authorization: Token {token}"))
                .arg("--data-binary")
                .arg(body)
                .arg(url)
                .output();
        });
    }

    /// "Now playing" for the scrobbling service.
    pub(super) fn scrobble_now_playing(&mut self, item: &media::MediaItem) {
        if item.kind == MediaKind::Audio {
            self.post_listen("playing_now", item);
        }
    }

    /// A finished listen (sent when a track ends after being half played).
    pub(super) fn scrobble_done(&mut self) {
        if !self.ui.settings.flag("privacy.lastfm") {
            return;
        }
        if let Some(item) = self.current.and_then(|i| self.playlist.get(i)).cloned() {
            if item.kind == MediaKind::Audio {
                self.post_listen("single", &item);
            }
        }
    }
}

/// Looks up cover art online (MusicBrainz → Cover Art Archive) and caches it.
fn fetch_cover_online(artist: &str, title: &str, album: &str) -> Option<PathBuf> {
    let cache = dirs_cache()?.join("covers");
    let _ = std::fs::create_dir_all(&cache);
    let key = format!("{:x}", {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (artist, title, album).hash(&mut h);
        h.finish()
    });
    let file = cache.join(format!("{key}.jpg"));
    if file.is_file() {
        return Some(file);
    }
    let enc = |s: &str| -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect() };
    let query = if album.is_empty() { format!("artist:\"{artist}\" AND recording:\"{title}\"") } else { format!("artist:\"{artist}\" AND release:\"{album}\"") };
    let kind = if album.is_empty() { "recording" } else { "release" };
    let url = format!("https://musicbrainz.org/ws/2/{kind}/?query={}&fmt=json&limit=1", enc(&query));
    let out = media::curl().args(["-s", "-m", "10", "-A", concat!("Velic/", env!("CARGO_PKG_VERSION"), " (media player)"), &url]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let marker = if album.is_empty() { "\"releases\":[{\"id\":\"" } else { "\"releases\":[{\"id\":\"" };
    let id: String = text.split(marker).nth(1)?.chars().take_while(|c| *c != '"').collect();
    if id.len() < 30 {
        return None;
    }
    let st = media::curl().args(["-s", "-L", "-f", "-m", "15", "-o"]).arg(&file).arg(format!("https://coverartarchive.org/release/{id}/front-250")).status().ok()?;
    (st.success() && file.is_file()).then_some(file)
}

pub fn dirs_cache() -> Option<PathBuf> {
    crate::platform::cache_dir()
}

impl VelicApp {
    /// Cover art for a song: inside the file, a cover image in its folder,
    /// or (when allowed) from the internet.
    pub(super) fn start_cover(&mut self, item: &media::MediaItem) {
        if self.ui.cover.as_ref().is_some_and(|(p, _)| *p == item.path) || media::is_url(&item.path) {
            return;
        }
        let online = self.ui.settings.flag("privacy.fetch") || self.ui.settings.index("library.fetch") == 1;
        let (path, artist, title, album) = (item.path.clone(), item.artist.clone(), item.title.clone(), item.album.clone());
        let slot = Arc::new(Mutex::new(None));
        let s2 = slot.clone();
        let shown = self.ui.now.cover.clone();
        std::thread::spawn(move || {
            let mut pic = media::decode_picture(&path, 600);
            if pic.is_none() {
                if let Some(dir) = path.parent() {
                    for name in ["cover.jpg", "cover.png", "folder.jpg", "folder.png", "front.jpg", "Cover.jpg", "Folder.jpg", "AlbumArt.jpg"] {
                        let f = dir.join(name);
                        if f.is_file() {
                            pic = media::decode_picture(&f, 600);
                            if pic.is_some() {
                                break;
                            }
                        }
                    }
                }
            }
            if pic.is_none() && online && !artist.is_empty() {
                if let Some(f) = fetch_cover_online(&artist, &title, &album) {
                    pic = media::decode_picture(&f, 600);
                }
            }
            if let Some(p) = &pic {
                super::nowplaying::save_cover(&shown, &path, p);
            }
            if let Ok(mut g) = s2.lock() {
                *g = Some(pic);
            }
        });
        self.ui.cover_job = Some((item.path.clone(), slot));
    }

    pub(super) fn cover_tick(&mut self, ctx: &egui::Context) {
        let Some((p, slot)) = &self.ui.cover_job else { return };
        let done = slot.lock().ok().and_then(|mut g| g.take());
        match done {
            Some(pic) => {
                let tex = pic.map(|(w, h, rgba)| ctx.load_texture("cover-art", egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba), egui::TextureOptions::LINEAR));
                self.ui.cover = Some((p.clone(), tex));
                self.ui.cover_job = None;
            }
            None => ctx.request_repaint_after(Duration::from_millis(200)),
        }
    }
}
