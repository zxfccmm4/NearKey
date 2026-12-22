//! macOS 26 Control Center–style `NSPopover` menu bar panel with crisp
//! SF Symbol status item and optional live RSSI readout.

use crate::coordinator::{with_coordinator, Coordinator};
use crate::settings::AppModel;
use crate::ui_helpers as ui;
use nearkey_core::{DistanceEstimate, Presence};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSButton, NSColor, NSControlSize, NSPopover, NSPopoverBehavior, NSStatusBar, NSStatusItem,
    NSTextField, NSView, NSViewController,
};
use objc2_foundation::{MainThreadMarker, NSObject, NSObjectProtocol, NSRectEdge, NSSize, NSString};
use std::cell::RefCell;

struct PopoverIvars {
    badge_slot: Retained<NSView>,
    bars_slot: Retained<NSView>,
    presence_label: Retained<NSTextField>,
    device_label: Retained<NSTextField>,
    rssi_label: Retained<NSTextField>,
    dist_label: Retained<NSTextField>,
    event_label: Retained<NSTextField>,
    pause_btn: Retained<NSButton>,
    last_state: RefCell<(Presence, bool)>,
    last_bars_rssi: RefCell<Option<i32>>,
    popover_ref: RefCell<Option<Retained<NSPopover>>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = PopoverIvars]
    #[name = "NKPopoverTarget"]
    struct NKPopoverTarget;

    unsafe impl NSObjectProtocol for NKPopoverTarget {}

    impl NKPopoverTarget {
        #[unsafe(method(manualLock:))]
        fn manual_lock(&self, _sender: Option<&AnyObject>) {
            self.close_popover();
            with_coordinator(Coordinator::manual_lock);
        }

        #[unsafe(method(togglePause:))]
        fn toggle_pause(&self, _sender: Option<&AnyObject>) {
            with_coordinator(Coordinator::toggle_pause);
        }

        #[unsafe(method(showSettings:))]
        fn show_settings(&self, _sender: Option<&AnyObject>) {
            self.close_popover();
            with_coordinator(Coordinator::show_settings);
        }

        #[unsafe(method(showOnboarding:))]
        fn show_onboarding(&self, _sender: Option<&AnyObject>) {
            self.close_popover();
            with_coordinator(Coordinator::show_onboarding);
        }

        #[unsafe(method(quitApp:))]
        fn quit_app(&self, _sender: Option<&AnyObject>) {
            self.close_popover();
            with_coordinator(Coordinator::quit);
        }
    }
);

impl NKPopoverTarget {
    fn close_popover(&self) {
        if let Some(p) = self.ivars().popover_ref.borrow().as_ref() {
            unsafe { p.performClose(None) };
        }
    }
}

struct StatusButtonIvars {
    popover: Retained<NSPopover>,
    status_item: Retained<NSStatusItem>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = StatusButtonIvars]
    #[name = "NKStatusButtonTarget"]
    struct NKStatusButtonTarget;

    unsafe impl NSObjectProtocol for NKStatusButtonTarget {}

    impl NKStatusButtonTarget {
        #[unsafe(method(togglePopover:))]
        fn toggle_popover(&self, _sender: Option<&AnyObject>) {
            let pop = &self.ivars().popover;
            let mtm = MainThreadMarker::from(self);
            if pop.isShown() {
                unsafe { pop.performClose(None) };
                return;
            }
            with_coordinator(|c| c.refresh_ui());
            if let Some(btn) = self.ivars().status_item.button(mtm) {
                pop.showRelativeToRect_ofView_preferredEdge(
                    btn.bounds(),
                    &btn,
                    NSRectEdge::MinY,
                );
            }
        }
    }
);

pub struct StatusMenuController {
    status_item: Retained<NSStatusItem>,
    target: Retained<NKPopoverTarget>,
    _button_target: Retained<NKStatusButtonTarget>,
    _popover: Retained<NSPopover>,
}

impl StatusMenuController {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let bar = NSStatusBar::systemStatusBar();
        let status_item: Retained<NSStatusItem> =
            unsafe { msg_send![&*bar, statusItemWithLength: -1.0_f64] };

        let popover = NSPopover::new(mtm);
        popover.setBehavior(NSPopoverBehavior::Transient);
        popover.setContentSize(NSSize::new(304.0, 236.0));

        let badge_slot = NSView::new(mtm);
        badge_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                ui::eq_const(&badge_slot.widthAnchor(), 44.0),
                ui::eq_const(&badge_slot.heightAnchor(), 44.0),
            ]),
        );
        badge_slot.addSubview(&ui::icon_badge(
            mtm,
            "lock.circle.fill",
            44.0,
            &NSColor::systemGrayColor(),
        ));

        let bars_slot = NSView::new(mtm);
        bars_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                ui::eq_const(&bars_slot.widthAnchor(), 20.0),
                ui::eq_const(&bars_slot.heightAnchor(), 16.0),
            ]),
        );

        let presence_label = ui::title_label(mtm, "等待信号");
        let device_label = ui::caption_label(mtm, "未选择设备");
        let rssi_label = ui::rssi_badge(mtm, "—");
        rssi_label.setFont(Some(&ui::mono_font(13.0)));
        rssi_label.setTextColor(Some(&NSColor::labelColor()));
        let dist_label = ui::caption_label(mtm, "—");
        let event_label = ui::caption_label(mtm, "最近事件：—");

        let pause_btn = ui::icon_button(mtm, "暂停监测", "pause.fill", None, sel!(togglePause:));
        let target_ivars = PopoverIvars {
            badge_slot: badge_slot.clone(),
            bars_slot: bars_slot.clone(),
            presence_label: presence_label.clone(),
            device_label: device_label.clone(),
            rssi_label: rssi_label.clone(),
            dist_label: dist_label.clone(),
            event_label: event_label.clone(),
            pause_btn,
            last_state: RefCell::new((Presence::Unknown, false)),
            last_bars_rssi: RefCell::new(None),
            popover_ref: RefCell::new(None),
        };
        let target = {
            let this = mtm.alloc::<NKPopoverTarget>().set_ivars(target_ivars);
            let obj: Retained<NKPopoverTarget> = unsafe { msg_send![super(this), init] };
            obj
        };
        unsafe {
            target.ivars().pause_btn.setTarget(Some(&target));
            target.ivars().pause_btn.setAction(Some(sel!(togglePause:)));
        }
        *target.ivars().popover_ref.borrow_mut() = Some(popover.clone());

        let root = ui::vstack(mtm, 12.0);
        // Header hero
        let header = ui::hstack(mtm, 12.0);
        let h_text = ui::vstack(mtm, 1.0);
        h_text.addArrangedSubview(&presence_label);
        h_text.addArrangedSubview(&device_label);

        let h_right = ui::vstack(mtm, 2.0);
        h_right.setAlignment(objc2_app_kit::NSLayoutAttribute::Trailing);
        let rssi_line = ui::hstack(mtm, 5.0);
        rssi_line.addArrangedSubview(&bars_slot);
        rssi_line.addArrangedSubview(&rssi_label);
        h_right.addArrangedSubview(&rssi_line);
        h_right.addArrangedSubview(&dist_label);

        header.addArrangedSubview(&badge_slot);
        header.addArrangedSubview(&h_text);
        header.addArrangedSubview(&ui::spacer(mtm));
        header.addArrangedSubview(&h_right);
        root.addArrangedSubview(&header);
        ui::pin_full_width(&header, &root);

        // Quick action glass card
        let (act_card, act_stack) = ui::grouped_card(mtm);
        let btn_row = ui::hstack(mtm, 8.0);
        let lock_btn = ui::icon_button(mtm, "立即锁定", "lock.fill", Some(&target), sel!(manualLock:));
        lock_btn.setContentHuggingPriority_forOrientation(
            1.0,
            objc2_app_kit::NSLayoutConstraintOrientation::Horizontal,
        );
        target.ivars().pause_btn.setContentHuggingPriority_forOrientation(
            1.0,
            objc2_app_kit::NSLayoutConstraintOrientation::Horizontal,
        );
        btn_row.addArrangedSubview(&lock_btn);
        btn_row.addArrangedSubview(&target.ivars().pause_btn);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                lock_btn.widthAnchor().constraintEqualToAnchor(&target.ivars().pause_btn.widthAnchor()),
            ]),
        );
        ui::add_card_row(mtm, &act_stack, false, &btn_row);
        ui::add_card_row(mtm, &act_stack, true, &event_label);
        root.addArrangedSubview(&act_card);
        ui::pin_full_width(&act_card, &root);

        // Clean borderless footer links
        let footer = ui::hstack(mtm, 10.0);
        let settings_btn =
            ui::icon_button(mtm, "设置…", "gearshape", Some(&target), sel!(showSettings:));
        settings_btn.setBordered(false);
        settings_btn.setControlSize(NSControlSize::Small);
        settings_btn.setFont(Some(&ui::system_font(12.0)));

        let wizard_btn = ui::button(mtm, "向导", Some(&target), sel!(showOnboarding:));
        wizard_btn.setBordered(false);
        wizard_btn.setControlSize(NSControlSize::Small);
        wizard_btn.setFont(Some(&ui::system_font(12.0)));

        let quit_btn = ui::button(mtm, "退出", Some(&target), sel!(quitApp:));
        quit_btn.setBordered(false);
        quit_btn.setControlSize(NSControlSize::Small);
        quit_btn.setFont(Some(&ui::system_font(12.0)));

        footer.addArrangedSubview(&settings_btn);
        footer.addArrangedSubview(&wizard_btn);
        footer.addArrangedSubview(&ui::spacer(mtm));
        footer.addArrangedSubview(&quit_btn);
        root.addArrangedSubview(&footer);
        ui::pin_full_width(&footer, &root);

        let vc = NSViewController::new(mtm);
        let container = ui::inset_box(mtm, &root, 16.0, 16.0, 12.0, 16.0);
        vc.setView(&container);
        popover.setContentViewController(Some(&vc));

        let button_target = {
            let this = mtm.alloc::<NKStatusButtonTarget>().set_ivars(StatusButtonIvars {
                popover: popover.clone(),
                status_item: status_item.clone(),
            });
            let obj: Retained<NKStatusButtonTarget> = unsafe { msg_send![super(this), init] };
            obj
        };
        if let Some(btn) = status_item.button(mtm) {
            btn.setFont(Some(&ui::mono_font(11.5)));
            unsafe {
                btn.setTarget(Some(&button_target));
                btn.setAction(Some(sel!(togglePopover:)));
                // NSImageLeading = 2
                let _: () = msg_send![&*btn, setImagePosition: 2_usize];
            }
        }

        Self {
            status_item,
            target,
            _button_target: button_target,
            _popover: popover,
        }
    }

    pub fn refresh(&self, mtm: MainThreadMarker, model: &AppModel) {
        let symbol = if model.is_paused {
            "pause.circle"
        } else {
            match model.presence {
                Presence::Near => "lock.open.fill",
                Presence::Away => "lock.fill",
                Presence::Unknown => "lock.circle",
            }
        };
        if let Some(btn) = self.status_item.button(mtm) {
            if let Some(img) = ui::menu_bar_symbol_image(
                symbol,
                &format!("NearKey {}", model.presence.display_zh()),
            ) {
                btn.setImage(Some(&img));
            }
            // Show subtle compact dBm readout in menu bar only when actively monitoring
            let bar_title = match (model.is_paused, model.smoothed_rssi) {
                (false, Some(r)) => format!(" {r}"),
                _ => String::new(),
            };
            btn.setTitle(&NSString::from_str(&bar_title));
            let tip = match model.smoothed_rssi {
                Some(r) => format!("NearKey · {} · {r} dBm", model.presence.display_zh()),
                None => format!("NearKey · {}", model.presence.display_zh()),
            };
            btn.setToolTip(Some(&NSString::from_str(&tip)));
        }

        let iv = self.target.ivars();
        let key = (model.presence, model.is_paused);
        if *iv.last_state.borrow() != key {
            *iv.last_state.borrow_mut() = key;
            let subs = iv.badge_slot.subviews();
            for i in (0..subs.count()).rev() {
                subs.objectAtIndex(i).removeFromSuperview();
            }
            let (badge_sym, tint) = if model.is_paused {
                ("pause.circle.fill", NSColor::systemOrangeColor())
            } else {
                match model.presence {
                    Presence::Near => ("lock.open.fill", NSColor::systemGreenColor()),
                    Presence::Away => ("lock.fill", NSColor::systemRedColor()),
                    Presence::Unknown => ("lock.circle.fill", NSColor::systemGrayColor()),
                }
            };
            iv.badge_slot.addSubview(&ui::icon_badge(mtm, badge_sym, 44.0, &tint));
        }

        if *iv.last_bars_rssi.borrow() != model.smoothed_rssi {
            *iv.last_bars_rssi.borrow_mut() = model.smoothed_rssi;
            let subs = iv.bars_slot.subviews();
            for i in (0..subs.count()).rev() {
                subs.objectAtIndex(i).removeFromSuperview();
            }
            if let Some(r) = model.smoothed_rssi {
                let bars = ui::signal_bars(mtm, r);
                iv.bars_slot.addSubview(&bars);
            }
        }

        let title = if model.is_paused {
            "已暂停"
        } else {
            match model.presence {
                Presence::Near => "在桌前",
                Presence::Away => "已离开",
                Presence::Unknown => "等待信号",
            }
        };
        iv.presence_label.setStringValue(&NSString::from_str(title));
        iv.device_label
            .setStringValue(&NSString::from_str(model.selected_device_name()));
        iv.rssi_label.setStringValue(&NSString::from_str(
            &model
                .smoothed_rssi
                .map(|r| format!("{r} dBm"))
                .unwrap_or_else(|| "—".into()),
        ));
        iv.dist_label.setStringValue(&NSString::from_str(
            &model
                .smoothed_rssi
                .map(DistanceEstimate::describe)
                .unwrap_or_else(|| "—".into()),
        ));
        iv.event_label
            .setStringValue(&NSString::from_str(&format!("最近事件：{}", model.last_event)));
        iv.pause_btn.setTitle(&NSString::from_str(if model.is_paused {
            "恢复监测"
        } else {
            "暂停监测"
        }));
    }
}
