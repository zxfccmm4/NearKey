//! Delivers the stored login password to macOS's own lock-screen password box.
//!
//! Thread-safety improvement over the Swift baseline:
//! - Every `NSWorkspace.frontmostApplication` check during background delivery
//!   is marshalled onto the main queue via `dispatch_sync_f` so AppKit is never
//!   read from a background thread.
//! - Success polling uses `screen_lock::authoritative_snapshot()` directly
//!   (CoreGraphics + IORegistry only, zero AppKit access).

use crate::keychain::KeychainStore;
use crate::permissions;
use crate::screen_lock;
use crate::unlock_target::{self, OwnedAXElement, UnlockTarget};
use core_foundation_sys::base::CFRelease;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnlockResult {
    Success,
    Skipped(String),
    Failed(String),
}

// Minimal libdispatch declarations for marshalling AppKit checks onto main.
#[allow(non_camel_case_types)]
type dispatch_queue_t = *mut c_void;
extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_sync_f(
        queue: dispatch_queue_t,
        context: *mut c_void,
        work: extern "C" fn(*mut c_void),
    );
    fn dispatch_async_f(
        queue: dispatch_queue_t,
        context: *mut c_void,
        work: extern "C" fn(*mut c_void),
    );
}

// Minimal CoreGraphics event declarations for `CGEvent.postToPid`.
type CGEventSourceRef = *mut c_void;
type CGEventRef = *mut c_void;
extern "C" {
    fn CGEventSourceCreate(state_id: i32) -> CGEventSourceRef;
    fn CGEventCreateKeyboardEvent(
        source: CGEventSourceRef,
        virtual_key: u16,
        key_down: bool,
    ) -> CGEventRef;
    fn CGEventKeyboardSetUnicodeString(
        event: CGEventRef,
        string_length: usize,
        unicode_string: *const u16,
    );
    fn CGEventPostToPid(pid: i32, event: CGEventRef);
}

const K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE: i32 = 1;
const VIRTUAL_KEY_RETURN: u16 = 0x24;

fn run_on_main_sync<F, R>(f: F) -> R
where
    F: FnOnce() -> R + Send,
    R: Send,
{
    struct Packet<F, R> {
        func: Option<F>,
        result: Option<R>,
    }
    extern "C" fn trampoline<F: FnOnce() -> R, R>(ctx: *mut c_void) {
        unsafe {
            let pkt = &mut *(ctx as *mut Packet<F, R>);
            if let Some(f) = pkt.func.take() {
                pkt.result = Some(f());
            }
        }
    }
    let mut pkt = Packet {
        func: Some(f),
        result: None,
    };
    unsafe {
        dispatch_sync_f(
            &_dispatch_main_q as *const _ as dispatch_queue_t,
            &mut pkt as *mut _ as *mut c_void,
            trampoline::<F, R>,
        );
    }
    pkt.result.expect("main sync closure must run")
}

pub fn run_on_main_async<F: FnOnce() + Send + 'static>(f: F) {
    extern "C" fn trampoline<F: FnOnce()>(ctx: *mut c_void) {
        unsafe {
            let boxed = Box::from_raw(ctx as *mut F);
            (*boxed)();
        }
    }
    let ptr = Box::into_raw(Box::new(f)) as *mut c_void;
    unsafe {
        dispatch_async_f(
            &_dispatch_main_q as *const _ as dispatch_queue_t,
            ptr,
            trampoline::<F>,
        );
    }
}

pub struct UnlockController {
    consecutive_failures: Arc<AtomicUsize>,
    in_flight: Arc<AtomicBool>,
}

impl Default for UnlockController {
    fn default() -> Self {
        Self::new()
    }
}

impl UnlockController {
    pub fn new() -> Self {
        Self {
            consecutive_failures: Arc::new(AtomicUsize::new(0)),
            in_flight: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn consecutive_failures(&self) -> usize {
        self.consecutive_failures.load(Ordering::SeqCst)
    }

    pub fn reset_failure_count(&self) {
        self.consecutive_failures.store(0, Ordering::SeqCst);
    }

    /// Gate checks run synchronously on the main thread; key delivery runs on a
    /// worker thread and delivers its result back onto the main queue.
    pub fn attempt_unlock<F>(&self, allow_platform_sso: bool, on_complete: F)
    where
        F: FnOnce(UnlockResult) + Send + 'static,
    {
        if self
            .in_flight
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            on_complete(UnlockResult::Skipped("已有解锁尝试进行中".into()));
            return;
        }
        let release = |flag: &AtomicBool| flag.store(false, Ordering::SeqCst);

        if !permissions::accessibility_trusted() {
            release(&self.in_flight);
            on_complete(UnlockResult::Skipped("缺少「辅助功能」权限".into()));
            return;
        }
        if !permissions::post_event_access() {
            release(&self.in_flight);
            on_complete(UnlockResult::Skipped("缺少「Post Event Access」权限".into()));
            return;
        }
        let Some(password) = KeychainStore::read_password().filter(|p| !p.is_empty()) else {
            release(&self.in_flight);
            on_complete(UnlockResult::Skipped("尚未在钥匙串中保存登录密码".into()));
            return;
        };
        if !screen_lock::is_locked_for_safety() {
            release(&self.in_flight);
            on_complete(UnlockResult::Skipped("当前不在锁屏状态".into()));
            return;
        }
        let Some(target) = unlock_target::current_on_main(allow_platform_sso) else {
            release(&self.in_flight);
            on_complete(UnlockResult::Skipped(
                "前台不是受信任的 loginwindow 锁屏界面".into(),
            ));
            return;
        };
        let Some(focus) = unlock_target::focused_secure_text_field(target.pid) else {
            release(&self.in_flight);
            on_complete(UnlockResult::Skipped(
                "焦点不在原生密码框（AXSecureTextField）".into(),
            ));
            return;
        };

        let in_flight = Arc::clone(&self.in_flight);
        let failures = Arc::clone(&self.consecutive_failures);
        thread::Builder::new()
            .name("nearkey-unlock".into())
            .spawn(move || {
                let result = deliver(&password, &target, &focus, allow_platform_sso);
                match result {
                    UnlockResult::Success => {
                        failures.store(0, Ordering::SeqCst);
                    }
                    UnlockResult::Failed(_) => {
                        failures.fetch_add(1, Ordering::SeqCst);
                    }
                    UnlockResult::Skipped(_) => {}
                }
                in_flight.store(false, Ordering::SeqCst);
                run_on_main_async(move || on_complete(result));
            })
            .expect("spawn unlock thread");
    }
}

fn deliver(
    password: &str,
    target: &UnlockTarget,
    expected_focus: &OwnedAXElement,
    allow_platform_sso: bool,
) -> UnlockResult {
    let source = unsafe { CGEventSourceCreate(K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE) };
    let utf16: Vec<u16> = password.encode_utf16().collect();

    for unit in utf16 {
        if let Some(reason) = revalidate_on_main(target, expected_focus, allow_platform_sso) {
            if !source.is_null() {
                unsafe { CFRelease(source) };
            }
            return UnlockResult::Failed(reason);
        }
        send_unicode(unit, target.pid, source);
        thread::sleep(Duration::from_millis(12));
    }

    if let Some(reason) = revalidate_on_main(target, expected_focus, allow_platform_sso) {
        if !source.is_null() {
            unsafe { CFRelease(source) };
        }
        return UnlockResult::Failed(reason);
    }

    unsafe {
        let down = CGEventCreateKeyboardEvent(source, VIRTUAL_KEY_RETURN, true);
        let up = CGEventCreateKeyboardEvent(source, VIRTUAL_KEY_RETURN, false);
        if !down.is_null() && !up.is_null() {
            CGEventPostToPid(target.pid, down);
            CGEventPostToPid(target.pid, up);
        }
        if !down.is_null() {
            CFRelease(down);
        }
        if !up.is_null() {
            CFRelease(up);
        }
        if !source.is_null() {
            CFRelease(source);
        }
    }

    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if screen_lock::authoritative_snapshot().0 == Some(false) {
            return UnlockResult::Success;
        }
        thread::sleep(Duration::from_millis(150));
    }
    UnlockResult::Failed("已投递密码但 3 秒内未观察到解锁".into())
}

fn revalidate_on_main(
    target: &UnlockTarget,
    expected_focus: &OwnedAXElement,
    allow_platform_sso: bool,
) -> Option<String> {
    if !screen_lock::is_locked_for_safety() {
        return Some("投递途中锁屏状态变化，已中止".into());
    }
    let expected_pid = target.pid;
    let current_ok = run_on_main_sync(move || {
        unlock_target::current_on_main(allow_platform_sso)
            .map(|t| t.pid == expected_pid)
            .unwrap_or(false)
    });
    if !current_ok {
        return Some("受信任的锁屏界面不再在前台，已中止".into());
    }
    let Some(focus) = unlock_target::focused_secure_text_field(target.pid) else {
        return Some("焦点不再是原生密码框，已中止".into());
    };
    if !expected_focus.same_as(&focus) {
        return Some("焦点元素已改变，已中止".into());
    }
    None
}

fn send_unicode(unit: u16, pid: i32, source: CGEventSourceRef) {
    unsafe {
        let down = CGEventCreateKeyboardEvent(source, 0, true);
        let up = CGEventCreateKeyboardEvent(source, 0, false);
        if !down.is_null() && !up.is_null() {
            CGEventKeyboardSetUnicodeString(down, 1, &unit);
            CGEventKeyboardSetUnicodeString(up, 1, &unit);
            CGEventPostToPid(pid, down);
            CGEventPostToPid(pid, up);
        }
        if !down.is_null() {
            CFRelease(down);
        }
        if !up.is_null() {
            CFRelease(up);
        }
    }
}
