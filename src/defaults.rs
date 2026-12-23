//! Making Velic the player that videos and songs open with.

#[derive(Clone, Copy, PartialEq)]
pub enum What {
    Video,
    Audio,
}

/// Ok holds what to tell the person.
#[cfg(target_os = "macos")]
pub fn set(what: What) -> Result<&'static str, String> {
    use objc2_foundation::NSBundle;
    let id = NSBundle::mainBundle().bundleIdentifier().ok_or("Move Velic to Applications and open it from there first")?;
    let mut failed = 0;
    let types = mac::types(what);
    for t in &types {
        // SAFETY: both arguments are live strings (NSString is CFString)
        if unsafe { mac::LSSetDefaultRoleHandlerForContentType(t, mac::ALL_ROLES, &id) } != 0 {
            failed += 1;
        }
    }
    if failed == types.len() { Err("macOS didn't accept the change".into()) } else { Ok("Files of this kind now open with Velic") }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::What;
    use objc2::rc::Retained;
    use objc2_foundation::{NSArray, NSString};

    /// kLSRolesAll
    pub const ALL_ROLES: u32 = 0xFFFF_FFFF;

    #[link(name = "CoreServices", kind = "framework")]
    extern "C" {
        pub fn LSSetDefaultRoleHandlerForContentType(content_type: &NSString, role: u32, bundle_id: &NSString) -> i32;
        fn UTTypeCreateAllIdentifiersForTag(class: &NSString, tag: &NSString, conforming: *const NSString) -> *mut NSArray<NSString>;
        #[cfg(test)]
        fn LSCopyDefaultRoleHandlerForContentType(content_type: &NSString, role: u32) -> *mut NSString;
    }

    /// Every name the system has for the file endings Velic plays: some come
    /// from other players and go when those are uninstalled.
    pub fn types(what: What) -> Vec<Retained<NSString>> {
        let exts = if what == What::Video { crate::media::VIDEO_EXTS } else { crate::media::AUDIO_EXTS };
        let class = NSString::from_str("public.filename-extension");
        let mut v: Vec<Retained<NSString>> = Vec::new();
        // animated pictures stay with the picture viewer
        for e in exts.iter().filter(|e| **e != "gif") {
            // SAFETY: a "Create" function: the result is ours to release
            let ids = unsafe { Retained::from_raw(UTTypeCreateAllIdentifiersForTag(&class, &NSString::from_str(e), std::ptr::null())) };
            for id in ids.iter().flat_map(|a| a.to_vec()) {
                if !v.contains(&id) {
                    v.push(id);
                }
            }
        }
        v
    }

    #[test]
    fn names() {
        let v: Vec<String> = types(What::Video).iter().map(|s| s.to_string()).collect();
        assert!(v.contains(&"public.mpeg-4".to_string()), "{v:?}");
        assert!(!v.contains(&"com.compuserve.gif".to_string()), "{v:?}");
    }

    /// Sets a type to the app that already has it, so nothing changes.
    #[test]
    #[ignore]
    fn handler_round_trip() {
        let t = NSString::from_str("public.mpeg-4");
        unsafe {
            let now = Retained::from_raw(LSCopyDefaultRoleHandlerForContentType(&t, ALL_ROLES)).expect("a handler");
            assert_eq!(LSSetDefaultRoleHandlerForContentType(&t, ALL_ROLES, &now), 0);
            let after = Retained::from_raw(LSCopyDefaultRoleHandlerForContentType(&t, ALL_ROLES)).expect("a handler");
            assert_eq!(now.to_string(), after.to_string());
        }
    }
}

/// Windows lets only the person choose; its page for Velic opens.
#[cfg(target_os = "windows")]
pub fn set(_what: What) -> Result<&'static str, String> {
    crate::platform::open("ms-settings:defaultapps?registeredAppUser=Velic");
    Ok("Choose Velic for the file types you want")
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn set(what: What) -> Result<&'static str, String> {
    let entry = include_str!("../packaging/velic.desktop");
    let start = if what == What::Video { "video/" } else { "audio/" };
    let types: Vec<&str> = entry.lines().find_map(|l| l.strip_prefix("MimeType=")).unwrap_or("").split(';').filter(|t| t.starts_with(start)).collect();
    let mut dirs: Vec<std::path::PathBuf> = std::env::var_os("XDG_DATA_DIRS").map(|d| std::env::split_paths(&d).collect()).unwrap_or_else(|| vec!["/usr/local/share".into(), "/usr/share".into()]);
    dirs.extend(dirs::data_dir());
    if !dirs.iter().any(|d| d.join("applications/velic.desktop").is_file()) {
        return Err("Install Velic's package first; a single file can't be a default player".into());
    }
    let mut c = crate::platform::command("xdg-mime");
    crate::platform::clean_env(&mut c);
    let ok = c.args(["default", "velic.desktop"]).args(types).status().is_ok_and(|s| s.success());
    if ok { Ok("Files of this kind now open with Velic") } else { Err("xdg-mime isn't installed".into()) }
}
