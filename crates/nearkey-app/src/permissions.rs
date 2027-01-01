//! Thin wrappers around macOS's three separate permissions relevant to NearKey.

use core_foundation::base::{CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFMutableDictionary;
use core_foundation::string::CFString;
use core_foundation_sys::dictionary::CFDictionaryRef;
use objc2::msg_send;
use objc2::runtime::AnyClass;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSURL};

extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
    static kAXTrustedCheckOptionPrompt: core_foundation_sys::string::CFStringRef;
    fn CGPreflightPostEventAccess() -> bool;
    fn CGRequestPostEventAccess() -> bool;
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
}

pub fn bluetooth_authorization_raw() -> i64 {
    let Some(cls) = AnyClass::get(c"CBCentralManager") else {
        return 0;
    };
    unsafe { msg_send![cls, authorization] }
}

pub fn accessibility_trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

pub fn post_event_access() -> bool {
    unsafe { CGPreflightPostEventAccess() }
}

pub fn listen_event_access() -> bool {
    unsafe { CGPreflightListenEventAccess() }
}

pub fn prompt_accessibility() {
    unsafe {
        let mut dict: CFMutableDictionary<CFString, CFTypeRef> = CFMutableDictionary::new();
        let prompt_key = CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt);
        let prompt_val = CFBoolean::true_value();
        dict.set(prompt_key, prompt_val.as_CFTypeRef());
        let _ = AXIsProcessTrustedWithOptions(dict.as_concrete_TypeRef());
    }
}

pub fn prompt_post_event() {
    unsafe {
        let _ = CGRequestPostEventAccess();
    }
}

pub fn prompt_listen_event() {
    unsafe {
        let _ = CGRequestListenEventAccess();
    }
}

pub fn open_accessibility_settings() {
    open_privacy_pane("Privacy_Accessibility");
}

/// On macOS, `CGPreflightPostEventAccess` (kTCCServicePostEvent) is controlled
/// by the Accessibility pane; Input Monitoring (`Privacy_ListenEvent`) only controls
/// `CGPreflightListenEventAccess`.
pub fn open_post_event_settings() {
    open_privacy_pane("Privacy_Accessibility");
}

pub fn open_input_monitoring_settings() {
    open_privacy_pane("Privacy_ListenEvent");
}

fn open_privacy_pane(anchor: &str) {
    let workspace = NSWorkspace::sharedWorkspace();
    let modern = format!("x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?{anchor}");
    if let Some(url) = NSURL::URLWithString(&NSString::from_str(&modern)) {
        if workspace.openURL(&url) {
            return;
        }
    }
    let legacy = format!("x-apple.systempreferences:com.apple.preference.security?{anchor}");
    if let Some(url) = NSURL::URLWithString(&NSString::from_str(&legacy)) {
        let _ = workspace.openURL(&url);
    }
}
