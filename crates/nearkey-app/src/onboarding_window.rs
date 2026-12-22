//! Native AppKit 5-step onboarding wizard window.

use crate::coordinator::{with_coordinator, Coordinator};
use crate::permissions;
use crate::settings::AppModel;
use crate::ui_helpers as ui;
use nearkey_core::DistancePreset;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSScrollView, NSSecureTextField, NSStackView, NSTextField, NSWindow,
    NSWindowStyleMask,
};
use objc2_foundation::{
    MainThreadMarker, NSEdgeInsets, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};
use std::cell::RefCell;

struct OnboardingTargetIvars {
    password_field: RefCell<Option<Retained<NSSecureTextField>>>,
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
        let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable;
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(680.0, 720.0));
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
        unsafe { window.setReleasedWhenClosed(false) };
        window.center();

        let target = NKOnboardingTarget::new(mtm);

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

        root.addArrangedSubview(&ui::title_label(mtm, "欢迎使用 NearKey"));
        root.addArrangedSubview(&ui::subtitle_label(
            mtm,
            "5 步完成配置。完成前 NearKey 不会碰你的屏幕。",
        ));

        // Step 1
        let (c1, b1) = ui::card(mtm, "1. 打开蓝牙");
        b1.addArrangedSubview(&ui::body_label(
            mtm,
            "NearKey 用 BLE 广播信号强度判断你的 iPhone / Apple Watch 离桌子多远。",
        ));
        let s1_row = ui::hstack(mtm, 10.0);
        s1_row.addArrangedSubview(&ui::button(
            mtm,
            "请求蓝牙权限 / 重试扫描",
            Some(&target),
            sel!(requestBluetooth:),
        ));
        let step1_status = ui::caption_label(mtm, "✗ 未授权");
        s1_row.addArrangedSubview(&step1_status);
        b1.addArrangedSubview(&s1_row);
        root.addArrangedSubview(&c1);
        ui::pin_full_width(&c1, &root);

        // Step 2
        let (c2, b2) = ui::card(mtm, "2. 授予辅助功能与 Post Event 权限");
        b2.addArrangedSubview(&ui::body_label(
            mtm,
            "自动解锁需要往 macOS 的锁屏密码框输入登录密码，所以需要这两个独立权限。",
        ));
        let s2_row = ui::hstack(mtm, 8.0);
        s2_row.addArrangedSubview(&ui::button(
            mtm,
            "打开辅助功能设置",
            Some(&target),
            sel!(openAccessibility:),
        ));
        s2_row.addArrangedSubview(&ui::button(
            mtm,
            "打开 Post Event 设置",
            Some(&target),
            sel!(openPostEvent:),
        ));
        b2.addArrangedSubview(&s2_row);
        let step2_status = ui::mono_caption(mtm, "辅助功能：✗   Post Event：✗");
        b2.addArrangedSubview(&step2_status);
        root.addArrangedSubview(&c2);
        ui::pin_full_width(&c2, &root);

        // Step 3
        let (c3, b3) = ui::card(mtm, "3. 保存登录密码到钥匙串");
        b3.addArrangedSubview(&ui::body_label(
            mtm,
            "密码只存本机登录钥匙串（AfterFirstUnlockThisDeviceOnly），不写日志、不上传。",
        ));
        let s3_row = ui::hstack(mtm, 8.0);
        let pw_field = ui::secure_field(mtm, "Mac 登录密码");
        s3_row.addArrangedSubview(&pw_field);
        s3_row.addArrangedSubview(&ui::button(mtm, "保存", Some(&target), sel!(savePassword:)));
        *target.ivars().password_field.borrow_mut() = Some(pw_field);
        b3.addArrangedSubview(&s3_row);
        ui::pin_full_width(&s3_row, &b3);
        let step3_status = ui::caption_label(mtm, "✗ 尚未保存");
        b3.addArrangedSubview(&step3_status);
        root.addArrangedSubview(&c3);
        ui::pin_full_width(&c3, &root);

        // Step 4
        let (c4, b4) = ui::card(mtm, "4. 选择你的设备");
        let step4_status = ui::caption_label(mtm, "当前：未选择设备");
        b4.addArrangedSubview(&step4_status);
        let device_list_stack = ui::vstack(mtm, 6.0);
        b4.addArrangedSubview(&device_list_stack);
        ui::pin_full_width(&device_list_stack, &b4);
        root.addArrangedSubview(&c4);
        ui::pin_full_width(&c4, &root);

        // Step 5
        let (c5, b5) = ui::card(mtm, "5. 选一个距离预设");
        let s5_row = ui::hstack(mtm, 8.0);
        for (idx, preset) in DistancePreset::ALL.iter().enumerate() {
            let btn = ui::button(mtm, preset.title(), Some(&target), sel!(selectPreset:));
            btn.setTag(idx as isize);
            s5_row.addArrangedSubview(&btn);
        }
        b5.addArrangedSubview(&s5_row);
        let step5_status = ui::caption_label(mtm, "解锁阈值 -60 / 锁定阈值 -80 dBm");
        b5.addArrangedSubview(&step5_status);
        root.addArrangedSubview(&c5);
        ui::pin_full_width(&c5, &root);

        root.addArrangedSubview(&ui::caption_label(
            mtm,
            "自动解锁默认关闭——想要「回来即解锁」，请到 设置 → 解锁 里手动打开。",
        ));

        let done_row = ui::hstack(mtm, 8.0);
        done_row.addArrangedSubview(&ui::spacer(mtm));
        let done_btn = ui::button(mtm, "完成，开始使用", Some(&target), sel!(finish:));
        done_btn.setKeyEquivalent(&NSString::from_str("\r"));
        done_row.addArrangedSubview(&done_btn);
        root.addArrangedSubview(&done_row);
        ui::pin_full_width(&done_row, &root);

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
        let set_text = |lbl: &NSTextField, text: &str| {
            lbl.setStringValue(&NSString::from_str(text));
        };
        set_text(
            &self.step1_status,
            &format!(
                "{} {}",
                if model.is_bluetooth_allowed() { "✓" } else { "✗" },
                model.bluetooth_auth_text()
            ),
        );
        set_text(
            &self.step2_status,
            &format!(
                "辅助功能：{}   Post Event：{}",
                if model.accessibility_trusted { "✓" } else { "✗" },
                if model.post_event_access { "✓" } else { "✗" },
            ),
        );
        set_text(
            &self.step3_status,
            if model.has_password { "✓ 已保存到钥匙串" } else { "✗ 尚未保存" },
        );
        set_text(
            &self.step4_status,
            &format!("当前：{}", model.selected_device_name()),
        );
        set_text(
            &self.step5_status,
            &format!(
                "解锁阈值 {} / 锁定阈值 {} dBm；之后可在设置里用「当前 RSSI」校准。",
                model.settings.proximity.unlock_rssi, model.settings.proximity.lock_rssi
            ),
        );

        let sig = model
            .discovered
            .iter()
            .take(10)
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
                self.device_list_stack
                    .addArrangedSubview(&ui::caption_label(mtm, "正在扫描附近 BLE 设备…"));
            } else {
                for (idx, dev) in model.discovered.iter().take(10).enumerate() {
                    let row = ui::hstack(mtm, 8.0);
                    row.addArrangedSubview(&ui::body_label(mtm, &dev.name));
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
