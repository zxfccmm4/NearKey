//! Private/low-level wrappers used by BLE proximity lockers on macOS.

use core_foundation::base::TCFType;
use core_foundation::string::CFString;
use core_foundation_sys::string::CFStringRef;
use std::ffi::{c_char, c_int, c_void};
use std::sync::OnceLock;

const RTLD_NOW: c_int = 2;

extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn IOPMAssertionDeclareUserActivity(
        assertion_name: CFStringRef,
        user_type: u32,
        assertion_id: *mut u32,
    ) -> i32;
}

const K_IOPM_USER_ACTIVE_LOCAL: u32 = 0;

type LockScreenFn = unsafe extern "C" fn() -> i32;

fn lock_screen_symbol() -> Option<LockScreenFn> {
    static PTR: OnceLock<Option<usize>> = OnceLock::new();
    let addr = *PTR.get_or_init(|| unsafe {
        let path = c"/System/Library/PrivateFrameworks/login.framework/Versions/A/login";
        let handle = dlopen(path.as_ptr(), RTLD_NOW);
        if handle.is_null() {
            return None;
        }
        let sym = dlsym(handle, c"SACLockScreenImmediate".as_ptr());
        if sym.is_null() {
            None
        } else {
            Some(sym as usize)
        }
    });
    addr.map(|p| unsafe { std::mem::transmute::<usize, LockScreenFn>(p) })
}

pub fn lock_screen() -> bool {
    let Some(func) = lock_screen_symbol() else {
        return false;
    };
    unsafe { func() == 0 }
}

pub fn wake_display() {
    let name = CFString::from_static_string("NearKey proximity wake");
    let mut assertion_id: u32 = 0;
    unsafe {
        let _ = IOPMAssertionDeclareUserActivity(
            name.as_concrete_TypeRef(),
            K_IOPM_USER_ACTIVE_LOCAL,
            &mut assertion_id,
        );
    }
}
