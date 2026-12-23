//! In-app updates. `latest.json` on the newest GitHub release names one file
//! per kind of install with its SHA-256; `latest.json.sig` signs it. Nothing
//! is installed unless the signature and then the checksum are right.

use crate::platform::{self, command};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const RELEASES: &str = "https://github.com/harshrastogii/velic/releases/latest";
const MANIFEST: &str = "https://github.com/harshrastogii/velic/releases/latest/download/latest.json";
/// The matching private key is kept out of the repository.
const PUBLIC_KEY: [u8; 32] = [0x30, 0x55, 0x0a, 0xc9, 0x13, 0xa1, 0x2d, 0x8d, 0x82, 0xd2, 0x4d, 0x4c, 0xeb, 0xb3, 0x2f, 0x35, 0xaf, 0x0a, 0xde, 0xde, 0xba, 0xfd, 0xb8, 0x89, 0x27, 0x5c, 0xb0, 0x89, 0x53, 0x95, 0xd6, 0x22];

/// A newer version, ready to download.
#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub version: String,
    /// the first line of the release notes
    pub notes: String,
    /// None when this copy can't replace itself (then the page opens)
    pub file: Option<UpdateFile>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UpdateFile {
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

/// How this copy was installed, which decides how it updates.
#[derive(Clone, Debug, PartialEq)]
pub enum Install {
    MacApp(PathBuf),
    WindowsSetup,
    AppImage(PathBuf),
    Deb,
    Rpm,
    /// built from source, or somewhere it can't write
    Other,
}

pub fn install_kind() -> Install {
    let Ok(exe) = std::env::current_exe().and_then(std::fs::canonicalize) else { return Install::Other };
    let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    if platform::MAC {
        let app = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app"));
        return match app {
            // opened straight from the disk image or Downloads, macOS runs a
            // read-only copy: there is nothing to replace
            Some(a) if !a.starts_with("/Volumes") && !a.to_string_lossy().contains("/AppTranslocation/") && can_write(a.parent()) => Install::MacApp(a.to_path_buf()),
            _ => Install::Other,
        };
    }
    if platform::WINDOWS {
        return if dir.join("uninstall.exe").is_file() { Install::WindowsSetup } else { Install::Other };
    }
    if let Some(p) = std::env::var_os("APPIMAGE").map(PathBuf::from) {
        return if can_write(p.parent()) { Install::AppImage(p) } else { Install::Other };
    }
    match std::fs::read_to_string(dir.join("package-kind")).unwrap_or_default().trim() {
        "deb" => Install::Deb,
        "rpm" => Install::Rpm,
        _ => Install::Other,
    }
}

fn can_write(dir: Option<&Path>) -> bool {
    let Some(dir) = dir else { return false };
    let probe = dir.join(format!(".velic-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

impl Install {
    /// The key of this install's file in `latest.json`.
    fn target(&self) -> Option<String> {
        let kind = match self {
            Install::MacApp(_) => "macos",
            Install::WindowsSetup => "windows",
            Install::AppImage(_) => "linux-appimage",
            Install::Deb => "linux-deb",
            Install::Rpm => "linux-rpm",
            Install::Other => return None,
        };
        Some(format!("{kind}-{}", std::env::consts::ARCH))
    }
}

pub fn is_newer(a: &str, b: &str) -> bool {
    let parts = |s: &str| -> Vec<u32> { s.trim_start_matches('v').split('.').map(|x| x.parse().unwrap_or(0)).collect() };
    parts(a) > parts(b)
}

pub fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let out = crate::media::curl().args(["-s", "-S", "-f", "-L", "-m", "20", url]).output().map_err(|e| format!("curl: {e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Looks for a newer version: Ok(None) when this is the latest.
pub fn check() -> Result<Option<Update>, String> {
    // a test build can look somewhere else; the signature still has to match
    let url = std::env::var("VELIC_UPDATE_URL").unwrap_or_else(|_| MANIFEST.into());
    let json = fetch(&url)?;
    let sig = fetch(&format!("{url}.sig"))?;
    read_manifest(&json, &sig, &PUBLIC_KEY, install_kind().target().as_deref(), platform::VERSION)
}

fn read_manifest(json: &[u8], sig: &[u8], key: &[u8; 32], target: Option<&str>, current: &str) -> Result<Option<Update>, String> {
    let bad = || "The update information isn't signed correctly".to_string();
    let key = ed25519_dalek::VerifyingKey::from_bytes(key).map_err(|_| bad())?;
    let sig = ed25519_dalek::Signature::from_slice(sig).map_err(|_| bad())?;
    key.verify_strict(json, &sig).map_err(|_| bad())?;
    let v: serde_json::Value = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    let version = v["version"].as_str().ok_or("The update information has no version")?.to_string();
    if !is_newer(&version, current) {
        return Ok(None);
    }
    let file = target.and_then(|t| v["files"].get(t)).and_then(|f| {
        Some(UpdateFile { url: f["url"].as_str()?.into(), sha256: f["sha256"].as_str()?.to_lowercase(), size: f["size"].as_u64().unwrap_or(0) })
    });
    let notes = v["notes"].as_str().unwrap_or("").lines().next().unwrap_or("").to_string();
    Ok(Some(Update { version, notes, file }))
}

/// A download in the background.
#[derive(Clone)]
pub struct Download {
    pub total: u64,
    got: Arc<AtomicU64>,
    result: Arc<Mutex<Option<Result<PathBuf, String>>>>,
}

impl Download {
    pub fn progress(&self) -> f32 {
        if self.total == 0 { 0.0 } else { (self.got.load(Ordering::Relaxed) as f32 / self.total as f32).min(1.0) }
    }

    /// The checked file, once.
    pub fn take(&self) -> Option<Result<PathBuf, String>> {
        self.result.lock().ok().and_then(|mut g| g.take())
    }
}

pub fn download(f: &UpdateFile, ctx: egui::Context) -> Download {
    download_to(f, "update", ctx)
}

/// The same for another file, through a cache folder of its own.
pub fn download_to(f: &UpdateFile, folder: &'static str, ctx: egui::Context) -> Download {
    let d = Download { total: f.size, got: Default::default(), result: Default::default() };
    let (d2, f) = (d.clone(), f.clone());
    std::thread::spawn(move || {
        let r = fetch_file(&f, folder, &d2.got, &ctx);
        if let Ok(mut g) = d2.result.lock() {
            *g = Some(r);
        }
        ctx.request_repaint();
    });
    d
}

fn fetch_file(f: &UpdateFile, folder: &str, got: &AtomicU64, ctx: &egui::Context) -> Result<PathBuf, String> {
    let dir = platform::cache_dir().ok_or("There is no cache folder")?.join(folder);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = f.url.rsplit('/').next().filter(|n| !n.is_empty() && !n.contains(['\\', ':'])).unwrap_or("velic-update");
    let to = dir.join(name);
    let mut child = crate::media::curl()
        .args(["-s", "-S", "-f", "-L", "--connect-timeout", "20", "-o"])
        .arg(&to)
        .arg(&f.url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("curl: {e}"))?;
    loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            if !st.success() {
                return Err("The download didn't finish".into());
            }
            break;
        }
        got.store(std::fs::metadata(&to).map(|m| m.len()).unwrap_or(0), Ordering::Relaxed);
        ctx.request_repaint();
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    if sha256(&to)? != f.sha256 {
        let _ = std::fs::remove_file(&to);
        return Err("The download was damaged, so it wasn't installed".into());
    }
    Ok(to)
}

fn sha256(p: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    std::io::copy(&mut file, &mut h).map_err(|e| e.to_string())?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Puts the checked file in place. On success the player should quit: the
/// new version opens by itself.
pub fn install(file: &Path) -> Result<(), String> {
    match install_kind() {
        Install::MacApp(app) => install_mac(file, &app),
        Install::WindowsSetup => command(file).args(["/S", "/UPDATE"]).spawn().map(|_| ()).map_err(|e| e.to_string()),
        Install::AppImage(to) => {
            // next to the old one first, so the swap itself can't fail halfway
            let new = to.with_extension("new");
            std::fs::copy(file, &new).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
            }
            std::fs::rename(&new, &to).map_err(|e| e.to_string())?;
            relaunch(&[&to.to_string_lossy()])
        }
        // the system's own password window asks for permission
        Install::Deb => package(&["dpkg", "-i"], file),
        Install::Rpm => package(&["rpm", "-U"], file),
        Install::Other => Err("This copy can't update itself".into()),
    }
}

fn package(tool: &[&str], file: &Path) -> Result<(), String> {
    let mut c = command("pkexec");
    let st = c.args(tool).arg(file).status().map_err(|e| format!("pkexec: {e}"))?;
    if !st.success() {
        return Err("The update wasn't installed".into());
    }
    relaunch(&["/usr/bin/velic"])
}

fn install_mac(file: &Path, app: &Path) -> Result<(), String> {
    let dir = file.parent().ok_or("No download folder")?;
    let run = |c: &mut std::process::Command, what: &str| -> Result<(), String> {
        c.status().ok().filter(|s| s.success()).map(|_| ()).ok_or(format!("Couldn't {what} the update"))
    };
    run(command("/usr/bin/tar").arg("-xzf").arg(file).arg("-C").arg(dir), "unpack")?;
    let new = dir.join("Velic.app");
    run(command("/usr/bin/codesign").args(["--verify", "--deep", "--strict"]).arg(&new), "verify")?;
    // copied beside the old app, then swapped by two renames
    let parent = app.parent().ok_or("No app folder")?;
    let staged = parent.join(".Velic-new.app");
    let old = parent.join(".Velic-old.app");
    let _ = std::fs::remove_dir_all(&staged);
    let _ = std::fs::remove_dir_all(&old);
    run(command("/usr/bin/ditto").arg(&new).arg(&staged), "copy")?;
    std::fs::rename(app, &old).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(&staged, app) {
        let _ = std::fs::rename(&old, app);
        return Err(e.to_string());
    }
    let _ = std::fs::remove_dir_all(&old);
    relaunch(&["/usr/bin/open", &app.to_string_lossy()])
}

/// Starts the new version as soon as this one has quit.
fn relaunch(cmd: &[&str]) -> Result<(), String> {
    let mut c = command("/bin/sh");
    // the program is passed as arguments, never pasted into the script
    c.args(["-c", "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; shift; exec \"$@\"", "sh", &std::process::id().to_string()]).args(cmd);
    platform::clean_env(&mut c);
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn versions() {
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
    }

    #[test]
    fn only_signed_manifests() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let public = key.verifying_key().to_bytes();
        let json = br#"{"version":"0.2.0","notes":"Faster\nmore","files":{"macos-aarch64":{"url":"https://x/a.tar.gz","sha256":"AB","size":5}}}"#;
        let sig = key.sign(json).to_bytes();
        let up = read_manifest(json, &sig, &public, Some("macos-aarch64"), "0.1.0").unwrap().unwrap();
        assert_eq!((up.version.as_str(), up.notes.as_str()), ("0.2.0", "Faster"));
        assert_eq!(up.file.unwrap().sha256, "ab");
        // already on it; no file for this install; changed after signing; another key
        assert_eq!(read_manifest(json, &sig, &public, None, "0.2.0"), Ok(None));
        assert!(read_manifest(json, &sig, &public, Some("windows-x86_64"), "0.1.0").unwrap().unwrap().file.is_none());
        let mut changed = json.to_vec();
        changed[12] = b'9';
        assert!(read_manifest(&changed, &sig, &public, None, "0.1.0").is_err());
        assert!(read_manifest(json, &sig, &PUBLIC_KEY, None, "0.1.0").is_err());
    }
}
