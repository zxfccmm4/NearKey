//! macOS 26 Liquid Glass System Settings–style dual-pane window:
//! frosted sidebar navigation on the left, clean focused canvas on the right.

use crate::coordinator::{with_coordinator, Coordinator};
use crate::permissions;
use crate::settings::AppModel;
use crate::ui_helpers as ui;
use nearkey_core::{DistanceEstimate, DistancePreset, Presence};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSButton, NSColor, NSControlSize, NSScrollView, NSSecureTextField,
    NSSegmentedControl, NSSlider, NSStackView, NSStepper, NSSwitch, NSTextField, NSView, NSWindow,
    NSWindowStyleMask,
};
use objc2_foundation::{
    MainThreadMarker, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};
use std::cell::{Cell, RefCell};

struct NavItem {
    title: &'static str,
    symbol: &'static str,
    tile_icon: &'static str,
    top_rgb: (f64, f64, f64),
    bot_rgb: (f64, f64, f64),
}

const NAV_ITEMS: [NavItem; 7] = [
    NavItem {
        title: "概览",
        symbol: "gauge.with.dots.needle.33percent",
        tile_icon: "icons/ui/nav-radar.png",
        top_rgb: (0.24, 0.63, 1.00),
        bot_rgb: (0.04, 0.42, 1.00),
    },
    NavItem {
        title: "设备",
        symbol: "iphone.and.arrow.forward",
        tile_icon: "icons/ui/nav-devices.png",
        top_rgb: (0.49, 0.51, 1.00),
        bot_rgb: (0.29, 0.32, 0.91),
    },
    NavItem {
        title: "距离与规则",
        symbol: "ruler",
        tile_icon: "icons/ui/nav-ruler.png",
        top_rgb: (0.20, 0.78, 0.85),
        bot_rgb: (0.05, 0.61, 0.69),
    },
    NavItem {
        title: "安全与解锁",
        symbol: "lock.shield",
        tile_icon: "icons/ui/nav-lock.png",
        top_rgb: (0.29, 0.85, 0.47),
        bot_rgb: (0.12, 0.66, 0.29),
    },
    NavItem {
        title: "权限与诊断",
        symbol: "checkmark.shield",
        tile_icon: "icons/ui/nav-shield.png",
        top_rgb: (1.00, 0.70, 0.25),
        bot_rgb: (0.95, 0.49, 0.09),
    },
    NavItem {
        title: "运行日志",
        symbol: "doc.text.magnifyingglass",
        tile_icon: "icons/ui/nav-logs.png",
        top_rgb: (0.35, 0.60, 0.96),
        bot_rgb: (0.18, 0.42, 0.82),
    },
    NavItem {
        title: "关于",
        symbol: "info.circle",
        tile_icon: "icons/about/nav-about.png",
        top_rgb: (0.46, 0.52, 0.62),
        bot_rgb: (0.28, 0.33, 0.42),
    },
];

struct AboutLinkSpec {
    title: &'static str,
    subtitle: &'static str,
    icon_path: &'static str,
    fallback_symbol: &'static str,
    url: &'static str,
}

const ABOUT_SOCIAL_LINKS: [AboutLinkSpec; 5] = [
    AboutLinkSpec {
        title: "官方网站",
        subtitle: "github.com/zxfccmm4/NearKey",
        icon_path: "icons/about/web-brand.png",
        fallback_symbol: "safari.fill",
        url: "https://github.com/zxfccmm4/NearKey",
    },
    AboutLinkSpec {
        title: "在 X (Twitter) 关注",
        subtitle: "@st7evechou",
        icon_path: "icons/about/x-brand.png",
        fallback_symbol: "at",
        url: "https://twitter.com/st7evechou",
    },
    AboutLinkSpec {
        title: "加入 Telegram",
        subtitle: "@st7eve",
        icon_path: "icons/about/telegram-brand.png",
        fallback_symbol: "paperplane.fill",
        url: "https://t.me/st7eve",
    },
    AboutLinkSpec {
        title: "发送反馈邮件",
        subtitle: "zxfccmm@gmail.com",
        icon_path: "icons/about/mail-brand.png",
        fallback_symbol: "envelope.fill",
        url: "mailto:zxfccmm@gmail.com?subject=Feedback%20for%20NearKey",
    },
    AboutLinkSpec {
        title: "GitHub 开源仓库",
        subtitle: "github.com/zxfccmm4/NearKey",
        icon_path: "icons/about/github-brand.png",
        fallback_symbol: "chevron.left.forwardslash.chevron.right",
        url: "https://github.com/zxfccmm4/NearKey",
    },
];

const ABOUT_ACK_LINKS: [AboutLinkSpec; 4] = [
    AboutLinkSpec {
        title: "Rust & Cargo 生态",
        subtitle: "serde · serde_json · chrono · core-foundation · io-kit-sys · security-framework-sys",
        icon_path: "icons/about/rust-brand.png",
        fallback_symbol: "wrench.and.screwdriver.fill",
        url: "https://www.rust-lang.org",
    },
    AboutLinkSpec {
        title: "objc2 原生桥接",
        subtitle: "objc2 · objc2-app-kit · objc2-foundation · objc2-quartz-core (MIT)",
        icon_path: "icons/about/github-brand.png",
        fallback_symbol: "cpu.fill",
        url: "https://github.com/madsmtm/objc2",
    },
    AboutLinkSpec {
        title: "Apple 原生框架",
        subtitle: "AppKit · CoreBluetooth · CoreGraphics · ApplicationServices · IOKit · Security",
        icon_path: "icons/about/apple-brand.png",
        fallback_symbol: "apple.logo",
        url: "https://developer.apple.com",
    },
    AboutLinkSpec {
        title: "Swift v0.1.0 历史基线",
        subtitle: "早期 SwiftUI / AppKit 原型（保留于 git 历史 2d838cb）",
        icon_path: "icons/about/swift-brand.png",
        fallback_symbol: "swift",
        url: "https://github.com/zxfccmm4/NearKey/tree/2d838cb",
    },
];

const ABOUT_LEGAL_URLS: [&str; 2] = [
    "https://github.com/zxfccmm4/NearKey/blob/main/LICENSE",
    "https://github.com/zxfccmm4/NearKey/releases",
];

fn copy_text_to_clipboard(text: &str) {
    unsafe {
        let pb_cls = objc2::class!(NSPasteboard);
        let pb: *mut AnyObject = msg_send![pb_cls, generalPasteboard];
        if !pb.is_null() {
            let _: isize = msg_send![pb, clearContents];
            let ns_type = NSString::from_str("public.utf8-plain-text");
            let ns_val = NSString::from_str(text);
            let _: bool = msg_send![pb, setString: &*ns_val, forType: &*ns_type];
        }
    }
}

fn open_external_url(url_str: &str) {
    if let Some(url) = objc2_foundation::NSURL::URLWithString(&NSString::from_str(url_str)) {
        let _ = objc2_app_kit::NSWorkspace::sharedWorkspace().openURL(&url);
    }
}

fn system_diagnostics_line() -> String {
    let ver: Retained<NSString> = unsafe {
        let pi: *mut AnyObject = msg_send![objc2::class!(NSProcessInfo), processInfo];
        msg_send![pi, operatingSystemVersionString]
    };
    let arch = if cfg!(target_arch = "aarch64") {
        "Apple Silicon"
    } else if cfg!(target_arch = "x86_64") {
        "Intel"
    } else {
        "Mac"
    };
    format!("NearKey {} (2) · macOS {} ({arch})", crate::updater::CURRENT_VERSION, ver)
}

fn match_log_filter(ev: &crate::log::ParsedLogEvent, mode: usize) -> bool {
    match mode {
        1 => ev.kind == crate::log::LogEventKind::Lock,
        2 => ev.kind == crate::log::LogEventKind::Unlock,
        3 => !ev.is_noise && ev.kind == crate::log::LogEventKind::Presence,
        4 => ev.kind == crate::log::LogEventKind::Permission,
        5 => true,
        _ => !ev.is_noise,
    }
}

fn log_event_tint(ev: &crate::log::ParsedLogEvent) -> Retained<NSColor> {
    if ev.is_failure {
        return match ev.kind {
            crate::log::LogEventKind::Permission => NSColor::systemOrangeColor(),
            _ => NSColor::systemRedColor(),
        };
    }
    match ev.kind {
        crate::log::LogEventKind::Lock => NSColor::systemOrangeColor(),
        crate::log::LogEventKind::Unlock => NSColor::systemGreenColor(),
        crate::log::LogEventKind::Presence => NSColor::systemBlueColor(),
        crate::log::LogEventKind::Permission => NSColor::systemGreenColor(),
        crate::log::LogEventKind::Settings => NSColor::systemIndigoColor(),
        crate::log::LogEventKind::Warning => NSColor::systemRedColor(),
        crate::log::LogEventKind::System => NSColor::secondaryLabelColor(),
    }
}

fn build_log_event_row(mtm: MainThreadMarker, ev: &crate::log::ParsedLogEvent) -> Retained<NSView> {
    let tint = log_event_tint(ev);
    let row = ui::hstack(mtm, 11.0);

    // Leading rounded icon badge
    let badge = NSView::new(mtm);
    badge.setTranslatesAutoresizingMaskIntoConstraints(false);
    badge.setWantsLayer(true);
    if let Some(layer) = badge.layer() {
        let bg = ui::with_alpha(&tint, 0.14);
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: 9.0_f64];
            layer.setBackgroundColor(Some(&bg.CGColor()));
        }
        ui::set_continuous_curve(&layer);
    }
    let sym_view = ui::sf_icon(mtm, ev.kind.symbol(), 13.0, &tint);
    badge.addSubview(&sym_view);
    let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
        &objc2_foundation::NSArray::from_retained_slice(&[
            ui::eq_const(&badge.widthAnchor(), 32.0),
            ui::eq_const(&badge.heightAnchor(), 32.0),
            sym_view.centerXAnchor().constraintEqualToAnchor(&badge.centerXAnchor()),
            sym_view.centerYAnchor().constraintEqualToAnchor(&badge.centerYAnchor()),
        ]),
    );
    row.addArrangedSubview(&badge);

    // Center title + human-readable description
    let text_col = ui::vstack(mtm, 2.0);
    let title_row = ui::hstack(mtm, 7.0);
    let title_lbl = ui::body_semibold(mtm, &ev.title);
    title_row.addArrangedSubview(&title_lbl);
    let (chip, _) = ui::status_chip(mtm, &ev.badge, &tint);
    title_row.addArrangedSubview(&chip);
    text_col.addArrangedSubview(&title_row);

    let detail_lbl = ui::caption_label(mtm, &ev.detail);
    detail_lbl.setSelectable(true);
    text_col.addArrangedSubview(&detail_lbl);
    row.addArrangedSubview(&text_col);

    row.addArrangedSubview(&ui::spacer(mtm));

    // Trailing local timestamp
    let time_lbl = ui::label(
        mtm,
        &ev.time_short,
        &ui::mono_font(11.5),
        &NSColor::tertiaryLabelColor(),
    );
    time_lbl.setAlignment(objc2_app_kit::NSTextAlignment::Right);
    time_lbl.setToolTip(Some(&NSString::from_str(&ev.time_full)));
    time_lbl.setContentCompressionResistancePriority_forOrientation(
        1000.0,
        objc2_app_kit::NSLayoutConstraintOrientation::Horizontal,
    );
    row.addArrangedSubview(&time_lbl);

    let wrap = ui::inset_box(mtm, &row, 1.0, 0.0, 1.0, 0.0);
    wrap
}

struct DeviceRowWidgets {
    badge_slot: Retained<NSView>,
    name_label: Retained<NSTextField>,
    kind_label: Retained<NSTextField>,
    bars: [Retained<NSView>; 4],
    dist_label: Retained<NSTextField>,
    action_btn: Retained<NSButton>,
    row_wrap: Retained<NSView>,
    last_badge_key: (String, bool, bool),
    last_selected: bool,
    last_bar_level: i32,
}

fn format_device_subtitle(name: &str, is_named: bool, rssi: i32) -> String {
    format!(
        "{} · {} · {rssi} dBm",
        ui::device_kind_zh(name, is_named),
        ui::signal_tier_zh(rssi),
    )
}

fn build_device_row(
    mtm: MainThreadMarker,
    target: &NKSettingsTarget,
    idx: usize,
    dev: &crate::settings::DiscoveredDevice,
    is_selected: bool,
) -> DeviceRowWidgets {
    let row = ui::hstack(mtm, 12.0);
    let badge_slot = NSView::new(mtm);
    badge_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
    let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
        &objc2_foundation::NSArray::from_retained_slice(&[
            ui::eq_const(&badge_slot.widthAnchor(), 40.0),
            ui::eq_const(&badge_slot.heightAnchor(), 40.0),
        ]),
    );
    let dev_tint = if is_selected {
        Some(NSColor::systemGreenColor())
    } else {
        None
    };
    let badge = ui::device_stage_badge(mtm, &dev.name, dev.is_named, 40.0, dev_tint.as_deref());
    badge_slot.addSubview(&badge);
    let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
        &objc2_foundation::NSArray::from_retained_slice(&[
            badge.centerXAnchor().constraintEqualToAnchor(&badge_slot.centerXAnchor()),
            badge.centerYAnchor().constraintEqualToAnchor(&badge_slot.centerYAnchor()),
        ]),
    );
    row.addArrangedSubview(&badge_slot);

    let name_text = if dev.is_named {
        dev.name.clone()
    } else {
        format!("未命名 ({})", &dev.id[..8.min(dev.id.len())])
    };
    let name_col = ui::vstack(mtm, 1.5);
    let name_label = if is_selected {
        ui::body_semibold(mtm, &name_text)
    } else {
        ui::body_label(mtm, &name_text)
    };
    let kind_text = format_device_subtitle(&dev.name, dev.is_named, dev.rssi);
    let kind_label = ui::caption_label(mtm, &kind_text);
    name_col.addArrangedSubview(&name_label);
    name_col.addArrangedSubview(&kind_label);
    row.addArrangedSubview(&name_col);
    row.addArrangedSubview(&ui::spacer(mtm));

    let (bars_view, bars) = ui::reusable_signal_bars(mtm);
    ui::update_signal_bars(&bars, Some(dev.rssi));
    row.addArrangedSubview(&bars_view);
    let dist_label = ui::rssi_badge(mtm, &DistanceEstimate::describe(dev.rssi));
    let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
        &objc2_foundation::NSArray::from_retained_slice(&[ui::eq_const(
            &dist_label.widthAnchor(),
            62.0,
        )]),
    );
    row.addArrangedSubview(&dist_label);

    let action_btn = ui::capsule_asset_button(
        mtm,
        if is_selected { "监测中" } else { "选择" },
        None,
        Some(target),
        sel!(selectDeviceByTag:),
    );
    let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
        &objc2_foundation::NSArray::from_retained_slice(&[ui::eq_const(
            &action_btn.widthAnchor(),
            58.0,
        )]),
    );
    action_btn.setTag(idx as isize);
    action_btn.setEnabled(!is_selected);
    row.addArrangedSubview(&action_btn);
    let row_wrap = ui::selectable_row_container(mtm, &row, is_selected);

    DeviceRowWidgets {
        badge_slot,
        name_label,
        kind_label,
        bars,
        dist_label,
        action_btn,
        row_wrap,
        last_badge_key: (
            ui::device_asset_path(&dev.name, dev.is_named).to_string(),
            dev.is_named,
            is_selected,
        ),
        last_selected: is_selected,
        last_bar_level: ui::signal_level(dev.rssi),
    }
}

fn update_device_row_in_place(
    mtm: MainThreadMarker,
    row: &mut DeviceRowWidgets,
    idx: usize,
    dev: &crate::settings::DiscoveredDevice,
    is_selected: bool,
) {
    let badge_key = (
        ui::device_asset_path(&dev.name, dev.is_named).to_string(),
        dev.is_named,
        is_selected,
    );
    if row.last_badge_key != badge_key {
        row.last_badge_key = badge_key;
        let subs = row.badge_slot.subviews();
        for i in (0..subs.count()).rev() {
            subs.objectAtIndex(i).removeFromSuperview();
        }
        let dev_tint = if is_selected {
            Some(NSColor::systemGreenColor())
        } else {
            None
        };
        let badge = ui::device_stage_badge(mtm, &dev.name, dev.is_named, 40.0, dev_tint.as_deref());
        row.badge_slot.addSubview(&badge);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                badge.centerXAnchor().constraintEqualToAnchor(&row.badge_slot.centerXAnchor()),
                badge.centerYAnchor().constraintEqualToAnchor(&row.badge_slot.centerYAnchor()),
            ]),
        );
    }

    let name_text = if dev.is_named {
        dev.name.clone()
    } else {
        format!("未命名 ({})", &dev.id[..8.min(dev.id.len())])
    };
    ui::set_text_if_changed(&row.name_label, &name_text);

    let kind_text = format_device_subtitle(&dev.name, dev.is_named, dev.rssi);
    ui::set_text_if_changed(&row.kind_label, &kind_text);

    let bar_level = ui::signal_level(dev.rssi);
    if row.last_bar_level != bar_level {
        row.last_bar_level = bar_level;
        ui::update_signal_bars(&row.bars, Some(dev.rssi));
    }

    ui::set_text_if_changed(&row.dist_label, &DistanceEstimate::describe(dev.rssi));

    if row.action_btn.tag() != idx as isize {
        row.action_btn.setTag(idx as isize);
    }
    if row.last_selected != is_selected {
        row.last_selected = is_selected;
        let font = if is_selected {
            ui::semibold_font(13.0)
        } else {
            ui::system_font(13.0)
        };
        row.name_label.setFont(Some(&font));
        ui::set_button_title_if_changed(
            &row.action_btn,
            if is_selected { "已选择 ✓" } else { "选择" },
        );
        row.action_btn.setEnabled(!is_selected);
        ui::set_row_selected(&row.row_wrap, is_selected);
    }
}

struct SettingsTargetIvars {
    password_field: RefCell<Option<Retained<NSSecureTextField>>>,
    selected_tab: Cell<usize>,
    show_unnamed: Cell<bool>,
    /// 0=关键事件, 1=锁屏, 2=解锁, 3=接近/离开, 4=权限, 5=全部(含心跳)
    log_filter_mode: Cell<usize>,
    /// Toggle between visual timeline (false) and raw text log view (true).
    log_raw_mode: Cell<bool>,
    force_log_refresh: Cell<bool>,
    visible_device_ids: RefCell<Vec<String>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = SettingsTargetIvars]
    #[name = "NKSettingsTarget"]
    struct NKSettingsTarget;

    unsafe impl NSObjectProtocol for NKSettingsTarget {}

    impl NKSettingsTarget {
        #[unsafe(method(selectNav:))]
        fn select_nav(&self, sender: &NSButton) {
            let idx = sender.tag().max(0) as usize;
            self.ivars().selected_tab.set(idx);
            crate::unlock_controller::run_on_main_async(|| {
                with_coordinator(|c| c.refresh_settings_only());
            });
        }

        #[unsafe(method(openSecurityTab:))]
        fn open_security_tab(&self, _sender: Option<&AnyObject>) {
            self.ivars().selected_tab.set(3);
            crate::unlock_controller::run_on_main_async(|| {
                with_coordinator(|c| c.refresh_settings_only());
            });
        }

        #[unsafe(method(toggleShowUnnamed:))]
        fn toggle_show_unnamed(&self, _sender: Option<&AnyObject>) {
            self.ivars().show_unnamed.set(!self.ivars().show_unnamed.get());
            crate::unlock_controller::run_on_main_async(|| {
                with_coordinator(|c| c.refresh_settings_only());
            });
        }

        #[unsafe(method(toggleLaunchAtLogin:))]
        fn toggle_launch_at_login(&self, sender: &NSSwitch) {
            let on = sender.state() != 0;
            with_coordinator(|c| c.toggle_launch_at_login(on));
        }

        #[unsafe(method(toggleWakeOnProximity:))]
        fn toggle_wake_on_proximity(&self, sender: &NSSwitch) {
            let on = sender.state() != 0;
            with_coordinator(|c| c.toggle_wake_on_proximity(on));
        }

        #[unsafe(method(toggleAutoUnlock:))]
        fn toggle_auto_unlock(&self, sender: &NSSwitch) {
            let on = sender.state() != 0;
            with_coordinator(|c| c.toggle_auto_unlock(on));
        }

        #[unsafe(method(togglePlatformSSO:))]
        fn toggle_platform_sso(&self, sender: &NSSwitch) {
            let on = sender.state() != 0;
            with_coordinator(|c| c.toggle_platform_sso(on));
        }

        #[unsafe(method(clearDevice:))]
        fn clear_device(&self, _sender: Option<&AnyObject>) {
            crate::unlock_controller::run_on_main_async(|| {
                with_coordinator(Coordinator::clear_selected_device);
            });
        }

        #[unsafe(method(selectDeviceByTag:))]
        fn select_device_by_tag(&self, sender: &NSButton) {
            let idx = sender.tag();
            if idx < 0 {
                return;
            }
            let target_id = self
                .ivars()
                .visible_device_ids
                .borrow()
                .get(idx as usize)
                .cloned();
            if let Some(id) = target_id {
                crate::unlock_controller::run_on_main_async(move || {
                    with_coordinator(|c| {
                        if let Some(dev) = c.model.discovered.iter().find(|d| d.id == id).cloned() {
                            c.select_device(dev);
                        }
                    });
                });
            }
        }

        #[unsafe(method(selectPreset:))]
        fn select_preset(&self, sender: &NSSegmentedControl) {
            let preset = match sender.selectedSegment() {
                0 => DistancePreset::Near,
                2 => DistancePreset::Far,
                _ => DistancePreset::Standard,
            };
            with_coordinator(|c| c.select_preset(preset));
        }

        #[unsafe(method(unlockSliderChanged:))]
        fn unlock_slider_changed(&self, sender: &NSSlider) {
            let v = sender.intValue();
            with_coordinator(|c| {
                c.update_proximity(|cfg| cfg.unlock_rssi = v);
            });
        }

        #[unsafe(method(lockSliderChanged:))]
        fn lock_slider_changed(&self, sender: &NSSlider) {
            let v = sender.intValue();
            with_coordinator(|c| {
                c.update_proximity(|cfg| cfg.lock_rssi = v);
            });
        }

        #[unsafe(method(calibrateUnlock:))]
        fn calibrate_unlock(&self, _sender: Option<&AnyObject>) {
            with_coordinator(|c| {
                if let Some(rssi) = c.model.smoothed_rssi {
                    c.update_proximity(|cfg| cfg.unlock_rssi = rssi);
                }
            });
        }

        #[unsafe(method(calibrateLock:))]
        fn calibrate_lock(&self, _sender: Option<&AnyObject>) {
            with_coordinator(|c| {
                if let Some(rssi) = c.model.smoothed_rssi {
                    c.update_proximity(|cfg| cfg.lock_rssi = rssi);
                }
            });
        }

        #[unsafe(method(lockDelayChanged:))]
        fn lock_delay_changed(&self, sender: &NSStepper) {
            let v = sender.doubleValue();
            with_coordinator(|c| {
                c.update_proximity(|cfg| cfg.lock_delay = v);
            });
        }

        #[unsafe(method(noSignalChanged:))]
        fn no_signal_changed(&self, sender: &NSStepper) {
            let v = sender.doubleValue();
            with_coordinator(|c| {
                c.update_proximity(|cfg| cfg.no_signal_timeout = v);
            });
        }

        #[unsafe(method(windowSizeChanged:))]
        fn window_size_changed(&self, sender: &NSStepper) {
            let v = sender.intValue().max(1) as usize;
            with_coordinator(|c| {
                c.update_proximity(|cfg| {
                    cfg.smoothing_window = v;
                    if cfg.minimum_unlock_samples > v {
                        cfg.minimum_unlock_samples = v;
                    }
                });
            });
        }

        #[unsafe(method(minSamplesChanged:))]
        fn min_samples_changed(&self, sender: &NSStepper) {
            let v = sender.intValue().max(1) as usize;
            with_coordinator(|c| {
                c.update_proximity(|cfg| {
                    cfg.minimum_unlock_samples = v.min(cfg.smoothing_window);
                });
            });
        }

        #[unsafe(method(savePassword:))]
        fn save_password(&self, _sender: Option<&AnyObject>) {
            let pw = self
                .ivars()
                .password_field
                .borrow()
                .as_ref()
                .map(|f| f.stringValue().to_string())
                .unwrap_or_default();
            if let Some(f) = self.ivars().password_field.borrow().as_ref() {
                f.setStringValue(&NSString::from_str(""));
            }
            with_coordinator(|c| {
                c.save_password(&pw);
            });
        }

        #[unsafe(method(clearPassword:))]
        fn clear_password(&self, _sender: Option<&AnyObject>) {
            with_coordinator(Coordinator::clear_password);
        }

        #[unsafe(method(requestBluetooth:))]
        fn request_bluetooth(&self, _sender: Option<&AnyObject>) {
            with_coordinator(Coordinator::request_bluetooth_permission);
        }

        #[unsafe(method(openAccessibility:))]
        fn open_accessibility(&self, _sender: Option<&AnyObject>) {
            permissions::prompt_accessibility();
            permissions::open_accessibility_settings();
            crate::unlock_controller::run_on_main_async(|| {
                with_coordinator(|c| {
                    c.refresh_permissions();
                    c.refresh_ui();
                });
            });
        }

        #[unsafe(method(openPostEvent:))]
        fn open_post_event(&self, _sender: Option<&AnyObject>) {
            permissions::prompt_post_event();
            permissions::open_post_event_settings();
            crate::unlock_controller::run_on_main_async(|| {
                with_coordinator(|c| {
                    c.refresh_permissions();
                    c.refresh_ui();
                });
            });
        }

        #[unsafe(method(openInputMonitoring:))]
        fn open_input_monitoring(&self, _sender: Option<&AnyObject>) {
            permissions::prompt_listen_event();
            permissions::open_input_monitoring_settings();
            crate::unlock_controller::run_on_main_async(|| {
                with_coordinator(|c| {
                    c.refresh_permissions();
                    c.refresh_ui();
                });
            });
        }

        #[unsafe(method(openLogs:))]
        fn open_logs(&self, _sender: Option<&AnyObject>) {
            with_coordinator(|c| c.open_log_directory());
        }

        #[unsafe(method(openLogsTab:))]
        fn open_logs_tab(&self, _sender: Option<&AnyObject>) {
            self.ivars().selected_tab.set(5);
            crate::unlock_controller::run_on_main_async(|| {
                with_coordinator(|c| c.refresh_settings_only());
            });
        }

        #[unsafe(method(selectLogFilter:))]
        fn select_log_filter(&self, sender: &NSSegmentedControl) {
            let mode = sender.selectedSegment().clamp(0, 5) as usize;
            self.ivars().log_filter_mode.set(mode);
            crate::unlock_controller::run_on_main_async(|| {
                with_coordinator(|c| c.refresh_settings_only());
            });
        }

        #[unsafe(method(toggleLogRawMode:))]
        fn toggle_log_raw_mode(&self, _sender: Option<&AnyObject>) {
            self.ivars()
                .log_raw_mode
                .set(!self.ivars().log_raw_mode.get());
            crate::unlock_controller::run_on_main_async(|| {
                with_coordinator(|c| c.refresh_settings_only());
            });
        }

        #[unsafe(method(refreshLogsView:))]
        fn refresh_logs_view(&self, _sender: Option<&AnyObject>) {
            self.ivars().force_log_refresh.set(true);
            crate::unlock_controller::run_on_main_async(|| {
                with_coordinator(|c| c.refresh_settings_only());
            });
        }

        #[unsafe(method(copyLogs:))]
        fn copy_logs(&self, _sender: Option<&AnyObject>) {
            let mode = self.ivars().log_filter_mode.get();
            let (events, _) = crate::log::read_recent_events(240);
            let lines: Vec<String> = events
                .into_iter()
                .filter(|ev| match_log_filter(ev, mode))
                .map(|ev| ev.raw)
                .collect();
            let text = if lines.is_empty() {
                "（暂无匹配日志）".to_string()
            } else {
                lines.join("\n")
            };
            copy_text_to_clipboard(&text);
        }

        #[unsafe(method(clearLogs:))]
        fn clear_logs(&self, _sender: Option<&AnyObject>) {
            let _ = crate::log::clear_log_file();
            self.ivars().force_log_refresh.set(true);
            crate::unlock_controller::run_on_main_async(|| {
                with_coordinator(|c| c.refresh_settings_only());
            });
        }

        #[unsafe(method(resetStats:))]
        fn reset_stats(&self, _sender: Option<&AnyObject>) {
            with_coordinator(Coordinator::reset_stats);
        }

        #[unsafe(method(copyAboutVersion:))]
        fn copy_about_version(&self, _sender: Option<&AnyObject>) {
            copy_text_to_clipboard(&format!("NearKey {} (1)", crate::updater::CURRENT_VERSION));
        }

        #[unsafe(method(checkUpdates:))]
        fn check_updates(&self, _sender: Option<&AnyObject>) {
            with_coordinator(|c| c.check_for_updates(true));
        }

        #[unsafe(method(installUpdate:))]
        fn install_update(&self, _sender: Option<&AnyObject>) {
            with_coordinator(Coordinator::install_update_if_available);
        }

        #[unsafe(method(openUpdateRelease:))]
        fn open_update_release(&self, _sender: Option<&AnyObject>) {
            with_coordinator(|c| {
                let url = match &c.model.update_state {
                    crate::updater::UpdateState::Available(info) => info.html_url.clone(),
                    _ => crate::updater::RELEASES_PAGE_URL.to_string(),
                };
                open_external_url(&url);
            });
        }

        #[unsafe(method(toggleAutoCheckUpdates:))]
        fn toggle_auto_check_updates(&self, sender: &NSSwitch) {
            let on = sender.state() != 0;
            with_coordinator(|c| c.toggle_auto_check_updates(on));
        }

        #[unsafe(method(copyAboutSysInfo:))]
        fn copy_about_sys_info(&self, _sender: Option<&AnyObject>) {
            copy_text_to_clipboard(&system_diagnostics_line());
        }

        #[unsafe(method(openSocialLink:))]
        fn open_social_link(&self, sender: &NSButton) {
            let idx = sender.tag().max(0) as usize;
            if let Some(item) = ABOUT_SOCIAL_LINKS.get(idx) {
                open_external_url(item.url);
            }
        }

        #[unsafe(method(openAckLink:))]
        fn open_ack_link(&self, sender: &NSButton) {
            let idx = sender.tag().max(0) as usize;
            if let Some(item) = ABOUT_ACK_LINKS.get(idx) {
                open_external_url(item.url);
            }
        }

        #[unsafe(method(openLegalLink:))]
        fn open_legal_link(&self, sender: &NSButton) {
            let idx = sender.tag().max(0) as usize;
            if let Some(url) = ABOUT_LEGAL_URLS.get(idx) {
                open_external_url(url);
            }
        }
    }
);

impl NKSettingsTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(SettingsTargetIvars {
            password_field: RefCell::new(None),
            selected_tab: Cell::new(0),
            show_unnamed: Cell::new(false),
            log_filter_mode: Cell::new(0),
            log_raw_mode: Cell::new(false),
            force_log_refresh: Cell::new(true),
            visible_device_ids: RefCell::new(Vec::new()),
        });
        unsafe { msg_send![super(this), init] }
    }
}

pub struct SettingsWindow {
    window: Retained<NSWindow>,
    target: Retained<NKSettingsTarget>,
    nav_rows: Vec<(Retained<NSView>, Retained<NSButton>)>,
    page_views: Vec<Retained<NSStackView>>,
    page_title_label: Retained<NSTextField>,
    page_event_dot_slot: Retained<NSView>,
    page_event_label: Retained<NSTextField>,
    side_bt_dot_slot: Retained<NSView>,
    side_bt_label: Retained<NSTextField>,
    // Page 0: 概览
    hero_badge_slot: Retained<NSView>,
    hero_bars: [Retained<NSView>; 4],
    hero_presence_label: Retained<NSTextField>,
    hero_chip_wrap: Retained<NSView>,
    hero_chip_label: Retained<NSTextField>,
    hero_device_label: Retained<NSTextField>,
    hero_rssi_label: Retained<NSTextField>,
    hero_dist_label: Retained<NSTextField>,
    overview_zone_bar_slot: Retained<NSView>,
    overview_zone_summary: Retained<NSTextField>,
    overview_preset_picker: Retained<NSSegmentedControl>,
    overview_cal_btn: Retained<NSButton>,
    login_item_switch: Retained<NSSwitch>,
    login_item_status: Retained<NSTextField>,
    wake_switch: Retained<NSSwitch>,
    auto_unlock_sub: Retained<NSTextField>,
    auto_unlock_link_btn: Retained<NSButton>,
    // Page 1: 设备
    current_dev_section: Retained<NSView>,
    current_dev_badge_slot: Retained<NSView>,
    current_dev_name: Retained<NSTextField>,
    current_dev_sub: Retained<NSTextField>,
    current_dev_bars: [Retained<NSView>; 4],
    current_dev_dist: Retained<NSTextField>,
    current_dev_chip_wrap: Retained<NSView>,
    current_dev_chip_lbl: Retained<NSTextField>,
    toggle_unnamed_btn: Retained<NSButton>,
    device_list_card: Retained<NSStackView>,
    // Page 2: 距离与规则
    zone_bar_slot: Retained<NSView>,
    rule_preset_picker: Retained<NSSegmentedControl>,
    unlock_threshold_label: Retained<NSTextField>,
    unlock_slider: Retained<NSSlider>,
    lock_threshold_label: Retained<NSTextField>,
    lock_slider: Retained<NSSlider>,
    lock_delay_label: Retained<NSTextField>,
    lock_delay_stepper: Retained<NSStepper>,
    no_signal_label: Retained<NSTextField>,
    no_signal_stepper: Retained<NSStepper>,
    window_size_label: Retained<NSTextField>,
    window_size_stepper: Retained<NSStepper>,
    min_samples_label: Retained<NSTextField>,
    min_samples_stepper: Retained<NSStepper>,
    // Page 3: 安全与解锁
    auto_unlock_switch: Retained<NSSwitch>,
    platform_sso_switch: Retained<NSSwitch>,
    password_status_label: Retained<NSTextField>,
    clear_password_btn: Retained<NSButton>,
    unlock_result_label: Retained<NSTextField>,
    // Page 4: 权限与诊断
    perm_bt_icon_slot: Retained<NSView>,
    perm_bt_status: Retained<NSTextField>,
    perm_ax_icon_slot: Retained<NSView>,
    perm_ax_status: Retained<NSTextField>,
    perm_pe_icon_slot: Retained<NSView>,
    perm_pe_status: Retained<NSTextField>,
    perm_li_icon_slot: Retained<NSView>,
    perm_li_status: Retained<NSTextField>,
    stats_locks_label: Retained<NSTextField>,
    stats_auto_locks_label: Retained<NSTextField>,
    stats_unlocks_label: Retained<NSTextField>,
    diag_event_label: Retained<NSTextField>,
    diag_snapshot_label: Retained<NSTextField>,
    // Page 5: 运行日志（视觉时间线 + 可切换原始文本）
    log_stat_locks: Retained<NSTextField>,
    log_stat_auto: Retained<NSTextField>,
    log_stat_unlocks: Retained<NSTextField>,
    log_filter_picker: Retained<NSSegmentedControl>,
    log_mode_btn: Retained<NSButton>,
    log_timeline_card: Retained<NSView>,
    log_timeline_stack: Retained<NSStackView>,
    log_raw_card: Retained<NSView>,
    log_text_label: Retained<NSTextField>,
    log_meta_label: Retained<NSTextField>,
    // Page 6: 关于（软件更新）
    update_icon_slot: Retained<NSView>,
    update_title_label: Retained<NSTextField>,
    update_sub_label: Retained<NSTextField>,
    update_check_btn: Retained<NSButton>,
    update_install_wrap: Retained<NSView>,
    update_install_btn: Retained<NSButton>,
    update_release_btn: Retained<NSButton>,
    update_auto_switch: Retained<NSSwitch>,
    update_notes_wrap: Retained<NSView>,
    update_notes_label: Retained<NSTextField>,
    last_update_icon_kind: Cell<u8>,
    // Diff keys
    last_active_tab: Cell<Option<usize>>,
    last_hero_key: RefCell<(Presence, bool, String, bool)>,
    last_hero_bar_level: Cell<i32>,
    last_side_bt_ok: RefCell<Option<(i64, bool)>>,
    last_perm_icons: RefCell<(Option<bool>, Option<bool>, Option<bool>, Option<bool>)>,
    last_overview_zone_key: RefCell<(i32, i32, Option<i32>)>,
    last_distance_zone_key: RefCell<(i32, i32, Option<i32>)>,
    last_overview_presets: RefCell<Option<[bool; 3]>>,
    last_rule_presets: RefCell<Option<[bool; 3]>>,
    last_current_dev_key: RefCell<(String, bool, i32)>,
    last_current_dev_bar_level: Cell<i32>,
    device_rows: RefCell<Vec<DeviceRowWidgets>>,
    last_device_signature: RefCell<String>,
    last_log_refresh_at: RefCell<Option<std::time::Instant>>,
    last_log_filter: Cell<usize>,
    last_log_raw_mode: Cell<bool>,
    last_log_signature: RefCell<String>,
}

impl SettingsWindow {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::FullSizeContentView;
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(836.0, 632.0));
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                mtm.alloc(),
                rect,
                style,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        window.setTitle(&NSString::from_str("NearKey"));
        window.setMinSize(NSSize::new(760.0, 560.0));
        unsafe {
            let _: () = msg_send![&*window, setTitlebarAppearsTransparent: true];
            let _: () = msg_send![&*window, setTitleVisibility: 1_isize];
            let _: () = msg_send![&*window, setTitlebarSeparatorStyle: 0_isize];
            let _: () = msg_send![&*window, setMovableByWindowBackground: true];
            // Attach a unified toolbar so macOS 26 Tahoe places the traffic lights
            // concentrically inside the floating glass sidebar corner.
            let tb_cls = objc2::class!(NSToolbar);
            let tb_alloc: *mut AnyObject = msg_send![tb_cls, alloc];
            let tb_id = NSString::from_str("NearKeySettingsToolbar");
            let toolbar_raw: *mut AnyObject = msg_send![tb_alloc, initWithIdentifier: &*tb_id];
            if !toolbar_raw.is_null() {
                let toolbar = Retained::from_raw(toolbar_raw).unwrap();
                let _: () = msg_send![&*window, setToolbar: &*toolbar];
                let _: () = msg_send![&*window, setToolbarStyle: 3_isize]; // NSWindowToolbarStyleUnified
            }
            window.setReleasedWhenClosed(false);
        }
        window.center();

        let target = NKSettingsTarget::new(mtm);
        let args: Vec<String> = std::env::args().collect();
        if let Some(pos) = args.iter().position(|a| a == "--tab") {
            if let Some(idx_str) = args.get(pos + 1) {
                if let Ok(idx) = idx_str.parse::<usize>() {
                    target.ivars().selected_tab.set(idx.min(NAV_ITEMS.len() - 1));
                }
            }
        }

        // --- Left Floating Concentric Liquid Glass Sidebar (macOS 26 Tahoe) ---
        let sidebar_backdrop = ui::content_canvas_backdrop(mtm);
        let sidebar_glass = ui::floating_glass_sidebar(mtm, 18.0);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[ui::eq_const(
                &sidebar_backdrop.widthAnchor(),
                232.0,
            )]),
        );
        let side_stack = ui::vstack(mtm, 3.0);
        // Brand row using the real Icon Composer NearKey badge inside sidebar below traffic lights
        let brand = ui::hstack(mtm, 10.0);
        let brand_icon = ui::asset_image_view(
            mtm,
            "icons/nearkey-badge.png",
            34.0,
            Some("key.radiowaves.forward.fill"),
            Some(&NSColor::controlAccentColor()),
        );
        brand.addArrangedSubview(&brand_icon);
        let brand_text = ui::vstack(mtm, 0.0);
        brand_text.addArrangedSubview(&ui::body_semibold(mtm, "NearKey"));
        brand_text.addArrangedSubview(&ui::caption_label(
            mtm,
            &format!("近钥 · {}", crate::updater::CURRENT_VERSION),
        ));
        brand.addArrangedSubview(&brand_text);
        let brand_wrap = ui::inset_box(mtm, &brand, 0.0, 6.0, 12.0, 6.0);
        side_stack.addArrangedSubview(&brand_wrap);
        ui::pin_full_width(&brand_wrap, &side_stack);

        let brand_sep = ui::separator(mtm);
        let brand_sep_wrap = ui::inset_box(mtm, &brand_sep, 0.0, 6.0, 8.0, 6.0);
        side_stack.addArrangedSubview(&brand_sep_wrap);
        ui::pin_full_width(&brand_sep_wrap, &side_stack);

        let mut nav_rows = Vec::new();
        for (idx, item) in NAV_ITEMS.iter().enumerate() {
            let row_bg = NSView::new(mtm);
            row_bg.setTranslatesAutoresizingMaskIntoConstraints(false);
            row_bg.setWantsLayer(true);
            if let Some(layer) = row_bg.layer() {
                unsafe {
                    let _: () = msg_send![&*layer, setCornerRadius: 10.0_f64];
                }
                ui::set_continuous_curve(&layer);
            }
            let inner = ui::hstack(mtm, 9.0);
            let tile = ui::nav_icon_tile(
                mtm,
                item.tile_icon,
                item.top_rgb,
                item.bot_rgb,
                item.symbol,
            );
            inner.addArrangedSubview(&tile);
            let btn = ui::button(mtm, item.title, Some(&target), sel!(selectNav:));
            btn.setBordered(false);
            btn.setAlignment(objc2_app_kit::NSTextAlignment::Left);
            btn.setFont(Some(&ui::system_font(13.0)));
            btn.setTag(idx as isize);
            inner.addArrangedSubview(&btn);
            inner.addArrangedSubview(&ui::spacer(mtm));

            let wrap = ui::inset_box(mtm, &inner, 5.0, 8.0, 5.0, 8.0);
            row_bg.addSubview(&wrap);
            let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                &objc2_foundation::NSArray::from_retained_slice(&[
                    wrap.topAnchor().constraintEqualToAnchor(&row_bg.topAnchor()),
                    wrap.bottomAnchor().constraintEqualToAnchor(&row_bg.bottomAnchor()),
                    wrap.leadingAnchor().constraintEqualToAnchor(&row_bg.leadingAnchor()),
                    wrap.trailingAnchor().constraintEqualToAnchor(&row_bg.trailingAnchor()),
                    ui::eq_const(&row_bg.heightAnchor(), 34.0),
                ]),
            );
            side_stack.addArrangedSubview(&row_bg);
            ui::pin_full_width(&row_bg, &side_stack);
            nav_rows.push((row_bg, btn));
        }

        let side_bt_dot_slot = NSView::new(mtm);
        side_bt_dot_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                ui::eq_const(&side_bt_dot_slot.widthAnchor(), 8.0),
                ui::eq_const(&side_bt_dot_slot.heightAnchor(), 8.0),
            ]),
        );
        let init_dot = ui::status_dot(mtm, &NSColor::systemGrayColor(), 7.0);
        side_bt_dot_slot.addSubview(&init_dot);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                init_dot.centerXAnchor().constraintEqualToAnchor(&side_bt_dot_slot.centerXAnchor()),
                init_dot.centerYAnchor().constraintEqualToAnchor(&side_bt_dot_slot.centerYAnchor()),
            ]),
        );
        let side_bt_label = ui::label(
            mtm,
            "等待蓝牙状态",
            &ui::system_font(11.5),
            &NSColor::secondaryLabelColor(),
        );
        let side_footer_row = ui::hstack(mtm, 8.0);
        side_footer_row.addArrangedSubview(&side_bt_dot_slot);
        side_footer_row.addArrangedSubview(&side_bt_label);
        let side_footer_stack = ui::vstack(mtm, 8.0);
        let side_footer_sep = ui::separator(mtm);
        side_footer_stack.addArrangedSubview(&side_footer_sep);
        ui::pin_full_width(&side_footer_sep, &side_footer_stack);
        let side_footer_inner = ui::inset_box(mtm, &side_footer_row, 0.0, 8.0, 4.0, 8.0);
        side_footer_stack.addArrangedSubview(&side_footer_inner);
        ui::pin_full_width(&side_footer_inner, &side_footer_stack);

        let side_content = ui::vstack(mtm, 0.0);
        side_content.addArrangedSubview(&side_stack);
        ui::pin_full_width(&side_stack, &side_content);
        side_content.addArrangedSubview(&ui::spacer(mtm));
        side_content.addArrangedSubview(&side_footer_stack);
        ui::pin_full_width(&side_footer_stack, &side_content);
        let side_content_inset = ui::inset_box(mtm, &side_content, 44.0, 10.0, 10.0, 10.0);
        ui::set_glass_content(&sidebar_glass, &side_content_inset);

        let sb_host: Retained<NSView> = unsafe { msg_send![&*sidebar_backdrop, contentView] };
        sb_host.setTranslatesAutoresizingMaskIntoConstraints(false);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                sb_host.topAnchor().constraintEqualToAnchor(&sidebar_backdrop.topAnchor()),
                sb_host.bottomAnchor().constraintEqualToAnchor(&sidebar_backdrop.bottomAnchor()),
                sb_host.leadingAnchor().constraintEqualToAnchor(&sidebar_backdrop.leadingAnchor()),
                sb_host.trailingAnchor().constraintEqualToAnchor(&sidebar_backdrop.trailingAnchor()),
            ]),
        );
        sb_host.addSubview(&sidebar_glass);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                ui::eq_anchor_const(&sidebar_glass.topAnchor(), &sb_host.topAnchor(), 10.0),
                ui::eq_anchor_const(&sidebar_glass.bottomAnchor(), &sb_host.bottomAnchor(), -10.0),
                ui::eq_anchor_const(&sidebar_glass.leadingAnchor(), &sb_host.leadingAnchor(), 10.0),
                ui::eq_anchor_const(&sidebar_glass.trailingAnchor(), &sb_host.trailingAnchor(), -6.0),
            ]),
        );

        // --- Right Detail Pane (Clean solid macOS 26 content canvas, zero glass cards) ---
        let detail_bg = ui::content_canvas_backdrop(mtm);
        let page_title_label = ui::label(mtm, "概览", &ui::bold_font(22.0), &NSColor::labelColor());
        let (event_pill, page_event_dot_slot, page_event_label) = ui::toolbar_status_pill(mtm);
        let page_header = ui::hstack(mtm, 12.0);
        page_header.addArrangedSubview(&page_title_label);
        page_header.addArrangedSubview(&ui::spacer(mtm));
        page_header.addArrangedSubview(&event_pill);
        let page_title_wrap = ui::inset_box(mtm, &page_header, 24.0, 26.0, 12.0, 24.0);

        let scroll = NSScrollView::new(mtm);
        scroll.setHasVerticalScroller(true);
        let scroll_bg: Retained<NSColor> =
            unsafe { msg_send![objc2::class!(NSColor), underPageBackgroundColor] };
        scroll.setDrawsBackground(true);
        scroll.setBackgroundColor(&scroll_bg);
        scroll.setTranslatesAutoresizingMaskIntoConstraints(false);

        let flipped_doc = ui::NKFlippedView::new(mtm);
        flipped_doc.setTranslatesAutoresizingMaskIntoConstraints(false);
        let body_host = ui::vstack(mtm, 12.0);
        let body_inset = ui::inset_box(mtm, &body_host, 4.0, 24.0, 24.0, 24.0);
        flipped_doc.addSubview(&body_inset);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                body_inset.topAnchor().constraintEqualToAnchor(&flipped_doc.topAnchor()),
                body_inset.bottomAnchor().constraintEqualToAnchor(&flipped_doc.bottomAnchor()),
                body_inset.leadingAnchor().constraintEqualToAnchor(&flipped_doc.leadingAnchor()),
                body_inset.trailingAnchor().constraintEqualToAnchor(&flipped_doc.trailingAnchor()),
            ]),
        );

        // ===== Page 0: 概览 =====
        let page0 = ui::vstack(mtm, 13.0);
        let (hero_card, hero_stack) = ui::grouped_card(mtm);
        let hero_row = ui::hstack(mtm, 16.0);
        let hero_badge_slot = NSView::new(mtm);
        hero_badge_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                ui::eq_const(&hero_badge_slot.widthAnchor(), 74.0),
                ui::eq_const(&hero_badge_slot.heightAnchor(), 74.0),
            ]),
        );
        let initial_badge = ui::device_stage_badge(
            mtm,
            "",
            false,
            74.0,
            Some(&NSColor::systemGrayColor()),
        );
        hero_badge_slot.addSubview(&initial_badge);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                initial_badge.centerXAnchor().constraintEqualToAnchor(&hero_badge_slot.centerXAnchor()),
                initial_badge.centerYAnchor().constraintEqualToAnchor(&hero_badge_slot.centerYAnchor()),
            ]),
        );
        let hero_text = ui::vstack(mtm, 4.0);
        let hero_state_line = ui::hstack(mtm, 8.0);
        let hero_presence_label = ui::label(mtm, "等待信号", &ui::bold_font(22.0), &NSColor::labelColor());
        let (hero_chip_wrap, hero_chip_label) =
            ui::status_chip(mtm, "等待中", &NSColor::secondaryLabelColor());
        hero_state_line.addArrangedSubview(&hero_presence_label);
        hero_state_line.addArrangedSubview(&hero_chip_wrap);
        let hero_device_label = ui::label(
            mtm,
            "未选择设备",
            &ui::system_font(12.0),
            &NSColor::secondaryLabelColor(),
        );
        hero_text.addArrangedSubview(&hero_state_line);
        hero_text.addArrangedSubview(&hero_device_label);

        let hero_metrics = ui::hstack(mtm, 18.0);
        let rssi_col = ui::vstack(mtm, 3.0);
        rssi_col.setAlignment(objc2_app_kit::NSLayoutAttribute::Trailing);
        let hero_rssi_label = ui::rssi_badge(mtm, "—");
        hero_rssi_label.setFont(Some(&ui::mono_font(26.0)));
        hero_rssi_label.setTextColor(Some(&NSColor::labelColor()));
        hero_rssi_label.setContentCompressionResistancePriority_forOrientation(
            1000.0,
            objc2_app_kit::NSLayoutConstraintOrientation::Horizontal,
        );
        rssi_col.addArrangedSubview(&hero_rssi_label);

        let (hero_bars_view, hero_bars) = ui::reusable_signal_bars(mtm);
        let hero_bars_slot: Retained<NSView> =
            unsafe { Retained::cast_unchecked::<NSView>(hero_bars_view) };
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                ui::eq_const(&hero_bars_slot.widthAnchor(), 20.0),
                ui::eq_const(&hero_bars_slot.heightAnchor(), 16.0),
            ]),
        );
        let hero_dist_label = ui::label(
            mtm,
            "等待测距",
            &ui::system_font(11.5),
            &NSColor::secondaryLabelColor(),
        );
        let hero_sig_line = ui::hstack(mtm, 6.0);
        hero_sig_line.addArrangedSubview(&hero_bars_slot);
        hero_sig_line.addArrangedSubview(&hero_dist_label);
        rssi_col.addArrangedSubview(&hero_sig_line);

        hero_metrics.addArrangedSubview(&rssi_col);
        hero_row.addArrangedSubview(&hero_badge_slot);
        hero_row.addArrangedSubview(&hero_text);
        hero_row.addArrangedSubview(&ui::spacer(mtm));
        hero_row.addArrangedSubview(&hero_metrics);
        ui::add_card_row(mtm, &hero_stack, false, &hero_row);
        page0.addArrangedSubview(&hero_card);
        ui::pin_full_width(&hero_card, &page0);

        // Live Distance Zone + Quick Preset Strip inside Overview (Direction 01)
        let (ov_zone_card, ov_zone_stack) = ui::grouped_card(mtm);
        let ov_zone_box = ui::vstack(mtm, 8.0);
        let ov_zone_top = ui::hstack(mtm, 8.0);
        ov_zone_top.addArrangedSubview(&ui::body_semibold(mtm, "实时距离区间"));
        ov_zone_top.addArrangedSubview(&ui::spacer(mtm));
        let overview_zone_summary = ui::label(
            mtm,
            "靠近 ≈1.1 m 解锁 · 远离 ≈11.2 m 锁定",
            &ui::system_font(11.5),
            &NSColor::secondaryLabelColor(),
        );
        ov_zone_top.addArrangedSubview(&overview_zone_summary);

        let overview_zone_bar_slot = NSView::new(mtm);
        overview_zone_bar_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[ui::eq_const(
                &overview_zone_bar_slot.heightAnchor(),
                16.0,
            )]),
        );
        let ov_scale = ui::equal_scale_row(
            mtm,
            &["远 (>20 m)", "离开锁定区", "滞回防抖带", "靠近解锁区", "近 (<1 m)"],
            false,
        );

        ov_zone_box.addArrangedSubview(&ov_zone_top);
        ui::pin_full_width(&ov_zone_top, &ov_zone_box);
        ov_zone_box.addArrangedSubview(&overview_zone_bar_slot);
        ui::pin_full_width(&overview_zone_bar_slot, &ov_zone_box);
        ov_zone_box.addArrangedSubview(&ov_scale);
        ui::pin_full_width(&ov_scale, &ov_zone_box);
        ui::add_card_row(mtm, &ov_zone_stack, false, &ov_zone_box);

        let ov_preset_row = ui::hstack(mtm, 8.0);
        let overview_preset_picker = ui::glass_segmented_picker(
            mtm,
            &["近 · 1 m", "中 · 3 m", "远 · 5 m"],
            Some(1),
            Some(&target),
            sel!(selectPreset:),
        );
        ov_preset_row.addArrangedSubview(&overview_preset_picker);
        ov_preset_row.addArrangedSubview(&ui::spacer(mtm));
        let overview_cal_btn = ui::capsule_asset_button(
            mtm,
            "用当前信号校准",
            Some("icons/ui/radar-color.png"),
            Some(&target),
            sel!(calibrateUnlock:),
        );
        ov_preset_row.addArrangedSubview(&overview_cal_btn);
        ui::add_card_row(mtm, &ov_zone_stack, true, &ov_preset_row);
        page0.addArrangedSubview(&ov_zone_card);
        ui::pin_full_width(&ov_zone_card, &page0);

        let gen_hdr = ui::section_header_row(mtm, "通用", None);
        page0.addArrangedSubview(&gen_hdr);
        ui::pin_full_width(&gen_hdr, &page0);

        let (gen_card, gen_stack) = ui::grouped_card(mtm);
        let login_right = ui::hstack(mtm, 10.0);
        let login_item_status = ui::caption_label(mtm, "");
        let login_item_switch = ui::switch_control(mtm, false, Some(&target), sel!(toggleLaunchAtLogin:));
        login_right.addArrangedSubview(&login_item_status);
        login_right.addArrangedSubview(&login_item_switch);
        ui::add_card_row(mtm, &gen_stack, false, &ui::form_row(mtm, "登录时自动启动", None, &login_right));

        let wake_switch = ui::switch_control(mtm, true, Some(&target), sel!(toggleWakeOnProximity:));
        ui::add_card_row(
            mtm,
            &gen_stack,
            true,
            &ui::form_row(mtm, "靠近时唤醒显示器", Some("检测到你回到桌前时点亮屏幕"), &wake_switch),
        );

        let auto_unlock_sub = ui::caption_label(mtm, "默认关闭以保障安全 · 点击前往配置");
        let auto_unlock_link_btn = ui::button(mtm, "已关闭 ›", Some(&target), sel!(openSecurityTab:));
        auto_unlock_link_btn.setBordered(false);
        auto_unlock_link_btn.setControlSize(NSControlSize::Small);
        auto_unlock_link_btn.setFont(Some(&ui::system_font(12.5)));
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[ui::eq_const(
                &auto_unlock_link_btn.widthAnchor(),
                58.0,
            )]),
        );
        auto_unlock_link_btn.setAlignment(objc2_app_kit::NSTextAlignment::Right);
        unsafe {
            let _: () = msg_send![&*auto_unlock_link_btn, setContentTintColor: &*NSColor::secondaryLabelColor()];
        }
        let au_left = ui::vstack(mtm, 2.0);
        au_left.addArrangedSubview(&ui::body_label(mtm, "自动解锁"));
        au_left.addArrangedSubview(&auto_unlock_sub);
        let au_row = ui::hstack(mtm, 12.0);
        au_row.addArrangedSubview(&au_left);
        au_row.addArrangedSubview(&ui::spacer(mtm));
        au_row.addArrangedSubview(&auto_unlock_link_btn);
        ui::add_card_row(mtm, &gen_stack, true, &au_row);
        page0.addArrangedSubview(&gen_card);
        ui::pin_full_width(&gen_card, &page0);

        // ===== Page 1: 设备 (macOS System Settings–style: 当前监测 + 附近设备) =====
        let page1 = ui::vstack(mtm, 10.0);

        // Selected device pinned card (hidden when no device selected)
        let current_dev_section = ui::vstack(mtm, 6.0);
        let cur_hdr_actions = ui::hstack(mtm, 6.0);
        let clear_device_btn = ui::capsule_asset_button(
            mtm,
            "清除选择",
            None,
            Some(&target),
            sel!(clearDevice:),
        );
        cur_hdr_actions.addArrangedSubview(&clear_device_btn);
        let cur_hdr = ui::section_header_row(mtm, "当前监测", Some(&cur_hdr_actions));
        current_dev_section.addArrangedSubview(&cur_hdr);
        ui::pin_full_width(&cur_hdr, &current_dev_section);

        let (cur_card, cur_stack) = ui::grouped_card(mtm);
        let cur_row = ui::hstack(mtm, 12.0);
        let current_dev_badge_slot = NSView::new(mtm);
        current_dev_badge_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                ui::eq_const(&current_dev_badge_slot.widthAnchor(), 44.0),
                ui::eq_const(&current_dev_badge_slot.heightAnchor(), 44.0),
            ]),
        );
        cur_row.addArrangedSubview(&current_dev_badge_slot);
        let cur_text = ui::vstack(mtm, 2.0);
        let current_dev_name = ui::body_semibold(mtm, "未选择设备");
        let current_dev_sub = ui::caption_label(mtm, "等待设备广播…");
        cur_text.addArrangedSubview(&current_dev_name);
        cur_text.addArrangedSubview(&current_dev_sub);
        cur_row.addArrangedSubview(&cur_text);
        cur_row.addArrangedSubview(&ui::spacer(mtm));

        let (cur_bars_view, current_dev_bars) = ui::reusable_signal_bars(mtm);
        cur_row.addArrangedSubview(&cur_bars_view);
        let current_dev_dist = ui::rssi_badge(mtm, "—");
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[ui::eq_const(
                &current_dev_dist.widthAnchor(),
                62.0,
            )]),
        );
        cur_row.addArrangedSubview(&current_dev_dist);
        let (current_dev_chip_wrap, current_dev_chip_lbl) =
            ui::status_chip(mtm, "监测中 ✓", &NSColor::systemGreenColor());
        cur_row.addArrangedSubview(&current_dev_chip_wrap);
        let cur_wrap = ui::inset_box(mtm, &cur_row, 10.0, 14.0, 10.0, 14.0);
        cur_stack.addArrangedSubview(&cur_wrap);
        ui::pin_full_width(&cur_wrap, &cur_stack);
        current_dev_section.addArrangedSubview(&cur_card);
        ui::pin_full_width(&cur_card, &current_dev_section);
        page1.addArrangedSubview(&current_dev_section);
        ui::pin_full_width(&current_dev_section, &page1);

        // Nearby devices list card
        let dev_actions = ui::hstack(mtm, 6.0);
        let toggle_unnamed_btn = ui::capsule_asset_button(
            mtm,
            "显示未命名",
            None,
            Some(&target),
            sel!(toggleShowUnnamed:),
        );
        dev_actions.addArrangedSubview(&toggle_unnamed_btn);
        let dev_hdr = ui::section_header_row(mtm, "附近其他设备", Some(&dev_actions));
        page1.addArrangedSubview(&dev_hdr);
        ui::pin_full_width(&dev_hdr, &page1);

        let (dev_list_container, device_list_card) = ui::grouped_card(mtm);
        page1.addArrangedSubview(&dev_list_container);
        ui::pin_full_width(&dev_list_container, &page1);
        let current_dev_section: Retained<NSView> =
            unsafe { Retained::cast_unchecked::<NSView>(current_dev_section) };

        // ===== Page 2: 距离与规则 =====
        let page2 = ui::vstack(mtm, 10.0);
        let zone_hdr = ui::section_header_row(mtm, "信号区间可视化", None);
        page2.addArrangedSubview(&zone_hdr);
        ui::pin_full_width(&zone_hdr, &page2);

        let (zone_card, zone_stack) = ui::grouped_card(mtm);
        let zone_box = ui::vstack(mtm, 8.0);
        let zone_bar_slot = NSView::new(mtm);
        zone_bar_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[ui::eq_const(
                &zone_bar_slot.heightAnchor(),
                16.0,
            )]),
        );
        let zone_scale = ui::equal_scale_row(mtm, &["远 (>20 m)", "≈3.5 m", "近 (<1 m)"], true);

        let zone_legend = ui::hstack(mtm, 16.0);
        zone_legend.addArrangedSubview(&ui::colored_dot_legend(mtm, &NSColor::systemRedColor(), "离开锁定区"));
        zone_legend.addArrangedSubview(&ui::colored_dot_legend(mtm, &NSColor::systemOrangeColor(), "滞回防抖带"));
        zone_legend.addArrangedSubview(&ui::colored_dot_legend(mtm, &NSColor::systemGreenColor(), "靠近解锁区"));
        zone_legend.addArrangedSubview(&ui::spacer(mtm));
        zone_box.addArrangedSubview(&zone_bar_slot);
        ui::pin_full_width(&zone_bar_slot, &zone_box);
        zone_box.addArrangedSubview(&zone_scale);
        ui::pin_full_width(&zone_scale, &zone_box);
        zone_box.addArrangedSubview(&zone_legend);
        ui::pin_full_width(&zone_legend, &zone_box);
        ui::add_card_row(mtm, &zone_stack, false, &zone_box);

        let preset_row = ui::hstack(mtm, 8.0);
        let rule_labels: Vec<&str> = DistancePreset::ALL.iter().map(|p| p.title()).collect();
        let rule_preset_picker = ui::glass_segmented_picker(
            mtm,
            &rule_labels,
            Some(1),
            Some(&target),
            sel!(selectPreset:),
        );
        preset_row.addArrangedSubview(&rule_preset_picker);
        preset_row.addArrangedSubview(&ui::spacer(mtm));
        ui::add_card_row(mtm, &zone_stack, true, &preset_row);
        page2.addArrangedSubview(&zone_card);
        ui::pin_full_width(&zone_card, &page2);

        let (thresh_card, thresh_stack) = ui::grouped_card(mtm);
        let unlock_box = ui::vstack(mtm, 6.0);
        let unlock_top = ui::hstack(mtm, 8.0);
        let unlock_threshold_label = ui::body_label(mtm, "解锁距离：靠近至 ≈1.1 m 以内判定为在桌前");
        let cal_unlock_btn = ui::button(mtm, "用当前值校准", Some(&target), sel!(calibrateUnlock:));
        cal_unlock_btn.setControlSize(NSControlSize::Small);
        unlock_top.addArrangedSubview(&unlock_threshold_label);
        unlock_top.addArrangedSubview(&ui::spacer(mtm));
        unlock_top.addArrangedSubview(&cal_unlock_btn);
        let unlock_slider = unsafe {
            NSSlider::sliderWithValue_minValue_maxValue_target_action(
                -60.0,
                -100.0,
                -30.0,
                Some(&target),
                Some(sel!(unlockSliderChanged:)),
                mtm,
            )
        };
        unlock_slider.setTranslatesAutoresizingMaskIntoConstraints(false);
        unlock_box.addArrangedSubview(&unlock_top);
        ui::pin_full_width(&unlock_top, &unlock_box);
        unlock_box.addArrangedSubview(&unlock_slider);
        ui::pin_full_width(&unlock_slider, &unlock_box);
        ui::add_card_row(mtm, &thresh_stack, false, &unlock_box);

        let lock_box = ui::vstack(mtm, 6.0);
        let lock_top = ui::hstack(mtm, 8.0);
        let lock_threshold_label = ui::body_label(mtm, "锁定距离：远离至 ≈11.2 m 以外开始计时离开");
        let cal_lock_btn = ui::button(mtm, "用当前值校准", Some(&target), sel!(calibrateLock:));
        cal_lock_btn.setControlSize(NSControlSize::Small);
        lock_top.addArrangedSubview(&lock_threshold_label);
        lock_top.addArrangedSubview(&ui::spacer(mtm));
        lock_top.addArrangedSubview(&cal_lock_btn);
        let lock_slider = unsafe {
            NSSlider::sliderWithValue_minValue_maxValue_target_action(
                -80.0,
                -110.0,
                -40.0,
                Some(&target),
                Some(sel!(lockSliderChanged:)),
                mtm,
            )
        };
        lock_slider.setTranslatesAutoresizingMaskIntoConstraints(false);
        lock_box.addArrangedSubview(&lock_top);
        ui::pin_full_width(&lock_top, &lock_box);
        lock_box.addArrangedSubview(&lock_slider);
        ui::pin_full_width(&lock_slider, &lock_box);
        ui::add_card_row(mtm, &thresh_stack, true, &lock_box);
        page2.addArrangedSubview(&thresh_card);
        ui::pin_full_width(&thresh_card, &page2);

        let time_hdr = ui::section_header_row(mtm, "防抖与超时", None);
        page2.addArrangedSubview(&time_hdr);
        ui::pin_full_width(&time_hdr, &page2);

        let (timing_card, timing_stack) = ui::grouped_card(mtm);
        let mk_stepper = |title: &str, min: f64, max: f64, inc: f64, val: f64, action, add_sep| {
            let right = ui::hstack(mtm, 8.0);
            let lbl = ui::rssi_badge(mtm, "");
            let st = NSStepper::new(mtm);
            st.setMinValue(min);
            st.setMaxValue(max);
            st.setIncrement(inc);
            st.setDoubleValue(val);
            unsafe {
                st.setTarget(Some(&target));
                st.setAction(Some(action));
            }
            st.setTranslatesAutoresizingMaskIntoConstraints(false);
            right.addArrangedSubview(&lbl);
            right.addArrangedSubview(&st);
            ui::add_card_row(mtm, &timing_stack, add_sep, &ui::form_row(mtm, title, None, &right));
            (lbl, st)
        };
        let (lock_delay_label, lock_delay_stepper) =
            mk_stepper("锁定延迟", 0.0, 60.0, 1.0, 5.0, sel!(lockDelayChanged:), false);
        let (no_signal_label, no_signal_stepper) =
            mk_stepper("无信号超时", 5.0, 300.0, 5.0, 30.0, sel!(noSignalChanged:), true);
        let (window_size_label, window_size_stepper) =
            mk_stepper("平滑窗口大小", 1.0, 15.0, 1.0, 5.0, sel!(windowSizeChanged:), true);
        let (min_samples_label, min_samples_stepper) =
            mk_stepper("最少确认样本", 1.0, 15.0, 1.0, 4.0, sel!(minSamplesChanged:), true);
        page2.addArrangedSubview(&timing_card);
        ui::pin_full_width(&timing_card, &page2);

        // ===== Page 3: 安全与解锁 =====
        let page3 = ui::vstack(mtm, 10.0);
        let (sec_card, sec_stack) = ui::grouped_card(mtm);
        let auto_unlock_switch = ui::switch_control(mtm, false, Some(&target), sel!(toggleAutoUnlock:));
        let au_row_inner = ui::hstack(mtm, 12.0);
        au_row_inner.addArrangedSubview(&ui::asset_image_view(
            mtm,
            "icons/ui/shield-color.png",
            24.0,
            Some("lock.shield"),
            Some(&NSColor::systemGreenColor()),
        ));
        au_row_inner.addArrangedSubview(&ui::form_row(
            mtm,
            "靠近时自动解锁",
            Some("仅在真实信号离开后再靠近时触发；连续失败 2 次自动清除密码"),
            &auto_unlock_switch,
        ));
        ui::add_card_row(mtm, &sec_stack, false, &au_row_inner);

        let platform_sso_switch = ui::switch_control(mtm, false, Some(&target), sel!(togglePlatformSSO:));
        let sso_row_inner = ui::hstack(mtm, 12.0);
        sso_row_inner.addArrangedSubview(&ui::asset_image_view(
            mtm,
            "icons/ui/settings-color.png",
            24.0,
            Some("gearshape"),
            Some(&NSColor::secondaryLabelColor()),
        ));
        sso_row_inner.addArrangedSubview(&ui::form_row(
            mtm,
            "兼容 Platform SSO 锁屏界面",
            Some("仅在确认锁屏由 PlatformSSO 托管时开启"),
            &platform_sso_switch,
        ));
        ui::add_card_row(mtm, &sec_stack, true, &sso_row_inner);
        page3.addArrangedSubview(&sec_card);
        ui::pin_full_width(&sec_card, &page3);

        let pw_hdr = ui::section_header_row(mtm, "钥匙串登录密码", None);
        page3.addArrangedSubview(&pw_hdr);
        ui::pin_full_width(&pw_hdr, &page3);

        let (pw_card, pw_stack) = ui::grouped_card(mtm);
        let pw_input_row = ui::hstack(mtm, 10.0);
        pw_input_row.addArrangedSubview(&ui::asset_image_view(
            mtm,
            "icons/ui/lock-color.png",
            24.0,
            Some("key.fill"),
            Some(&NSColor::systemOrangeColor()),
        ));
        let pw_field = ui::secure_field(mtm, "输入 Mac 登录密码");
        pw_input_row.addArrangedSubview(&pw_field);
        let save_pw_btn = ui::capsule_asset_button(mtm, "保存", None, Some(&target), sel!(savePassword:));
        pw_input_row.addArrangedSubview(&save_pw_btn);
        *target.ivars().password_field.borrow_mut() = Some(pw_field);
        ui::add_card_row(mtm, &pw_stack, false, &pw_input_row);

        let password_status_label = ui::caption_label(mtm, "钥匙串中尚未保存登录密码");
        let clear_password_btn =
            ui::capsule_asset_button(mtm, "清除密码", None, Some(&target), sel!(clearPassword:));
        let pw_status_row = ui::hstack(mtm, 8.0);
        pw_status_row.addArrangedSubview(&password_status_label);
        pw_status_row.addArrangedSubview(&ui::spacer(mtm));
        pw_status_row.addArrangedSubview(&clear_password_btn);
        ui::add_card_row(mtm, &pw_stack, true, &pw_status_row);
        page3.addArrangedSubview(&pw_card);
        ui::pin_full_width(&pw_card, &page3);

        let unlock_result_label = ui::caption_label(mtm, "最近一次解锁结果：—");
        page3.addArrangedSubview(&ui::inset_box(mtm, &unlock_result_label, 2.0, 14.0, 0.0, 0.0));

        // ===== Page 4: 权限与诊断 =====
        let page4 = ui::vstack(mtm, 10.0);
        let (perm_card, perm_stack) = ui::grouped_card(mtm);
        let mk_perm = |icon_path: &str, title: &str, subtitle: &str, action, add_sep| {
            let icon_slot = NSView::new(mtm);
            icon_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
            let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                &objc2_foundation::NSArray::from_retained_slice(&[
                    ui::eq_const(&icon_slot.widthAnchor(), 20.0),
                    ui::eq_const(&icon_slot.heightAnchor(), 20.0),
                ]),
            );
            let right = ui::hstack(mtm, 8.0);
            let status = ui::caption_label(mtm, "");
            let btn = ui::capsule_asset_button(mtm, "授权 / 重检", None, Some(&target), action);
            right.addArrangedSubview(&icon_slot);
            right.addArrangedSubview(&status);
            right.addArrangedSubview(&btn);

            let row = ui::hstack(mtm, 12.0);
            row.addArrangedSubview(&ui::asset_image_view(mtm, icon_path, 24.0, Some("checkmark.shield"), None));
            row.addArrangedSubview(&ui::form_row(mtm, title, Some(subtitle), &right));
            ui::add_card_row(mtm, &perm_stack, add_sep, &row);
            (icon_slot, status)
        };
        let (perm_bt_icon_slot, perm_bt_status) = mk_perm(
            "icons/ui/shield-color.png",
            "蓝牙",
            "扫描附近设备广播信号",
            sel!(requestBluetooth:),
            false,
        );
        let (perm_ax_icon_slot, perm_ax_status) = mk_perm(
            "icons/ui/settings-color.png",
            "辅助功能",
            "定位原生锁屏密码输入框",
            sel!(openAccessibility:),
            true,
        );
        let (perm_pe_icon_slot, perm_pe_status) = mk_perm(
            "icons/ui/lock-color.png",
            "Post Event Access",
            "向 loginwindow 投递按键（在「辅助功能」开关中授权）",
            sel!(openPostEvent:),
            true,
        );
        let (perm_li_icon_slot, perm_li_status) = mk_perm(
            "icons/ui/keyboard-color.png",
            "输入监控（可选诊断）",
            "对应系统设置 →「输入监控」，自动解锁本身不依赖此项",
            sel!(openInputMonitoring:),
            true,
        );
        page4.addArrangedSubview(&perm_card);
        ui::pin_full_width(&perm_card, &page4);

        let perm_tip = ui::caption_label(
            mtm,
            "提示：若已在系统设置开启仍显示未授权，多因重新编译导致签名哈希变化。请先在系统设置中移除旧 NearKey 条目后重新勾选，或确保使用同一签名证书构建。",
        );
        page4.addArrangedSubview(&ui::inset_box(mtm, &perm_tip, 0.0, 14.0, 2.0, 14.0));

        // Lock / Proximity-Unlock statistics card
        let reset_stats_btn = ui::capsule_asset_button(
            mtm,
            "重置计数",
            None,
            Some(&target),
            sel!(resetStats:),
        );
        let stats_hdr = ui::section_header_row(mtm, "锁屏与解锁统计", Some(&reset_stats_btn));
        page4.addArrangedSubview(&stats_hdr);
        ui::pin_full_width(&stats_hdr, &page4);

        let (stats_card, stats_stack) = ui::grouped_card(mtm);
        let stats_row = ui::hstack(mtm, 0.0);
        unsafe {
            // NSStackViewDistributionFillEqually = 1
            let _: () = msg_send![&*stats_row, setDistribution: 1_isize];
        }
        let mk_stat_col = |title: &str, color: &NSColor| -> (Retained<NSStackView>, Retained<NSTextField>) {
            let col = ui::vstack(mtm, 2.0);
            col.setAlignment(objc2_app_kit::NSLayoutAttribute::CenterX);
            let val = ui::label(mtm, "0", &ui::mono_font(22.0), color);
            val.setAlignment(objc2_app_kit::NSTextAlignment::Center);
            let cap = ui::caption_label(mtm, title);
            cap.setAlignment(objc2_app_kit::NSTextAlignment::Center);
            col.addArrangedSubview(&val);
            col.addArrangedSubview(&cap);
            (col, val)
        };
        let (col_locks, stats_locks_label) = mk_stat_col("总锁定次数", &NSColor::labelColor());
        let (col_auto, stats_auto_locks_label) = mk_stat_col("离开自动锁定", &NSColor::systemOrangeColor());
        let (col_unlocks, stats_unlocks_label) = mk_stat_col("接近成功解锁", &NSColor::systemGreenColor());
        stats_row.addArrangedSubview(&col_locks);
        stats_row.addArrangedSubview(&col_auto);
        stats_row.addArrangedSubview(&col_unlocks);
        ui::add_card_row(mtm, &stats_stack, false, &stats_row);
        page4.addArrangedSubview(&stats_card);
        ui::pin_full_width(&stats_card, &page4);

        let diag_actions = ui::hstack(mtm, 6.0);
        let view_logs_btn =
            ui::capsule_asset_button(mtm, "查看日志 ›", None, Some(&target), sel!(openLogsTab:));
        let diag_btn =
            ui::capsule_asset_button(mtm, "打开日志目录", None, Some(&target), sel!(openLogs:));
        diag_actions.addArrangedSubview(&view_logs_btn);
        diag_actions.addArrangedSubview(&diag_btn);
        let diag_hdr = ui::section_header_row(mtm, "运行诊断", Some(&diag_actions));
        page4.addArrangedSubview(&diag_hdr);
        ui::pin_full_width(&diag_hdr, &page4);

        let (diag_card, diag_stack) = ui::grouped_card(mtm);
        let diag_top_row = ui::hstack(mtm, 12.0);
        diag_top_row.addArrangedSubview(&ui::asset_image_view(
            mtm,
            "icons/ui/gauge-color.png",
            24.0,
            Some("gauge.with.dots.needle.33percent"),
            None,
        ));
        let diag_event_label = ui::mono_caption(mtm, "最近事件：—");
        diag_top_row.addArrangedSubview(&diag_event_label);
        ui::add_card_row(mtm, &diag_stack, false, &diag_top_row);
        let diag_snapshot_label = ui::mono_caption(mtm, "—");
        diag_snapshot_label.setSelectable(true);
        ui::add_card_row(mtm, &diag_stack, true, &diag_snapshot_label);
        page4.addArrangedSubview(&diag_card);
        ui::pin_full_width(&diag_card, &page4);

        // ===== Page 5: 运行日志（视觉事件时间线 + 可切换原始日志文本） =====
        let page5 = ui::vstack(mtm, 11.0);

        // Top summary KPI strip matching persistent counters
        let (log_kpi_card, log_kpi_stack) = ui::grouped_card(mtm);
        let log_kpi_row = ui::hstack(mtm, 0.0);
        unsafe {
            let _: () = msg_send![&*log_kpi_row, setDistribution: 1_isize];
        }
        let mk_log_kpi = |title: &str, sym: &str, color: &NSColor| {
            let box_row = ui::hstack(mtm, 10.0);
            let badge = NSView::new(mtm);
            badge.setTranslatesAutoresizingMaskIntoConstraints(false);
            badge.setWantsLayer(true);
            if let Some(layer) = badge.layer() {
                let bg = ui::with_alpha(color, 0.16);
                unsafe {
                    let _: () = msg_send![&*layer, setCornerRadius: 10.0_f64];
                    layer.setBackgroundColor(Some(&bg.CGColor()));
                }
                ui::set_continuous_curve(&layer);
            }
            let ic = ui::sf_icon(mtm, sym, 14.0, color);
            badge.addSubview(&ic);
            let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                &objc2_foundation::NSArray::from_retained_slice(&[
                    ui::eq_const(&badge.widthAnchor(), 34.0),
                    ui::eq_const(&badge.heightAnchor(), 34.0),
                    ic.centerXAnchor().constraintEqualToAnchor(&badge.centerXAnchor()),
                    ic.centerYAnchor().constraintEqualToAnchor(&badge.centerYAnchor()),
                ]),
            );
            let col = ui::vstack(mtm, 0.5);
            let val = ui::label(mtm, "0", &ui::bold_font(20.0), color);
            let cap = ui::caption_label(mtm, title);
            col.addArrangedSubview(&val);
            col.addArrangedSubview(&cap);
            box_row.addArrangedSubview(&badge);
            box_row.addArrangedSubview(&col);
            let wrap = ui::inset_box(mtm, &box_row, 2.0, 6.0, 2.0, 6.0);
            (wrap, val)
        };
        let (kpi_l, log_stat_locks) = mk_log_kpi("累计锁定", "lock.fill", &NSColor::labelColor());
        let (kpi_a, log_stat_auto) =
            mk_log_kpi("离开自动锁", "figure.walk", &NSColor::systemOrangeColor());
        let (kpi_u, log_stat_unlocks) =
            mk_log_kpi("接近解锁", "lock.open.fill", &NSColor::systemGreenColor());
        log_kpi_row.addArrangedSubview(&kpi_l);
        log_kpi_row.addArrangedSubview(&kpi_a);
        log_kpi_row.addArrangedSubview(&kpi_u);
        ui::add_card_row(mtm, &log_kpi_stack, false, &log_kpi_row);
        page5.addArrangedSubview(&log_kpi_card);
        ui::pin_full_width(&log_kpi_card, &page5);

        // Native Liquid Glass filter picker + utility actions
        let log_filter_picker = ui::glass_segmented_picker(
            mtm,
            &["关键", "锁屏", "解锁", "接近", "权限", "全部"],
            Some(0),
            Some(&target),
            sel!(selectLogFilter:),
        );
        let log_seg = log_filter_picker.clone();

        let log_tools = ui::hstack(mtm, 6.0);
        let log_mode_btn = ui::capsule_asset_button(
            mtm,
            "原始文本",
            None,
            Some(&target),
            sel!(toggleLogRawMode:),
        );
        let log_copy_btn =
            ui::capsule_asset_button(mtm, "复制", None, Some(&target), sel!(copyLogs:));
        let log_clear_btn =
            ui::capsule_asset_button(mtm, "清空", None, Some(&target), sel!(clearLogs:));
        let log_open_dir_btn =
            ui::capsule_asset_button(mtm, "目录", None, Some(&target), sel!(openLogs:));
        log_tools.addArrangedSubview(&log_mode_btn);
        log_tools.addArrangedSubview(&log_copy_btn);
        log_tools.addArrangedSubview(&log_clear_btn);
        log_tools.addArrangedSubview(&log_open_dir_btn);

        let log_toolbar = ui::hstack(mtm, 8.0);
        log_toolbar.addArrangedSubview(&log_seg);
        log_toolbar.addArrangedSubview(&ui::spacer(mtm));
        log_toolbar.addArrangedSubview(&log_tools);
        page5.addArrangedSubview(&log_toolbar);
        ui::pin_full_width(&log_toolbar, &page5);

        let log_meta_label = ui::caption_label(mtm, "时间线 · 最新事件排在最上方");
        log_meta_label.setSelectable(true);
        let log_meta_wrap = ui::inset_box(mtm, &log_meta_label, 0.0, 12.0, 0.0, 4.0);
        page5.addArrangedSubview(&log_meta_wrap);
        ui::pin_full_width(&log_meta_wrap, &page5);

        // Visual event timeline card (default)
        let (log_timeline_card, log_timeline_stack) = ui::grouped_card(mtm);
        page5.addArrangedSubview(&log_timeline_card);
        ui::pin_full_width(&log_timeline_card, &page5);

        // Raw monospace log card (toggled via 「原始文本」)
        let (log_raw_card, log_raw_stack) = ui::grouped_card(mtm);
        let log_scroll = NSScrollView::new(mtm);
        log_scroll.setHasVerticalScroller(true);
        log_scroll.setDrawsBackground(false);
        log_scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[ui::eq_const(
                &log_scroll.heightAnchor(),
                360.0,
            )]),
        );
        let log_doc = ui::NKFlippedView::new(mtm);
        log_doc.setTranslatesAutoresizingMaskIntoConstraints(false);
        let log_text_label = ui::mono_caption(mtm, "（暂无日志记录）");
        log_text_label.setSelectable(true);
        log_text_label.setTextColor(Some(&NSColor::labelColor()));
        let log_text_wrap = ui::inset_box(mtm, &log_text_label, 4.0, 2.0, 6.0, 8.0);
        log_doc.addSubview(&log_text_wrap);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                log_text_wrap.topAnchor().constraintEqualToAnchor(&log_doc.topAnchor()),
                log_text_wrap.bottomAnchor().constraintEqualToAnchor(&log_doc.bottomAnchor()),
                log_text_wrap.leadingAnchor().constraintEqualToAnchor(&log_doc.leadingAnchor()),
                log_text_wrap.trailingAnchor().constraintEqualToAnchor(&log_doc.trailingAnchor()),
            ]),
        );
        log_scroll.setDocumentView(Some(&log_doc));
        let log_clip = log_scroll.contentView();
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                log_doc.leadingAnchor().constraintEqualToAnchor(&log_clip.leadingAnchor()),
                log_doc.trailingAnchor().constraintEqualToAnchor(&log_clip.trailingAnchor()),
                log_doc.topAnchor().constraintEqualToAnchor(&log_clip.topAnchor()),
            ]),
        );
        let log_raw_wrap = ui::inset_box(mtm, &log_scroll, 8.0, 14.0, 10.0, 14.0);
        log_raw_stack.addArrangedSubview(&log_raw_wrap);
        ui::pin_full_width(&log_raw_wrap, &log_raw_stack);
        log_raw_card.setHidden(true);
        page5.addArrangedSubview(&log_raw_card);
        ui::pin_full_width(&log_raw_card, &page5);

        // ===== Page 6: 关于（参考 SteveMail AboutView，使用真实品牌 Icon） =====
        let page6 = ui::vstack(mtm, 12.0);

        // Header: AppIcon + name + subtitle + version pill + feature pills
        let about_hero = ui::vstack(mtm, 8.0);
        about_hero.setAlignment(objc2_app_kit::NSLayoutAttribute::CenterX);
        let about_icon = ui::asset_image_view(
            mtm,
            "icons/nearkey-badge.png",
            80.0,
            Some("key.radiowaves.forward.fill"),
            Some(&NSColor::controlAccentColor()),
        );
        about_hero.addArrangedSubview(&about_icon);
        about_hero.addArrangedSubview(&ui::label(
            mtm,
            "NearKey 近钥",
            &ui::bold_font(22.0),
            &NSColor::labelColor(),
        ));
        let about_sub = ui::caption_label(
            mtm,
            "轻量化原生 macOS 蓝牙近场自动锁屏 / 解锁菜单栏工具",
        );
        about_sub.setAlignment(objc2_app_kit::NSTextAlignment::Center);
        about_hero.addArrangedSubview(&about_sub);

        let ver_btn = ui::capsule_asset_button(
            mtm,
            &format!("Version {} (2)  ·  点击复制", crate::updater::CURRENT_VERSION),
            None,
            Some(&target),
            sel!(copyAboutVersion:),
        );
        about_hero.addArrangedSubview(&ver_btn);

        let tags_row = ui::hstack(mtm, 6.0);
        for (tag, tint) in [
            ("Rust + objc2", NSColor::systemOrangeColor()),
            ("Liquid Glass", NSColor::systemBlueColor()),
            ("BLE Local-Only", NSColor::systemGreenColor()),
            ("MIT License", NSColor::systemIndigoColor()),
        ] {
            let (chip, _) = ui::status_chip(mtm, tag, &tint);
            tags_row.addArrangedSubview(&chip);
        }
        about_hero.addArrangedSubview(&tags_row);
        let about_hero_wrap = ui::inset_box(mtm, &about_hero, 6.0, 10.0, 4.0, 10.0);
        page6.addArrangedSubview(&about_hero_wrap);
        ui::pin_full_width(&about_hero_wrap, &page6);

        // Update checker card (placed right below hero for instant visibility)
        let update_hdr = ui::section_header_row(mtm, "软件更新", None);
        page6.addArrangedSubview(&update_hdr);
        ui::pin_full_width(&update_hdr, &page6);
        let (update_card, update_stack) = ui::grouped_card(mtm);
        let upd_row = ui::hstack(mtm, 12.0);
        let update_icon_slot = NSView::new(mtm);
        update_icon_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                ui::eq_const(&update_icon_slot.widthAnchor(), 32.0),
                ui::eq_const(&update_icon_slot.heightAnchor(), 32.0),
            ]),
        );
        let init_upd_icon = ui::sf_icon(
            mtm,
            "arrow.triangle.2.circlepath.circle.fill",
            22.0,
            &NSColor::systemBlueColor(),
        );
        update_icon_slot.addSubview(&init_upd_icon);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                init_upd_icon.centerXAnchor().constraintEqualToAnchor(&update_icon_slot.centerXAnchor()),
                init_upd_icon.centerYAnchor().constraintEqualToAnchor(&update_icon_slot.centerYAnchor()),
            ]),
        );
        upd_row.addArrangedSubview(&update_icon_slot);

        let upd_text = ui::vstack(mtm, 1.5);
        let update_title_label = ui::body_semibold(mtm, &format!("NearKey {}", crate::updater::CURRENT_VERSION));
        let update_sub_label = ui::caption_label(mtm, "点击右侧按钮检查 GitHub Releases 最新版本");
        upd_text.addArrangedSubview(&update_title_label);
        upd_text.addArrangedSubview(&update_sub_label);
        upd_row.addArrangedSubview(&upd_text);
        upd_row.addArrangedSubview(&ui::spacer(mtm));

        let upd_btns = ui::hstack(mtm, 6.0);
        let update_release_btn = ui::capsule_asset_button(
            mtm,
            "发布页 ↗",
            None,
            Some(&target),
            sel!(openUpdateRelease:),
        );
        update_release_btn.setHidden(true);
        let update_check_btn = ui::capsule_asset_button(
            mtm,
            "检查更新",
            None,
            Some(&target),
            sel!(checkUpdates:),
        );
        let upd_install_tint = ui::with_alpha(&NSColor::systemBlueColor(), 0.88);
        let upd_install_pill = ui::glass_capsule_button(
            mtm,
            "更新并重启",
            Some("arrow.down.circle.fill"),
            Some(&upd_install_tint),
            None,
            &NSColor::whiteColor(),
            26.0,
            13.0,
            11.0,
            &ui::semibold_font(11.5),
            Some(&target),
            sel!(installUpdate:),
        );
        let update_install_wrap = upd_install_pill.view;
        let update_install_btn = upd_install_pill.button;
        update_install_wrap.setHidden(true);
        upd_btns.addArrangedSubview(&update_release_btn);
        upd_btns.addArrangedSubview(&update_install_wrap);
        upd_btns.addArrangedSubview(&update_check_btn);
        upd_row.addArrangedSubview(&upd_btns);
        ui::add_card_row(mtm, &update_stack, false, &upd_row);

        let update_notes_label = ui::caption_label(mtm, "");
        update_notes_label.setSelectable(true);
        let update_notes_wrap = ui::inset_box(mtm, &update_notes_label, 0.0, 0.0, 0.0, 0.0);
        update_notes_wrap.setHidden(true);
        let notes_row_sep = ui::vstack(mtm, 0.0);
        ui::add_card_row(mtm, &notes_row_sep, true, &update_notes_wrap);
        notes_row_sep.setHidden(true);
        update_stack.addArrangedSubview(&notes_row_sep);
        ui::pin_full_width(&notes_row_sep, &update_stack);

        let update_auto_switch = ui::switch_control(mtm, true, Some(&target), sel!(toggleAutoCheckUpdates:));
        ui::add_card_row(
            mtm,
            &update_stack,
            true,
            &ui::form_row(
                mtm,
                "启动时自动检查更新",
                Some("检测到新版本时弹窗提醒，确认后自动校验、替换并重启"),
                &update_auto_switch,
            ),
        );
        let update_notes_wrap: Retained<NSView> =
            unsafe { Retained::cast_unchecked::<NSView>(notes_row_sep) };
        page6.addArrangedSubview(&update_card);
        ui::pin_full_width(&update_card, &page6);

        // Overview card
        let about_ov_hdr = ui::section_header_row(mtm, "软件简介", None);
        page6.addArrangedSubview(&about_ov_hdr);
        ui::pin_full_width(&about_ov_hdr, &page6);
        let (about_ov_card, about_ov_stack) = ui::grouped_card(mtm);
        let about_ov_text = ui::wrapping_label(
            mtm,
            "NearKey 使用 Rust 与 objc2 原生 AppKit 构建（零 WebView、零 Swift 运行时依赖），通过 iPhone / Apple Watch 的低功耗蓝牙广播信号强度判断离席与靠近状态，自动锁屏、唤醒显示器并可选定向投递密码解锁。所有配置与密码仅保存在本机 UserDefaults 与 macOS 钥匙串中，不上传任何服务器。",
            &ui::system_font(12.5),
            &NSColor::labelColor(),
        );
        ui::add_card_row(mtm, &about_ov_stack, false, &about_ov_text);
        page6.addArrangedSubview(&about_ov_card);
        ui::pin_full_width(&about_ov_card, &page6);

        // Contact & Social Links (Real brand icons: Web, X, Telegram, Mail, GitHub)
        let social_hdr = ui::section_header_row(mtm, "联系作者与反馈", None);
        page6.addArrangedSubview(&social_hdr);
        ui::pin_full_width(&social_hdr, &page6);
        let (social_card, social_stack) = ui::grouped_card(mtm);
        for (idx, item) in ABOUT_SOCIAL_LINKS.iter().enumerate() {
            let row = ui::hstack(mtm, 12.0);
            row.addArrangedSubview(&ui::asset_image_view(
                mtm,
                item.icon_path,
                30.0,
                Some(item.fallback_symbol),
                None,
            ));
            let text_col = ui::vstack(mtm, 1.5);
            text_col.addArrangedSubview(&ui::body_label(mtm, item.title));
            text_col.addArrangedSubview(&ui::caption_label(mtm, item.subtitle));
            row.addArrangedSubview(&text_col);
            row.addArrangedSubview(&ui::spacer(mtm));
            let btn = ui::capsule_asset_button(
                mtm,
                "打开 ↗",
                None,
                Some(&target),
                sel!(openSocialLink:),
            );
            btn.setTag(idx as isize);
            row.addArrangedSubview(&btn);
            ui::add_card_row(mtm, &social_stack, idx > 0, &row);
        }
        page6.addArrangedSubview(&social_card);
        ui::pin_full_width(&social_card, &page6);

        // Version & system info
        let sys_hdr = ui::section_header_row(mtm, "版本与诊断信息", None);
        page6.addArrangedSubview(&sys_hdr);
        ui::pin_full_width(&sys_hdr, &page6);
        let (sys_card, sys_stack) = ui::grouped_card(mtm);
        let sys_row = ui::hstack(mtm, 12.0);
        sys_row.addArrangedSubview(&ui::asset_image_view(
            mtm,
            "icons/ui/gauge-color.png",
            28.0,
            Some("cpu.fill"),
            None,
        ));
        let sys_col = ui::vstack(mtm, 2.0);
        sys_col.addArrangedSubview(&ui::body_label(mtm, "复制系统与版本信息"));
        sys_col.addArrangedSubview(&ui::caption_label(mtm, &system_diagnostics_line()));
        sys_row.addArrangedSubview(&sys_col);
        sys_row.addArrangedSubview(&ui::spacer(mtm));
        let copy_sys_btn = ui::capsule_asset_button(
            mtm,
            "复制",
            None,
            Some(&target),
            sel!(copyAboutSysInfo:),
        );
        sys_row.addArrangedSubview(&copy_sys_btn);
        ui::add_card_row(mtm, &sys_stack, false, &sys_row);

        let rn_row = ui::hstack(mtm, 12.0);
        rn_row.addArrangedSubview(&ui::asset_image_view(
            mtm,
            "icons/about/license-brand.png",
            28.0,
            Some("doc.plaintext.fill"),
            None,
        ));
        let rn_col = ui::vstack(mtm, 2.0);
        rn_col.addArrangedSubview(&ui::body_label(mtm, "版本发布记录"));
        rn_col.addArrangedSubview(&ui::caption_label(mtm, "github.com/zxfccmm4/NearKey/releases"));
        rn_row.addArrangedSubview(&rn_col);
        rn_row.addArrangedSubview(&ui::spacer(mtm));
        let rn_btn = ui::capsule_asset_button(
            mtm,
            "打开 ↗",
            None,
            Some(&target),
            sel!(openLegalLink:),
        );
        rn_btn.setTag(1);
        rn_row.addArrangedSubview(&rn_btn);
        ui::add_card_row(mtm, &sys_stack, true, &rn_row);
        page6.addArrangedSubview(&sys_card);
        ui::pin_full_width(&sys_card, &page6);

        // Acknowledgements & Open Source Stack (Real brand icons: Rust, GitHub/objc2, Apple, Swift)
        let ack_hdr = ui::section_header_row(mtm, "致谢与技术栈", None);
        page6.addArrangedSubview(&ack_hdr);
        ui::pin_full_width(&ack_hdr, &page6);
        let (ack_card, ack_stack) = ui::grouped_card(mtm);
        for (idx, item) in ABOUT_ACK_LINKS.iter().enumerate() {
            let row = ui::hstack(mtm, 12.0);
            row.addArrangedSubview(&ui::asset_image_view(
                mtm,
                item.icon_path,
                30.0,
                Some(item.fallback_symbol),
                None,
            ));
            let text_col = ui::vstack(mtm, 1.5);
            text_col.addArrangedSubview(&ui::body_label(mtm, item.title));
            text_col.addArrangedSubview(&ui::caption_label(mtm, item.subtitle));
            row.addArrangedSubview(&text_col);
            row.addArrangedSubview(&ui::spacer(mtm));
            let btn = ui::capsule_asset_button(
                mtm,
                "打开 ↗",
                None,
                Some(&target),
                sel!(openAckLink:),
            );
            btn.setTag(idx as isize);
            row.addArrangedSubview(&btn);
            ui::add_card_row(mtm, &ack_stack, idx > 0, &row);
        }
        page6.addArrangedSubview(&ack_card);
        ui::pin_full_width(&ack_card, &page6);

        // Legal & Open Source Licenses
        let legal_hdr = ui::section_header_row(mtm, "法律与开源许可", None);
        page6.addArrangedSubview(&legal_hdr);
        ui::pin_full_width(&legal_hdr, &page6);
        let (legal_card, legal_stack) = ui::grouped_card(mtm);

        let priv_row = ui::hstack(mtm, 12.0);
        priv_row.addArrangedSubview(&ui::asset_image_view(
            mtm,
            "icons/about/privacy-brand.png",
            30.0,
            Some("hand.raised.fill"),
            None,
        ));
        let priv_col = ui::vstack(mtm, 1.5);
        priv_col.addArrangedSubview(&ui::body_label(mtm, "隐私说明"));
        priv_col.addArrangedSubview(&ui::caption_label(
            mtm,
            "零遥测、零云端上传；密码仅存储在本地 macOS 钥匙串（AfterFirstUnlockThisDeviceOnly）",
        ));
        priv_row.addArrangedSubview(&priv_col);
        ui::add_card_row(mtm, &legal_stack, false, &priv_row);

        let lic_row = ui::hstack(mtm, 12.0);
        lic_row.addArrangedSubview(&ui::asset_image_view(
            mtm,
            "icons/about/license-brand.png",
            30.0,
            Some("doc.text.fill"),
            None,
        ));
        let lic_col = ui::vstack(mtm, 1.5);
        lic_col.addArrangedSubview(&ui::body_label(mtm, "开源协议（MIT License）"));
        lic_col.addArrangedSubview(&ui::caption_label(
            mtm,
            "NearKey 使用 MIT 协议开源；依赖的 Rust crate 为 MIT / Apache-2.0 许可",
        ));
        lic_row.addArrangedSubview(&lic_col);
        lic_row.addArrangedSubview(&ui::spacer(mtm));
        let lic_btn = ui::capsule_asset_button(
            mtm,
            "查看 ↗",
            None,
            Some(&target),
            sel!(openLegalLink:),
        );
        lic_btn.setTag(0);
        lic_row.addArrangedSubview(&lic_btn);
        ui::add_card_row(mtm, &legal_stack, true, &lic_row);

        let eula_row = ui::hstack(mtm, 12.0);
        eula_row.addArrangedSubview(&ui::asset_image_view(
            mtm,
            "icons/about/lock-brand.png",
            30.0,
            Some("checkmark.seal.fill"),
            None,
        ));
        let eula_col = ui::vstack(mtm, 1.5);
        eula_col.addArrangedSubview(&ui::body_label(mtm, "使用与安全免责声明"));
        eula_col.addArrangedSubview(&ui::caption_label(
            mtm,
            "被动 BLE RSSI 受环境影响且不防伪造，仅作便利工具而非密码学安全边界",
        ));
        eula_row.addArrangedSubview(&eula_col);
        ui::add_card_row(mtm, &legal_stack, true, &eula_row);

        page6.addArrangedSubview(&legal_card);
        ui::pin_full_width(&legal_card, &page6);

        // Made with love footer
        let footer = ui::vstack(mtm, 4.0);
        footer.setAlignment(objc2_app_kit::NSLayoutAttribute::CenterX);
        let made_row = ui::hstack(mtm, 5.0);
        made_row.addArrangedSubview(&ui::asset_image_view(
            mtm,
            "icons/about/heart-color.png",
            14.0,
            Some("heart.fill"),
            Some(&NSColor::systemRedColor()),
        ));
        made_row.addArrangedSubview(&ui::caption_label(mtm, "Made with love by Steve"));
        footer.addArrangedSubview(&made_row);
        let copy_lbl = ui::label(
            mtm,
            "© 2026–2027 NearKey · zxfccmm4 · MIT License",
            &ui::system_font(11.0),
            &NSColor::tertiaryLabelColor(),
        );
        footer.addArrangedSubview(&copy_lbl);
        let footer_wrap = ui::inset_box(mtm, &footer, 6.0, 0.0, 10.0, 0.0);
        page6.addArrangedSubview(&footer_wrap);
        ui::pin_full_width(&footer_wrap, &page6);

        let page_views = vec![page0, page1, page2, page3, page4, page5, page6];
        for (idx, pv) in page_views.iter().enumerate() {
            pv.setHidden(idx != 0);
            body_host.addArrangedSubview(pv);
            ui::pin_full_width(pv, &body_host);
        }

        scroll.setDocumentView(Some(&flipped_doc));
        let split_sep = NSView::new(mtm);
        split_sep.setTranslatesAutoresizingMaskIntoConstraints(false);
        split_sep.setWantsLayer(true);
        if let Some(layer) = split_sep.layer() {
            let color = ui::with_alpha(&NSColor::separatorColor(), 0.25);
            layer.setBackgroundColor(Some(&color.CGColor()));
        }

        let _ = split_sep;
        if let Some(content) = window.contentView() {
            let doc_clip = scroll.contentView();
            content.addSubview(&detail_bg);
            content.addSubview(&sidebar_backdrop);
            content.addSubview(&page_title_wrap);
            content.addSubview(&scroll);

            let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                &objc2_foundation::NSArray::from_retained_slice(&[
                    detail_bg.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
                    detail_bg.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
                    detail_bg.leadingAnchor().constraintEqualToAnchor(&content.leadingAnchor()),
                    detail_bg.trailingAnchor().constraintEqualToAnchor(&content.trailingAnchor()),
                    sidebar_backdrop.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
                    sidebar_backdrop.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
                    sidebar_backdrop.leadingAnchor().constraintEqualToAnchor(&content.leadingAnchor()),
                    page_title_wrap.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
                    page_title_wrap.leadingAnchor().constraintEqualToAnchor(&sidebar_backdrop.trailingAnchor()),
                    page_title_wrap.trailingAnchor().constraintEqualToAnchor(&content.trailingAnchor()),
                    scroll.topAnchor().constraintEqualToAnchor(&page_title_wrap.bottomAnchor()),
                    scroll.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
                    scroll.leadingAnchor().constraintEqualToAnchor(&sidebar_backdrop.trailingAnchor()),
                    scroll.trailingAnchor().constraintEqualToAnchor(&content.trailingAnchor()),
                    flipped_doc.leadingAnchor().constraintEqualToAnchor(&doc_clip.leadingAnchor()),
                    flipped_doc.trailingAnchor().constraintEqualToAnchor(&doc_clip.trailingAnchor()),
                    flipped_doc.topAnchor().constraintEqualToAnchor(&doc_clip.topAnchor()),
                ]),
            );
        }

        Self {
            window,
            target,
            nav_rows,
            page_views,
            page_title_label,
            page_event_dot_slot,
            page_event_label,
            side_bt_dot_slot,
            side_bt_label,
            hero_badge_slot,
            hero_bars,
            hero_presence_label,
            hero_chip_wrap,
            hero_chip_label,
            hero_device_label,
            hero_rssi_label,
            hero_dist_label,
            overview_zone_bar_slot,
            overview_zone_summary,
            overview_preset_picker,
            overview_cal_btn,
            login_item_switch,
            login_item_status,
            wake_switch,
            auto_unlock_sub,
            auto_unlock_link_btn,
            current_dev_section,
            current_dev_badge_slot,
            current_dev_name,
            current_dev_sub,
            current_dev_bars,
            current_dev_dist,
            current_dev_chip_wrap,
            current_dev_chip_lbl,
            toggle_unnamed_btn,
            device_list_card,
            zone_bar_slot,
            rule_preset_picker,
            unlock_threshold_label,
            unlock_slider,
            lock_threshold_label,
            lock_slider,
            lock_delay_label,
            lock_delay_stepper,
            no_signal_label,
            no_signal_stepper,
            window_size_label,
            window_size_stepper,
            min_samples_label,
            min_samples_stepper,
            auto_unlock_switch,
            platform_sso_switch,
            password_status_label,
            clear_password_btn,
            unlock_result_label,
            perm_bt_icon_slot,
            perm_bt_status,
            perm_ax_icon_slot,
            perm_ax_status,
            perm_pe_icon_slot,
            perm_pe_status,
            perm_li_icon_slot,
            perm_li_status,
            stats_locks_label,
            stats_auto_locks_label,
            stats_unlocks_label,
            diag_event_label,
            diag_snapshot_label,
            log_stat_locks,
            log_stat_auto,
            log_stat_unlocks,
            log_filter_picker,
            log_mode_btn,
            log_timeline_card,
            log_timeline_stack,
            log_raw_card,
            log_text_label,
            log_meta_label,
            update_icon_slot,
            update_title_label,
            update_sub_label,
            update_check_btn,
            update_install_wrap,
            update_install_btn,
            update_release_btn,
            update_auto_switch,
            update_notes_wrap,
            update_notes_label,
            last_update_icon_kind: Cell::new(0),
            last_active_tab: Cell::new(None),
            last_hero_key: RefCell::new((Presence::Unknown, false, String::new(), false)),
            last_hero_bar_level: Cell::new(-1),
            last_side_bt_ok: RefCell::new(None),
            last_perm_icons: RefCell::new((None, None, None, None)),
            last_overview_zone_key: RefCell::new((i32::MIN, i32::MIN, None)),
            last_distance_zone_key: RefCell::new((i32::MIN, i32::MIN, None)),
            last_overview_presets: RefCell::new(None),
            last_rule_presets: RefCell::new(None),
            last_current_dev_key: RefCell::new((String::new(), false, -1)),
            last_current_dev_bar_level: Cell::new(-1),
            device_rows: RefCell::new(Vec::new()),
            last_device_signature: RefCell::new(String::new()),
            last_log_refresh_at: RefCell::new(None),
            last_log_filter: Cell::new(0),
            last_log_raw_mode: Cell::new(false),
            last_log_signature: RefCell::new(String::new()),
        }
    }

    pub fn show(&self) {
        self.window.makeKeyAndOrderFront(None);
    }

    pub fn is_visible(&self) -> bool {
        self.window.isVisible()
    }

    pub fn refresh(&self, mtm: MainThreadMarker, model: &AppModel) {
        let active = self.target.ivars().selected_tab.get().min(NAV_ITEMS.len() - 1);
        let tab_changed = self.last_active_tab.get() != Some(active);
        if tab_changed {
            self.last_active_tab.set(Some(active));
            for (idx, (row, btn)) in self.nav_rows.iter().enumerate() {
                let selected = idx == active;
                if let Some(layer) = row.layer() {
                    if selected {
                        let bg = ui::with_alpha(&NSColor::labelColor(), 0.10);
                        let border = ui::with_alpha(&NSColor::labelColor(), 0.08);
                        layer.setBackgroundColor(Some(&bg.CGColor()));
                        layer.setBorderColor(Some(&border.CGColor()));
                        unsafe {
                            let _: () = msg_send![&*layer, setBorderWidth: 0.5_f64];
                        }
                    } else {
                        layer.setBackgroundColor(None);
                        layer.setBorderColor(None);
                        unsafe {
                            let _: () = msg_send![&*layer, setBorderWidth: 0.0_f64];
                        }
                    }
                }
                let font = if selected {
                    ui::semibold_font(13.0)
                } else {
                    ui::system_font(13.0)
                };
                btn.setFont(Some(&font));
                let text_tint = if selected {
                    NSColor::labelColor()
                } else {
                    NSColor::secondaryLabelColor()
                };
                unsafe {
                    let _: () = msg_send![&**btn, setContentTintColor: &*text_tint];
                }
            }
            for (idx, pv) in self.page_views.iter().enumerate() {
                pv.setHidden(idx != active);
            }
            ui::set_text_if_changed(&self.page_title_label, NAV_ITEMS[active].title);
        }

        let set_text = |lbl: &NSTextField, text: &str| {
            ui::set_text_if_changed(lbl, text);
        };

        // Header floating glass event pill & sidebar footer Bluetooth status
        let header_ev = if model.last_event.trim().is_empty() || model.last_event == "—" {
            if model.is_paused { "已暂停监测" } else { "监测已就绪" }
        } else {
            model.last_event.as_str()
        };
        set_text(&self.page_event_label, header_ev);
        let bt_ok = model.is_bluetooth_allowed();
        let side_bt_key = (model.bluetooth_auth_raw, model.is_paused);
        if *self.last_side_bt_ok.borrow() != Some(side_bt_key) {
            *self.last_side_bt_ok.borrow_mut() = Some(side_bt_key);
            let dot_color = if model.is_paused {
                NSColor::systemOrangeColor()
            } else if bt_ok {
                NSColor::systemGreenColor()
            } else if model.bluetooth_auth_raw == 2 {
                NSColor::systemRedColor()
            } else {
                NSColor::systemOrangeColor()
            };
            for (slot, sz) in [(&self.side_bt_dot_slot, 7.0), (&self.page_event_dot_slot, 6.0)] {
                let subs = slot.subviews();
                for i in (0..subs.count()).rev() {
                    subs.objectAtIndex(i).removeFromSuperview();
                }
                let dot = ui::status_dot(mtm, &dot_color, sz);
                slot.addSubview(&dot);
                let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                    &objc2_foundation::NSArray::from_retained_slice(&[
                        dot.centerXAnchor().constraintEqualToAnchor(&slot.centerXAnchor()),
                        dot.centerYAnchor().constraintEqualToAnchor(&slot.centerYAnchor()),
                    ]),
                );
            }
        }
        let side_bt_text = if model.is_paused {
            "已暂停监测".to_string()
        } else if bt_ok {
            "正在扫描 · 蓝牙已允许".to_string()
        } else {
            format!("蓝牙{}", model.bluetooth_auth_text())
        };
        set_text(&self.side_bt_label, &side_bt_text);

        let cfg = &model.settings.proximity;
        let preset_flags: [bool; 3] = [
            cfg.unlock_rssi == DistancePreset::ALL[0].unlock_rssi()
                && cfg.lock_rssi == DistancePreset::ALL[0].lock_rssi(),
            cfg.unlock_rssi == DistancePreset::ALL[1].unlock_rssi()
                && cfg.lock_rssi == DistancePreset::ALL[1].lock_rssi(),
            cfg.unlock_rssi == DistancePreset::ALL[2].unlock_rssi()
                && cfg.lock_rssi == DistancePreset::ALL[2].lock_rssi(),
        ];

        // ===== Page 0: 概览 (only update when active) =====
        if active == 0 {
            let selected_name = model.selected_device_name().to_string();
            let has_selected = model.settings.selected_device_id.is_some();
            let hero_key = (model.presence, model.is_paused, selected_name.clone(), has_selected);
            if *self.last_hero_key.borrow() != hero_key {
                *self.last_hero_key.borrow_mut() = hero_key;
                let subs = self.hero_badge_slot.subviews();
                for i in (0..subs.count()).rev() {
                    subs.objectAtIndex(i).removeFromSuperview();
                }
                let (tint, chip_text) = if model.is_paused {
                    (NSColor::systemOrangeColor(), "已暂停")
                } else {
                    match model.presence {
                        Presence::Near => (NSColor::systemGreenColor(), "监测中"),
                        Presence::Away => (NSColor::systemRedColor(), "已离开"),
                        Presence::Unknown => (NSColor::systemGrayColor(), "等待中"),
                    }
                };
                let badge = ui::device_stage_badge(
                    mtm,
                    &selected_name,
                    has_selected,
                    74.0,
                    Some(&tint),
                );
                self.hero_badge_slot.addSubview(&badge);
                let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                    &objc2_foundation::NSArray::from_retained_slice(&[
                        badge.centerXAnchor().constraintEqualToAnchor(&self.hero_badge_slot.centerXAnchor()),
                        badge.centerYAnchor().constraintEqualToAnchor(&self.hero_badge_slot.centerYAnchor()),
                    ]),
                );
                ui::style_status_chip(&self.hero_chip_wrap, &self.hero_chip_label, chip_text, &tint);
            }

            let hero_bar_level = model.smoothed_rssi.map(ui::signal_level).unwrap_or(-1);
            if self.last_hero_bar_level.get() != hero_bar_level {
                self.last_hero_bar_level.set(hero_bar_level);
                ui::update_signal_bars(&self.hero_bars, model.smoothed_rssi);
            }

            let status_title = if model.is_paused {
                "已暂停监测"
            } else {
                match model.presence {
                    Presence::Near => "在桌前",
                    Presence::Away => "已离开",
                    Presence::Unknown => "等待信号",
                }
            };
            set_text(&self.hero_presence_label, status_title);
            set_text(
                &self.hero_device_label,
                &format!("{} · {}", model.selected_device_name(), model.monitor_state_text),
            );
            let dist_text = model
                .smoothed_rssi
                .map(DistanceEstimate::describe)
                .unwrap_or_else(|| "—".into());
            set_text(&self.hero_rssi_label, &dist_text);
            let sig_desc = match model.smoothed_rssi {
                Some(r) if r >= -55 => "估算距离 · 信号极强",
                Some(r) if r >= -65 => "估算距离 · 信号良好",
                Some(r) if r >= -75 => "估算距离 · 信号一般",
                Some(_) => "估算距离 · 信号较弱",
                None => "等待设备广播信号",
            };
            set_text(&self.hero_dist_label, sig_desc);
            let can_cal = model.smoothed_rssi.is_some();
            if self.overview_cal_btn.isEnabled() != can_cal {
                self.overview_cal_btn.setEnabled(can_cal);
            }

            set_text(
                &self.overview_zone_summary,
                &format!(
                    "靠近 {} 解锁 · 远离 {} 锁定",
                    DistanceEstimate::describe(cfg.unlock_rssi),
                    DistanceEstimate::describe(cfg.lock_rssi),
                ),
            );
            if *self.last_overview_presets.borrow() != Some(preset_flags) {
                *self.last_overview_presets.borrow_mut() = Some(preset_flags);
                let sel_idx = preset_flags.iter().position(|&v| v);
                ui::set_segmented_selected(&self.overview_preset_picker, sel_idx);
            }
            let zone_key = (cfg.lock_rssi, cfg.unlock_rssi, model.smoothed_rssi);
            if *self.last_overview_zone_key.borrow() != zone_key {
                *self.last_overview_zone_key.borrow_mut() = zone_key;
                let subs = self.overview_zone_bar_slot.subviews();
                for i in (0..subs.count()).rev() {
                    subs.objectAtIndex(i).removeFromSuperview();
                }
                let bar =
                    ui::threshold_zone_bar(mtm, cfg.lock_rssi, cfg.unlock_rssi, model.smoothed_rssi);
                self.overview_zone_bar_slot.addSubview(&bar);
                let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                    &objc2_foundation::NSArray::from_retained_slice(&[
                        bar.topAnchor().constraintEqualToAnchor(&self.overview_zone_bar_slot.topAnchor()),
                        bar.bottomAnchor().constraintEqualToAnchor(&self.overview_zone_bar_slot.bottomAnchor()),
                        bar.leadingAnchor().constraintEqualToAnchor(&self.overview_zone_bar_slot.leadingAnchor()),
                        bar.trailingAnchor().constraintEqualToAnchor(&self.overview_zone_bar_slot.trailingAnchor()),
                    ]),
                );
            }

            let login_state = if model.launch_at_login { 1 } else { 0 };
            if self.login_item_switch.state() != login_state {
                self.login_item_switch.setState(login_state);
            }
            let login_hint = if model.launch_at_login_status_text == "未启用"
                || model.launch_at_login_status_text == "已启用"
            {
                ""
            } else {
                model.launch_at_login_status_text.as_str()
            };
            set_text(&self.login_item_status, login_hint);
            let wake_state = if model.settings.wake_on_proximity { 1 } else { 0 };
            if self.wake_switch.state() != wake_state {
                self.wake_switch.setState(wake_state);
            }
            let au_sub_text = if model.settings.auto_unlock_enabled {
                if model.has_password {
                    "钥匙串已保存密码 · 仅离开后再靠近触发"
                } else {
                    "已开启，但钥匙串尚未保存登录密码"
                }
            } else if model.has_password {
                "默认关闭以保障安全 · 点击前往开启"
            } else {
                "钥匙串未保存密码 · 默认关闭以保障安全"
            };
            set_text(&self.auto_unlock_sub, au_sub_text);
            ui::set_button_title_if_changed(
                &self.auto_unlock_link_btn,
                if model.settings.auto_unlock_enabled {
                    "已开启 ›"
                } else {
                    "已关闭 ›"
                },
            );
        }

        // ===== Page 1: 设备 (only update when active; pinned selected card + monotonic nearby list) =====
        if active == 1 {
            let sel_id = model.settings.selected_device_id.as_deref();
            let has_selected = sel_id.is_some();
            if self.current_dev_section.isHidden() != !has_selected {
                self.current_dev_section.setHidden(!has_selected);
            }
            if has_selected {
                let live = sel_id.and_then(|id| model.discovered.iter().find(|d| d.id == id));
                let sel_name = model.selected_device_name();
                let is_named = live.map(|d| d.is_named).unwrap_or(true);
                let live_rssi = live.map(|d| d.rssi).or(model.smoothed_rssi);
                let (chip_text, chip_tint, state_key) = if model.is_paused {
                    ("已暂停", NSColor::systemOrangeColor(), 2)
                } else if live.is_some() {
                    ("监测中 ✓", NSColor::systemGreenColor(), 1)
                } else {
                    ("未广播", NSColor::systemGrayColor(), 0)
                };
                let badge_key = (
                    ui::device_asset_path(sel_name, is_named).to_string(),
                    is_named,
                    state_key,
                );
                if *self.last_current_dev_key.borrow() != badge_key {
                    *self.last_current_dev_key.borrow_mut() = badge_key;
                    let subs = self.current_dev_badge_slot.subviews();
                    for i in (0..subs.count()).rev() {
                        subs.objectAtIndex(i).removeFromSuperview();
                    }
                    let badge = ui::device_stage_badge(
                        mtm,
                        sel_name,
                        is_named,
                        44.0,
                        Some(&chip_tint),
                    );
                    self.current_dev_badge_slot.addSubview(&badge);
                    let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                        &objc2_foundation::NSArray::from_retained_slice(&[
                            badge.centerXAnchor().constraintEqualToAnchor(&self.current_dev_badge_slot.centerXAnchor()),
                            badge.centerYAnchor().constraintEqualToAnchor(&self.current_dev_badge_slot.centerYAnchor()),
                        ]),
                    );
                    ui::style_status_chip(
                        &self.current_dev_chip_wrap,
                        &self.current_dev_chip_lbl,
                        chip_text,
                        &chip_tint,
                    );
                }
                ui::set_text_if_changed(&self.current_dev_name, sel_name);
                let sub = match live_rssi {
                    Some(r) => format_device_subtitle(sel_name, is_named, r),
                    None => format!("{} · 等待设备广播…", ui::device_kind_zh(sel_name, is_named)),
                };
                ui::set_text_if_changed(&self.current_dev_sub, &sub);
                let bar_level = live_rssi.map(ui::signal_level).unwrap_or(-1);
                if self.last_current_dev_bar_level.get() != bar_level {
                    self.last_current_dev_bar_level.set(bar_level);
                    ui::update_signal_bars(&self.current_dev_bars, live_rssi);
                }
                let dist_str = live_rssi
                    .map(DistanceEstimate::describe)
                    .unwrap_or_else(|| "—".into());
                ui::set_text_if_changed(&self.current_dev_dist, &dist_str);
            }

            let unnamed_count = model
                .discovered
                .iter()
                .filter(|d| !d.is_named && sel_id != Some(d.id.as_str()))
                .count();
            let show_unnamed = self.target.ivars().show_unnamed.get();
            let toggle_title = if show_unnamed {
                "隐藏未命名设备".to_string()
            } else if unnamed_count > 0 {
                format!("显示未命名 ({unnamed_count})")
            } else {
                "显示未命名".to_string()
            };
            ui::set_button_title_if_changed(&self.toggle_unnamed_btn, &toggle_title);

            let filtered: Vec<_> = model
                .discovered
                .iter()
                .filter(|d| sel_id != Some(d.id.as_str()) && (show_unnamed || d.is_named))
                .take(16)
                .cloned()
                .collect();

            let sig = format!(
                "{}:{}:{}",
                show_unnamed,
                sel_id.unwrap_or(""),
                filtered
                    .iter()
                    .map(|d| format!("{}:{}:{}", d.id, d.name, d.rssi))
                    .collect::<Vec<_>>()
                    .join("|")
            );
            if *self.last_device_signature.borrow() != sig {
                *self.last_device_signature.borrow_mut() = sig;
                *self.target.ivars().visible_device_ids.borrow_mut() =
                    filtered.iter().map(|d| d.id.clone()).collect();

                let mut rows = self.device_rows.borrow_mut();
                if filtered.is_empty() {
                    rows.clear();
                    let views = self.device_list_card.arrangedSubviews();
                    for i in (0..views.count()).rev() {
                        let v = views.objectAtIndex(i);
                        self.device_list_card.removeArrangedSubview(&v);
                        v.removeFromSuperview();
                    }
                    let empty = ui::caption_label(
                        mtm,
                        if model.discovered.is_empty() {
                            "正在扫描附近 BLE 设备，请确认蓝牙已开启…"
                        } else {
                            "暂未发现其他有名称的设备，可点击右上角「显示未命名」查看。"
                        },
                    );
                    ui::add_card_row(mtm, &self.device_list_card, false, &empty);
                } else if rows.len() == filtered.len() {
                    // Fast path: reuse every NSButton, NSBox, NSStackView, and constraint in-place.
                    for (idx, dev) in filtered.iter().enumerate() {
                        update_device_row_in_place(mtm, &mut rows[idx], idx, dev, false);
                    }
                } else {
                    rows.clear();
                    let views = self.device_list_card.arrangedSubviews();
                    for i in (0..views.count()).rev() {
                        let v = views.objectAtIndex(i);
                        self.device_list_card.removeArrangedSubview(&v);
                        v.removeFromSuperview();
                    }
                    for (idx, dev) in filtered.iter().enumerate() {
                        if idx > 0 {
                            let sep_wrap = NSView::new(mtm);
                            sep_wrap.setTranslatesAutoresizingMaskIntoConstraints(false);
                            let sep = ui::separator(mtm);
                            sep_wrap.addSubview(&sep);
                            let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                                &objc2_foundation::NSArray::from_retained_slice(&[
                                    sep.topAnchor().constraintEqualToAnchor(&sep_wrap.topAnchor()),
                                    sep.bottomAnchor().constraintEqualToAnchor(&sep_wrap.bottomAnchor()),
                                    ui::eq_anchor_const(&sep.leadingAnchor(), &sep_wrap.leadingAnchor(), 66.0),
                                    ui::eq_anchor_const(&sep.trailingAnchor(), &sep_wrap.trailingAnchor(), -14.0),
                                ]),
                            );
                            self.device_list_card.addArrangedSubview(&sep_wrap);
                            ui::pin_full_width(&sep_wrap, &self.device_list_card);
                        }
                        let w = build_device_row(mtm, &self.target, idx, dev, false);
                        self.device_list_card.addArrangedSubview(&w.row_wrap);
                        ui::pin_full_width(&w.row_wrap, &self.device_list_card);
                        rows.push(w);
                    }
                }
            }
        }

        // ===== Page 2: 距离与规则 (only update when active) =====
        if active == 2 {
            if *self.last_rule_presets.borrow() != Some(preset_flags) {
                *self.last_rule_presets.borrow_mut() = Some(preset_flags);
                let sel_idx = preset_flags.iter().position(|&v| v);
                ui::set_segmented_selected(&self.rule_preset_picker, sel_idx);
            }
            let zone_key = (cfg.lock_rssi, cfg.unlock_rssi, model.smoothed_rssi);
            if *self.last_distance_zone_key.borrow() != zone_key {
                *self.last_distance_zone_key.borrow_mut() = zone_key;
                let subs = self.zone_bar_slot.subviews();
                for i in (0..subs.count()).rev() {
                    subs.objectAtIndex(i).removeFromSuperview();
                }
                let bar =
                    ui::threshold_zone_bar(mtm, cfg.lock_rssi, cfg.unlock_rssi, model.smoothed_rssi);
                self.zone_bar_slot.addSubview(&bar);
                let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                    &objc2_foundation::NSArray::from_retained_slice(&[
                        bar.topAnchor().constraintEqualToAnchor(&self.zone_bar_slot.topAnchor()),
                        bar.bottomAnchor().constraintEqualToAnchor(&self.zone_bar_slot.bottomAnchor()),
                        bar.leadingAnchor().constraintEqualToAnchor(&self.zone_bar_slot.leadingAnchor()),
                        bar.trailingAnchor().constraintEqualToAnchor(&self.zone_bar_slot.trailingAnchor()),
                    ]),
                );
            }

            set_text(
                &self.unlock_threshold_label,
                &format!(
                    "解锁距离：靠近至 {} 以内判定为在桌前",
                    DistanceEstimate::describe(cfg.unlock_rssi)
                ),
            );
            if self.unlock_slider.intValue() != cfg.unlock_rssi {
                self.unlock_slider.setIntValue(cfg.unlock_rssi);
            }
            set_text(
                &self.lock_threshold_label,
                &format!(
                    "锁定距离：远离至 {} 以外开始计时离开",
                    DistanceEstimate::describe(cfg.lock_rssi)
                ),
            );
            if self.lock_slider.intValue() != cfg.lock_rssi {
                self.lock_slider.setIntValue(cfg.lock_rssi);
            }
            set_text(&self.lock_delay_label, &format!("{} 秒", cfg.lock_delay as i64));
            if (self.lock_delay_stepper.doubleValue() - cfg.lock_delay).abs() > f64::EPSILON {
                self.lock_delay_stepper.setDoubleValue(cfg.lock_delay);
            }
            set_text(&self.no_signal_label, &format!("{} 秒", cfg.no_signal_timeout as i64));
            if (self.no_signal_stepper.doubleValue() - cfg.no_signal_timeout).abs() > f64::EPSILON {
                self.no_signal_stepper.setDoubleValue(cfg.no_signal_timeout);
            }
            set_text(&self.window_size_label, &format!("{} 个", cfg.smoothing_window));
            if self.window_size_stepper.intValue() != cfg.smoothing_window as i32 {
                self.window_size_stepper.setIntValue(cfg.smoothing_window as i32);
            }
            set_text(&self.min_samples_label, &format!("{} 个", cfg.minimum_unlock_samples));
            if (self.min_samples_stepper.maxValue() - cfg.smoothing_window as f64).abs()
                > f64::EPSILON
            {
                self.min_samples_stepper.setMaxValue(cfg.smoothing_window as f64);
            }
            if self.min_samples_stepper.intValue() != cfg.minimum_unlock_samples as i32 {
                self.min_samples_stepper.setIntValue(cfg.minimum_unlock_samples as i32);
            }
        }

        // ===== Page 3: 安全与解锁 (only update when active) =====
        if active == 3 {
            let au_state = if model.settings.auto_unlock_enabled { 1 } else { 0 };
            if self.auto_unlock_switch.state() != au_state {
                self.auto_unlock_switch.setState(au_state);
            }
            let sso_state = if model.settings.allow_platform_sso { 1 } else { 0 };
            if self.platform_sso_switch.state() != sso_state {
                self.platform_sso_switch.setState(sso_state);
            }
            if model.has_password {
                set_text(&self.password_status_label, "✓ 钥匙串中已保存登录密码");
                self.password_status_label
                    .setTextColor(Some(&NSColor::systemGreenColor()));
            } else {
                set_text(&self.password_status_label, "钥匙串中尚未保存登录密码");
                self.password_status_label
                    .setTextColor(Some(&NSColor::secondaryLabelColor()));
            }
            if self.clear_password_btn.isHidden() != !model.has_password {
                self.clear_password_btn.setHidden(!model.has_password);
            }
            set_text(
                &self.unlock_result_label,
                &format!("最近一次解锁结果：{}", model.last_unlock_result),
            );
        }

        // ===== Page 4: 权限与诊断 (only update when active) =====
        if active == 4 {
            let perm_key = (
                Some(model.is_bluetooth_allowed()),
                Some(model.accessibility_trusted),
                Some(model.post_event_access),
                Some(model.listen_event_access),
            );
            if *self.last_perm_icons.borrow() != perm_key {
                *self.last_perm_icons.borrow_mut() = perm_key;
                for (slot, ok) in [
                    (&self.perm_bt_icon_slot, model.is_bluetooth_allowed()),
                    (&self.perm_ax_icon_slot, model.accessibility_trusted),
                    (&self.perm_pe_icon_slot, model.post_event_access),
                    (&self.perm_li_icon_slot, model.listen_event_access),
                ] {
                    let subs = slot.subviews();
                    for i in (0..subs.count()).rev() {
                        subs.objectAtIndex(i).removeFromSuperview();
                    }
                    let path = if ok {
                        "icons/ui/check-badge.png"
                    } else {
                        "icons/ui/warning-color.png"
                    };
                    let sym = if ok { "checkmark.circle.fill" } else { "exclamationmark.triangle.fill" };
                    let color = if ok {
                        NSColor::systemGreenColor()
                    } else {
                        NSColor::systemOrangeColor()
                    };
                    let iv = ui::asset_image_view(mtm, path, 18.0, Some(sym), Some(&color));
                    slot.addSubview(&iv);
                    let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                        &objc2_foundation::NSArray::from_retained_slice(&[
                            iv.centerXAnchor().constraintEqualToAnchor(&slot.centerXAnchor()),
                            iv.centerYAnchor().constraintEqualToAnchor(&slot.centerYAnchor()),
                        ]),
                    );
                }
            }
            let set_perm = |lbl: &NSTextField, ok: bool, detail: &str| {
                ui::set_text_if_changed(lbl, detail);
                let perm_color = if ok {
                    NSColor::systemGreenColor()
                } else {
                    NSColor::systemOrangeColor()
                };
                lbl.setTextColor(Some(&perm_color));
            };
            set_perm(&self.perm_bt_status, model.is_bluetooth_allowed(), model.bluetooth_auth_text());
            set_perm(
                &self.perm_ax_status,
                model.accessibility_trusted,
                if model.accessibility_trusted { "已授权" } else { "未授权" },
            );
            set_perm(
                &self.perm_pe_status,
                model.post_event_access,
                if model.post_event_access { "已授权" } else { "未授权" },
            );
            set_perm(
                &self.perm_li_status,
                model.listen_event_access,
                if model.listen_event_access { "已授权" } else { "未授权" },
            );
            set_text(&self.stats_locks_label, &model.settings.lock_count.to_string());
            set_text(&self.stats_auto_locks_label, &model.settings.auto_lock_count.to_string());
            set_text(
                &self.stats_unlocks_label,
                &model.settings.proximity_unlock_count.to_string(),
            );
            set_text(&self.diag_event_label, &format!("最近事件：{}", model.last_event));
            set_text(&self.diag_snapshot_label, &model.screen_lock_snapshot_text);
        }

        // ===== Page 5: 运行日志 (wall-clock throttled to >= 2s when active) =====
        if active == 5 {
            set_text(&self.log_stat_locks, &model.settings.lock_count.to_string());
            set_text(&self.log_stat_auto, &model.settings.auto_lock_count.to_string());
            set_text(
                &self.log_stat_unlocks,
                &model.settings.proximity_unlock_count.to_string(),
            );
            let filter_mode = self.target.ivars().log_filter_mode.get();
            let raw_mode = self.target.ivars().log_raw_mode.get();
            let filter_changed =
                self.last_log_filter.get() != filter_mode || self.last_log_raw_mode.get() != raw_mode;
            let force_refresh = self.target.ivars().force_log_refresh.replace(false);
            let now = std::time::Instant::now();
            let due = self
                .last_log_refresh_at
                .borrow()
                .map(|t| now.duration_since(t) >= std::time::Duration::from_secs(2))
                .unwrap_or(true);
            if tab_changed || filter_changed || force_refresh || due {
                *self.last_log_refresh_at.borrow_mut() = Some(now);
                if filter_changed || tab_changed {
                    self.last_log_filter.set(filter_mode);
                    self.last_log_raw_mode.set(raw_mode);
                    ui::set_segmented_selected(&self.log_filter_picker, Some(filter_mode));
                    ui::set_button_title_if_changed(
                        &self.log_mode_btn,
                        if raw_mode { "时间线" } else { "原始文本" },
                    );
                    self.log_timeline_card.setHidden(raw_mode);
                    self.log_raw_card.setHidden(!raw_mode);
                }

                let (events, counts) = crate::log::read_recent_events(240);
                let filtered: Vec<_> = events
                    .into_iter()
                    .filter(|ev| match_log_filter(ev, filter_mode))
                    .take(80)
                    .collect();
                let sig = format!(
                    "{filter_mode}:{raw_mode}:{}:{}",
                    filtered.len(),
                    filtered
                        .first()
                        .map(|e| e.raw.as_str())
                        .unwrap_or("")
                );
                if *self.last_log_signature.borrow() != sig {
                    *self.last_log_signature.borrow_mut() = sig;
                    let filter_name = match filter_mode {
                        1 => "锁屏",
                        2 => "解锁",
                        3 => "接近 / 离开",
                        4 => "权限",
                        5 => "全部（含心跳与界面记录）",
                        _ => "关键事件（已过滤心跳与窗口记录）",
                    };
                    let full_path = crate::log::log_file_path().display().to_string();
                    set_text(
                        &self.log_meta_label,
                        &format!(
                            "{filter_name} · 当前 {} 条（共关键 {} · 锁屏 {} · 解锁 {} · 权限 {}）",
                            filtered.len(),
                            counts.key_events,
                            counts.lock_events,
                            counts.unlock_events,
                            counts.perm_events,
                        ),
                    );
                    self.log_meta_label
                        .setToolTip(Some(&NSString::from_str(&full_path)));

                    if raw_mode {
                        let raw_text = if filtered.is_empty() {
                            "（当前筛选下暂无日志记录）".to_string()
                        } else {
                            filtered
                                .iter()
                                .map(|e| e.raw.as_str())
                                .collect::<Vec<_>>()
                                .join("\n")
                        };
                        set_text(&self.log_text_label, &raw_text);
                    } else {
                        let arranged = self.log_timeline_stack.arrangedSubviews();
                        for i in (0..arranged.count()).rev() {
                            let v = arranged.objectAtIndex(i);
                            self.log_timeline_stack.removeArrangedSubview(&v);
                            v.removeFromSuperview();
                        }
                        if filtered.is_empty() {
                            let empty_row = ui::hstack(mtm, 10.0);
                            empty_row.addArrangedSubview(&ui::sf_icon(
                                mtm,
                                "tray",
                                16.0,
                                &NSColor::secondaryLabelColor(),
                            ));
                            let empty_col = ui::vstack(mtm, 2.0);
                            empty_col.addArrangedSubview(&ui::body_label(mtm, "当前筛选下暂无事件记录"));
                            empty_col.addArrangedSubview(&ui::caption_label(
                                mtm,
                                "尝试切换上方分类（如「关键」或「全部」），或在离开/靠近触发后自动更新。",
                            ));
                            empty_row.addArrangedSubview(&empty_col);
                            ui::add_card_row(mtm, &self.log_timeline_stack, false, &empty_row);
                        } else {
                            for (idx, ev) in filtered.iter().enumerate() {
                                let row = build_log_event_row(mtm, ev);
                                ui::add_card_row(mtm, &self.log_timeline_stack, idx > 0, &row);
                            }
                        }
                    }
                }
            }
        }

        // ===== Page 6: 关于（更新检测状态） =====
        if active == 6 {
            let auto_state = if model.settings.auto_check_updates { 1 } else { 0 };
            if self.update_auto_switch.state() != auto_state {
                self.update_auto_switch.setState(auto_state);
            }
            let cur_ver = crate::updater::CURRENT_VERSION;
            let checked_str = crate::updater::format_checked_at(model.settings.last_update_check_at);
            let (icon_kind, title, sub, check_enabled, check_title, show_install, show_release, notes_opt) =
                match &model.update_state {
                    crate::updater::UpdateState::Idle => (
                        1_u8,
                        format!("NearKey {cur_ver}"),
                        format!("上次检查：{checked_str}"),
                        true,
                        "检查更新",
                        false,
                        false,
                        None,
                    ),
                    crate::updater::UpdateState::Checking => (
                        1_u8,
                        "正在检查更新…".to_string(),
                        "正在连接 GitHub Releases 获取最新版本信息".to_string(),
                        false,
                        "检查中…",
                        false,
                        false,
                        None,
                    ),
                    crate::updater::UpdateState::UpToDate { checked_at } => (
                        2_u8,
                        "已是最新版本".to_string(),
                        format!(
                            "当前版本 {cur_ver} · 上次检查：{}",
                            crate::updater::format_checked_at(Some(*checked_at))
                        ),
                        true,
                        "重新检查",
                        false,
                        false,
                        None,
                    ),
                    crate::updater::UpdateState::Available(info) => (
                        3_u8,
                        format!("发现新版本 {}", info.tag),
                        format!(
                            "当前 {cur_ver} → 最新 {}{}",
                            info.version,
                            if info.published_at.is_empty() {
                                String::new()
                            } else {
                                format!("（发布于 {}）", info.published_at)
                            }
                        ),
                        true,
                        "重检",
                        true,
                        true,
                        Some(info.notes.clone()),
                    ),
                    crate::updater::UpdateState::Downloading { tag, stage } => (
                        1_u8,
                        format!("正在更新至 {tag}…"),
                        stage.clone(),
                        false,
                        "更新中…",
                        false,
                        true,
                        None,
                    ),
                    crate::updater::UpdateState::Error(err) => (
                        4_u8,
                        "更新操作未完成".to_string(),
                        err.clone(),
                        true,
                        "重试",
                        false,
                        true,
                        None,
                    ),
                };

            if self.last_update_icon_kind.get() != icon_kind {
                self.last_update_icon_kind.set(icon_kind);
                let subs = self.update_icon_slot.subviews();
                for i in (0..subs.count()).rev() {
                    subs.objectAtIndex(i).removeFromSuperview();
                }
                let (sym, color) = match icon_kind {
                    2 => ("checkmark.circle.fill", NSColor::systemGreenColor()),
                    3 => ("arrow.down.circle.fill", NSColor::systemBlueColor()),
                    4 => ("exclamationmark.triangle.fill", NSColor::systemOrangeColor()),
                    _ => ("arrow.triangle.2.circlepath.circle.fill", NSColor::systemBlueColor()),
                };
                let iv = ui::sf_icon(mtm, sym, 22.0, &color);
                self.update_icon_slot.addSubview(&iv);
                let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                    &objc2_foundation::NSArray::from_retained_slice(&[
                        iv.centerXAnchor().constraintEqualToAnchor(&self.update_icon_slot.centerXAnchor()),
                        iv.centerYAnchor().constraintEqualToAnchor(&self.update_icon_slot.centerYAnchor()),
                    ]),
                );
            }
            ui::set_text_if_changed(&self.update_title_label, &title);
            ui::set_text_if_changed(&self.update_sub_label, &sub);
            if self.update_check_btn.isEnabled() != check_enabled {
                self.update_check_btn.setEnabled(check_enabled);
            }
            ui::set_button_title_if_changed(&self.update_check_btn, check_title);
            if self.update_install_wrap.isHidden() != !show_install {
                self.update_install_wrap.setHidden(!show_install);
            }
            if show_install {
                self.update_install_btn.setEnabled(true);
            }
            if self.update_release_btn.isHidden() != !show_release {
                self.update_release_btn.setHidden(!show_release);
            }
            let show_notes = notes_opt.is_some();
            if self.update_notes_wrap.isHidden() != !show_notes {
                self.update_notes_wrap.setHidden(!show_notes);
            }
            if let Some(n) = notes_opt {
                ui::set_text_if_changed(&self.update_notes_label, &n);
            }
        }
    }
}
