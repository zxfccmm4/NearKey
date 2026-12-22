//! Reads macOS lock-screen state using `CGSessionCopyCurrentDictionary` and
//! IORegistry root property `IOConsoleLocked`, evaluated by `ScreenLockEvaluator`.

use core_foundation::base::{CFGetTypeID, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;
use core_foundation_sys::base::kCFAllocatorDefault;
use core_foundation_sys::dictionary::{CFDictionaryGetValue, CFDictionaryRef};
use io_kit_sys::{kIOMasterPortDefault, IOObjectRelease, IORegistryEntryCreateCFProperty, IORegistryGetRootEntry};
use nearkey_core::{ScreenLockEvaluator, SessionSnapshot};
use objc2_app_kit::NSWorkspace;

extern "C" {
    fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
    fn getuid() -> u32;
}

#[derive(Debug, Clone)]
pub struct LockSnapshot {
    pub is_locked: Option<bool>,
    pub authoritative_is_locked: Option<bool>,
    pub console_locked: Option<bool>,
    pub legacy: Option<bool>,
    pub frontmost_bundle_id: Option<String>,
}

impl LockSnapshot {
    pub fn text(&self) -> String {
        fn fmt_bool<'a>(v: Option<bool>, none: &'a str) -> &'a str {
            match v {
                Some(true) => "true",
                Some(false) => "false",
                None => none,
            }
        }
        format!(
            "locked={} · authoritative={} · CGSSessionScreenIsLocked={} · IOConsoleLocked={} · 前台={}",
            fmt_bool(self.is_locked, "未知"),
            fmt_bool(self.authoritative_is_locked, "未知"),
            fmt_bool(self.legacy, "无"),
            fmt_bool(self.console_locked, "无"),
            self.frontmost_bundle_id.as_deref().unwrap_or("?"),
        )
    }
}

/// Thread-safe authoritative lock check that does NOT touch AppKit (`NSWorkspace`).
pub fn authoritative_snapshot() -> (Option<bool>, Option<bool>, Option<bool>) {
    let session = read_session_snapshot();
    let console_locked = read_io_console_locked();
    let legacy = session.and_then(|s| s.legacy_screen_is_locked);
    let uid = unsafe { getuid() };
    let authoritative = ScreenLockEvaluator::evaluate(session, console_locked, uid);
    (authoritative, console_locked, legacy)
}

pub fn is_locked_for_safety() -> bool {
    authoritative_snapshot().0 == Some(true)
}

/// Must be called on the main thread (reads `NSWorkspace.sharedWorkspace.frontmostApplication`).
pub fn snapshot_on_main() -> LockSnapshot {
    let (authoritative, console_locked, legacy) = authoritative_snapshot();
    let front = NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .and_then(|app| app.bundleIdentifier().map(|id| id.to_string()));

    let mut evaluated = authoritative;
    if evaluated.is_none() {
        if let Some(ref bundle_id) = front {
            if bundle_id == "com.apple.loginwindow"
                || bundle_id == "com.apple.PlatformSSO.PlatformSSOUIAgent"
            {
                evaluated = Some(true);
            }
        }
    }

    LockSnapshot {
        is_locked: evaluated,
        authoritative_is_locked: authoritative,
        console_locked,
        legacy,
        frontmost_bundle_id: front,
    }
}

fn read_session_snapshot() -> Option<SessionSnapshot> {
    unsafe {
        let dict = CGSessionCopyCurrentDictionary();
        if dict.is_null() {
            return None;
        }
        let result = SessionSnapshot {
            user_id: get_dict_u32(dict, "kCGSSessionUserIDKey"),
            on_console: get_dict_bool(dict, "kCGSSessionOnConsoleKey"),
            login_done: get_dict_bool(dict, "kCGSessionLoginDoneKey"),
            legacy_screen_is_locked: get_dict_bool(dict, "CGSSessionScreenIsLocked"),
        };
        core_foundation_sys::base::CFRelease(dict as CFTypeRef);
        Some(result)
    }
}

unsafe fn get_dict_u32(dict: CFDictionaryRef, key: &str) -> Option<u32> {
    let cf_key = CFString::new(key);
    let val = CFDictionaryGetValue(dict, cf_key.as_CFTypeRef());
    if val.is_null() {
        return None;
    }
    if CFGetTypeID(val) == CFNumber::type_id() {
        let num = CFNumber::wrap_under_get_rule(val as _);
        return num.to_i64().and_then(|v| u32::try_from(v).ok());
    }
    None
}

unsafe fn get_dict_bool(dict: CFDictionaryRef, key: &str) -> Option<bool> {
    let cf_key = CFString::new(key);
    let val = CFDictionaryGetValue(dict, cf_key.as_CFTypeRef());
    if val.is_null() {
        return None;
    }
    let tid = CFGetTypeID(val);
    if tid == CFBoolean::type_id() {
        return Some(bool::from(CFBoolean::wrap_under_get_rule(val as _)));
    }
    if tid == CFNumber::type_id() {
        let num = CFNumber::wrap_under_get_rule(val as _);
        return num.to_i64().map(|v| v != 0);
    }
    None
}

fn read_io_console_locked() -> Option<bool> {
    unsafe {
        let root = IORegistryGetRootEntry(kIOMasterPortDefault);
        if root == 0 {
            return None;
        }
        let key = CFString::from_static_string("IOConsoleLocked");
        let raw = IORegistryEntryCreateCFProperty(
            root,
            key.as_concrete_TypeRef(),
            kCFAllocatorDefault,
            0,
        );
        IOObjectRelease(root);
        if raw.is_null() {
            return None;
        }
        let val = if CFGetTypeID(raw) == CFBoolean::type_id() {
            Some(bool::from(CFBoolean::wrap_under_get_rule(raw as _)))
        } else {
            None
        };
        core_foundation_sys::base::CFRelease(raw);
        val
    }
}
