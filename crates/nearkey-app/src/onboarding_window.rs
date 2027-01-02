//! Step-by-step macOS 26 Liquid Glass onboarding wizard (one task per screen).

use crate::coordinator::{with_coordinator, Coordinator};
use crate::permissions;
use crate::settings::AppModel;
use crate::ui_helpers as ui;
use nearkey_core::DistancePreset;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSButton, NSColor, NSControlSize, NSSecureTextField, NSStackView,
    NSTextField, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{
    MainThreadMarker, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};
use std::cell::{Cell, RefCell};

const TOTAL_STEPS: usize = 5;

struct OnboardingTargetIvars {
    step: Cell<usize>,
    password_field: RefCell<Option<Retained<NSSecureTextField>>>,
    visible_device_ids: RefCell<Vec<String>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = OnboardingTargetIvars]
    #[name = "NKOnboardingTarget"]
    struct NKOnboardingTarget;

    unsafe impl NSObjectProtocol for NKOnboardingTarget {}

    impl NKOnboardingTarget {
        #[unsafe(method(prevStep:))]
        fn prev_step(&self, _sender: Option<&AnyObject>) {
            let cur = self.ivars().step.get();
            if cur > 0 {
                self.ivars().step.set(cur - 1);
                crate::unlock_controller::run_on_main_async(|| {
                    with_coordinator(|c| c.refresh_ui());
                });
            }
        }

        #[unsafe(method(nextStep:))]
        fn next_step(&self, _sender: Option<&AnyObject>) {
            let cur = self.ivars().step.get();
            if cur + 1 >= TOTAL_STEPS {
                with_coordinator(Coordinator::finish_onboarding);
            } else {
                self.ivars().step.set(cur + 1);
                crate::unlock_controller::run_on_main_async(|| {
                    with_coordinator(|c| c.refresh_ui());
                });
            }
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
            with_coordinator(|c| c.save_password(&pw));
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
    }
);

impl NKOnboardingTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(OnboardingTargetIvars {
            step: Cell::new(0),
            password_field: RefCell::new(None),
            visible_device_ids: RefCell::new(Vec::new()),
        });
        unsafe { msg_send![super(this), init] }
    }
}

pub struct OnboardingWindow {
    window: Retained<NSWindow>,
    target: Retained<NKOnboardingTarget>,
    step_dots: Vec<(Retained<NSView>, Retained<objc2_app_kit::NSLayoutConstraint>)>,
    step_pages: Vec<Retained<NSStackView>>,
    prev_btn: Retained<NSButton>,
    next_btn: Retained<NSButton>,
    bt_status: Retained<NSTextField>,
    perm_status: Retained<NSTextField>,
    pw_status: Retained<NSTextField>,
    device_list_stack: Retained<NSStackView>,
    preset_buttons: Vec<Retained<NSButton>>,
    preset_status: Retained<NSTextField>,
    last_device_signature: RefCell<String>,
}

impl OnboardingWindow {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let style =
            NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::FullSizeContentView;
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(560.0, 460.0));
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                mtm.alloc(),
                rect,
                style,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        window.setTitle(&NSString::from_str("欢迎使用 NearKey"));
        unsafe {
            let _: () = msg_send![&*window, setTitlebarAppearsTransparent: true];
            let _: () = msg_send![&*window, setTitleVisibility: 1_isize];
            let _: () = msg_send![&*window, setMovableByWindowBackground: true];
            window.setReleasedWhenClosed(false);
        }
        window.center();

        let target = NKOnboardingTarget::new(mtm);

        // Top capsule step indicator dots (Direction 01)
        let dots_row = ui::hstack(mtm, 7.0);
        dots_row.addArrangedSubview(&ui::spacer(mtm));
        let mut step_dots = Vec::new();
        for idx in 0..TOTAL_STEPS {
            let dot = NSView::new(mtm);
            dot.setTranslatesAutoresizingMaskIntoConstraints(false);
            dot.setWantsLayer(true);
            if let Some(layer) = dot.layer() {
                unsafe {
                    let _: () = msg_send![&*layer, setCornerRadius: 3.5_f64];
                }
            }
            let w_constraint = ui::eq_const(&dot.widthAnchor(), if idx == 0 { 20.0 } else { 7.0 });
            let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                &objc2_foundation::NSArray::from_retained_slice(&[
                    w_constraint.clone(),
                    ui::eq_const(&dot.heightAnchor(), 7.0),
                ]),
            );
            dots_row.addArrangedSubview(&dot);
            step_dots.push((dot, w_constraint));
        }
        dots_row.addArrangedSubview(&ui::spacer(mtm));

        // Step 0: Welcome (real Apple device images flanking the Icon Composer NearKey badge)
        let page0 = ui::vstack(mtm, 14.0);
        page0.setAlignment(objc2_app_kit::NSLayoutAttribute::CenterX);
        let hero_trio = ui::hstack(mtm, 12.0);
        hero_trio.addArrangedSubview(&ui::device_stage_badge(mtm, "iPhone", true, 58.0, None));
        hero_trio.addArrangedSubview(&ui::asset_image_view(
            mtm,
            "icons/nearkey-badge.png",
            74.0,
            Some("key.radiowaves.forward.fill"),
            Some(&NSColor::controlAccentColor()),
        ));
        hero_trio.addArrangedSubview(&ui::device_stage_badge(mtm, "Apple Watch", true, 58.0, None));
        page0.addArrangedSubview(&hero_trio);
        page0.addArrangedSubview(&ui::title_label(mtm, "欢迎使用 NearKey"));
        let welcome_sub = ui::caption_label(
            mtm,
            "用 iPhone 或 Apple Watch 的蓝牙信号判断你是否在桌前。\n走开自动锁屏，回来可选自动解锁（默认关闭）。",
        );
        welcome_sub.setAlignment(objc2_app_kit::NSTextAlignment::Center);
        page0.addArrangedSubview(&welcome_sub);

        // Step 1: Bluetooth & Permissions
        let page1 = ui::vstack(mtm, 10.0);
        page1.addArrangedSubview(&ui::title_label(mtm, "开启蓝牙与系统权限"));
        page1.addArrangedSubview(&ui::caption_label(
            mtm,
            "只使用自动锁屏仅需蓝牙；如需自动解锁，请同时授予辅助功能与 Post Event。",
        ));
        let (p_card, p_stack) = ui::grouped_card(mtm);
        let bt_right = ui::hstack(mtm, 8.0);
        let bt_status = ui::caption_label(mtm, "✗");
        let bt_btn = ui::button(mtm, "请求蓝牙", Some(&target), sel!(requestBluetooth:));
        bt_btn.setControlSize(NSControlSize::Small);
        bt_right.addArrangedSubview(&bt_status);
        bt_right.addArrangedSubview(&bt_btn);
        ui::add_card_row(mtm, &p_stack, false, &ui::form_row(mtm, "蓝牙扫描", None, &bt_right));

        let perm_right = ui::hstack(mtm, 6.0);
        let perm_status = ui::caption_label(mtm, "✗");
        let ax_btn = ui::button(mtm, "辅助功能", Some(&target), sel!(openAccessibility:));
        ax_btn.setControlSize(NSControlSize::Small);
        let pe_btn = ui::button(mtm, "Post Event", Some(&target), sel!(openPostEvent:));
        pe_btn.setControlSize(NSControlSize::Small);
        perm_right.addArrangedSubview(&perm_status);
        perm_right.addArrangedSubview(&ax_btn);
        perm_right.addArrangedSubview(&pe_btn);
        ui::add_card_row(mtm, &p_stack, true, &ui::form_row(mtm, "自动解锁权限（可选）", None, &perm_right));
        page1.addArrangedSubview(&p_card);
        ui::pin_full_width(&p_card, &page1);

        // Step 2: Select Device
        let page2 = ui::vstack(mtm, 10.0);
        page2.addArrangedSubview(&ui::title_label(mtm, "选择你的设备"));
        page2.addArrangedSubview(&ui::caption_label(
            mtm,
            "下面仅展示附近有名称的设备，选择你要用来感应距离的 iPhone 或 Apple Watch。",
        ));
        let (d_card, device_list_stack) = ui::grouped_card(mtm);
        page2.addArrangedSubview(&d_card);
        ui::pin_full_width(&d_card, &page2);

        // Step 3: Distance Preset
        let page3 = ui::vstack(mtm, 10.0);
        page3.addArrangedSubview(&ui::title_label(mtm, "选择距离预设"));
        page3.addArrangedSubview(&ui::caption_label(
            mtm,
            "之后随时可以在设置中查看实时信号区间并一键校准。",
        ));
        let (pr_card, pr_stack) = ui::grouped_card(mtm);
        let p_row = ui::hstack(mtm, 8.0);
        let mut preset_buttons = Vec::new();
        for (idx, preset) in DistancePreset::ALL.iter().enumerate() {
            let btn = ui::preset_button(
                mtm,
                preset.title(),
                idx as isize,
                idx == 1,
                Some(&target),
                sel!(selectPreset:),
            );
            preset_buttons.push(btn);
        }
        p_row.addArrangedSubview(&ui::segmented_pill_bar(mtm, &preset_buttons));
        p_row.addArrangedSubview(&ui::spacer(mtm));
        let preset_status = ui::caption_label(mtm, "当前范围：靠近至 ≈1.1 m 解锁 / 远离至 ≈11.2 m 锁定");
        ui::add_card_row(mtm, &pr_stack, false, &p_row);
        ui::add_card_row(mtm, &pr_stack, true, &preset_status);
        page3.addArrangedSubview(&pr_card);
        ui::pin_full_width(&pr_card, &page3);

        // Step 4: Optional Password & Finish
        let page4 = ui::vstack(mtm, 10.0);
        page4.addArrangedSubview(&ui::title_label(mtm, "准备就绪"));
        page4.addArrangedSubview(&ui::caption_label(
            mtm,
            "如需开启「靠近时自动解锁」，可先将登录密码存入本机钥匙串（可跳过，稍后在设置中配置）。",
        ));
        let (pw_card, pw_stack) = ui::grouped_card(mtm);
        let pw_row = ui::hstack(mtm, 8.0);
        let pw_field = ui::secure_field(mtm, "Mac 登录密码（可选）");
        let save_btn = ui::button(mtm, "保存", Some(&target), sel!(savePassword:));
        save_btn.setControlSize(NSControlSize::Small);
        pw_row.addArrangedSubview(&pw_field);
        pw_row.addArrangedSubview(&save_btn);
        *target.ivars().password_field.borrow_mut() = Some(pw_field);
        let pw_status = ui::caption_label(mtm, "尚未保存（自动解锁默认关闭）");
        ui::add_card_row(mtm, &pw_stack, false, &pw_row);
        ui::add_card_row(mtm, &pw_stack, true, &pw_status);
        page4.addArrangedSubview(&pw_card);
        ui::pin_full_width(&pw_card, &page4);

        let step_pages = vec![page0, page1, page2, page3, page4];
        let stage = ui::vstack(mtm, 0.0);
        for (idx, p) in step_pages.iter().enumerate() {
            p.setHidden(idx != 0);
            stage.addArrangedSubview(p);
            ui::pin_full_width(p, &stage);
        }

        // Bottom navigation bar (macOS 26 capsule primary/secondary buttons)
        let footer = ui::hstack(mtm, 10.0);
        let prev_btn = ui::capsule_asset_button(mtm, "上一步", None, Some(&target), sel!(prevStep:));
        let next_btn = ui::capsule_asset_button(mtm, "下一步", None, Some(&target), sel!(nextStep:));
        unsafe {
            let accent = NSColor::controlAccentColor();
            let _: () = msg_send![&*next_btn, setBezelColor: &*accent];
            let _: () = msg_send![&*next_btn, setContentTintColor: &*NSColor::whiteColor()];
        }
        next_btn.setControlSize(NSControlSize::Regular);
        prev_btn.setControlSize(NSControlSize::Regular);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                ui::eq_const(&next_btn.heightAnchor(), 30.0),
                ui::eq_const(&prev_btn.heightAnchor(), 30.0),
            ]),
        );
        next_btn.setKeyEquivalent(&NSString::from_str("\r"));
        footer.addArrangedSubview(&prev_btn);
        footer.addArrangedSubview(&ui::spacer(mtm));
        footer.addArrangedSubview(&next_btn);

        let root = ui::vstack(mtm, 18.0);
        root.addArrangedSubview(&dots_row);
        ui::pin_full_width(&dots_row, &root);
        root.addArrangedSubview(&stage);
        ui::pin_full_width(&stage, &root);
        root.addArrangedSubview(&ui::spacer(mtm));
        root.addArrangedSubview(&footer);
        ui::pin_full_width(&footer, &root);

        let layout = ui::inset_box(mtm, &root, 36.0, 28.0, 22.0, 28.0);

        if let Some(content) = window.contentView() {
            let backdrop = ui::content_canvas_backdrop(mtm);
            content.addSubview(&backdrop);
            content.addSubview(&layout);
            let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                &objc2_foundation::NSArray::from_retained_slice(&[
                    backdrop.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
                    backdrop.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
                    backdrop.leadingAnchor().constraintEqualToAnchor(&content.leadingAnchor()),
                    backdrop.trailingAnchor().constraintEqualToAnchor(&content.trailingAnchor()),
                    layout.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
                    layout.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
                    layout.leadingAnchor().constraintEqualToAnchor(&content.leadingAnchor()),
                    layout.trailingAnchor().constraintEqualToAnchor(&content.trailingAnchor()),
                ]),
            );
        }

        Self {
            window,
            target,
            step_dots,
            step_pages,
            prev_btn,
            next_btn,
            bt_status,
            perm_status,
            pw_status,
            device_list_stack,
            preset_buttons,
            preset_status,
            last_device_signature: RefCell::new(String::new()),
        }
    }

    pub fn show(&self) {
        self.window.makeKeyAndOrderFront(None);
    }

    pub fn close(&self) {
        self.window.close();
    }

    pub fn is_visible(&self) -> bool {
        self.window.isVisible()
    }

    pub fn refresh(&self, mtm: MainThreadMarker, model: &AppModel) {
        let cur = self.target.ivars().step.get();
        for (idx, (dot, w_constraint)) in self.step_dots.iter().enumerate() {
            let w: f64 = if idx == cur { 20.0 } else { 7.0 };
            unsafe {
                let _: () = msg_send![&**w_constraint, setConstant: w];
            }
            if let Some(layer) = dot.layer() {
                let color = if idx == cur {
                    NSColor::controlAccentColor()
                } else if idx < cur {
                    ui::with_alpha(&NSColor::controlAccentColor(), 0.45)
                } else {
                    ui::with_alpha(&NSColor::tertiaryLabelColor(), 0.28)
                };
                layer.setBackgroundColor(Some(&color.CGColor()));
            }
        }
        for (idx, p) in self.step_pages.iter().enumerate() {
            p.setHidden(idx != cur);
        }
        self.prev_btn.setHidden(cur == 0);
        self.next_btn.setTitle(&NSString::from_str(if cur + 1 >= TOTAL_STEPS {
            "开始使用"
        } else if cur == 0 {
            "开始配置"
        } else {
            "下一步"
        }));

        let set_status = |lbl: &NSTextField, ok: bool, txt: &str| {
            lbl.setStringValue(&NSString::from_str(txt));
            let c = if ok {
                NSColor::systemGreenColor()
            } else {
                NSColor::secondaryLabelColor()
            };
            lbl.setTextColor(Some(&c));
        };
        set_status(
            &self.bt_status,
            model.is_bluetooth_allowed(),
            &format!(
                "{} {}",
                if model.is_bluetooth_allowed() { "✓" } else { "✗" },
                model.bluetooth_auth_text()
            ),
        );
        let both_perm = model.accessibility_trusted && model.post_event_access;
        set_status(
            &self.perm_status,
            both_perm,
            &format!(
                "{} 辅助 · {} 事件",
                if model.accessibility_trusted { "✓" } else { "✗" },
                if model.post_event_access { "✓" } else { "✗" },
            ),
        );
        set_status(
            &self.pw_status,
            model.has_password,
            if model.has_password {
                "✓ 已保存到本机钥匙串"
            } else {
                "尚未保存（自动解锁默认关闭）"
            },
        );
        let cfg = &model.settings.proximity;
        for (idx, btn) in self.preset_buttons.iter().enumerate() {
            let p = DistancePreset::ALL[idx];
            let active = cfg.unlock_rssi == p.unlock_rssi() && cfg.lock_rssi == p.lock_rssi();
            ui::style_preset_button(btn, active);
        }
        self.preset_status.setStringValue(&NSString::from_str(&format!(
            "当前范围：靠近至 {} 解锁 / 远离至 {} 锁定",
            nearkey_core::DistanceEstimate::describe(cfg.unlock_rssi),
            nearkey_core::DistanceEstimate::describe(cfg.lock_rssi)
        )));

        if cur != 2 {
            return;
        }
        let named: Vec<_> = model
            .discovered
            .iter()
            .filter(|d| {
                d.is_named || model.settings.selected_device_id.as_deref() == Some(d.id.as_str())
            })
            .take(5)
            .cloned()
            .collect();
        let sig = format!(
            "{}:{}",
            model.settings.selected_device_id.as_deref().unwrap_or(""),
            named
                .iter()
                .map(|d| format!("{}:{}:{}", d.id, d.name, d.rssi))
                .collect::<Vec<_>>()
                .join("|")
        );
        if *self.last_device_signature.borrow() != sig {
            *self.last_device_signature.borrow_mut() = sig;
            *self.target.ivars().visible_device_ids.borrow_mut() =
                named.iter().map(|d| d.id.clone()).collect();

            let views = self.device_list_stack.arrangedSubviews();
            for i in (0..views.count()).rev() {
                let v = views.objectAtIndex(i);
                self.device_list_stack.removeArrangedSubview(&v);
                v.removeFromSuperview();
            }
            if named.is_empty() {
                let empty = ui::caption_label(mtm, "正在扫描附近的有名称设备…");
                ui::add_card_row(mtm, &self.device_list_stack, false, &empty);
            } else {
                for (idx, dev) in named.iter().enumerate() {
                    if idx > 0 {
                        let sep_wrap = NSView::new(mtm);
                        sep_wrap.setTranslatesAutoresizingMaskIntoConstraints(false);
                        let sep = ui::separator(mtm);
                        sep_wrap.addSubview(&sep);
                        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                            &objc2_foundation::NSArray::from_retained_slice(&[
                                sep.topAnchor().constraintEqualToAnchor(&sep_wrap.topAnchor()),
                                sep.bottomAnchor().constraintEqualToAnchor(&sep_wrap.bottomAnchor()),
                                ui::eq_anchor_const(&sep.leadingAnchor(), &sep_wrap.leadingAnchor(), 60.0),
                                ui::eq_anchor_const(&sep.trailingAnchor(), &sep_wrap.trailingAnchor(), -12.0),
                            ]),
                        );
                        self.device_list_stack.addArrangedSubview(&sep_wrap);
                        ui::pin_full_width(&sep_wrap, &self.device_list_stack);
                    }
                    let is_selected =
                        model.settings.selected_device_id.as_deref() == Some(dev.id.as_str());
                    let row = ui::hstack(mtm, 10.0);
                    let dev_tint = if is_selected {
                        Some(NSColor::controlAccentColor())
                    } else {
                        None
                    };
                    row.addArrangedSubview(&ui::device_stage_badge(
                        mtm,
                        &dev.name,
                        dev.is_named,
                        36.0,
                        dev_tint.as_deref(),
                    ));
                    row.addArrangedSubview(&ui::body_label(mtm, &dev.name));
                    row.addArrangedSubview(&ui::spacer(mtm));
                    row.addArrangedSubview(&ui::signal_bars(mtm, dev.rssi));
                    row.addArrangedSubview(&ui::rssi_badge(
                        mtm,
                        &nearkey_core::DistanceEstimate::describe(dev.rssi),
                    ));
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
                    self.device_list_stack.addArrangedSubview(&row_wrap);
                    ui::pin_full_width(&row_wrap, &self.device_list_stack);
                }
            }
        }
    }
}
