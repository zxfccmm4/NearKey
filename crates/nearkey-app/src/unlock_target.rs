//! Resolves the exact system process allowed to receive the stored login
//! password (`loginwindow` or opt-in PlatformSSO agent) and verifies that its
//! focused element is a native `AXTextField` / `AXSecureTextField`.

use core_foundation::base::{CFEqual, CFGetTypeID, CFTypeRef, TCFType};
use core_foundation::string::CFString;
use core_foundation_sys::base::CFRelease;
use core_foundation_sys::string::CFStringRef;
use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use std::ffi::c_void;
use std::ptr;

pub const CLASSIC_BUNDLE_ID: &str = "com.apple.loginwindow";
pub const CLASSIC_PATH: &str = "/System/Library/CoreServices/loginwindow.app/Contents/MacOS/loginwindow";
pub const PLATFORM_SSO_BUNDLE_ID: &str = "com.apple.PlatformSSO.PlatformSSOUIAgent";
pub const PLATFORM_SSO_PATH: &str =
    "/System/Library/PrivateFrameworks/PlatformSSO.framework/Support/PlatformSSOUIAgent.app/Contents/MacOS/PlatformSSOUIAgent";

type AXUIElementRef = *const c_void;

extern "C" {
    fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
    fn AXUIElementGetTypeID() -> usize;
    fn AXUIElementCopyAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
}

const K_AX_ERROR_SUCCESS: i32 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnlockTarget {
    pub pid: i32,
    pub bundle_id: String,
    pub executable_path: String,
}

/// Owned wrapper around `AXUIElementRef` that releases on drop.
pub struct OwnedAXElement(AXUIElementRef);

// AXUIElementRef is a CoreFoundation object safe to hold and compare across
// threads when actual UI queries are guarded properly.
unsafe impl Send for OwnedAXElement {}

impl OwnedAXElement {
    pub fn same_as(&self, other: &OwnedAXElement) -> bool {
        unsafe { CFEqual(self.0, other.0) != 0 }
    }
}

impl Drop for OwnedAXElement {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) };
        }
    }
}

pub fn target_for_app(app: &NSRunningApplication, allow_platform_sso: bool) -> Option<UnlockTarget> {
    let bundle_id = app.bundleIdentifier()?.to_string();
    let path = app
        .executableURL()
        .and_then(|u| u.URLByResolvingSymlinksInPath())
        .and_then(|u| u.path())
        .map(|p| p.to_string())?;
    let pid: i32 = unsafe { objc2::msg_send![app, processIdentifier] };

    if bundle_id == CLASSIC_BUNDLE_ID && path == CLASSIC_PATH {
        return Some(UnlockTarget {
            pid,
            bundle_id,
            executable_path: path,
        });
    }
    if allow_platform_sso && bundle_id == PLATFORM_SSO_BUNDLE_ID && path == PLATFORM_SSO_PATH {
        return Some(UnlockTarget {
            pid,
            bundle_id,
            executable_path: path,
        });
    }
    None
}

/// Must be called on the main thread (reads `NSWorkspace.sharedWorkspace.frontmostApplication`).
pub fn current_on_main(allow_platform_sso: bool) -> Option<UnlockTarget> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    if !app.isActive() {
        return None;
    }
    target_for_app(&app, allow_platform_sso)
}

pub fn focused_secure_text_field(pid: i32) -> Option<OwnedAXElement> {
    unsafe {
        let app_el = AXUIElementCreateApplication(pid);
        if app_el.is_null() {
            return None;
        }
        let focused = copy_attribute(app_el, "AXFocusedUIElement");
        CFRelease(app_el);
        let focused = focused?;
        if CFGetTypeID(focused) != AXUIElementGetTypeID() {
            CFRelease(focused);
            return None;
        }
        let role = copy_string_attribute(focused, "AXRole");
        let subrole = copy_string_attribute(focused, "AXSubrole");
        if role.as_deref() == Some("AXTextField")
            && subrole.as_deref() == Some("AXSecureTextField")
        {
            Some(OwnedAXElement(focused))
        } else {
            CFRelease(focused);
            None
        }
    }
}

unsafe fn copy_attribute(element: AXUIElementRef, name: &str) -> Option<CFTypeRef> {
    let key = CFString::new(name);
    let mut value: CFTypeRef = ptr::null();
    let err = AXUIElementCopyAttributeValue(element, key.as_concrete_TypeRef(), &mut value);
    if err == K_AX_ERROR_SUCCESS && !value.is_null() {
        Some(value)
    } else {
        None
    }
}

unsafe fn copy_string_attribute(element: AXUIElementRef, name: &str) -> Option<String> {
    let raw = copy_attribute(element, name)?;
    let result = if CFGetTypeID(raw) == CFString::type_id() {
        Some(CFString::wrap_under_get_rule(raw as _).to_string())
    } else {
        None
    };
    CFRelease(raw);
    result
}
