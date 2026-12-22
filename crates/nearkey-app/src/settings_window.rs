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
    NSSlider, NSStackView, NSStepper, NSSwitch, NSTextField, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{
    MainThreadMarker, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};
use std::cell::{Cell, RefCell};

const NAV_ITEMS: [(&str, &str); 5] = [
    ("概览", "gauge.with.dots.needle.33percent"),
    ("设备", "iphone.and.arrow.forward"),
    ("距离与规则", "ruler"),
    ("安全与解锁", "lock.shield"),
    ("权限与诊断", "checkmark.shield"),
];

struct SettingsTargetIvars {
    password_field: RefCell<Option<Retained<NSSecureTextField>>>,
    selected_tab: Cell<usize>,
    show_unnamed: Cell<bool>,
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
        fn select_preset(&self, sender: &NSButton) {
            let preset = match sender.tag() {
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
        }

        #[unsafe(method(openPostEvent:))]
        fn open_post_event(&self, _sender: Option<&AnyObject>) {
            permissions::prompt_post_event();
            permissions::open_post_event_settings();
        }

        #[unsafe(method(openLogs:))]
        fn open_logs(&self, _sender: Option<&AnyObject>) {
            with_coordinator(|c| c.open_log_directory());
        }
    }
);

impl NKSettingsTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(SettingsTargetIvars {
            password_field: RefCell::new(None),
            selected_tab: Cell::new(0),
            show_unnamed: Cell::new(false),
            visible_device_ids: RefCell::new(Vec::new()),
        });
        unsafe { msg_send![super(this), init] }
    }
}

pub struct SettingsWindow {
    window: Retained<NSWindow>,
    target: Retained<NKSettingsTarget>,
    nav_rows: Vec<(Retained<NSView>, Retained<NSView>, Retained<NSButton>)>,
    page_views: Vec<Retained<NSStackView>>,
    page_title_label: Retained<NSTextField>,
    // Page 0: 概览
    hero_badge_slot: Retained<NSView>,
    hero_bars_slot: Retained<NSView>,
    hero_presence_label: Retained<NSTextField>,
    hero_device_label: Retained<NSTextField>,
    hero_rssi_label: Retained<NSTextField>,
    hero_dist_label: Retained<NSTextField>,
    login_item_switch: Retained<NSSwitch>,
    login_item_status: Retained<NSTextField>,
    wake_switch: Retained<NSSwitch>,
    auto_unlock_summary: Retained<NSTextField>,
    // Page 1: 设备
    clear_device_btn: Retained<NSButton>,
    toggle_unnamed_btn: Retained<NSButton>,
    device_list_card: Retained<NSStackView>,
    // Page 2: 距离与规则
    zone_bar_slot: Retained<NSView>,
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
    perm_bt_status: Retained<NSTextField>,
    perm_ax_status: Retained<NSTextField>,
    perm_pe_status: Retained<NSTextField>,
    diag_event_label: Retained<NSTextField>,
    diag_snapshot_label: Retained<NSTextField>,
    // Diff keys
    last_hero_state: RefCell<(Presence, bool)>,
    last_hero_bars: RefCell<Option<i32>>,
    last_zone_key: RefCell<(i32, i32, Option<i32>)>,
    last_device_signature: RefCell<String>,
}

impl SettingsWindow {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::FullSizeContentView;
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(780.0, 560.0));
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
        window.setMinSize(NSSize::new(700.0, 500.0));
        unsafe {
            let _: () = msg_send![&*window, setTitlebarAppearsTransparent: true];
            let _: () = msg_send![&*window, setTitleVisibility: 1_isize];
            let _: () = msg_send![&*window, setMovableByWindowBackground: true];
            window.setReleasedWhenClosed(false);
        }
        window.center();

        let target = NKSettingsTarget::new(mtm);

        // --- Left Frosted Sidebar ---
        let sidebar = ui::sidebar_backdrop(mtm);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[ui::eq_const(
                &sidebar.widthAnchor(),
                208.0,
            )]),
        );
        let side_stack = ui::vstack(mtm, 4.0);
        // Brand row inside sidebar below traffic lights
        let brand = ui::hstack(mtm, 10.0);
        brand.addArrangedSubview(&ui::icon_badge(
            mtm,
            "key.radiowaves.forward.fill",
            30.0,
            &NSColor::controlAccentColor(),
        ));
        let brand_text = ui::vstack(mtm, 0.0);
        brand_text.addArrangedSubview(&ui::body_semibold(mtm, "NearKey"));
        brand_text.addArrangedSubview(&ui::caption_label(mtm, "近钥 · 0.1"));
        brand.addArrangedSubview(&brand_text);
        let brand_wrap = ui::inset_box(mtm, &brand, 0.0, 8.0, 14.0, 8.0);
        side_stack.addArrangedSubview(&brand_wrap);
        ui::pin_full_width(&brand_wrap, &side_stack);

        let mut nav_rows = Vec::new();
        for (idx, (title, sym)) in NAV_ITEMS.iter().enumerate() {
            let row_bg = NSView::new(mtm);
            row_bg.setTranslatesAutoresizingMaskIntoConstraints(false);
            row_bg.setWantsLayer(true);
            if let Some(layer) = row_bg.layer() {
                unsafe {
                    let _: () = msg_send![&*layer, setCornerRadius: 9.0_f64];
                }
            }
            let inner = ui::hstack(mtm, 10.0);
            let icon_slot = NSView::new(mtm);
            icon_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
            let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                &objc2_foundation::NSArray::from_retained_slice(&[
                    ui::eq_const(&icon_slot.widthAnchor(), 22.0),
                    ui::eq_const(&icon_slot.heightAnchor(), 22.0),
                ]),
            );
            let initial_color = if idx == 0 {
                NSColor::controlAccentColor()
            } else {
                NSColor::secondaryLabelColor()
            };
            icon_slot.addSubview(&ui::sf_icon(mtm, sym, 14.0, &initial_color));
            inner.addArrangedSubview(&icon_slot);
            let btn = ui::button(mtm, title, Some(&target), sel!(selectNav:));
            btn.setBordered(false);
            btn.setAlignment(objc2_app_kit::NSTextAlignment::Left);
            btn.setFont(Some(&ui::system_font(13.0)));
            btn.setTag(idx as isize);
            inner.addArrangedSubview(&btn);
            inner.addArrangedSubview(&ui::spacer(mtm));

            let wrap = ui::inset_box(mtm, &inner, 6.0, 10.0, 6.0, 10.0);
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
            nav_rows.push((row_bg, icon_slot, btn));
        }

        let side_inset = ui::inset_box(mtm, &side_stack, 42.0, 12.0, 16.0, 12.0);
        sidebar.addSubview(&side_inset);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                side_inset.topAnchor().constraintEqualToAnchor(&sidebar.topAnchor()),
                side_inset.leadingAnchor().constraintEqualToAnchor(&sidebar.leadingAnchor()),
                side_inset.trailingAnchor().constraintEqualToAnchor(&sidebar.trailingAnchor()),
            ]),
        );

        // --- Right Detail Pane ---
        let detail_bg = ui::glass_window_backdrop(mtm);
        let page_title_label = ui::title_label(mtm, "概览");
        let page_title_wrap = ui::inset_box(mtm, &page_title_label, 34.0, 26.0, 10.0, 26.0);

        let scroll = NSScrollView::new(mtm);
        scroll.setHasVerticalScroller(true);
        scroll.setDrawsBackground(false);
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
        let page0 = ui::vstack(mtm, 12.0);
        let (hero_card, hero_stack) = ui::grouped_card(mtm);
        let hero_row = ui::hstack(mtm, 14.0);
        let hero_badge_slot = NSView::new(mtm);
        hero_badge_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                ui::eq_const(&hero_badge_slot.widthAnchor(), 52.0),
                ui::eq_const(&hero_badge_slot.heightAnchor(), 52.0),
            ]),
        );
        hero_badge_slot.addSubview(&ui::icon_badge(
            mtm,
            "lock.circle.fill",
            52.0,
            &NSColor::systemGrayColor(),
        ));
        let hero_text = ui::vstack(mtm, 2.0);
        let hero_presence_label = ui::title_label(mtm, "等待信号");
        let hero_device_label = ui::caption_label(mtm, "未选择设备");
        hero_text.addArrangedSubview(&hero_presence_label);
        hero_text.addArrangedSubview(&hero_device_label);

        let hero_metrics = ui::hstack(mtm, 22.0);
        let rssi_col = ui::vstack(mtm, 2.0);
        rssi_col.setAlignment(objc2_app_kit::NSLayoutAttribute::Trailing);
        rssi_col.addArrangedSubview(&ui::caption_label(mtm, "平滑信号"));
        let hero_bars_slot = NSView::new(mtm);
        hero_bars_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                ui::eq_const(&hero_bars_slot.widthAnchor(), 20.0),
                ui::eq_const(&hero_bars_slot.heightAnchor(), 16.0),
            ]),
        );
        let hero_rssi_line = ui::hstack(mtm, 6.0);
        hero_rssi_line.addArrangedSubview(&hero_bars_slot);
        let hero_rssi_label = ui::rssi_badge(mtm, "—");
        hero_rssi_label.setFont(Some(&ui::mono_font(16.0)));
        hero_rssi_label.setTextColor(Some(&NSColor::labelColor()));
        hero_rssi_line.addArrangedSubview(&hero_rssi_label);
        rssi_col.addArrangedSubview(&hero_rssi_line);

        let dist_col = ui::vstack(mtm, 1.0);
        dist_col.setAlignment(objc2_app_kit::NSLayoutAttribute::Trailing);
        dist_col.addArrangedSubview(&ui::caption_label(mtm, "估算距离"));
        let hero_dist_label = ui::rssi_badge(mtm, "—");
        hero_dist_label.setFont(Some(&ui::mono_font(16.0)));
        hero_dist_label.setTextColor(Some(&NSColor::labelColor()));
        dist_col.addArrangedSubview(&hero_dist_label);

        hero_metrics.addArrangedSubview(&rssi_col);
        hero_metrics.addArrangedSubview(&dist_col);
        hero_row.addArrangedSubview(&hero_badge_slot);
        hero_row.addArrangedSubview(&hero_text);
        hero_row.addArrangedSubview(&ui::spacer(mtm));
        hero_row.addArrangedSubview(&hero_metrics);
        ui::add_card_row(mtm, &hero_stack, false, &hero_row);
        page0.addArrangedSubview(&hero_card);
        ui::pin_full_width(&hero_card, &page0);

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

        let auto_unlock_summary = ui::caption_label(mtm, "已关闭");
        ui::add_card_row(
            mtm,
            &gen_stack,
            true,
            &ui::form_row(mtm, "自动解锁", Some("可在「安全与解锁」中开启"), &auto_unlock_summary),
        );
        page0.addArrangedSubview(&gen_card);
        ui::pin_full_width(&gen_card, &page0);

        // ===== Page 1: 设备 =====
        let page1 = ui::vstack(mtm, 10.0);
        let dev_actions = ui::hstack(mtm, 6.0);
        let clear_device_btn = ui::button(mtm, "清除选择", Some(&target), sel!(clearDevice:));
        clear_device_btn.setControlSize(NSControlSize::Small);
        let toggle_unnamed_btn = ui::button(mtm, "显示未命名设备", Some(&target), sel!(toggleShowUnnamed:));
        toggle_unnamed_btn.setControlSize(NSControlSize::Small);
        dev_actions.addArrangedSubview(&clear_device_btn);
        dev_actions.addArrangedSubview(&toggle_unnamed_btn);
        let dev_hdr = ui::section_header_row(mtm, "附近蓝牙设备", Some(&dev_actions));
        page1.addArrangedSubview(&dev_hdr);
        ui::pin_full_width(&dev_hdr, &page1);

        let (dev_list_container, device_list_card) = ui::grouped_card(mtm);
        page1.addArrangedSubview(&dev_list_container);
        ui::pin_full_width(&dev_list_container, &page1);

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
                12.0,
            )]),
        );
        let zone_scale = ui::hstack(mtm, 0.0);
        zone_scale.addArrangedSubview(&ui::mono_caption(mtm, "-110 dBm"));
        zone_scale.addArrangedSubview(&ui::spacer(mtm));
        zone_scale.addArrangedSubview(&ui::mono_caption(mtm, "-70 dBm"));
        zone_scale.addArrangedSubview(&ui::spacer(mtm));
        zone_scale.addArrangedSubview(&ui::mono_caption(mtm, "-30 dBm"));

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
        for (idx, preset) in DistancePreset::ALL.iter().enumerate() {
            let btn = ui::button(mtm, preset.title(), Some(&target), sel!(selectPreset:));
            btn.setControlSize(NSControlSize::Small);
            btn.setTag(idx as isize);
            preset_row.addArrangedSubview(&btn);
        }
        preset_row.addArrangedSubview(&ui::spacer(mtm));
        ui::add_card_row(mtm, &zone_stack, true, &preset_row);
        page2.addArrangedSubview(&zone_card);
        ui::pin_full_width(&zone_card, &page2);

        let (thresh_card, thresh_stack) = ui::grouped_card(mtm);
        let unlock_box = ui::vstack(mtm, 6.0);
        let unlock_top = ui::hstack(mtm, 8.0);
        let unlock_threshold_label = ui::body_label(mtm, "解锁阈值：≥ -60 dBm");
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
        let lock_threshold_label = ui::body_label(mtm, "锁定阈值：≤ -80 dBm");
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
        ui::add_card_row(
            mtm,
            &sec_stack,
            false,
            &ui::form_row(
                mtm,
                "靠近时自动解锁",
                Some("仅在真实信号离开后再靠近时触发；连续失败 2 次自动清除密码"),
                &auto_unlock_switch,
            ),
        );
        let platform_sso_switch = ui::switch_control(mtm, false, Some(&target), sel!(togglePlatformSSO:));
        ui::add_card_row(
            mtm,
            &sec_stack,
            true,
            &ui::form_row(
                mtm,
                "兼容 Platform SSO 锁屏界面",
                Some("仅在确认锁屏由 PlatformSSO 托管时开启"),
                &platform_sso_switch,
            ),
        );
        page3.addArrangedSubview(&sec_card);
        ui::pin_full_width(&sec_card, &page3);

        let pw_hdr = ui::section_header_row(mtm, "钥匙串登录密码", None);
        page3.addArrangedSubview(&pw_hdr);
        ui::pin_full_width(&pw_hdr, &page3);

        let (pw_card, pw_stack) = ui::grouped_card(mtm);
        let pw_input_row = ui::hstack(mtm, 8.0);
        let pw_field = ui::secure_field(mtm, "输入 Mac 登录密码");
        pw_input_row.addArrangedSubview(&pw_field);
        pw_input_row.addArrangedSubview(&ui::button(mtm, "保存", Some(&target), sel!(savePassword:)));
        *target.ivars().password_field.borrow_mut() = Some(pw_field);
        ui::add_card_row(mtm, &pw_stack, false, &pw_input_row);

        let password_status_label = ui::caption_label(mtm, "钥匙串中尚未保存登录密码");
        let clear_password_btn = ui::button(mtm, "清除密码", Some(&target), sel!(clearPassword:));
        clear_password_btn.setControlSize(NSControlSize::Small);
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
        let mk_perm = |title: &str, subtitle: &str, action, add_sep| {
            let right = ui::hstack(mtm, 10.0);
            let status = ui::caption_label(mtm, "✗");
            let btn = ui::button(mtm, "授权 / 重检", Some(&target), action);
            btn.setControlSize(NSControlSize::Small);
            right.addArrangedSubview(&status);
            right.addArrangedSubview(&btn);
            ui::add_card_row(mtm, &perm_stack, add_sep, &ui::form_row(mtm, title, Some(subtitle), &right));
            status
        };
        let perm_bt_status = mk_perm("蓝牙", "扫描附近设备广播信号", sel!(requestBluetooth:), false);
        let perm_ax_status = mk_perm("辅助功能", "定位原生锁屏密码输入框", sel!(openAccessibility:), true);
        let perm_pe_status = mk_perm("Post Event Access", "向 loginwindow 投递按键", sel!(openPostEvent:), true);
        page4.addArrangedSubview(&perm_card);
        ui::pin_full_width(&perm_card, &page4);

        let diag_btn = ui::button(mtm, "打开日志目录", Some(&target), sel!(openLogs:));
        diag_btn.setControlSize(NSControlSize::Small);
        let diag_hdr = ui::section_header_row(mtm, "运行诊断", Some(&diag_btn));
        page4.addArrangedSubview(&diag_hdr);
        ui::pin_full_width(&diag_hdr, &page4);

        let (diag_card, diag_stack) = ui::grouped_card(mtm);
        let diag_event_label = ui::mono_caption(mtm, "最近事件：—");
        ui::add_card_row(mtm, &diag_stack, false, &diag_event_label);
        let diag_snapshot_label = ui::mono_caption(mtm, "—");
        ui::add_card_row(mtm, &diag_stack, true, &diag_snapshot_label);
        page4.addArrangedSubview(&diag_card);
        ui::pin_full_width(&diag_card, &page4);

        let page_views = vec![page0, page1, page2, page3, page4];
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

        if let Some(content) = window.contentView() {
            let doc_clip = scroll.contentView();
            content.addSubview(&sidebar);
            content.addSubview(&split_sep);
            content.addSubview(&detail_bg);
            content.addSubview(&page_title_wrap);
            content.addSubview(&scroll);

            let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                &objc2_foundation::NSArray::from_retained_slice(&[
                    sidebar.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
                    sidebar.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
                    sidebar.leadingAnchor().constraintEqualToAnchor(&content.leadingAnchor()),
                    split_sep.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
                    split_sep.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
                    split_sep.leadingAnchor().constraintEqualToAnchor(&sidebar.trailingAnchor()),
                    ui::eq_const(&split_sep.widthAnchor(), 1.0),
                    detail_bg.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
                    detail_bg.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
                    detail_bg.leadingAnchor().constraintEqualToAnchor(&split_sep.trailingAnchor()),
                    detail_bg.trailingAnchor().constraintEqualToAnchor(&content.trailingAnchor()),
                    page_title_wrap.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
                    page_title_wrap.leadingAnchor().constraintEqualToAnchor(&split_sep.trailingAnchor()),
                    page_title_wrap.trailingAnchor().constraintEqualToAnchor(&content.trailingAnchor()),
                    scroll.topAnchor().constraintEqualToAnchor(&page_title_wrap.bottomAnchor()),
                    scroll.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
                    scroll.leadingAnchor().constraintEqualToAnchor(&split_sep.trailingAnchor()),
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
            hero_badge_slot,
            hero_bars_slot,
            hero_presence_label,
            hero_device_label,
            hero_rssi_label,
            hero_dist_label,
            login_item_switch,
            login_item_status,
            wake_switch,
            auto_unlock_summary,
            clear_device_btn,
            toggle_unnamed_btn,
            device_list_card,
            zone_bar_slot,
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
            perm_bt_status,
            perm_ax_status,
            perm_pe_status,
            diag_event_label,
            diag_snapshot_label,
            last_hero_state: RefCell::new((Presence::Unknown, false)),
            last_hero_bars: RefCell::new(None),
            last_zone_key: RefCell::new((-80, -60, None)),
            last_device_signature: RefCell::new(String::new()),
        }
    }

    pub fn show(&self) {
        self.window.makeKeyAndOrderFront(None);
    }

    pub fn refresh(&self, mtm: MainThreadMarker, model: &AppModel) {
        let active = self.target.ivars().selected_tab.get().min(NAV_ITEMS.len() - 1);
        for (idx, (row, icon_slot, btn)) in self.nav_rows.iter().enumerate() {
            let selected = idx == active;
            if let Some(layer) = row.layer() {
                if selected {
                    let bg = ui::with_alpha(&NSColor::controlAccentColor(), 0.14);
                    layer.setBackgroundColor(Some(&bg.CGColor()));
                } else {
                    layer.setBackgroundColor(None);
                }
            }
            let subs = icon_slot.subviews();
            for i in (0..subs.count()).rev() {
                subs.objectAtIndex(i).removeFromSuperview();
            }
            let tint = if selected {
                NSColor::controlAccentColor()
            } else {
                NSColor::secondaryLabelColor()
            };
            icon_slot.addSubview(&ui::sf_icon(mtm, NAV_ITEMS[idx].1, 14.0, &tint));
            let font = if selected {
                ui::semibold_font(13.0)
            } else {
                ui::system_font(13.0)
            };
            btn.setFont(Some(&font));
        }
        for (idx, pv) in self.page_views.iter().enumerate() {
            pv.setHidden(idx != active);
        }
        self.page_title_label
            .setStringValue(&NSString::from_str(NAV_ITEMS[active].0));

        let set_text = |lbl: &NSTextField, text: &str| {
            lbl.setStringValue(&NSString::from_str(text));
        };

        // Hero badge
        let hero_key = (model.presence, model.is_paused);
        if *self.last_hero_state.borrow() != hero_key {
            *self.last_hero_state.borrow_mut() = hero_key;
            let subs = self.hero_badge_slot.subviews();
            for i in (0..subs.count()).rev() {
                subs.objectAtIndex(i).removeFromSuperview();
            }
            let (symbol, tint) = if model.is_paused {
                ("pause.circle.fill", NSColor::systemOrangeColor())
            } else {
                match model.presence {
                    Presence::Near => ("lock.open.fill", NSColor::systemGreenColor()),
                    Presence::Away => ("lock.fill", NSColor::systemRedColor()),
                    Presence::Unknown => ("lock.circle.fill", NSColor::systemGrayColor()),
                }
            };
            self.hero_badge_slot
                .addSubview(&ui::icon_badge(mtm, symbol, 52.0, &tint));
        }

        if *self.last_hero_bars.borrow() != model.smoothed_rssi {
            *self.last_hero_bars.borrow_mut() = model.smoothed_rssi;
            let subs = self.hero_bars_slot.subviews();
            for i in (0..subs.count()).rev() {
                subs.objectAtIndex(i).removeFromSuperview();
            }
            if let Some(r) = model.smoothed_rssi {
                self.hero_bars_slot.addSubview(&ui::signal_bars(mtm, r));
            }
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
        set_text(
            &self.hero_rssi_label,
            &model
                .smoothed_rssi
                .map(|r| format!("{r} dBm"))
                .unwrap_or_else(|| "—".into()),
        );
        set_text(
            &self.hero_dist_label,
            &model
                .smoothed_rssi
                .map(DistanceEstimate::describe)
                .unwrap_or_else(|| "—".into()),
        );

        self.login_item_switch
            .setState(if model.launch_at_login { 1 } else { 0 });
        let login_hint = if model.launch_at_login_status_text == "未启用"
            || model.launch_at_login_status_text == "已启用"
        {
            ""
        } else {
            model.launch_at_login_status_text.as_str()
        };
        set_text(&self.login_item_status, login_hint);
        self.wake_switch
            .setState(if model.settings.wake_on_proximity { 1 } else { 0 });
        set_text(
            &self.auto_unlock_summary,
            if model.settings.auto_unlock_enabled { "已开启" } else { "已关闭" },
        );

        // Devices page
        self.clear_device_btn
            .setHidden(model.settings.selected_device_id.is_none());
        let unnamed_count = model.discovered.iter().filter(|d| !d.is_named).count();
        let show_unnamed = self.target.ivars().show_unnamed.get();
        let toggle_title = if show_unnamed {
            "隐藏未命名设备".to_string()
        } else if unnamed_count > 0 {
            format!("显示未命名 ({unnamed_count})")
        } else {
            "显示未命名".to_string()
        };
        self.toggle_unnamed_btn
            .setTitle(&NSString::from_str(&toggle_title));

        let filtered: Vec<_> = model
            .discovered
            .iter()
            .filter(|d| {
                show_unnamed
                    || d.is_named
                    || model.settings.selected_device_id.as_deref() == Some(d.id.as_str())
            })
            .take(16)
            .cloned()
            .collect();

        let sig = format!(
            "{}:{}:{}",
            show_unnamed,
            model.settings.selected_device_id.as_deref().unwrap_or(""),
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

            let views = self.device_list_card.arrangedSubviews();
            for i in (0..views.count()).rev() {
                let v = views.objectAtIndex(i);
                self.device_list_card.removeArrangedSubview(&v);
                v.removeFromSuperview();
            }

            if filtered.is_empty() {
                let empty = ui::caption_label(
                    mtm,
                    if model.discovered.is_empty() {
                        "正在扫描附近 BLE 设备，请确认蓝牙已开启…"
                    } else {
                        "暂未发现有名称的设备，可点击右上角「显示未命名」查看。"
                    },
                );
                ui::add_card_row(mtm, &self.device_list_card, false, &empty);
            } else {
                for (idx, dev) in filtered.iter().enumerate() {
                    let is_selected =
                        model.settings.selected_device_id.as_deref() == Some(dev.id.as_str());
                    let row = ui::hstack(mtm, 10.0);
                    let icon_tint = if is_selected {
                        NSColor::controlAccentColor()
                    } else {
                        NSColor::secondaryLabelColor()
                    };
                    row.addArrangedSubview(&ui::sf_icon(
                        mtm,
                        ui::device_icon_name(&dev.name, dev.is_named),
                        15.0,
                        &icon_tint,
                    ));
                    let name_text = if dev.is_named {
                        dev.name.clone()
                    } else {
                        format!("未命名 ({})", &dev.id[..8.min(dev.id.len())])
                    };
                    let name_lbl = if is_selected {
                        ui::body_semibold(mtm, &name_text)
                    } else {
                        ui::body_label(mtm, &name_text)
                    };
                    row.addArrangedSubview(&name_lbl);
                    row.addArrangedSubview(&ui::spacer(mtm));
                    row.addArrangedSubview(&ui::signal_bars(mtm, dev.rssi));
                    row.addArrangedSubview(&ui::rssi_badge(mtm, &format!("{} dBm", dev.rssi)));
                    let btn = ui::button(
                        mtm,
                        if is_selected { "已选择 ✓" } else { "选择" },
                        Some(&self.target),
                        sel!(selectDeviceByTag:),
                    );
                    btn.setControlSize(NSControlSize::Small);
                    btn.setTag(idx as isize);
                    btn.setEnabled(!is_selected);
                    row.addArrangedSubview(&btn);
                    ui::add_card_row(mtm, &self.device_list_card, idx > 0, &row);
                }
            }
        }

        // Distance & rules
        let cfg = &model.settings.proximity;
        let zone_key = (cfg.lock_rssi, cfg.unlock_rssi, model.smoothed_rssi);
        if *self.last_zone_key.borrow() != zone_key {
            *self.last_zone_key.borrow_mut() = zone_key;
            let subs = self.zone_bar_slot.subviews();
            for i in (0..subs.count()).rev() {
                subs.objectAtIndex(i).removeFromSuperview();
            }
            let bar = ui::threshold_zone_bar(mtm, cfg.lock_rssi, cfg.unlock_rssi, model.smoothed_rssi);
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
            &format!("解锁阈值：平滑 RSSI ≥ {} dBm 判定为在桌前", cfg.unlock_rssi),
        );
        self.unlock_slider.setIntValue(cfg.unlock_rssi);
        set_text(
            &self.lock_threshold_label,
            &format!("锁定阈值：平滑 RSSI ≤ {} dBm 开始计时离开", cfg.lock_rssi),
        );
        self.lock_slider.setIntValue(cfg.lock_rssi);
        set_text(&self.lock_delay_label, &format!("{} 秒", cfg.lock_delay as i64));
        self.lock_delay_stepper.setDoubleValue(cfg.lock_delay);
        set_text(&self.no_signal_label, &format!("{} 秒", cfg.no_signal_timeout as i64));
        self.no_signal_stepper.setDoubleValue(cfg.no_signal_timeout);
        set_text(&self.window_size_label, &format!("{} 个", cfg.smoothing_window));
        self.window_size_stepper.setIntValue(cfg.smoothing_window as i32);
        set_text(&self.min_samples_label, &format!("{} 个", cfg.minimum_unlock_samples));
        self.min_samples_stepper.setMaxValue(cfg.smoothing_window as f64);
        self.min_samples_stepper.setIntValue(cfg.minimum_unlock_samples as i32);

        // Security
        self.auto_unlock_switch
            .setState(if model.settings.auto_unlock_enabled { 1 } else { 0 });
        self.platform_sso_switch
            .setState(if model.settings.allow_platform_sso { 1 } else { 0 });
        if model.has_password {
            set_text(&self.password_status_label, "✓ 钥匙串中已保存登录密码");
            self.password_status_label
                .setTextColor(Some(&NSColor::systemGreenColor()));
        } else {
            set_text(&self.password_status_label, "钥匙串中尚未保存登录密码");
            self.password_status_label
                .setTextColor(Some(&NSColor::secondaryLabelColor()));
        }
        self.clear_password_btn.setHidden(!model.has_password);
        set_text(
            &self.unlock_result_label,
            &format!("最近一次解锁结果：{}", model.last_unlock_result),
        );

        // Permissions & diagnostics
        let set_perm = |lbl: &NSTextField, ok: bool, detail: &str| {
            let txt = if ok {
                format!("✓ {detail}")
            } else {
                format!("✗ {detail}")
            };
            lbl.setStringValue(&NSString::from_str(&txt));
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
        set_text(&self.diag_event_label, &format!("最近事件：{}", model.last_event));
        set_text(&self.diag_snapshot_label, &model.screen_lock_snapshot_text);
    }
}
