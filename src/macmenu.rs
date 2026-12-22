//! The Mac menu bar (Velic, File, Playback, Audio, Video, Subtitles, Window,
//! Help). The app describes the menus every frame; they are rebuilt only
//! when something in them changed. A chosen item is queued by its id and
//! handled by the app on its next frame.

use std::sync::Mutex;

pub const CMD: u32 = 1 << 20;
pub const SHIFT: u32 = 1 << 17;
pub const OPT: u32 = 1 << 19;
pub const CTRL: u32 = 1 << 18;

/// Key equivalents for the arrow keys (NSUpArrowFunctionKey …).
pub const UP: &str = "\u{F700}";
pub const DOWN: &str = "\u{F701}";
pub const LEFT: &str = "\u{F702}";
pub const RIGHT: &str = "\u{F703}";

#[derive(Clone, PartialEq, Debug)]
pub enum Entry {
    /// An item the app handles: id, title, key, modifiers, checked, enabled.
    Item { id: String, title: String, key: String, mods: u32, checked: bool, enabled: bool },
    Sub { title: String, items: Vec<Entry> },
    Sep,
    /// A standard AppKit action sent to the app itself (hide:, …).
    Std { title: String, sel: &'static str, key: String, mods: u32 },
    Services,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role {
    App,
    Normal,
    Window,
    Help,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Menu {
    pub title: String,
    pub role: Role,
    pub items: Vec<Entry>,
}

static ACTIONS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Items chosen since the last call.
pub fn take_actions() -> Vec<String> {
    ACTIONS.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default()
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject, Sel};
    use objc2::{define_class, msg_send, sel, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
    use objc2_foundation::NSString;
    use std::cell::RefCell;

    static CTX: std::sync::OnceLock<egui::Context> = std::sync::OnceLock::new();

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "VelicMenuTarget"]
        struct Target;

        impl Target {
            #[unsafe(method(menuAction:))]
            fn menu_action(&self, sender: &NSMenuItem) {
                let tag = sender.tag();
                let id = IDS.with(|ids| ids.borrow().get(tag as usize).cloned());
                if let Some(id) = id {
                    if let Ok(mut v) = ACTIONS.lock() {
                        v.push(id);
                    }
                }
                if let Some(c) = CTX.get() {
                    c.request_repaint();
                }
            }
        }
    );

    impl Target {
        fn new(mtm: MainThreadMarker) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(());
            unsafe { msg_send![super(this), init] }
        }
    }

    thread_local! {
        static LAST: RefCell<Option<Vec<Menu>>> = const { RefCell::new(None) };
        static LAST_LANG: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) };
        static IDS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        static TARGET: RefCell<Option<Retained<Target>>> = const { RefCell::new(None) };
        static MAIN: RefCell<Option<Retained<NSMenu>>> = const { RefCell::new(None) };
    }

    /// Installs `menus` as the menu bar unless they are what is there already.
    pub fn set(ctx: &egui::Context, menus: &[Menu]) {
        let _ = CTX.set(ctx.clone());
        let Some(mtm) = MainThreadMarker::new() else { return };
        let lang = crate::i18n::language();
        let same = LAST.with(|l| l.borrow().as_deref() == Some(menus)) && LAST_LANG.with(|c| c.get()) == lang;
        LAST_LANG.with(|c| c.set(lang));
        if same {
            return;
        }
        LAST.with(|l| *l.borrow_mut() = Some(menus.to_vec()));
        let target = TARGET.with(|t| t.borrow_mut().get_or_insert_with(|| Target::new(mtm)).clone());
        let mut ids: Vec<String> = Vec::new();
        let app = NSApplication::sharedApplication(mtm);
        let bar = NSMenu::new(mtm);
        for m in menus {
            let top = NSMenuItem::new(mtm);
            let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(crate::i18n::tr(&m.title)));
            menu.setAutoenablesItems(false);
            fill(mtm, &app, &menu, &m.items, &target, &mut ids);
            top.setSubmenu(Some(&menu));
            bar.addItem(&top);
            unsafe {
                match m.role {
                    Role::Window => app.setWindowsMenu(Some(&menu)),
                    Role::Help => {
                        let _: () = msg_send![&*app, setHelpMenu: &*menu];
                    }
                    _ => {}
                }
            }
        }
        IDS.with(|i| *i.borrow_mut() = ids);
        app.setMainMenu(Some(&bar));
        MAIN.with(|m| *m.borrow_mut() = Some(bar));
    }

    fn fill(mtm: MainThreadMarker, app: &NSApplication, menu: &NSMenu, items: &[Entry], target: &Target, ids: &mut Vec<String>) {
        for e in items {
            match e {
                Entry::Sep => menu.addItem(&NSMenuItem::separatorItem(mtm)),
                Entry::Item { id, title, key, mods, checked, enabled } => {
                    let mi = item(mtm, title, Some(sel!(menuAction:)), key, *mods);
                    let obj: &AnyObject = target;
                    unsafe { mi.setTarget(Some(obj)) };
                    mi.setTag(ids.len() as isize);
                    ids.push(id.clone());
                    mi.setEnabled(*enabled);
                    if *checked {
                        unsafe {
                            let _: () = msg_send![&*mi, setState: 1isize];
                        }
                    }
                    menu.addItem(&mi);
                }
                Entry::Sub { title, items } => {
                    let mi = item(mtm, title, None, "", 0);
                    let sub = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(crate::i18n::tr(title)));
                    sub.setAutoenablesItems(false);
                    fill(mtm, app, &sub, items, target, ids);
                    mi.setEnabled(!items.is_empty());
                    mi.setSubmenu(Some(&sub));
                    menu.addItem(&mi);
                }
                Entry::Std { title, sel, key, mods } => {
                    let mi = item(mtm, title, std::ffi::CString::new(*sel).ok().map(|c| Sel::register(&c)), key, *mods);
                    mi.setEnabled(true);
                    menu.addItem(&mi);
                }
                Entry::Services => {
                    let mi = item(mtm, "Services", None, "", 0);
                    let sub = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(crate::i18n::tr("Services")));
                    mi.setSubmenu(Some(&sub));
                    app.setServicesMenu(Some(&sub));
                    menu.addItem(&mi);
                }
            }
        }
    }

    fn item(mtm: MainThreadMarker, title: &str, action: Option<Sel>, key: &str, mods: u32) -> Retained<NSMenuItem> {
        let mi = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(crate::i18n::tr(title)), action, &NSString::from_str(key)) };
        if !key.is_empty() {
            unsafe {
                let _: () = msg_send![&*mi, setKeyEquivalentModifierMask: mods as usize];
            }
        }
        mi
    }
}

#[cfg(target_os = "macos")]
pub use imp::set;

#[cfg(not(target_os = "macos"))]
pub fn set(_ctx: &egui::Context, _menus: &[Menu]) {}
