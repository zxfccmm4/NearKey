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

struct NavItem {
    title: &'static str,
    symbol: &'static str,
    tile_icon: &'static str,
    top_rgb: (f64, f64, f64),
    bot_rgb: (f64, f64, f64),
}

const NAV_ITEMS: [NavItem; 5] = [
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
    nav_rows: Vec<(Retained<NSView>, Retained<NSButton>)>,
    page_views: Vec<Retained<NSStackView>>,
    page_title_label: Retained<NSTextField>,
    page_event_dot_slot: Retained<NSView>,
    page_event_label: Retained<NSTextField>,
    side_bt_dot_slot: Retained<NSView>,
    side_bt_label: Retained<NSTextField>,
    // Page 0: 概览
    hero_badge_slot: Retained<NSView>,
    hero_bars_slot: Retained<NSView>,
    hero_presence_label: Retained<NSTextField>,
    hero_chip_wrap: Retained<NSView>,
    hero_chip_label: Retained<NSTextField>,
    hero_device_label: Retained<NSTextField>,
    hero_rssi_label: Retained<NSTextField>,
    hero_dist_label: Retained<NSTextField>,
    overview_zone_bar_slot: Retained<NSView>,
    overview_zone_summary: Retained<NSTextField>,
    overview_preset_buttons: Vec<Retained<NSButton>>,
    overview_cal_btn: Retained<NSButton>,
    login_item_switch: Retained<NSSwitch>,
    login_item_status: Retained<NSTextField>,
    wake_switch: Retained<NSSwitch>,
    auto_unlock_sub: Retained<NSTextField>,
    auto_unlock_link_btn: Retained<NSButton>,
    // Page 1: 设备
    clear_device_btn: Retained<NSButton>,
    toggle_unnamed_btn: Retained<NSButton>,
    device_list_card: Retained<NSStackView>,
    // Page 2: 距离与规则
    zone_bar_slot: Retained<NSView>,
    rule_preset_buttons: Vec<Retained<NSButton>>,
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
    diag_event_label: Retained<NSTextField>,
    diag_snapshot_label: Retained<NSTextField>,
    // Diff keys
    last_hero_key: RefCell<(Presence, bool, String, bool)>,
    last_hero_bars: RefCell<Option<i32>>,
    last_side_bt_ok: RefCell<Option<(i64, bool)>>,
    last_perm_icons: RefCell<(Option<bool>, Option<bool>, Option<bool>)>,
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
        brand_text.addArrangedSubview(&ui::caption_label(mtm, "近钥 · 0.1.0"));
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

        let hero_bars_slot = NSView::new(mtm);
        hero_bars_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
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
        let mut overview_preset_buttons = Vec::new();
        for (idx, preset) in DistancePreset::ALL.iter().enumerate() {
            let short = match preset {
                DistancePreset::Near => "近 · 1 m",
                DistancePreset::Standard => "中 · 3 m",
                DistancePreset::Far => "远 · 5 m",
            };
            let btn = ui::preset_button(
                mtm,
                short,
                idx as isize,
                idx == 1,
                Some(&target),
                sel!(selectPreset:),
            );
            overview_preset_buttons.push(btn);
        }
        let ov_seg_bar = ui::segmented_pill_bar(mtm, &overview_preset_buttons);
        ov_preset_row.addArrangedSubview(&ov_seg_bar);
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
        let mut rule_preset_buttons = Vec::new();
        for (idx, preset) in DistancePreset::ALL.iter().enumerate() {
            let btn = ui::preset_button(
                mtm,
                preset.title(),
                idx as isize,
                idx == 1,
                Some(&target),
                sel!(selectPreset:),
            );
            rule_preset_buttons.push(btn);
        }
        let rule_seg_bar = ui::segmented_pill_bar(mtm, &rule_preset_buttons);
        preset_row.addArrangedSubview(&rule_seg_bar);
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
            "向 loginwindow 投递按键",
            sel!(openPostEvent:),
            true,
        );
        page4.addArrangedSubview(&perm_card);
        ui::pin_full_width(&perm_card, &page4);

        let diag_btn = ui::capsule_asset_button(mtm, "打开日志目录", None, Some(&target), sel!(openLogs:));
        let diag_hdr = ui::section_header_row(mtm, "运行诊断", Some(&diag_btn));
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
            hero_bars_slot,
            hero_presence_label,
            hero_chip_wrap,
            hero_chip_label,
            hero_device_label,
            hero_rssi_label,
            hero_dist_label,
            overview_zone_bar_slot,
            overview_zone_summary,
            overview_preset_buttons,
            overview_cal_btn,
            login_item_switch,
            login_item_status,
            wake_switch,
            auto_unlock_sub,
            auto_unlock_link_btn,
            clear_device_btn,
            toggle_unnamed_btn,
            device_list_card,
            zone_bar_slot,
            rule_preset_buttons,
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
            diag_event_label,
            diag_snapshot_label,
            last_hero_key: RefCell::new((Presence::Unknown, false, String::new(), false)),
            last_hero_bars: RefCell::new(None),
            last_side_bt_ok: RefCell::new(None),
            last_perm_icons: RefCell::new((None, None, None)),
            last_zone_key: RefCell::new((i32::MIN, i32::MIN, None)),
            last_device_signature: RefCell::new(String::new()),
        }
    }

    pub fn show(&self) {
        self.window.makeKeyAndOrderFront(None);
    }

    pub fn refresh(&self, mtm: MainThreadMarker, model: &AppModel) {
        let active = self.target.ivars().selected_tab.get().min(NAV_ITEMS.len() - 1);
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
        self.page_title_label
            .setStringValue(&NSString::from_str(NAV_ITEMS[active].title));

        let set_text = |lbl: &NSTextField, text: &str| {
            lbl.setStringValue(&NSString::from_str(text));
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

        // Hero real hardware device stage badge + status chip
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
        self.overview_cal_btn.setEnabled(model.smoothed_rssi.is_some());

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
        self.auto_unlock_link_btn.setTitle(&NSString::from_str(
            if model.settings.auto_unlock_enabled {
                "已开启 ›"
            } else {
                "已关闭 ›"
            },
        ));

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
                    let is_selected =
                        model.settings.selected_device_id.as_deref() == Some(dev.id.as_str());
                    let row = ui::hstack(mtm, 12.0);
                    let dev_tint = if is_selected {
                        Some(NSColor::controlAccentColor())
                    } else {
                        None
                    };
                    row.addArrangedSubview(&ui::device_stage_badge(
                        mtm,
                        &dev.name,
                        dev.is_named,
                        40.0,
                        dev_tint.as_deref(),
                    ));
                    let name_text = if dev.is_named {
                        dev.name.clone()
                    } else {
                        format!("未命名 ({})", &dev.id[..8.min(dev.id.len())])
                    };
                    let name_col = ui::vstack(mtm, 1.0);
                    let name_lbl = if is_selected {
                        ui::body_semibold(mtm, &name_text)
                    } else {
                        ui::body_label(mtm, &name_text)
                    };
                    let kind_text = if is_selected {
                        "正在感应"
                    } else if dev.is_named {
                        "点击切换监测设备"
                    } else {
                        "未知 BLE 广播设备"
                    };
                    name_col.addArrangedSubview(&name_lbl);
                    name_col.addArrangedSubview(&ui::caption_label(mtm, kind_text));
                    row.addArrangedSubview(&name_col);
                    row.addArrangedSubview(&ui::spacer(mtm));
                    row.addArrangedSubview(&ui::signal_bars(mtm, dev.rssi));
                    row.addArrangedSubview(&ui::rssi_badge(mtm, &DistanceEstimate::describe(dev.rssi)));
                    let btn = ui::capsule_asset_button(
                        mtm,
                        if is_selected { "已选择 ✓" } else { "选择" },
                        None,
                        Some(&self.target),
                        sel!(selectDeviceByTag:),
                    );
                    btn.setTag(idx as isize);
                    btn.setEnabled(!is_selected);
                    row.addArrangedSubview(&btn);
                    let row_wrap = ui::selectable_row_container(mtm, &row, is_selected);
                    self.device_list_card.addArrangedSubview(&row_wrap);
                    ui::pin_full_width(&row_wrap, &self.device_list_card);
                }
            }
        }

        // Distance & rules (update both Overview and Distance tab zone bars + preset highlights)
        let cfg = &model.settings.proximity;
        set_text(
            &self.overview_zone_summary,
            &format!(
                "靠近 {} 解锁 · 远离 {} 锁定",
                DistanceEstimate::describe(cfg.unlock_rssi),
                DistanceEstimate::describe(cfg.lock_rssi),
            ),
        );
        for (idx, btn) in self.overview_preset_buttons.iter().enumerate() {
            let p = DistancePreset::ALL[idx];
            let active = cfg.unlock_rssi == p.unlock_rssi() && cfg.lock_rssi == p.lock_rssi();
            ui::style_preset_button(btn, active);
        }
        for (idx, btn) in self.rule_preset_buttons.iter().enumerate() {
            let p = DistancePreset::ALL[idx];
            let active = cfg.unlock_rssi == p.unlock_rssi() && cfg.lock_rssi == p.lock_rssi();
            ui::style_preset_button(btn, active);
        }

        let zone_key = (cfg.lock_rssi, cfg.unlock_rssi, model.smoothed_rssi);
        if *self.last_zone_key.borrow() != zone_key {
            *self.last_zone_key.borrow_mut() = zone_key;
            for slot in [&self.overview_zone_bar_slot, &self.zone_bar_slot] {
                let subs = slot.subviews();
                for i in (0..subs.count()).rev() {
                    subs.objectAtIndex(i).removeFromSuperview();
                }
                let bar =
                    ui::threshold_zone_bar(mtm, cfg.lock_rssi, cfg.unlock_rssi, model.smoothed_rssi);
                slot.addSubview(&bar);
                let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                    &objc2_foundation::NSArray::from_retained_slice(&[
                        bar.topAnchor().constraintEqualToAnchor(&slot.topAnchor()),
                        bar.bottomAnchor().constraintEqualToAnchor(&slot.bottomAnchor()),
                        bar.leadingAnchor().constraintEqualToAnchor(&slot.leadingAnchor()),
                        bar.trailingAnchor().constraintEqualToAnchor(&slot.trailingAnchor()),
                    ]),
                );
            }
        }

        set_text(
            &self.unlock_threshold_label,
            &format!(
                "解锁距离：靠近至 {} 以内判定为在桌前",
                DistanceEstimate::describe(cfg.unlock_rssi)
            ),
        );
        self.unlock_slider.setIntValue(cfg.unlock_rssi);
        set_text(
            &self.lock_threshold_label,
            &format!(
                "锁定距离：远离至 {} 以外开始计时离开",
                DistanceEstimate::describe(cfg.lock_rssi)
            ),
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

        // Permissions & diagnostics with real Fluent Color status icons
        let perm_key = (
            Some(model.is_bluetooth_allowed()),
            Some(model.accessibility_trusted),
            Some(model.post_event_access),
        );
        if *self.last_perm_icons.borrow() != perm_key {
            *self.last_perm_icons.borrow_mut() = perm_key;
            for (slot, ok) in [
                (&self.perm_bt_icon_slot, model.is_bluetooth_allowed()),
                (&self.perm_ax_icon_slot, model.accessibility_trusted),
                (&self.perm_pe_icon_slot, model.post_event_access),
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
            lbl.setStringValue(&NSString::from_str(detail));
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
