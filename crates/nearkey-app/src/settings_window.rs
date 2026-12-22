//! Native AppKit Settings window (`NSWindow` + `NSScrollView` + rounded cards).

use crate::coordinator::{with_coordinator, Coordinator};
use crate::permissions;
use crate::settings::AppModel;
use crate::ui_helpers as ui;
use nearkey_core::{DistanceEstimate, DistancePreset};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSScrollView, NSSecureTextField, NSSlider, NSStackView,
    NSStepper, NSSwitch, NSTextField, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{MainThreadMarker, NSEdgeInsets, NSPoint, NSRect, NSSize, NSString};
use std::cell::RefCell;

struct SettingsTargetIvars {
    password_field: RefCell<Option<Retained<NSSecureTextField>>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = SettingsTargetIvars]
    #[name = "NKSettingsTarget"]
    struct NKSettingsTarget;

    unsafe impl NSObjectProtocol for NKSettingsTarget {}

    impl NKSettingsTarget {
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
            with_coordinator(Coordinator::clear_selected_device);
        }

        #[unsafe(method(selectDeviceByTag:))]
        fn select_device_by_tag(&self, sender: &objc2_app_kit::NSButton) {
            let idx = sender.tag();
            if idx >= 0 {
                with_coordinator(|c| c.select_device_at_index(idx as usize));
            }
        }

        #[unsafe(method(selectPreset:))]
        fn select_preset(&self, sender: &objc2_app_kit::NSButton) {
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
                c.update_proximity(|cfg| {
                    cfg.unlock_rssi = v;
                });
            });
        }

        #[unsafe(method(lockSliderChanged:))]
        fn lock_slider_changed(&self, sender: &NSSlider) {
            let v = sender.intValue();
            with_coordinator(|c| {
                c.update_proximity(|cfg| {
                    cfg.lock_rssi = v;
                });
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
    }
);

use objc2_foundation::{NSObject, NSObjectProtocol};

impl NKSettingsTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(SettingsTargetIvars {
            password_field: RefCell::new(None),
        });
        unsafe { msg_send![super(this), init] }
    }
}

pub struct SettingsWindow {
    window: Retained<NSWindow>,
    target: Retained<NKSettingsTarget>,
    // Dynamic refs updated in place
    presence_val: Retained<NSTextField>,
    rssi_val: Retained<NSTextField>,
    distance_val: Retained<NSTextField>,
    event_val: Retained<NSTextField>,
    snapshot_label: Retained<NSTextField>,
    unlock_result_label: Retained<NSTextField>,
    login_item_switch: Retained<NSSwitch>,
    login_item_status: Retained<NSTextField>,
    wake_switch: Retained<NSSwitch>,
    selected_device_label: Retained<NSTextField>,
    device_list_stack: Retained<NSStackView>,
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
    auto_unlock_switch: Retained<NSSwitch>,
    platform_sso_switch: Retained<NSSwitch>,
    password_status_label: Retained<NSTextField>,
    perm_bt_label: Retained<NSTextField>,
    perm_ax_label: Retained<NSTextField>,
    perm_pe_label: Retained<NSTextField>,
    diag_snapshot_label: Retained<NSTextField>,
    diag_perm_label: Retained<NSTextField>,
    last_device_signature: RefCell<String>,
}

impl SettingsWindow {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable;
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(780.0, 760.0));
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                mtm.alloc(),
                rect,
                style,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        window.setTitle(&NSString::from_str("NearKey 设置"));
        unsafe { window.setReleasedWhenClosed(false) };
        window.center();

        let target = NKSettingsTarget::new(mtm);

        let scroll = NSScrollView::new(mtm);
        scroll.setHasVerticalScroller(true);
        scroll.setDrawsBackground(false);
        scroll.setTranslatesAutoresizingMaskIntoConstraints(false);

        let root = ui::vstack(mtm, 14.0);
        root.setEdgeInsets(NSEdgeInsets {
            top: 22.0,
            left: 24.0,
            bottom: 24.0,
            right: 24.0,
        });

        root.addArrangedSubview(&ui::title_label(mtm, "NearKey 设置"));
        root.addArrangedSubview(&ui::subtitle_label(
            mtm,
            "使用 iPhone / Apple Watch 的 BLE 信号强度判断你在不在桌前（纯原生 Rust + AppKit）。",
        ));

        // 1. 状态卡
        let (status_card, status_body) = ui::card(mtm, "当前状态");
        let metrics_row = ui::hstack(mtm, 28.0);
        let mk_metric = |title: &str| {
            let col = ui::vstack(mtm, 2.0);
            col.addArrangedSubview(&ui::caption_label(mtm, title));
            let val = ui::metric_value_label(mtm, "—");
            col.addArrangedSubview(&val);
            metrics_row.addArrangedSubview(&col);
            val
        };
        let presence_val = mk_metric("在场状态");
        let rssi_val = mk_metric("平滑 RSSI");
        let distance_val = mk_metric("估算距离");
        let event_val = mk_metric("最近事件");
        status_body.addArrangedSubview(&metrics_row);
        let snapshot_label = ui::mono_caption(mtm, "—");
        let unlock_result_label = ui::caption_label(mtm, "最近一次解锁结果：—");
        status_body.addArrangedSubview(&snapshot_label);
        status_body.addArrangedSubview(&unlock_result_label);
        root.addArrangedSubview(&status_card);
        ui::pin_full_width(&status_card, &root);

        // 2. 通用卡（含 SMAppService.mainApp 开机自启）
        let (general_card, general_body) = ui::card(mtm, "通用");
        let login_row = ui::hstack(mtm, 10.0);
        let login_item_switch = ui::switch_control(mtm, false, Some(&target), sel!(toggleLaunchAtLogin:));
        let login_item_status = ui::caption_label(mtm, "未启用");
        login_row.addArrangedSubview(&login_item_switch);
        login_row.addArrangedSubview(&ui::body_label(mtm, "登录时自动启动（SMAppService）"));
        login_row.addArrangedSubview(&ui::spacer(mtm));
        login_row.addArrangedSubview(&login_item_status);
        general_body.addArrangedSubview(&login_row);
        ui::pin_full_width(&login_row, &general_body);

        let wake_row = ui::hstack(mtm, 10.0);
        let wake_switch = ui::switch_control(mtm, true, Some(&target), sel!(toggleWakeOnProximity:));
        wake_row.addArrangedSubview(&wake_switch);
        wake_row.addArrangedSubview(&ui::body_label(mtm, "靠近时唤醒显示器"));
        general_body.addArrangedSubview(&wake_row);
        root.addArrangedSubview(&general_card);
        ui::pin_full_width(&general_card, &root);

        // 3. 设备卡
        let (device_card, device_body) = ui::card(mtm, "设备");
        let sel_row = ui::hstack(mtm, 10.0);
        let selected_device_label = ui::body_label(mtm, "已选设备：未选择设备");
        sel_row.addArrangedSubview(&selected_device_label);
        sel_row.addArrangedSubview(&ui::spacer(mtm));
        sel_row.addArrangedSubview(&ui::button(mtm, "清除选择", Some(&target), sel!(clearDevice:)));
        device_body.addArrangedSubview(&sel_row);
        ui::pin_full_width(&sel_row, &device_body);
        device_body.addArrangedSubview(&ui::caption_label(mtm, "附近扫描到的设备（按信号强度降序）："));
        let device_list_stack = ui::vstack(mtm, 6.0);
        device_body.addArrangedSubview(&device_list_stack);
        ui::pin_full_width(&device_list_stack, &device_body);
        root.addArrangedSubview(&device_card);
        ui::pin_full_width(&device_card, &root);

        // 4. 距离与阈值卡
        let (dist_card, dist_body) = ui::card(mtm, "距离与阈值");
        let preset_row = ui::hstack(mtm, 8.0);
        for (idx, preset) in DistancePreset::ALL.iter().enumerate() {
            let btn = ui::button(mtm, preset.title(), Some(&target), sel!(selectPreset:));
            btn.setTag(idx as isize);
            preset_row.addArrangedSubview(&btn);
        }
        dist_body.addArrangedSubview(&preset_row);

        let unlock_hdr = ui::hstack(mtm, 8.0);
        let unlock_threshold_label = ui::caption_label(mtm, "解锁阈值：平滑 RSSI ≥ -60 dBm");
        unlock_hdr.addArrangedSubview(&unlock_threshold_label);
        unlock_hdr.addArrangedSubview(&ui::spacer(mtm));
        unlock_hdr.addArrangedSubview(&ui::button(mtm, "用当前 RSSI 设为解锁阈值", Some(&target), sel!(calibrateUnlock:)));
        dist_body.addArrangedSubview(&unlock_hdr);
        ui::pin_full_width(&unlock_hdr, &dist_body);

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
        dist_body.addArrangedSubview(&unlock_slider);
        ui::pin_full_width(&unlock_slider, &dist_body);

        let lock_hdr = ui::hstack(mtm, 8.0);
        let lock_threshold_label = ui::caption_label(mtm, "锁定阈值：平滑 RSSI ≤ -80 dBm");
        lock_hdr.addArrangedSubview(&lock_threshold_label);
        lock_hdr.addArrangedSubview(&ui::spacer(mtm));
        lock_hdr.addArrangedSubview(&ui::button(mtm, "用当前 RSSI 设为锁定阈值", Some(&target), sel!(calibrateLock:)));
        dist_body.addArrangedSubview(&lock_hdr);
        ui::pin_full_width(&lock_hdr, &dist_body);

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
        dist_body.addArrangedSubview(&lock_slider);
        ui::pin_full_width(&lock_slider, &dist_body);
        dist_body.addArrangedSubview(&ui::caption_label(
            mtm,
            "阈值必须满足 锁定阈值 < 解锁阈值（滞回带防抖）。默认 -60 / -80 dBm。",
        ));
        root.addArrangedSubview(&dist_card);
        ui::pin_full_width(&dist_card, &root);

        // 5. 时间卡
        let (timing_card, timing_body) = ui::card(mtm, "时间参数");
        let mk_stepper_row = |label_txt: &str, min: f64, max: f64, inc: f64, val: f64, action| {
            let row = ui::hstack(mtm, 8.0);
            let lbl = ui::body_label(mtm, label_txt);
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
            row.addArrangedSubview(&lbl);
            row.addArrangedSubview(&ui::spacer(mtm));
            row.addArrangedSubview(&st);
            timing_body.addArrangedSubview(&row);
            ui::pin_full_width(&row, &timing_body);
            (lbl, st)
        };
        let (lock_delay_label, lock_delay_stepper) =
            mk_stepper_row("锁定延迟：5 秒", 0.0, 60.0, 1.0, 5.0, sel!(lockDelayChanged:));
        let (no_signal_label, no_signal_stepper) =
            mk_stepper_row("无信号超时：30 秒", 5.0, 300.0, 5.0, 30.0, sel!(noSignalChanged:));
        let (window_size_label, window_size_stepper) =
            mk_stepper_row("平滑窗口：5 个样本", 1.0, 15.0, 1.0, 5.0, sel!(windowSizeChanged:));
        let (min_samples_label, min_samples_stepper) =
            mk_stepper_row("最少确认样本：4 个", 1.0, 15.0, 1.0, 4.0, sel!(minSamplesChanged:));
        root.addArrangedSubview(&timing_card);
        ui::pin_full_width(&timing_card, &root);

        // 6. 解锁与钥匙串卡
        let (sec_card, sec_body) = ui::card(mtm, "解锁（默认关闭）");
        let auto_row = ui::hstack(mtm, 10.0);
        let auto_unlock_switch = ui::switch_control(mtm, false, Some(&target), sel!(toggleAutoUnlock:));
        auto_row.addArrangedSubview(&auto_unlock_switch);
        auto_row.addArrangedSubview(&ui::body_label(mtm, "靠近时自动解锁"));
        sec_body.addArrangedSubview(&auto_row);
        sec_body.addArrangedSubview(&ui::caption_label(
            mtm,
            "仅在「真实 RSSI 离开 → 再靠近」时才尝试解锁；刚启动（状态未知）或超时离开不会触发。",
        ));

        let pw_row = ui::hstack(mtm, 8.0);
        let pw_field = ui::secure_field(mtm, "输入 Mac 登录密码");
        pw_row.addArrangedSubview(&pw_field);
        pw_row.addArrangedSubview(&ui::button(mtm, "保存到钥匙串", Some(&target), sel!(savePassword:)));
        pw_row.addArrangedSubview(&ui::button(mtm, "清除密码", Some(&target), sel!(clearPassword:)));
        *target.ivars().password_field.borrow_mut() = Some(pw_field);
        sec_body.addArrangedSubview(&pw_row);
        ui::pin_full_width(&pw_row, &sec_body);

        let password_status_label = ui::caption_label(mtm, "钥匙串中尚未保存登录密码");
        sec_body.addArrangedSubview(&password_status_label);

        let sso_row = ui::hstack(mtm, 10.0);
        let platform_sso_switch = ui::switch_control(mtm, false, Some(&target), sel!(togglePlatformSSO:));
        sso_row.addArrangedSubview(&platform_sso_switch);
        sso_row.addArrangedSubview(&ui::body_label(mtm, "允许 macOS 27 的 Platform SSO 锁屏界面"));
        sec_body.addArrangedSubview(&sso_row);
        root.addArrangedSubview(&sec_card);
        ui::pin_full_width(&sec_card, &root);

        // 7. 权限卡
        let (perm_card, perm_body) = ui::card(mtm, "权限");
        let mk_perm_row = |title: &str, action| {
            let row = ui::hstack(mtm, 8.0);
            let lbl = ui::body_label(mtm, title);
            row.addArrangedSubview(&lbl);
            row.addArrangedSubview(&ui::spacer(mtm));
            row.addArrangedSubview(&ui::button(mtm, "去授权 / 重检", Some(&target), action));
            perm_body.addArrangedSubview(&row);
            ui::pin_full_width(&row, &perm_body);
            lbl
        };
        let perm_bt_label = mk_perm_row("✗ 蓝牙", sel!(requestBluetooth:));
        let perm_ax_label = mk_perm_row("✗ 辅助功能（Accessibility）", sel!(openAccessibility:));
        let perm_pe_label = mk_perm_row("✗ Post Event Access", sel!(openPostEvent:));
        perm_body.addArrangedSubview(&ui::caption_label(
            mtm,
            "macOS 27 将「发送事件」独立成权限：辅助功能与 Post Event 全部变为 ✓ 才可解锁。",
        ));
        root.addArrangedSubview(&perm_card);
        ui::pin_full_width(&perm_card, &root);

        // 8. 诊断卡
        let (diag_card, diag_body) = ui::card(mtm, "诊断");
        diag_body.addArrangedSubview(&ui::mono_caption(mtm, "日志：~/Library/Logs/NearKey/nearkey.log"));
        let diag_snapshot_label = ui::mono_caption(mtm, "—");
        let diag_perm_label = ui::mono_caption(mtm, "—");
        diag_body.addArrangedSubview(&diag_snapshot_label);
        diag_body.addArrangedSubview(&diag_perm_label);
        root.addArrangedSubview(&diag_card);
        ui::pin_full_width(&diag_card, &root);

        scroll.setDocumentView(Some(&root));
        if let Some(content) = window.contentView() {
            content.addSubview(&scroll);
            let doc_clip = scroll.contentView();
            let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                &objc2_foundation::NSArray::from_retained_slice(&[
                    scroll.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
                    scroll.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
                    scroll.leadingAnchor().constraintEqualToAnchor(&content.leadingAnchor()),
                    scroll.trailingAnchor().constraintEqualToAnchor(&content.trailingAnchor()),
                    root.leadingAnchor().constraintEqualToAnchor(&doc_clip.leadingAnchor()),
                    root.trailingAnchor().constraintEqualToAnchor(&doc_clip.trailingAnchor()),
                    root.topAnchor().constraintEqualToAnchor(&doc_clip.topAnchor()),
                ]),
            );
        }

        Self {
            window,
            target,
            presence_val,
            rssi_val,
            distance_val,
            event_val,
            snapshot_label,
            unlock_result_label,
            login_item_switch,
            login_item_status,
            wake_switch,
            selected_device_label,
            device_list_stack,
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
            perm_bt_label,
            perm_ax_label,
            perm_pe_label,
            diag_snapshot_label,
            diag_perm_label,
            last_device_signature: RefCell::new(String::new()),
        }
    }

    pub fn show(&self) {
        self.window.makeKeyAndOrderFront(None);
    }

    pub fn refresh(&self, mtm: MainThreadMarker, model: &AppModel) {
        let set_text = |lbl: &NSTextField, text: &str| {
            lbl.setStringValue(&NSString::from_str(text));
        };
        set_text(&self.presence_val, model.presence.display_zh());
        let rssi_s = model
            .smoothed_rssi
            .map(|r| format!("{r} dBm"))
            .unwrap_or_else(|| "—".into());
        set_text(&self.rssi_val, &rssi_s);
        let dist_s = model
            .smoothed_rssi
            .map(DistanceEstimate::describe)
            .unwrap_or_else(|| "—".into());
        set_text(&self.distance_val, &dist_s);
        set_text(&self.event_val, &model.last_event);
        set_text(&self.snapshot_label, &model.screen_lock_snapshot_text);
        set_text(
            &self.unlock_result_label,
            &format!("最近一次解锁结果：{}", model.last_unlock_result),
        );

        self.login_item_switch
            .setState(if model.launch_at_login { 1 } else { 0 });
        set_text(&self.login_item_status, &model.launch_at_login_status_text);
        self.wake_switch
            .setState(if model.settings.wake_on_proximity { 1 } else { 0 });

        set_text(
            &self.selected_device_label,
            &format!("已选设备：{}", model.selected_device_name()),
        );

        let cfg = &model.settings.proximity;
        set_text(
            &self.unlock_threshold_label,
            &format!("解锁阈值：平滑 RSSI ≥ {} dBm 才算「靠近」", cfg.unlock_rssi),
        );
        self.unlock_slider.setIntValue(cfg.unlock_rssi);
        set_text(
            &self.lock_threshold_label,
            &format!("锁定阈值：平滑 RSSI ≤ {} dBm 持续若干秒才算「离开」", cfg.lock_rssi),
        );
        self.lock_slider.setIntValue(cfg.lock_rssi);

        set_text(
            &self.lock_delay_label,
            &format!("锁定延迟：{} 秒", cfg.lock_delay as i64),
        );
        self.lock_delay_stepper.setDoubleValue(cfg.lock_delay);
        set_text(
            &self.no_signal_label,
            &format!("无信号超时：{} 秒", cfg.no_signal_timeout as i64),
        );
        self.no_signal_stepper.setDoubleValue(cfg.no_signal_timeout);
        set_text(
            &self.window_size_label,
            &format!("平滑窗口：{} 个样本", cfg.smoothing_window),
        );
        self.window_size_stepper.setIntValue(cfg.smoothing_window as i32);
        set_text(
            &self.min_samples_label,
            &format!("最少确认样本：{} 个", cfg.minimum_unlock_samples),
        );
        self.min_samples_stepper
            .setMaxValue(cfg.smoothing_window as f64);
        self.min_samples_stepper
            .setIntValue(cfg.minimum_unlock_samples as i32);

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

        let mark = |ok: bool| if ok { "✓" } else { "✗" };
        set_text(
            &self.perm_bt_label,
            &format!(
                "{} 蓝牙（{}）",
                mark(model.is_bluetooth_allowed()),
                model.bluetooth_auth_text()
            ),
        );
        set_text(
            &self.perm_ax_label,
            &format!("{} 辅助功能（Accessibility）", mark(model.accessibility_trusted)),
        );
        set_text(
            &self.perm_pe_label,
            &format!("{} Post Event Access", mark(model.post_event_access)),
        );
        set_text(&self.diag_snapshot_label, &model.screen_lock_snapshot_text);
        set_text(
            &self.diag_perm_label,
            &format!(
                "权限检查：蓝牙={} · 辅助功能={} · Post Event={} · 密码={} · 开机自启={}",
                mark(model.is_bluetooth_allowed()),
                mark(model.accessibility_trusted),
                mark(model.post_event_access),
                mark(model.has_password),
                model.launch_at_login_status_text,
            ),
        );

        // Rebuild device list only when entries change to avoid button flicker.
        let sig = model
            .discovered
            .iter()
            .take(15)
            .map(|d| format!("{}:{}:{}", d.id, d.name, d.rssi))
            .collect::<Vec<_>>()
            .join("|");
        if *self.last_device_signature.borrow() != sig {
            *self.last_device_signature.borrow_mut() = sig;
            let views = self.device_list_stack.arrangedSubviews();
            for i in (0..views.count()).rev() {
                let v = views.objectAtIndex(i);
                self.device_list_stack.removeArrangedSubview(&v);
                v.removeFromSuperview();
            }
            if model.discovered.is_empty() {
                self.device_list_stack.addArrangedSubview(&ui::caption_label(
                    mtm,
                    "尚未发现设备——确认蓝牙已打开、附近有发出 BLE 广播的设备。",
                ));
            } else {
                for (idx, dev) in model.discovered.iter().take(15).enumerate() {
                    let row = ui::hstack(mtm, 8.0);
                    let name = if dev.is_named {
                        dev.name.clone()
                    } else {
                        format!("{}（未命名）", dev.name)
                    };
                    row.addArrangedSubview(&ui::body_label(mtm, &name));
                    row.addArrangedSubview(&ui::spacer(mtm));
                    row.addArrangedSubview(&ui::mono_caption(mtm, &format!("{} dBm", dev.rssi)));
                    let btn = ui::button(
                        mtm,
                        "选择",
                        Some(&self.target),
                        sel!(selectDeviceByTag:),
                    );
                    btn.setTag(idx as isize);
                    row.addArrangedSubview(&btn);
                    self.device_list_stack.addArrangedSubview(&row);
                    ui::pin_full_width(&row, &self.device_list_stack);
                }
            }
        }
    }
}
