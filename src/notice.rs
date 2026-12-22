//! System notifications ("Now playing"), posted as Velic's own through the
//! UserNotifications framework, so clicking one brings Velic forward.
//!
//! Only an app bundle (dist/Velic.app) has an identity macOS can show
//! notifications for; the bare program posts none and the app shows its
//! on-screen message instead. (AppleScript's `display notification` was used
//! before: those belong to Script Editor, and clicking one opened it.)

/// Posts a notification. Returns false when this copy can't (not bundled).
pub fn post(title: &str, subtitle: &str, body: &str) -> bool {
    imp::post(title, subtitle, body)
}

#[cfg(target_os = "macos")]
mod imp {
    use block2::RcBlock;
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;
    use std::sync::Once;

    #[link(name = "UserNotifications", kind = "framework")]
    extern "C" {}

    pub fn post(title: &str, subtitle: &str, body: &str) -> bool {
        unsafe {
            // UNUserNotificationCenter raises for a process without a bundle id
            let bundle: *mut AnyObject = msg_send![class!(NSBundle), mainBundle];
            let ident: *mut AnyObject = msg_send![bundle, bundleIdentifier];
            if ident.is_null() {
                return false;
            }
            let (Some(center_cls), Some(content_cls), Some(req_cls)) = (
                AnyClass::get(c"UNUserNotificationCenter"),
                AnyClass::get(c"UNMutableNotificationContent"),
                AnyClass::get(c"UNNotificationRequest"),
            ) else {
                return false;
            };
            let center: *mut AnyObject = msg_send![center_cls, currentNotificationCenter];
            if center.is_null() {
                return false;
            }
            // the first time, macOS asks the person whether Velic may notify
            static ASK: Once = Once::new();
            ASK.call_once(|| {
                let done = RcBlock::new(|_granted: Bool, _err: *mut AnyObject| {});
                let alert: usize = 1 << 2; // UNAuthorizationOptionAlert
                let _: () = msg_send![center, requestAuthorizationWithOptions: alert, completionHandler: &*done];
            });
            let content: *mut AnyObject = msg_send![content_cls, new];
            let _: () = msg_send![content, setTitle: &*NSString::from_str(title)];
            let _: () = msg_send![content, setSubtitle: &*NSString::from_str(subtitle)];
            let _: () = msg_send![content, setBody: &*NSString::from_str(body)];
            let ident = NSString::from_str("now-playing");
            let nil: *mut AnyObject = std::ptr::null_mut();
            let req: *mut AnyObject = msg_send![req_cls, requestWithIdentifier: &*ident, content: content, trigger: nil];
            let done = RcBlock::new(|_err: *mut AnyObject| {});
            let _: () = msg_send![center, addNotificationRequest: req, withCompletionHandler: &*done];
            let _: () = msg_send![content, release];
            true
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    pub fn post(_: &str, _: &str, _: &str) -> bool {
        false
    }
}
