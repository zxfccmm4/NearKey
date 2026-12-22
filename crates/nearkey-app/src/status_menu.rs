//! Menu bar status item (`NSStatusItem`) with dynamic SF Symbols and status menu.

use crate::coordinator::{with_coordinator, Coordinator};
use nearkey_core::Presence;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadOnly};
use objc2_app_kit::{NSImage, NSMenu, NSMenuDelegate, NSMenuItem, NSStatusBar, NSStatusItem};
use objc2_foundation::{MainThreadMarker, NSObject, NSObjectProtocol, NSString};

struct MenuDelegateIvars {
    target: Retained<NKMenuTarget>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NKMenuTarget"]
    struct NKMenuTarget;

    unsafe impl NSObjectProtocol for NKMenuTarget {}

    impl NKMenuTarget {
        #[unsafe(method(manualLock:))]
        fn manual_lock(&self, _sender: Option<&AnyObject>) {
            with_coordinator(|c| c.manual_lock());
        }

        #[unsafe(method(togglePause:))]
        fn toggle_pause(&self, _sender: Option<&AnyObject>) {
            with_coordinator(|c| c.toggle_pause());
        }

        #[unsafe(method(showSettings:))]
        fn show_settings(&self, _sender: Option<&AnyObject>) {
            with_coordinator(|c| c.show_settings());
        }

        #[unsafe(method(showOnboarding:))]
        fn show_onboarding(&self, _sender: Option<&AnyObject>) {
            with_coordinator(|c| c.show_onboarding());
        }

        #[unsafe(method(quitApp:))]
        fn quit_app(&self, _sender: Option<&AnyObject>) {
            with_coordinator(Coordinator::quit);
        }
    }
);

impl NKMenuTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = MenuDelegateIvars]
    #[name = "NKStatusMenuDelegate"]
    struct NKStatusMenuDelegate;

    unsafe impl NSObjectProtocol for NKStatusMenuDelegate {}

    unsafe impl NSMenuDelegate for NKStatusMenuDelegate {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            let mtm = MainThreadMarker::from(self);
            menu.removeAllItems();
            let target = &*self.ivars().target;

            let (presence_zh, paused, device_name, rssi_text, last_event) = with_coordinator(|c| {
                let m = &c.model;
                (
                    m.presence.display_zh(),
                    m.is_paused,
                    m.selected_device_name().to_string(),
                    m.rssi_text(),
                    m.last_event.clone(),
                )
            })
            .unwrap_or(("未知", false, "未选择设备".into(), "—".into(), "—".into()));

            let header_title = format!(
                "NearKey · {}{}",
                presence_zh,
                if paused { "（已暂停）" } else { "" }
            );
            let header = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    mtm.alloc(),
                    &NSString::from_str(&header_title),
                    None,
                    &NSString::from_str(""),
                )
            };
            header.setEnabled(false);
            menu.addItem(&header);

            let device = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    mtm.alloc(),
                    &NSString::from_str(&format!("设备：{device_name}")),
                    None,
                    &NSString::from_str(""),
                )
            };
            device.setEnabled(false);
            menu.addItem(&device);

            let rssi = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    mtm.alloc(),
                    &NSString::from_str(&format!("{rssi_text} · {last_event}")),
                    None,
                    &NSString::from_str(""),
                )
            };
            rssi.setEnabled(false);
            menu.addItem(&rssi);

            menu.addItem(&NSMenuItem::separatorItem(mtm));

            let add_item = |title: &str, action: objc2::runtime::Sel, key: &str| {
                let item = unsafe {
                    NSMenuItem::initWithTitle_action_keyEquivalent(
                        mtm.alloc(),
                        &NSString::from_str(title),
                        Some(action),
                        &NSString::from_str(key),
                    )
                };
                unsafe { item.setTarget(Some(target)) };
                menu.addItem(&item);
            };

            add_item("立即锁定", sel!(manualLock:), "");
            add_item(if paused { "恢复监测" } else { "暂停监测" }, sel!(togglePause:), "");
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            add_item("设置…", sel!(showSettings:), ",");
            add_item("首次配置向导…", sel!(showOnboarding:), "");
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            add_item("退出 NearKey", sel!(quitApp:), "q");
        }
    }
);

impl NKStatusMenuDelegate {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let target = NKMenuTarget::new(mtm);
        let this = mtm.alloc::<Self>().set_ivars(MenuDelegateIvars { target });
        unsafe { msg_send![super(this), init] }
    }
}

pub struct StatusMenuController {
    status_item: Retained<NSStatusItem>,
    _menu: Retained<NSMenu>,
    _delegate: Retained<NKStatusMenuDelegate>,
}

impl StatusMenuController {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let bar = NSStatusBar::systemStatusBar();
        let status_item: Retained<NSStatusItem> =
            unsafe { msg_send![&*bar, statusItemWithLength: -1.0_f64] };
        let menu = NSMenu::new(mtm);
        let delegate = NKStatusMenuDelegate::new(mtm);
        let proto = objc2::runtime::ProtocolObject::from_ref(&*delegate);
        menu.setDelegate(Some(proto));
        status_item.setMenu(Some(&menu));
        Self {
            status_item,
            _menu: menu,
            _delegate: delegate,
        }
    }

    pub fn refresh(&self, presence: Presence, is_paused: bool, smoothed_rssi: Option<i32>) {
        let symbol = if is_paused {
            "pause.circle"
        } else {
            match presence {
                Presence::Near => "lock.open.fill",
                Presence::Away => "lock.fill",
                Presence::Unknown => "lock.circle",
            }
        };
        let desc = format!("NearKey {}", presence.display_zh());
        if let Some(button) = self.status_item.button(MainThreadMarker::new().unwrap()) {
            let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &NSString::from_str(symbol),
                Some(&NSString::from_str(&desc)),
            );
            if let Some(img) = image {
                img.setTemplate(true);
                button.setImage(Some(&img));
            }
            let tip = match smoothed_rssi {
                Some(r) => format!("NearKey · {} · {r} dBm", presence.display_zh()),
                None => format!("NearKey · {}", presence.display_zh()),
            };
            button.setToolTip(Some(&NSString::from_str(&tip)));
        }
    }
}
