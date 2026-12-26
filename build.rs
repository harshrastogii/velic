//! The Windows program gets its icon, name and version here, and every build
//! its OpenSubtitles key: from OPENSUBTITLES_KEY, or the file opensubtitles.key
//! (which git ignores). Without one, Velic leaves the online search out.
fn main() {
    println!("cargo:rerun-if-env-changed=OPENSUBTITLES_KEY");
    // watching a file that isn't there would rebuild everything every time
    if std::path::Path::new("opensubtitles.key").exists() {
        println!("cargo:rerun-if-changed=opensubtitles.key");
    }
    let key = std::env::var("OPENSUBTITLES_KEY").ok().filter(|k| !k.trim().is_empty()).or_else(|| std::fs::read_to_string("opensubtitles.key").ok()).unwrap_or_default();
    let key = key.trim();
    if !key.is_empty() {
        assert!(key.chars().all(|c| c.is_ascii_alphanumeric()), "The OpenSubtitles key has characters a key never has");
        println!("cargo:rustc-env=OPENSUBTITLES_KEY={key}");
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/app/velic.ico");
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app/velic.ico");
        res.set("ProductName", "Velic");
        res.set("FileDescription", "Velic");
        res.set("CompanyName", "Harsh Rastogi");
        res.set("LegalCopyright", "Made by Harsh Rastogi. Designed by JUXTOPPOSED.");
        res.compile().expect("the Windows resources");
    }
}
