mod ble_monitor;
mod coordinator;
mod keychain;
mod log;
mod login_item;
mod onboarding_window;
mod permissions;
mod screen_lock;
mod settings;
mod settings_window;
mod status_menu;
mod system_actions;
mod ui_helpers;
mod unlock_controller;
mod unlock_target;
mod updater;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{define_class, msg_send, MainThreadOnly};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate};
use objc2_foundation::{MainThreadMarker, NSNotification, NSObject, NSObjectProtocol};

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NKAppDelegate"]
    struct NKAppDelegate;

    unsafe impl NSObjectProtocol for NKAppDelegate {}

    unsafe impl NSApplicationDelegate for NKAppDelegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn application_did_finish_launching(&self, _notification: &NSNotification) {
            let mtm = MainThreadMarker::from(self);
            coordinator::init_coordinator(mtm);
        }

        #[unsafe(method(applicationWillTerminate:))]
        fn application_will_terminate(&self, _notification: &NSNotification) {
            coordinator::shutdown_coordinator();
        }

        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn should_terminate_after_last_window_closed(&self, _sender: &NSApplication) -> bool {
            false
        }

        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn should_handle_reopen(&self, _sender: &NSApplication, has_visible: bool) -> bool {
            if !has_visible {
                coordinator::with_coordinator(coordinator::Coordinator::show_settings);
            }
            true
        }
    }
);

impl NKAppDelegate {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("PANIC: {info}");
        log::write("panic", &msg);
        eprintln!("{msg}");
    }));

    if std::env::args().any(|a| a == "--version") {
        println!("NearKey {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let mtm = MainThreadMarker::new().expect("NearKey must run on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let delegate = NKAppDelegate::new(mtm);
    let proto = ProtocolObject::from_ref(&*delegate);
    app.setDelegate(Some(proto));
    app.run();
}
