//! Subtitle search on OpenSubtitles.com (their REST API, version 1).
//!
//! Velic has one key of its own, put in when it is built (see build.rs); a
//! build without one doesn't offer the search. Searching needs no account.
//! Downloads without one are limited to a few a day, more with a free account:
//! people sign in with their own. The password goes to OpenSubtitles once and
//! is never kept; the sign-in it gives back lasts a day.

use serde_json::Value;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const SITE: &str = "https://www.opensubtitles.com";
const HOST: &str = "https://api.opensubtitles.com";
/// The hosts a sign-in may move the later requests to.
const HOSTS: [&str; 2] = ["api.opensubtitles.com", "vip-api.opensubtitles.com"];
const AGENT: &str = concat!("Velic v", env!("CARGO_PKG_VERSION"));

/// Languages with many subtitles, and their codes in the API.
pub const LANGUAGES: [(&str, &str); 34] = [
    ("English", "en"),
    ("Spanish", "es"),
    ("French", "fr"),
    ("German", "de"),
    ("Italian", "it"),
    ("Portuguese", "pt-pt"),
    ("Portuguese (Brazil)", "pt-br"),
    ("Russian", "ru"),
    ("Chinese (simplified)", "zh-cn"),
    ("Chinese (traditional)", "zh-tw"),
    ("Japanese", "ja"),
    ("Korean", "ko"),
    ("Arabic", "ar"),
    ("Bulgarian", "bg"),
    ("Croatian", "hr"),
    ("Czech", "cs"),
    ("Danish", "da"),
    ("Dutch", "nl"),
    ("Finnish", "fi"),
    ("Greek", "el"),
    ("Hebrew", "he"),
    ("Hindi", "hi"),
    ("Hungarian", "hu"),
    ("Indonesian", "id"),
    ("Norwegian", "no"),
    ("Persian", "fa"),
    ("Polish", "pl"),
    ("Romanian", "ro"),
    ("Serbian", "sr"),
    ("Swedish", "sv"),
    ("Thai", "th"),
    ("Turkish", "tr"),
    ("Ukrainian", "uk"),
    ("Vietnamese", "vi"),
];

/// The place in LANGUAGES of a system language like "pt_BR" or "zh-Hant-TW".
pub fn language_index(locale: &str) -> usize {
    let l = locale.to_lowercase().replace('_', "-");
    let code = match l.split('-').next().unwrap_or("") {
        "zh" if ["hant", "-tw", "-hk", "-mo"].iter().any(|x| l.contains(x)) => "zh-tw",
        "zh" => "zh-cn",
        "pt" if l.contains("-br") => "pt-br",
        "pt" => "pt-pt",
        "nb" | "nn" => "no",
        c => c,
    };
    LANGUAGES.iter().position(|(_, c)| *c == code).unwrap_or(0)
}

/// Where to ask, and with which key.
#[derive(Clone)]
pub struct Api {
    base: String,
    key: String,
    /// a stand-in server on this computer, for tests
    local: bool,
}

/// None when this copy was built without a key.
pub fn api() -> Option<Api> {
    let set = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let key = set("VELIC_OPENSUBTITLES_KEY").or_else(|| option_env!("OPENSUBTITLES_KEY").map(String::from)).filter(|k| !k.is_empty())?;
    let local = set("VELIC_OPENSUBTITLES_URL").filter(|u| u.starts_with("http://127.0.0.1:"));
    Some(Api { local: local.is_some(), base: local.unwrap_or_else(|| HOST.into()), key })
}

/// A sign-in. Its token stands for the person for a day.
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub user: String,
    pub a_day: u64,
    token: String,
    host: String,
    until: u64,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Account {
    /// One line for the settings folder.
    pub fn to_line(&self) -> String {
        [self.user.as_str(), &self.a_day.to_string(), &self.token, &self.host, &self.until.to_string()].join("\t")
    }

    /// None when it has run out.
    pub fn from_line(line: &str) -> Option<Self> {
        let f: Vec<&str> = line.trim_end().split('\t').collect();
        let [user, a_day, token, host, until] = f[..] else { return None };
        let a = Account { user: user.into(), a_day: a_day.parse().ok()?, token: token.into(), host: host.into(), until: until.parse().ok()? };
        (a.until > now() && HOSTS.contains(&host) && !token.is_empty()).then_some(a)
    }
}

/// One subtitle file that can be downloaded.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Hit {
    pub file: u64,
    pub name: String,
    pub language: String,
    pub downloads: u64,
    /// made for exactly this video file
    pub exact: bool,
    pub hearing: bool,
    pub ai: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub hits: Vec<Hit>,
    pub page: u64,
    pub pages: u64,
}

/// Why something didn't work, in words for the person.
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    Said(&'static str),
    /// signing in (again) would help
    SignIn(&'static str),
}

const OFFLINE: Fail = Fail::Said("OpenSubtitles can't be reached. Check your internet connection.");
const BUSY: Fail = Fail::Said("OpenSubtitles is busy. Try again in a moment.");
const TROUBLE: Fail = Fail::Said("OpenSubtitles had a problem. Try again later.");
const REFUSED: Fail = Fail::Said("OpenSubtitles didn't accept this copy of Velic. An update may fix it.");
const BAD_LOGIN: Fail = Fail::Said("The username or password isn't right.");
const USED_UP: Fail = Fail::Said("You've used all of today's downloads. There will be more after midnight UTC.");
const NEEDS_LOGIN: Fail = Fail::SignIn("You've used today's downloads without an account. Sign in for more.");
const RAN_OUT: Fail = Fail::SignIn("Your sign-in has run out. Sign in again.");
const BROKEN: Fail = Fail::Said("The subtitle file couldn't be downloaded.");

/// A value in curl's config format. The key, the sign-in and the password go
/// to curl this way: anything on a command line can be seen by other programs.
fn quoted(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' | '\r' => {}
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn run_curl(config: &str, args: &[&str]) -> Option<Vec<u8>> {
    let mut child = crate::media::curl()
        .args(["-s", "--connect-timeout", "10", "-m", "30", "-K", "-"])
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    child.stdin.take()?.write_all(config.as_bytes()).ok()?;
    let out = child.wait_with_output().ok()?;
    out.status.success().then_some(out.stdout)
}

impl Api {
    fn send(&self, method: &str, path: &str, who: Option<&Account>, body: Option<&Value>) -> Result<(u16, Value), Fail> {
        let base = match who {
            Some(a) if !self.local => format!("https://{}", a.host),
            _ => self.base.clone(),
        };
        let mut c = format!("url = {}\nuser-agent = {}\n", quoted(&format!("{base}/api/v1{path}")), quoted(AGENT));
        for h in ["Accept: */*", "Content-Type: application/json"] {
            c += &format!("header = {}\n", quoted(h));
        }
        c += &format!("header = {}\n", quoted(&format!("Api-Key: {}", self.key)));
        if let Some(a) = who {
            c += &format!("header = {}\n", quoted(&format!("Authorization: Bearer {}", a.token)));
        }
        match body {
            Some(b) => c += &format!("data-raw = {}\n", quoted(&b.to_string())),
            None if method != "GET" => c += &format!("request = {}\n", quoted(method)),
            // searches are sent on to their tidied-up address
            None => c += "location\nmax-redirs = 3\n",
        }
        let secure = if self.local { "=http" } else { "=https" };
        // too many at once, or trouble there: once more after a second. A
        // download isn't asked for twice, since each one counts.
        for turn in 0..2 {
            let out = run_curl(&c, &["--proto", secure, "--proto-redir", secure, "-w", "\n%{http_code}"]).ok_or(OFFLINE)?;
            let text = String::from_utf8_lossy(&out);
            let (json, code) = text.rsplit_once('\n').ok_or(TROUBLE)?;
            let code: u16 = code.trim().parse().unwrap_or(0);
            if turn == 0 && (code == 429 || (code >= 500 && body.is_none())) {
                std::thread::sleep(Duration::from_millis(1100));
                continue;
            }
            return Ok((code, serde_json::from_str(json).unwrap_or(Value::Null)));
        }
        Err(BUSY)
    }

    /// Subtitles for these words; `file` is the video they are for.
    pub fn search(&self, words: &str, language: &str, file: Option<&Path>, page: u64) -> Result<Page, Fail> {
        let hash = file.and_then(movie_hash);
        let (code, v) = self.send("GET", &search_path(words, language, hash.as_deref(), page), None, None)?;
        match code {
            200 => Ok(read_page(&v)),
            _ => Err(problem(code)),
        }
    }

    pub fn sign_in(&self, user: &str, password: &str) -> Result<Account, Fail> {
        let (code, v) = self.send("POST", "/login", None, Some(&serde_json::json!({ "username": user, "password": password })))?;
        if code == 401 || code == 400 {
            return Err(BAD_LOGIN);
        }
        let token = v["token"].as_str().filter(|t| code == 200 && !t.is_empty() && t.chars().all(|c| c.is_ascii_graphic())).ok_or_else(|| problem(code))?;
        let host = v["base_url"].as_str().filter(|h| HOSTS.contains(h)).unwrap_or(HOSTS[0]);
        Ok(Account {
            user: user.replace(['\t', '\n', '\r'], " "),
            a_day: v["user"]["allowed_downloads"].as_u64().unwrap_or(0),
            token: token.into(),
            host: host.into(),
            // a little before the day is over
            until: now() + 23 * 3600,
        })
    }

    pub fn sign_out(&self, who: &Account) {
        let _ = self.send("DELETE", "/logout", Some(who), None);
    }

    /// The text of a subtitle file (.srt, always UTF-8).
    pub fn download(&self, file: u64, who: Option<&Account>) -> Result<Vec<u8>, Fail> {
        let (code, v) = self.send("POST", "/download", who, Some(&serde_json::json!({ "file_id": file })))?;
        let said = v["message"].as_str().unwrap_or("").to_lowercase();
        let link = match (code, v["link"].as_str()) {
            (200, Some(l)) => l.replace(' ', "%20"),
            _ if who.is_some() && (code == 401 || said.contains("invalid token") || (code == 500 && said.contains("invalid"))) => return Err(RAN_OUT),
            _ if v["remaining"].as_i64().is_some_and(|n| n <= 0) || v["reset_time"].is_string() => return Err(if who.is_some() { USED_UP } else { NEEDS_LOGIN }),
            (401, _) => return Err(NEEDS_LOGIN),
            (406, _) => return Err(BROKEN),
            _ => return Err(problem(code)),
        };
        let secure = if self.local { "=http" } else { "=https" };
        let c = format!("url = {}\nuser-agent = {}\n", quoted(&link), quoted(AGENT));
        for turn in 0..2 {
            let got = run_curl(&c, &["-f", "-L", "--max-redirs", "3", "--max-filesize", "20000000", "--proto", secure, "--proto-redir", secure]);
            // a page instead of the file means something went wrong there
            if let Some(t) = got.filter(|t| t.iter().any(|b| !b.is_ascii_whitespace()) && !looks_like_a_page(t)) {
                return Ok(t);
            }
            if turn == 0 {
                std::thread::sleep(Duration::from_secs(1));
            }
        }
        Err(BROKEN)
    }
}

fn problem(code: u16) -> Fail {
    match code {
        429 => BUSY,
        401 | 403 => REFUSED,
        _ => TROUBLE,
    }
}

fn looks_like_a_page(t: &[u8]) -> bool {
    let start = String::from_utf8_lossy(&t[..t.len().min(200)]).trim_start_matches('\u{feff}').trim_start().to_lowercase();
    start.starts_with("<!doctype") || start.starts_with("<html")
}

/// In the order and spelling the API answers directly: names sorted, lower
/// case, "+" for a space, nothing that is the default.
fn search_path(words: &str, language: &str, hash: Option<&str>, page: u64) -> String {
    let enc: String = words
        .to_lowercase()
        .split_whitespace()
        .map(|w| w.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02x}") }).collect::<String>())
        .collect::<Vec<_>>()
        .join("+");
    let mut p = format!("/subtitles?languages={language}");
    if let Some(h) = hash {
        p += &format!("&moviehash={h}");
    }
    if page > 1 {
        p += &format!("&page={page}");
    }
    if !enc.is_empty() {
        p += &format!("&query={enc}");
    }
    p
}

fn read_page(v: &Value) -> Page {
    let mut hits = Vec::new();
    for a in v["data"].as_array().into_iter().flatten().map(|d| &d["attributes"]) {
        let files = a["files"].as_array().map(Vec::as_slice).unwrap_or_default();
        for (i, f) in files.iter().enumerate() {
            let Some(id) = f["file_id"].as_u64() else { continue };
            let text = |v: &Value| v.as_str().map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|s| !s.is_empty());
            let mut name = text(&a["release"]).or_else(|| text(&f["file_name"])).or_else(|| text(&a["feature_details"]["movie_name"])).unwrap_or_else(|| format!("{id}"));
            if files.len() > 1 {
                name += &format!(" (CD {})", f["cd_number"].as_u64().unwrap_or(i as u64 + 1));
            }
            hits.push(Hit {
                file: id,
                name,
                language: a["language"].as_str().unwrap_or("").to_lowercase(),
                downloads: a["download_count"].as_u64().unwrap_or(0),
                exact: a["moviehash_match"].as_bool().unwrap_or(false),
                hearing: a["hearing_impaired"].as_bool().unwrap_or(false),
                ai: a["ai_translated"].as_bool().unwrap_or(false) || a["machine_translated"].as_bool().unwrap_or(false),
            });
        }
    }
    Page { hits, page: v["page"].as_u64().unwrap_or(1), pages: v["total_pages"].as_u64().unwrap_or(1) }
}

/// OpenSubtitles' fingerprint of a video: its size plus the first and last
/// 64 KB added up as little-endian numbers.
pub fn movie_hash(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let size = f.metadata().ok().filter(|m| m.is_file())?.len();
    if !(131_073..9_000_000_000).contains(&size) {
        return None;
    }
    let mut sum = size;
    let mut buf = vec![0u8; 65536];
    for at in [0, size - 65536] {
        f.seek(SeekFrom::Start(at)).ok()?;
        f.read_exact(&mut buf).ok()?;
        for n in buf.chunks_exact(8) {
            sum = sum.wrapping_add(u64::from_le_bytes(n.try_into().ok()?));
        }
    }
    Some(format!("{sum:016x}"))
}

/// What to search for, from a file name: "The.Film.2010.1080p.BluRay.x264-GRP"
/// is "The Film 2010".
pub fn words_of(stem: &str) -> String {
    const STOP: [&str; 22] = [
        "bluray", "blu-ray", "bdrip", "brrip", "dvdrip", "webrip", "web-dl", "webdl", "web-rip", "hdtv", "hdrip", "remux", "x264", "x265", "h264", "h265", "hevc", "xvid", "divx", "uhd", "hdr10", "10bit",
    ];
    let mut s = stem.trim();
    // "[Group] Title"
    if let Some(rest) = s.strip_prefix('[').and_then(|r| r.split_once(']')).map(|(_, r)| r.trim()).filter(|r| !r.is_empty()) {
        s = rest;
    }
    let flat = s.replace(['_', '.', '(', ')', '[', ']', '{', '}'], " ");
    let is_tag = |w: &str| {
        let w = w.to_lowercase();
        let lines = w.strip_suffix(['p', 'i']).is_some_and(|n| (3..=4).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit()));
        lines || STOP.iter().any(|t| w == *t || w.strip_prefix(t).is_some_and(|r| r.starts_with('-')))
    };
    let words: Vec<&str> = flat.split_whitespace().enumerate().take_while(|(i, w)| *i == 0 || !is_tag(w)).map(|(_, w)| w).collect();
    words.join(" ").trim_end_matches(['-', ' ']).to_string()
}

/// Puts a subtitle next to its video as "Film.en.srt", where every player
/// finds it, or in Velic's own folder when that place can't be written to.
/// Never replaces a file.
pub fn save(text: &[u8], video: &Path, language: &str, own: Option<PathBuf>) -> Option<PathBuf> {
    let stem = if crate::media::is_url(video) { "stream".into() } else { video.file_stem()?.to_string_lossy().to_string() };
    let lang: String = language.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    let beside = video.parent().filter(|_| !crate::media::is_url(video)).map(Path::to_path_buf);
    for dir in [beside, own].into_iter().flatten() {
        for n in 1..100 {
            let name = if n == 1 { format!("{stem}.{lang}.srt") } else { format!("{stem}.{lang}.{n}.srt") };
            let to = dir.join(name);
            let made = std::fs::create_dir_all(&dir).and_then(|_| std::fs::OpenOptions::new().write(true).create_new(true).open(&to));
            match made {
                Ok(mut f) => {
                    if f.write_all(text).is_ok() {
                        return Some(to);
                    }
                    drop(f);
                    let _ = std::fs::remove_file(&to);
                    break;
                }
                // the same subtitle from an earlier time
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    if std::fs::read(&to).is_ok_and(|old| old == text) {
                        return Some(to);
                    }
                }
                Err(_) => break,
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::sync::mpsc;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("velic-os-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn words_leave_the_release_out() {
        assert_eq!(words_of("The.Film.2010.1080p.BluRay.x264-GRP"), "The Film 2010");
        assert_eq!(words_of("Some_Show.S01E02.WEB-DL.H.264"), "Some Show S01E02");
        assert_eq!(words_of("[Group] A Title - 03 [720p]"), "A Title - 03");
        assert_eq!(words_of("Holiday"), "Holiday");
        assert_eq!(words_of("1080p"), "1080p");
        assert_eq!(words_of("Film.2020.x265-ABC"), "Film 2020");
    }

    #[test]
    fn hash_adds_size_and_both_ends() {
        let d = folder("hash");
        let f = d.join("a.bin");
        let mut data = vec![0u8; 200_000];
        data[0] = 1;
        data[199_999] = 1; // the top byte of the last number
        std::fs::write(&f, &data).unwrap();
        assert_eq!(movie_hash(&f).unwrap(), format!("{:016x}", 200_000u64 + 1 + (1u64 << 56)));
        std::fs::write(&f, vec![0u8; 131_072]).unwrap();
        assert_eq!(movie_hash(&f), None);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn languages_from_the_system() {
        let l = |s| LANGUAGES[language_index(s)].1;
        assert_eq!([l("en-AU"), l("pt_BR"), l("pt-PT"), l("zh-Hant-TW"), l("zh-Hans-CN"), l("nb-NO"), l("xx"), l("")], ["en", "pt-br", "pt-pt", "zh-tw", "zh-cn", "no", "en", "en"]);
    }

    #[test]
    fn saving_never_replaces() {
        let d = folder("save");
        let v = d.join("Film.mkv");
        let a = save(b"one", &v, "en", None).unwrap();
        assert_eq!(a, d.join("Film.en.srt"));
        assert_eq!(save(b"one", &v, "en", None).unwrap(), a);
        assert_eq!(save(b"two", &v, "en", None).unwrap(), d.join("Film.en.2.srt"));
        assert_eq!(std::fs::read(&a).unwrap(), b"one");
        let own = d.join("own");
        assert_eq!(save(b"x", Path::new("https://a.b/c.m3u8"), "en", Some(own.clone())).unwrap(), own.join("stream.en.srt"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_sign_in_is_kept_until_it_runs_out() {
        let mut a = Account { user: "me".into(), a_day: 20, token: "t".into(), host: HOSTS[0].into(), until: now() + 60 };
        assert_eq!(Account::from_line(&a.to_line()), Some(a.clone()));
        a.until = now() - 1;
        assert_eq!(Account::from_line(&a.to_line()), None);
        a.until = now() + 60;
        a.host = "evil.example".into();
        assert_eq!(Account::from_line(&a.to_line()), None);
    }

    /// A stand-in server that gives these answers in turn and tells what it
    /// was asked. PORT in an answer is its own port.
    fn server(answers: Vec<(&'static str, String)>) -> (Api, mpsc::Receiver<String>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for (head, body) in answers {
                let (mut s, _) = l.accept().unwrap();
                let mut r = BufReader::new(s.try_clone().unwrap());
                let (mut asked, mut len) = (String::new(), 0usize);
                loop {
                    let mut line = String::new();
                    r.read_line(&mut line).unwrap();
                    if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                        len = n.trim().parse().unwrap();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                    asked += &line;
                }
                let mut b = vec![0; len];
                r.read_exact(&mut b).unwrap();
                asked += &String::from_utf8_lossy(&b);
                let (head, body) = (head.replace("PORT", &port.to_string()), body.replace("PORT", &port.to_string()));
                write!(s, "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
                let _ = tx.send(asked);
            }
        });
        (Api { base: format!("http://127.0.0.1:{port}"), key: "KEY".into(), local: true }, rx)
    }

    #[test]
    fn searches_and_follows_the_redirect() {
        let page = r#"{"total_pages":3,"page":1,"data":[
            {"attributes":{"language":"en","download_count":1200,"moviehash_match":true,"hearing_impaired":true,"release":" The  Film ","files":[{"file_id":7,"file_name":"a.srt"}]}},
            {"attributes":{"language":"en","ai_translated":true,"release":"","files":[{"file_id":8,"file_name":"b.srt"},{"file_id":9,"cd_number":2,"file_name":"c.srt"}]}},
            {"attributes":{"files":[]}}]}"#;
        let (api, asked) = server(vec![("301 Moved\r\nLocation: /api/v1/subtitles?x=1", String::new()), ("200 OK", page.into())]);
        let p = api.search("The Film: \u{e9}", "en", None, 1).unwrap();
        assert_eq!(p.hits.iter().map(|h| (h.file, h.name.as_str())).collect::<Vec<_>>(), [(7, "The Film"), (8, "b.srt (CD 1)"), (9, "c.srt (CD 2)")]);
        assert!(p.hits[0].exact && p.hits[0].hearing && !p.hits[0].ai && p.hits[1].ai && p.pages == 3);
        let first = asked.recv().unwrap();
        assert!(first.starts_with("GET /api/v1/subtitles?languages=en&query=the+film%3a+%c3%a9 "), "{first}");
        assert!(first.contains("Api-Key: KEY") && first.contains(&format!("User-Agent: {AGENT}")), "{first}");
    }

    #[test]
    fn tries_again_when_it_is_busy() {
        let (api, _asked) = server(vec![("429 Too Many", "{}".into()), ("200 OK", r#"{"data":[]}"#.into())]);
        assert!(api.search("x", "en", None, 1).unwrap().hits.is_empty());
    }

    #[test]
    fn signs_in_and_downloads() {
        let (api, asked) = server(vec![
            ("200 OK", r#"{"user":{"allowed_downloads":20},"base_url":"evil.example","token":"TOK","status":200}"#.into()),
            ("200 OK", r#"{"link":"http://127.0.0.1:PORT/a file.srt","remaining":19}"#.into()),
            ("200 OK", "1\n00:00:01,000 --> 00:00:02,000\nHi\n".into()),
        ]);
        let odd = "p\"a\\s$ s'\u{fc}@";
        let a = api.sign_in("me", odd).unwrap();
        assert_eq!((a.host.as_str(), a.a_day), (HOSTS[0], 20));
        let login = asked.recv().unwrap();
        let sent: Value = serde_json::from_str(login.rsplit("\r\n").next().unwrap()).unwrap();
        assert_eq!((sent["username"].as_str(), sent["password"].as_str()), (Some("me"), Some(odd)));
        assert!(api.download(7, Some(&a)).unwrap().ends_with(b"Hi\n"));
        let ask = asked.recv().unwrap();
        assert!(ask.starts_with("POST /api/v1/download ") && ask.contains("Authorization: Bearer TOK") && ask.ends_with(r#"{"file_id":7}"#), "{ask}");
        // the key and the sign-in stay with the API
        let file = asked.recv().unwrap();
        assert!(file.starts_with("GET /a%20file.srt ") && !file.contains("KEY") && !file.contains("TOK"), "{file}");
    }

    #[test]
    fn says_what_went_wrong() {
        let who = Account { user: "me".into(), a_day: 20, token: "T".into(), host: HOSTS[0].into(), until: now() + 60 };
        let quota = r#"{"requests":21,"remaining":-1,"message":"You have downloaded your allowed 20 subtitles","reset_time":"23 hours"}"#;
        let one = |head, body: &str, who: Option<&Account>| server(vec![(head, body.to_string())]).0.download(1, who).unwrap_err();
        assert_eq!(one("406 No", quota, None), NEEDS_LOGIN);
        assert_eq!(one("406 No", quota, Some(&who)), USED_UP);
        assert_eq!(one("406 No", r#"{"message":"invalid token"}"#, Some(&who)), RAN_OUT);
        assert_eq!(one("406 No", r#"{"message":"Invalid file_id","status":406}"#, None), BROKEN);
        assert_eq!(server(vec![("401 No", "{}".into())]).0.sign_in("a", "b").unwrap_err(), BAD_LOGIN);
        assert_eq!(server(vec![("403 No", "{}".into())]).0.search("a", "en", None, 1).unwrap_err(), REFUSED);
        let gone = Api { base: "http://127.0.0.1:1".into(), key: "K".into(), local: true };
        assert_eq!(gone.search("a", "en", None, 1).unwrap_err(), OFFLINE);
        assert!(looks_like_a_page(b"\n<!DOCTYPE html>") && !looks_like_a_page(b"1\n00:00"));
    }
}
