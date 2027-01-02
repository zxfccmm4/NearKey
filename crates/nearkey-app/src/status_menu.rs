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
use std::cell::{Cell, RefCell};

struct PopoverIvars {
    badge_slot: Retained<NSView>,
    bars: [Retained<NSView>; 4],
    presence_label: Retained<NSTextField>,
    device_label: Retained<NSTextField>,
    rssi_label: Retained<NSTextField>,
    dist_label: Retained<NSTextField>,
    event_label: Retained<NSTextField>,
    pause_btn: Retained<NSButton>,
    last_state: RefCell<(Presence, bool, String, bool)>,
    last_bars_level: Cell<i32>,
    last_paused: Cell<Option<bool>>,
    last_status_symbol: RefCell<String>,
    last_status_tip: RefCell<String>,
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
            with_coordinator(|c| c.refresh_status_menu_for_open());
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
        popover.setContentSize(NSSize::new(320.0, 228.0));

        let badge_slot = NSView::new(mtm);
        badge_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                ui::eq_const(&badge_slot.widthAnchor(), 48.0),
                ui::eq_const(&badge_slot.heightAnchor(), 48.0),
            ]),
        );
        let init_badge = ui::device_stage_badge(mtm, "", false, 48.0, None);
        badge_slot.addSubview(&init_badge);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                init_badge.centerXAnchor().constraintEqualToAnchor(&badge_slot.centerXAnchor()),
                init_badge.centerYAnchor().constraintEqualToAnchor(&badge_slot.centerYAnchor()),
            ]),
        );

        let (bars_slot, bars) = ui::reusable_signal_bars(mtm);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                ui::eq_const(&bars_slot.widthAnchor(), 20.0),
                ui::eq_const(&bars_slot.heightAnchor(), 16.0),
            ]),
        );

        let presence_label = ui::label(mtm, "等待信号", &ui::bold_font(16.0), &NSColor::labelColor());
        let device_label = ui::caption_label(mtm, "未选择设备");
        let rssi_label = ui::rssi_badge(mtm, "—");
        rssi_label.setFont(Some(&ui::semibold_font(16.0)));
        rssi_label.setTextColor(Some(&NSColor::labelColor()));
        let dist_label = ui::caption_label(mtm, "等待测距");
        let event_label = ui::caption_label(mtm, "最近事件：—");

        let pause_btn = ui::icon_button(mtm, "暂停监测", "pause.fill", None, sel!(togglePause:));
        ui::set_capsule_bezel(&pause_btn);
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[ui::eq_const(
                &pause_btn.heightAnchor(),
                32.0,
            )]),
        );
        let target_ivars = PopoverIvars {
            badge_slot: badge_slot.clone(),
            bars,
            presence_label: presence_label.clone(),
            device_label: device_label.clone(),
            rssi_label: rssi_label.clone(),
            dist_label: dist_label.clone(),
            event_label: event_label.clone(),
            pause_btn,
            last_state: RefCell::new((Presence::Unknown, false, String::new(), false)),
            last_bars_level: Cell::new(-1),
            last_paused: Cell::new(None),
            last_status_symbol: RefCell::new(String::new()),
            last_status_tip: RefCell::new(String::new()),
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
        let h_text = ui::vstack(mtm, 2.0);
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

        // Quick action row (high-contrast primary Lock + secondary Pause)
        let btn_row = ui::hstack(mtm, 8.0);
        let lock_btn =
            ui::primary_icon_button(mtm, "立即锁定", "lock.fill", Some(&target), sel!(manualLock:));
        let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[ui::eq_const(
                &lock_btn.heightAnchor(),
                32.0,
            )]),
        );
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
        root.addArrangedSubview(&btn_row);
        ui::pin_full_width(&btn_row, &root);

        // Event line framed by subtle hairlines (no redundant nested glass card)
        let sep_top = ui::separator(mtm);
        root.addArrangedSubview(&sep_top);
        ui::pin_full_width(&sep_top, &root);

        let ev_row = ui::hstack(mtm, 8.0);
        ev_row.addArrangedSubview(&ui::caption_label(mtm, "最近事件"));
        ev_row.addArrangedSubview(&ui::spacer(mtm));
        ev_row.addArrangedSubview(&event_label);
        root.addArrangedSubview(&ev_row);
        ui::pin_full_width(&ev_row, &root);

        let sep_bot = ui::separator(mtm);
        root.addArrangedSubview(&sep_bot);
        ui::pin_full_width(&sep_bot, &root);

        // Clean borderless footer links
        let footer = ui::hstack(mtm, 12.0);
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
        unsafe {
            let _: () = msg_send![&*quit_btn, setContentTintColor: &*NSColor::secondaryLabelColor()];
        }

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

    pub fn refresh(&self, mtm: MainThreadMarker, model: &AppModel, force_popover: bool) {
        let symbol = if model.is_paused {
            "pause.circle"
        } else {
            match model.presence {
                Presence::Near => "key.radiowaves.forward.fill",
                Presence::Away => "key.radiowaves.forward",
                Presence::Unknown => "dot.radiowaves.left.and.right",
            }
        };
        let iv = self.target.ivars();
        if let Some(btn) = self.status_item.button(mtm) {
            if *iv.last_status_symbol.borrow() != symbol {
                *iv.last_status_symbol.borrow_mut() = symbol.to_string();
                if let Some(img) = ui::menu_bar_symbol_image(
                    symbol,
                    &format!("NearKey {}", model.presence.display_zh()),
                ) {
                    btn.setImage(Some(&img));
                }
                // Keep the menu bar clean: icon only, no RSSI text.
                btn.setTitle(&NSString::from_str(""));
            }
            let tip = match model.smoothed_rssi {
                Some(r) => format!(
                    "NearKey · {} · {}",
                    model.presence.display_zh(),
                    DistanceEstimate::describe(r)
                ),
                None => format!("NearKey · {}", model.presence.display_zh()),
            };
            if *iv.last_status_tip.borrow() != tip {
                *iv.last_status_tip.borrow_mut() = tip.clone();
                btn.setToolTip(Some(&NSString::from_str(&tip)));
            }
        }

        if !force_popover && !self._popover.isShown() {
            return;
        }

        let sel_name = model.selected_device_name().to_string();
        let has_sel = model.settings.selected_device_id.is_some();
        let key = (model.presence, model.is_paused, sel_name.clone(), has_sel);
        if *iv.last_state.borrow() != key {
            *iv.last_state.borrow_mut() = key;
            let subs = iv.badge_slot.subviews();
            for i in (0..subs.count()).rev() {
                subs.objectAtIndex(i).removeFromSuperview();
            }
            let tint = if model.is_paused {
                NSColor::systemOrangeColor()
            } else {
                match model.presence {
                    Presence::Near => NSColor::systemGreenColor(),
                    Presence::Away => NSColor::systemRedColor(),
                    Presence::Unknown => NSColor::systemGrayColor(),
                }
            };
            let badge = ui::device_stage_badge(mtm, &sel_name, has_sel, 48.0, Some(&tint));
            iv.badge_slot.addSubview(&badge);
            let _ = objc2_app_kit::NSLayoutConstraint::activateConstraints(
                &objc2_foundation::NSArray::from_retained_slice(&[
                    badge.centerXAnchor().constraintEqualToAnchor(&iv.badge_slot.centerXAnchor()),
                    badge.centerYAnchor().constraintEqualToAnchor(&iv.badge_slot.centerYAnchor()),
                ]),
            );
        }

        let bar_level = model.smoothed_rssi.map(ui::signal_level).unwrap_or(-1);
        if iv.last_bars_level.get() != bar_level {
            iv.last_bars_level.set(bar_level);
            ui::update_signal_bars(&iv.bars, model.smoothed_rssi);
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
        ui::set_text_if_changed(&iv.presence_label, title);
        ui::set_text_if_changed(&iv.device_label, model.selected_device_name());
        let dist_text = model
            .smoothed_rssi
            .map(DistanceEstimate::describe)
            .unwrap_or_else(|| "—".into());
        ui::set_text_if_changed(&iv.rssi_label, &dist_text);
        ui::set_text_if_changed(
            &iv.dist_label,
            if model.smoothed_rssi.is_some() { "估算距离" } else { "等待测距" },
        );
        ui::set_text_if_changed(&iv.event_label, &model.last_event);
        if iv.last_paused.get() != Some(model.is_paused) {
            iv.last_paused.set(Some(model.is_paused));
            iv.pause_btn.setTitle(&NSString::from_str(if model.is_paused {
                "恢复监测"
            } else {
                "暂停监测"
            }));
            if let Some(img) = objc2_app_kit::NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &NSString::from_str(if model.is_paused { "play.fill" } else { "pause.fill" }),
                None,
            ) {
                img.setTemplate(true);
                iv.pause_btn.setImage(Some(&img));
            }
        }
    }
}
