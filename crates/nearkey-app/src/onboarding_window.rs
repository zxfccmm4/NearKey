//! Clean macOS System Settings–style 5-step onboarding wizard.

use crate::coordinator::{with_coordinator, Coordinator};
use crate::permissions;
use crate::settings::AppModel;
use crate::ui_helpers as ui;
use nearkey_core::DistancePreset;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSScrollView, NSSecureTextField, NSStackView, NSTextField,
    NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{
    MainThreadMarker, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};
use std::cell::RefCell;

struct OnboardingTargetIvars {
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
        fn select_device_by_tag(&self, sender: &objc2_app_kit::NSButton) {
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
                // Defer so we never removeFromSuperview() the button while its own action is running.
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
        fn select_preset(&self, sender: &objc2_app_kit::NSButton) {
            let preset = match sender.tag() {
                0 => DistancePreset::Near,
                2 => DistancePreset::Far,
                _ => DistancePreset::Standard,
            };
            with_coordinator(|c| c.select_preset(preset));
        }

        #[unsafe(method(finish:))]
        fn finish(&self, _sender: Option<&AnyObject>) {
            with_coordinator(Coordinator::finish_onboarding);
        }
    }
);

impl NKOnboardingTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(OnboardingTargetIvars {
            password_field: RefCell::new(None),
            visible_device_ids: RefCell::new(Vec::new()),
        });
        unsafe { msg_send![super(this), init] }
    }
}

pub struct OnboardingWindow {
    window: Retained<NSWindow>,
    target: Retained<NKOnboardingTarget>,
    step1_status: Retained<NSTextField>,
    step2_status: Retained<NSTextField>,
    step3_status: Retained<NSTextField>,
    step4_status: Retained<NSTextField>,
    step5_status: Retained<NSTextField>,
    device_list_stack: Retained<NSStackView>,
    last_device_signature: RefCell<String>,
}

impl OnboardingWindow {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let style =
            NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::FullSizeContentView;
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(620.0, 680.0));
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

        let scroll = NSScrollView::new(mtm);
        scroll.setHasVerticalScroller(true);
        scroll.setDrawsBackground(false);
        scroll.setTranslatesAutoresizingMaskIntoConstraints(false);

        let root = ui::vstack(mtm, 10.0);
        let flipped_doc = ui::NKFlippedView::new(mtm);
        flipped_doc.setTranslatesAutoresizingMaskIntoConstraints(false);
        let root_inset = ui::inset_box(mtm, &root, 40.0, 26.0, 26.0, 26.0);
        flipped_doc.addSubview(&root_inset);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                root_inset.topAnchor().constraintEqualToAnchor(&flipped_doc.topAnchor()),
                root_inset.bottomAnchor().constraintEqualToAnchor(&flipped_doc.bottomAnchor()),
                root_inset.leadingAnchor().constraintEqualToAnchor(&flipped_doc.leadingAnchor()),
                root_inset.trailingAnchor().constraintEqualToAnchor(&flipped_doc.trailingAnchor()),
            ]),
        );

        let header = ui::hstack(mtm, 14.0);
        header.addArrangedSubview(&ui::icon_badge(
            mtm,
            "key.radiowaves.forward.fill",
            44.0,
            &NSColor::controlAccentColor(),
        ));
        let title_col = ui::vstack(mtm, 2.0);
        title_col.addArrangedSubview(&ui::title_label(mtm, "欢迎使用 NearKey"));
        title_col.addArrangedSubview(&ui::caption_label(
            mtm,
            "完成以下 5 步即可开始自动锁屏；自动解锁默认关闭。",
        ));
        header.addArrangedSubview(&title_col);
        root.addArrangedSubview(&header);

        // Steps 1–3 in one grouped card
        root.addArrangedSubview(&ui::section_label(mtm, "权限与密码"));
        let (perm_card, perm_stack) = ui::grouped_card(mtm);

        let s1_right = ui::hstack(mtm, 8.0);
        let step1_status = ui::caption_label(mtm, "✗");
        let s1_btn = ui::button(mtm, "请求蓝牙", Some(&target), sel!(requestBluetooth:));
        s1_btn.setControlSize(objc2_app_kit::NSControlSize::Small);
        s1_right.addArrangedSubview(&step1_status);
        s1_right.addArrangedSubview(&s1_btn);
        let s1 = ui::form_row(mtm, "1. 开启蓝牙", Some("检测附近设备广播信号"), &s1_right);
        ui::add_card_row(mtm, &perm_stack, false, &s1);

        let s2_right = ui::hstack(mtm, 6.0);
        let step2_status = ui::caption_label(mtm, "✗");
        let ax_btn = ui::button(mtm, "辅助功能", Some(&target), sel!(openAccessibility:));
        ax_btn.setControlSize(objc2_app_kit::NSControlSize::Small);
        let pe_btn = ui::button(mtm, "Post Event", Some(&target), sel!(openPostEvent:));
        pe_btn.setControlSize(objc2_app_kit::NSControlSize::Small);
        s2_right.addArrangedSubview(&step2_status);
        s2_right.addArrangedSubview(&ax_btn);
        s2_right.addArrangedSubview(&pe_btn);
        let s2 = ui::form_row(mtm, "2. 解锁权限", Some("辅助功能 + Post Event 均需授权"), &s2_right);
        ui::add_card_row(mtm, &perm_stack, true, &s2);

        let s3_box = ui::vstack(mtm, 8.0);
        let s3_top = ui::hstack(mtm, 8.0);
        s3_top.addArrangedSubview(&ui::body_label(mtm, "3. 保存登录密码（仅存本机钥匙串）"));
        s3_top.addArrangedSubview(&ui::spacer(mtm));
        let step3_status = ui::caption_label(mtm, "✗ 未保存");
        s3_top.addArrangedSubview(&step3_status);
        let s3_row = ui::hstack(mtm, 8.0);
        let pw_field = ui::secure_field(mtm, "Mac 登录密码");
        let save_btn = ui::button(mtm, "保存", Some(&target), sel!(savePassword:));
        save_btn.setControlSize(objc2_app_kit::NSControlSize::Small);
        s3_row.addArrangedSubview(&pw_field);
        s3_row.addArrangedSubview(&save_btn);
        *target.ivars().password_field.borrow_mut() = Some(pw_field);
        s3_box.addArrangedSubview(&s3_top);
        ui::pin_full_width(&s3_top, &s3_box);
        s3_box.addArrangedSubview(&s3_row);
        ui::pin_full_width(&s3_row, &s3_box);
        ui::add_card_row(mtm, &perm_stack, true, &s3_box);

        root.addArrangedSubview(&perm_card);
        ui::pin_full_width(&perm_card, &root);

        // Step 4: Device
        let s4_hdr = ui::hstack(mtm, 8.0);
        s4_hdr.addArrangedSubview(&ui::section_label(mtm, "4. 选择你的设备（仅显示命名设备）"));
        s4_hdr.addArrangedSubview(&ui::spacer(mtm));
        let step4_status = ui::caption_label(mtm, "未选择");
        s4_hdr.addArrangedSubview(&step4_status);
        root.addArrangedSubview(&s4_hdr);
        ui::pin_full_width(&s4_hdr, &root);

        let (dev_card, device_list_stack) = ui::grouped_card(mtm);
        root.addArrangedSubview(&dev_card);
        ui::pin_full_width(&dev_card, &root);

        // Step 5: Preset
        root.addArrangedSubview(&ui::section_label(mtm, "5. 距离预设"));
        let (preset_card, preset_stack) = ui::grouped_card(mtm);
        let p_box = ui::vstack(mtm, 8.0);
        let p_row = ui::hstack(mtm, 8.0);
        for (idx, preset) in DistancePreset::ALL.iter().enumerate() {
            let btn = ui::button(mtm, preset.title(), Some(&target), sel!(selectPreset:));
            btn.setTag(idx as isize);
            p_row.addArrangedSubview(&btn);
        }
        p_row.addArrangedSubview(&ui::spacer(mtm));
        let step5_status = ui::caption_label(mtm, "解锁 -60 / 锁定 -80 dBm");
        p_box.addArrangedSubview(&p_row);
        p_box.addArrangedSubview(&step5_status);
        ui::add_card_row(mtm, &preset_stack, false, &p_box);
        root.addArrangedSubview(&preset_card);
        ui::pin_full_width(&preset_card, &root);

        let done_row = ui::hstack(mtm, 8.0);
        done_row.addArrangedSubview(&ui::caption_label(
            mtm,
            "稍后可在菜单栏 → 设置中继续微调阈值与开机自启。",
        ));
        done_row.addArrangedSubview(&ui::spacer(mtm));
        let done_btn = ui::button(mtm, "完成，开始使用", Some(&target), sel!(finish:));
        done_btn.setKeyEquivalent(&NSString::from_str("\r"));
        done_row.addArrangedSubview(&done_btn);
        root.addArrangedSubview(&done_row);
        ui::pin_full_width(&done_row, &root);

        scroll.setDocumentView(Some(&flipped_doc));
        if let Some(content) = window.contentView() {
            let backdrop = ui::glass_window_backdrop(mtm);
            content.addSubview(&backdrop);
            content.addSubview(&scroll);
            let doc_clip = scroll.contentView();
            let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                &objc2_foundation::NSArray::from_retained_slice(&[
                    backdrop.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
                    backdrop.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
                    backdrop.leadingAnchor().constraintEqualToAnchor(&content.leadingAnchor()),
                    backdrop.trailingAnchor().constraintEqualToAnchor(&content.trailingAnchor()),
                    scroll.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
                    scroll.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
                    scroll.leadingAnchor().constraintEqualToAnchor(&content.leadingAnchor()),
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
            step1_status,
            step2_status,
            step3_status,
            step4_status,
            step5_status,
            device_list_stack,
            last_device_signature: RefCell::new(String::new()),
        }
    }

    pub fn show(&self) {
        self.window.makeKeyAndOrderFront(None);
    }

    pub fn close(&self) {
        self.window.close();
    }

    pub fn refresh(&self, mtm: MainThreadMarker, model: &AppModel) {
        let set_status = |lbl: &NSTextField, ok: bool, text: &str| {
            lbl.setStringValue(&NSString::from_str(text));
            let ok_color = if ok {
                NSColor::systemGreenColor()
            } else {
                NSColor::secondaryLabelColor()
            };
            lbl.setTextColor(Some(&ok_color));
        };
        set_status(
            &self.step1_status,
            model.is_bluetooth_allowed(),
            &format!(
                "{} {}",
                if model.is_bluetooth_allowed() { "✓" } else { "✗" },
                model.bluetooth_auth_text()
            ),
        );
        let both_perm = model.accessibility_trusted && model.post_event_access;
        set_status(
            &self.step2_status,
            both_perm,
            &format!(
                "{} 辅助 · {} 事件",
                if model.accessibility_trusted { "✓" } else { "✗" },
                if model.post_event_access { "✓" } else { "✗" },
            ),
        );
        set_status(
            &self.step3_status,
            model.has_password,
            if model.has_password { "✓ 已保存" } else { "✗ 未保存" },
        );
        self.step4_status
            .setStringValue(&NSString::from_str(model.selected_device_name()));
        self.step5_status.setStringValue(&NSString::from_str(&format!(
            "当前阈值：解锁 ≥ {} dBm / 锁定 ≤ {} dBm",
            model.settings.proximity.unlock_rssi, model.settings.proximity.lock_rssi
        )));

        let named: Vec<_> = model
            .discovered
            .iter()
            .filter(|d| d.is_named || model.settings.selected_device_id.as_deref() == Some(d.id.as_str()))
            .take(8)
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
                    let is_selected = model.settings.selected_device_id.as_deref() == Some(dev.id.as_str());
                    let row = ui::hstack(mtm, 10.0);
                    let icon_color = if is_selected {
                        NSColor::controlAccentColor()
                    } else {
                        NSColor::secondaryLabelColor()
                    };
                    let icon = ui::sf_icon(
                        mtm,
                        ui::device_icon_name(&dev.name, dev.is_named),
                        15.0,
                        &icon_color,
                    );
                    row.addArrangedSubview(&icon);
                    row.addArrangedSubview(&ui::body_label(mtm, &dev.name));
                    row.addArrangedSubview(&ui::spacer(mtm));
                    row.addArrangedSubview(&ui::signal_bars(mtm, dev.rssi));
                    row.addArrangedSubview(&ui::rssi_badge(mtm, &format!("{} dBm", dev.rssi)));
                    let btn = ui::button(
                        mtm,
                        if is_selected { "已选择 ✓" } else { "选择" },
                        Some(&self.target),
                        sel!(selectDeviceByTag:),
                    );
                    btn.setControlSize(objc2_app_kit::NSControlSize::Small);
                    btn.setTag(idx as isize);
                    btn.setEnabled(!is_selected);
                    row.addArrangedSubview(&btn);
                    ui::add_card_row(mtm, &self.device_list_stack, idx > 0, &row);
                }
            }
        }
    }
}
