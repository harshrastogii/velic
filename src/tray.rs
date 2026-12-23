//! The menu-bar ("system tray") icon on macOS: an NSStatusItem with a small
//! menu. Clicks are queued for the app, which reads them every frame.

use std::sync::Mutex;
#[cfg(target_os = "macos")]
use std::sync::OnceLock;

static EVENTS: Mutex<Vec<isize>> = Mutex::new(Vec::new());
#[cfg(target_os = "macos")]
static CTX: OnceLock<egui::Context> = OnceLock::new();

pub const SHOW: isize = 1;
pub const PLAY: isize = 2;
pub const NEXT: isize = 3;
pub const PREV: isize = 4;
pub const QUIT: isize = 5;

pub fn take_events() -> Vec<isize> {
    EVENTS.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default()
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{define_class, msg_send, sel, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{NSMenu, NSMenuItem, NSStatusBar, NSStatusItem, NSVariableStatusItemLength};
    use objc2_foundation::NSString;
    use std::cell::RefCell;

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "VelicTrayTarget"]
        struct Target;

        impl Target {
            #[unsafe(method(trayAction:))]
            fn tray_action(&self, sender: &NSMenuItem) {
                let tag = sender.tag();
                if let Ok(mut v) = EVENTS.lock() {
                    v.push(tag);
                }
                if let Some(c) = CTX.get() {
                    c.request_repaint();
                }
            }
        }
    );

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "VelicOpenHandler"]
        struct OpenHandler;

        impl OpenHandler {
            /// NSApplicationWillFinishLaunchingNotification: AppKit has put in
            /// its own handlers by now, so ours goes in after them (in time
            /// for the file the app was launched with).
            #[unsafe(method(willFinishLaunching:))]
            fn will_finish_launching(&self, _note: &AnyObject) {
                register(self);
            }

            #[unsafe(method(handleOpen:withReply:))]
            fn handle_open(&self, event: &objc2_foundation::NSAppleEventDescriptor, _reply: &objc2_foundation::NSAppleEventDescriptor) {
                const DIRECT: u32 = u32::from_be_bytes(*b"----");
                let list: Option<Retained<objc2_foundation::NSAppleEventDescriptor>> = unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT] };
                let Some(list) = list else { return };
                let n = list.numberOfItems();
                let mut found = Vec::new();
                // a single file comes as one descriptor, several as a list (1-based)
                let items: Vec<Retained<objc2_foundation::NSAppleEventDescriptor>> = if n == 0 { vec![list] } else { (1..=n).filter_map(|i| list.descriptorAtIndex(i)).collect() };
                for d in items {
                    if let Some(p) = d.fileURLValue().and_then(|u| u.path()) {
                        found.push(std::path::PathBuf::from(p.to_string()));
                        continue;
                    }
                    // an address comes as its text
                    if let Some(l) = d.stringValue().map(|s| s.to_string()).filter(|s| crate::media::is_url(std::path::Path::new(s)) && !s.starts_with("file:")) {
                        found.push(l.into());
                    }
                }
                if std::env::var_os("VELIC_DEBUG").is_some() {
                    eprintln!("OPEN EVENT {found:?}");
                }
                if let Ok(mut v) = OPEN_FILES.lock() {
                    v.extend(found);
                }
                if let Some(c) = CTX.get() {
                    c.request_repaint();
                }
            }
        }
    );

    impl OpenHandler {
        fn new(mtm: MainThreadMarker) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(());
            unsafe { msg_send![super(this), init] }
        }
    }

    thread_local! {
        static OPEN_HANDLER: RefCell<Option<Retained<OpenHandler>>> = const { RefCell::new(None) };
    }

    /// Takes over macOS's "open documents" event (call on the main thread;
    /// again after launch, since AppKit installs its own while launching).
    pub fn install_open_handler(ctx: Option<&egui::Context>) {
        if let Some(c) = ctx {
            let _ = CTX.set(c.clone());
        }
        let Some(mtm) = MainThreadMarker::new() else { return };
        OPEN_HANDLER.with(|h| {
            let mut h = h.borrow_mut();
            let first = h.is_none();
            let handler = h.get_or_insert_with(|| OpenHandler::new(mtm)).clone();
            if first {
                unsafe {
                    let center = objc2_foundation::NSNotificationCenter::defaultCenter();
                    let obj: &AnyObject = &handler;
                    let name = NSString::from_str("NSApplicationWillFinishLaunchingNotification");
                    let _: () = msg_send![&*center, addObserver: obj, selector: sel!(willFinishLaunching:), name: &*name, object: std::ptr::null::<AnyObject>()];
                }
            }
            register(&handler);
        });
    }

    fn register(handler: &OpenHandler) {
        unsafe {
            let mgr = objc2_foundation::NSAppleEventManager::sharedAppleEventManager();
            let obj: &AnyObject = handler;
            let _: () = msg_send![&*mgr, setEventHandler: obj, andSelector: sel!(handleOpen:withReply:), forEventClass: u32::from_be_bytes(*b"aevt"), andEventID: u32::from_be_bytes(*b"odoc")];
            let _: () = msg_send![&*mgr, setEventHandler: obj, andSelector: sel!(handleOpen:withReply:), forEventClass: u32::from_be_bytes(*b"GURL"), andEventID: u32::from_be_bytes(*b"GURL")];
        }
    }

    impl Target {
        fn new(mtm: MainThreadMarker) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(());
            unsafe { msg_send![super(this), init] }
        }
    }

    struct Tray {
        item: Retained<NSStatusItem>,
        _menu: Retained<NSMenu>,
        _target: Retained<Target>,
    }

    thread_local! {
        static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
    }

    pub fn set_visible(ctx: &egui::Context, on: bool) {
        let _ = CTX.set(ctx.clone());
        let Some(mtm) = MainThreadMarker::new() else { return };
        TRAY.with(|t| {
            let mut t = t.borrow_mut();
            if !on {
                if let Some(tr) = t.take() {
                    NSStatusBar::systemStatusBar().removeStatusItem(&tr.item);
                }
                return;
            }
            if t.is_some() {
                return;
            }
            unsafe {
                let bar = NSStatusBar::systemStatusBar();
                let item = bar.statusItemWithLength(NSVariableStatusItemLength);
                if let Some(button) = item.button(mtm) {
                    button.setTitle(&NSString::from_str("\u{25B2} Velic"));
                }
                let target = Target::new(mtm);
                let menu = NSMenu::new(mtm);
                for (title, tag) in [("Show Velic", SHOW), ("Play / Pause", PLAY), ("Next", NEXT), ("Previous", PREV), ("", 0), ("Quit Velic", QUIT)] {
                    if tag == 0 {
                        menu.addItem(&NSMenuItem::separatorItem(mtm));
                        continue;
                    }
                    let mi = NSMenuItem::initWithTitle_action_keyEquivalent(
                        NSMenuItem::alloc(mtm),
                        &NSString::from_str(title),
                        Some(sel!(trayAction:)),
                        &NSString::from_str(""),
                    );
                    let obj: &AnyObject = &target;
                    mi.setTarget(Some(obj));
                    mi.setTag(tag);
                    menu.addItem(&mi);
                }
                item.setMenu(Some(&menu));
                *t = Some(Tray { item, _menu: menu, _target: target });
            }
        });
    }

    /// Puts the window called `title` on the desktop: full screen, behind the
    /// desktop icons, on every Space, ignoring the mouse (video wallpaper).
    pub fn pin_to_desktop(title: &str) -> bool {
        use objc2_app_kit::{NSApplication, NSScreen, NSWindowCollectionBehavior};
        const DESKTOP_LEVEL: isize = -2147483623; // kCGDesktopWindowLevel
        let Some(mtm) = MainThreadMarker::new() else { return false };
        let app = NSApplication::sharedApplication(mtm);
        for w in app.windows().iter() {
            if w.title().to_string() != title {
                continue;
            }
            if w.level() != DESKTOP_LEVEL {
                w.setLevel(DESKTOP_LEVEL);
                if let Some(screen) = w.screen().or_else(|| NSScreen::mainScreen(mtm)) {
                    w.setFrame_display(screen.frame(), true);
                }
                w.setIgnoresMouseEvents(true);
                w.setCollectionBehavior(
                    NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle,
                );
            }
            return true;
        }
        false
    }
}

/// Files macOS asked the app to open (Finder double-click, Open With, the Dock icon).
static OPEN_FILES: Mutex<Vec<std::path::PathBuf>> = Mutex::new(Vec::new());

pub fn take_open_files() -> Vec<std::path::PathBuf> {
    OPEN_FILES.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default()
}

#[cfg(target_os = "macos")]
pub use imp::{install_open_handler, pin_to_desktop, set_visible};

#[cfg(not(target_os = "macos"))]
pub fn install_open_handler(_ctx: Option<&egui::Context>) {}

#[cfg(not(target_os = "macos"))]
pub fn set_visible(_ctx: &egui::Context, _on: bool) {}

#[cfg(not(target_os = "macos"))]
pub fn pin_to_desktop(_title: &str) -> bool {
    false
}
