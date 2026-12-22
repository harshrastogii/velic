//! The Windows program gets its icon, name and version here.
fn main() {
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
