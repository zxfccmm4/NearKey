//! macOS System Settings–style native AppKit components.

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Sel};
use objc2::{class, define_class, msg_send, AnyThread, MainThreadOnly};
use objc2_app_kit::{
    NSBezelStyle, NSButton, NSColor, NSFont, NSImage, NSImageSymbolConfiguration, NSImageView,
    NSLayoutAttribute, NSLayoutConstraint, NSLayoutConstraintOrientation, NSLineBreakMode,
    NSSecureTextField, NSStackView, NSSwitch, NSTextAlignment, NSTextField,
    NSUserInterfaceLayoutOrientation, NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
    NSVisualEffectState, NSVisualEffectView,
};
use objc2_foundation::{MainThreadMarker, NSBundle, NSObjectProtocol, NSString};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "NKFlippedView"]
    pub struct NKFlippedView;

    unsafe impl NSObjectProtocol for NKFlippedView {}

    impl NKFlippedView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl NKFlippedView {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

/// Wraps any view with explicit Auto Layout insets (avoids `NSStackView.edgeInsets` quirks).
pub fn inset_box(
    mtm: MainThreadMarker,
    child: &NSView,
    top: f64,
    left: f64,
    bottom: f64,
    right: f64,
) -> Retained<NSView> {
    let wrap = NSView::new(mtm);
    wrap.setTranslatesAutoresizingMaskIntoConstraints(false);
    wrap.addSubview(child);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            eq_anchor_const(&child.topAnchor(), &wrap.topAnchor(), top),
            eq_anchor_const(&child.bottomAnchor(), &wrap.bottomAnchor(), -bottom),
            eq_anchor_const(&child.leadingAnchor(), &wrap.leadingAnchor(), left),
            eq_anchor_const(&child.trailingAnchor(), &wrap.trailingAnchor(), -right),
        ],
    ));
    wrap
}

/// Apple System Settings–style section header aligned with the text inside grouped cards.
pub fn section_header_row(mtm: MainThreadMarker, title: &str, trailing: Option<&NSView>) -> Retained<NSView> {
    let row = hstack(mtm, 8.0);
    row.addArrangedSubview(&section_label(mtm, title));
    if let Some(t) = trailing {
        row.addArrangedSubview(&spacer(mtm));
        row.addArrangedSubview(t);
    }
    inset_box(mtm, &row, 6.0, 14.0, 2.0, 2.0)
}

extern "C" {
    static NSFontWeightMedium: f64;
    static NSFontWeightSemibold: f64;
    static NSFontWeightBold: f64;
}

pub fn eq_const(anchor: &objc2_app_kit::NSLayoutDimension, value: f64) -> Retained<NSLayoutConstraint> {
    unsafe { msg_send![anchor, constraintEqualToConstant: value] }
}

pub fn eq_anchor_const(
    anchor: &AnyObject,
    other: &AnyObject,
    constant: f64,
) -> Retained<NSLayoutConstraint> {
    unsafe { msg_send![anchor, constraintEqualToAnchor: other, constant: constant] }
}

pub fn with_alpha(color: &NSColor, alpha: f64) -> Retained<NSColor> {
    unsafe { msg_send![color, colorWithAlphaComponent: alpha] }
}

pub fn srgb(r: f64, g: f64, b: f64, a: f64) -> Retained<NSColor> {
    unsafe {
        msg_send![class!(NSColor), colorWithSRGBRed: r, green: g, blue: b, alpha: a]
    }
}

pub fn set_continuous_curve(layer: &objc2_quartz_core::CALayer) {
    let curve = NSString::from_str("continuous");
    unsafe {
        let _: () = msg_send![layer, setCornerCurve: &*curve];
    }
}

fn has_liquid_glass() -> bool {
    AnyClass::get(c"NSGlassEffectView").is_some()
}

/// Applies macOS 26 Liquid Glass capsule bezel style (`NSBezelStyleGlass = 16` +
/// `NSControlBorderShapeCapsule = 1`) with clean `NSBezelStyle::Push` fallback on macOS 14–15.
pub fn set_capsule_bezel(btn: &NSButton) {
    unsafe {
        if has_liquid_glass() {
            let _: () = msg_send![btn, setBezelStyle: 16_usize]; // NSBezelStyleGlass
        } else {
            btn.setBezelStyle(NSBezelStyle::Push);
        }
        let sel_bs = objc2::sel!(setBorderShape:);
        let responds: bool = msg_send![btn, respondsToSelector: sel_bs];
        if responds {
            let _: () = msg_send![btn, setBorderShape: 1_isize]; // NSControlBorderShapeCapsule
        }
    }
}

pub fn system_font(size: f64) -> Retained<NSFont> {
    unsafe { msg_send![class!(NSFont), systemFontOfSize: size] }
}

pub fn bold_font(size: f64) -> Retained<NSFont> {
    unsafe { msg_send![class!(NSFont), systemFontOfSize: size, weight: NSFontWeightBold] }
}

pub fn semibold_font(size: f64) -> Retained<NSFont> {
    unsafe { msg_send![class!(NSFont), systemFontOfSize: size, weight: NSFontWeightSemibold] }
}

pub fn mono_font(size: f64) -> Retained<NSFont> {
    unsafe { msg_send![class!(NSFont), monospacedDigitSystemFontOfSize: size, weight: 0.0_f64] }
}

pub fn mono_code_font(size: f64) -> Retained<NSFont> {
    unsafe { msg_send![class!(NSFont), monospacedSystemFontOfSize: size, weight: 0.0_f64] }
}

pub fn label(
    mtm: MainThreadMarker,
    text: &str,
    font: &NSFont,
    color: &NSColor,
) -> Retained<NSTextField> {
    let tf = NSTextField::labelWithString(&NSString::from_str(text), mtm);
    tf.setFont(Some(font));
    tf.setTextColor(Some(color));
    tf.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    tf.setTranslatesAutoresizingMaskIntoConstraints(false);
    tf
}

pub fn wrapping_label(
    mtm: MainThreadMarker,
    text: &str,
    font: &NSFont,
    color: &NSColor,
) -> Retained<NSTextField> {
    let tf = label(mtm, text, font, color);
    tf.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
    tf.setMaximumNumberOfLines(0);
    tf.setContentCompressionResistancePriority_forOrientation(
        250.0,
        NSLayoutConstraintOrientation::Horizontal,
    );
    tf
}

pub fn title_label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    label(mtm, text, &bold_font(20.0), &NSColor::labelColor())
}

pub fn section_label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    label(mtm, text, &semibold_font(12.0), &NSColor::secondaryLabelColor())
}

pub fn body_label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    label(mtm, text, &system_font(13.0), &NSColor::labelColor())
}

pub fn body_semibold(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    label(mtm, text, &semibold_font(13.0), &NSColor::labelColor())
}

pub fn caption_label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    wrapping_label(mtm, text, &system_font(11.5), &NSColor::secondaryLabelColor())
}

pub fn mono_caption(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    wrapping_label(mtm, text, &mono_code_font(11.0), &NSColor::secondaryLabelColor())
}

pub fn rssi_badge(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let tf = label(mtm, text, &mono_font(12.0), &NSColor::secondaryLabelColor());
    tf.setAlignment(NSTextAlignment::Right);
    tf
}

pub fn sf_icon(mtm: MainThreadMarker, name: &str, point_size: f64, color: &NSColor) -> Retained<NSImageView> {
    let view = NSImageView::new(mtm);
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    if let Some(img) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        None,
    ) {
        let configured: Option<Retained<NSImage>> = unsafe {
            let cfg: Retained<NSImageSymbolConfiguration> = msg_send![
                class!(NSImageSymbolConfiguration),
                configurationWithPointSize: point_size,
                weight: NSFontWeightMedium
            ];
            let tinted: Retained<NSImageSymbolConfiguration> = msg_send![
                class!(NSImageSymbolConfiguration),
                configurationWithHierarchicalColor: color
            ];
            let merged: Retained<NSImageSymbolConfiguration> = msg_send![
                &*cfg,
                configurationByApplyingConfiguration: &*tinted
            ];
            msg_send![&*img, imageWithSymbolConfiguration: &*merged]
        };
        if let Some(c) = configured {
            view.setImage(Some(&c));
        } else {
            img.setTemplate(true);
            view.setImage(Some(&img));
        }
    }
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            eq_const(&view.widthAnchor(), point_size + 8.0),
            eq_const(&view.heightAnchor(), point_size + 8.0),
        ],
    ));
    view
}

pub fn vstack(mtm: MainThreadMarker, spacing: f64) -> Retained<NSStackView> {
    let stack = NSStackView::new(mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    stack.setAlignment(NSLayoutAttribute::Leading);
    let _: () = unsafe { msg_send![&*stack, setSpacing: spacing] };
    stack.setTranslatesAutoresizingMaskIntoConstraints(false);
    stack
}

pub fn hstack(mtm: MainThreadMarker, spacing: f64) -> Retained<NSStackView> {
    let stack = NSStackView::new(mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    stack.setAlignment(NSLayoutAttribute::CenterY);
    let _: () = unsafe { msg_send![&*stack, setSpacing: spacing] };
    stack.setTranslatesAutoresizingMaskIntoConstraints(false);
    stack
}

/// Evenly spaced single-line scale row (avoids multi-spacer compression bugs in AppKit).
pub fn equal_scale_row(mtm: MainThreadMarker, items: &[&str], mono: bool) -> Retained<NSStackView> {
    let row = hstack(mtm, 8.0);
    // NSStackViewDistributionEqualSpacing = 3
    let _: () = unsafe { msg_send![&*row, setDistribution: 3_isize] };
    let font = if mono { mono_code_font(11.0) } else { system_font(11.0) };
    let color = NSColor::tertiaryLabelColor();
    for text in items {
        let lbl = label(mtm, text, &font, &color);
        row.addArrangedSubview(&lbl);
    }
    row
}

pub fn spacer(mtm: MainThreadMarker) -> Retained<NSView> {
    let v = NSView::new(mtm);
    v.setTranslatesAutoresizingMaskIntoConstraints(false);
    v.setContentHuggingPriority_forOrientation(1.0, NSLayoutConstraintOrientation::Horizontal);
    v.setContentCompressionResistancePriority_forOrientation(
        1.0,
        NSLayoutConstraintOrientation::Horizontal,
    );
    v
}

pub fn separator(mtm: MainThreadMarker) -> Retained<NSView> {
    let v = NSView::new(mtm);
    v.setTranslatesAutoresizingMaskIntoConstraints(false);
    v.setWantsLayer(true);
    if let Some(layer) = v.layer() {
        let color = with_alpha(&NSColor::separatorColor(), 0.22);
        layer.setBackgroundColor(Some(&color.CGColor()));
    }
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[eq_const(&v.heightAnchor(), 1.0)],
    ));
    v
}

pub fn colored_dot_legend(mtm: MainThreadMarker, color: &NSColor, text: &str) -> Retained<NSStackView> {
    let row = hstack(mtm, 5.0);
    let dot = NSView::new(mtm);
    dot.setTranslatesAutoresizingMaskIntoConstraints(false);
    dot.setWantsLayer(true);
    if let Some(layer) = dot.layer() {
        let c = with_alpha(color, 0.85);
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: 3.5_f64];
            layer.setBackgroundColor(Some(&c.CGColor()));
        }
    }
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            eq_const(&dot.widthAnchor(), 7.0),
            eq_const(&dot.heightAnchor(), 7.0),
        ],
    ));
    row.addArrangedSubview(&dot);
    row.addArrangedSubview(&caption_label(mtm, text));
    row
}

#[allow(dead_code)]
pub fn icon_button(
    mtm: MainThreadMarker,
    title: &str,
    symbol: &str,
    target: Option<&AnyObject>,
    action: Sel,
) -> Retained<NSButton> {
    let btn = button(mtm, title, target, action);
    if let Some(img) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(symbol),
        None,
    ) {
        let configured: Option<Retained<NSImage>> = unsafe {
            let cfg: Retained<NSImageSymbolConfiguration> = msg_send![
                class!(NSImageSymbolConfiguration),
                configurationWithPointSize: 12.0_f64,
                weight: NSFontWeightMedium
            ];
            msg_send![&*img, imageWithSymbolConfiguration: &*cfg]
        };
        if let Some(c) = configured {
            c.setTemplate(true);
            btn.setImage(Some(&c));
        } else {
            img.setTemplate(true);
            btn.setImage(Some(&img));
        }
        unsafe {
            // NSImageLeading = 7 (keeps icon inline next to centered title; 2 is NSImageLeft edge)
            let _: () = msg_send![&*btn, setImagePosition: 7_usize];
        }
    }
    btn
}

pub fn menu_bar_symbol_image(symbol: &str, desc: &str) -> Option<Retained<NSImage>> {
    let img = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(symbol),
        Some(&NSString::from_str(desc)),
    )?;
    let configured: Option<Retained<NSImage>> = unsafe {
        let cfg: Retained<NSImageSymbolConfiguration> = msg_send![
            class!(NSImageSymbolConfiguration),
            configurationWithPointSize: 13.5_f64,
            weight: NSFontWeightMedium
        ];
        msg_send![&*img, imageWithSymbolConfiguration: &*cfg]
    };
    let final_img = configured.unwrap_or(img);
    final_img.setTemplate(true);
    Some(final_img)
}

pub fn button(
    mtm: MainThreadMarker,
    title: &str,
    target: Option<&AnyObject>,
    action: Sel,
) -> Retained<NSButton> {
    let btn = unsafe {
        NSButton::buttonWithTitle_target_action(&NSString::from_str(title), target, Some(action), mtm)
    };
    set_capsule_bezel(&btn);
    btn.setTranslatesAutoresizingMaskIntoConstraints(false);
    btn
}

pub fn switch_control(
    mtm: MainThreadMarker,
    checked: bool,
    target: Option<&AnyObject>,
    action: Sel,
) -> Retained<NSSwitch> {
    let sw = NSSwitch::new(mtm);
    sw.setState(if checked { 1 } else { 0 });
    unsafe {
        sw.setTarget(target);
        sw.setAction(Some(action));
    }
    sw.setTranslatesAutoresizingMaskIntoConstraints(false);
    sw
}

pub fn secure_field(mtm: MainThreadMarker, placeholder: &str) -> Retained<NSSecureTextField> {
    let tf = NSSecureTextField::new(mtm);
    tf.setPlaceholderString(Some(&NSString::from_str(placeholder)));
    tf.setTranslatesAutoresizingMaskIntoConstraints(false);
    tf
}

/// Frosted sidebar surface helper (kept for `NSGlassEffectView` macOS 14–15 fallback).
#[allow(dead_code)]
pub fn sidebar_backdrop(mtm: MainThreadMarker) -> Retained<NSVisualEffectView> {
    let v = NSVisualEffectView::new(mtm);
    v.setTranslatesAutoresizingMaskIntoConstraints(false);
    v.setMaterial(NSVisualEffectMaterial::Sidebar);
    v.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    v.setState(NSVisualEffectState::Active);
    v
}

/// Draws a visual 3-zone RSSI threshold bar (lock zone / hysteresis / unlock zone)
/// plus a live indicator dot that stays unclipped above the track.
pub fn threshold_zone_bar(
    mtm: MainThreadMarker,
    lock_rssi: i32,
    unlock_rssi: i32,
    current_rssi: Option<i32>,
) -> Retained<NSView> {
    let min_dbm = -110.0_f64;
    let max_dbm = -30.0_f64;
    let norm = |v: i32| ((v as f64 - min_dbm) / (max_dbm - min_dbm)).clamp(0.0, 1.0);
    let lock_f = norm(lock_rssi);
    let unlock_f = norm(unlock_rssi).max(lock_f + 0.04);

    let host = NSView::new(mtm);
    host.setTranslatesAutoresizingMaskIntoConstraints(false);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[eq_const(&host.heightAnchor(), 16.0)],
    ));

    let bar = NSView::new(mtm);
    bar.setTranslatesAutoresizingMaskIntoConstraints(false);
    bar.setWantsLayer(true);
    if let Some(layer) = bar.layer() {
        let bg = with_alpha(&NSColor::tertiaryLabelColor(), 0.14);
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: 5.0_f64];
            let _: () = msg_send![&*layer, setMasksToBounds: true];
            layer.setBackgroundColor(Some(&bg.CGColor()));
        }
    }
    host.addSubview(&bar);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            bar.leadingAnchor().constraintEqualToAnchor(&host.leadingAnchor()),
            bar.trailingAnchor().constraintEqualToAnchor(&host.trailingAnchor()),
            bar.centerYAnchor().constraintEqualToAnchor(&host.centerYAnchor()),
            eq_const(&bar.heightAnchor(), 10.0),
        ],
    ));

    let make_zone = |color: &NSColor| {
        let z = NSView::new(mtm);
        z.setTranslatesAutoresizingMaskIntoConstraints(false);
        z.setWantsLayer(true);
        if let Some(layer) = z.layer() {
            layer.setBackgroundColor(Some(&color.CGColor()));
        }
        z
    };

    let red_zone = make_zone(&with_alpha(&NSColor::systemRedColor(), 0.44));
    let amber_zone = make_zone(&with_alpha(&NSColor::systemOrangeColor(), 0.30));
    let green_zone = make_zone(&with_alpha(&NSColor::systemGreenColor(), 0.50));
    bar.addSubview(&red_zone);
    bar.addSubview(&amber_zone);
    bar.addSubview(&green_zone);

    let mul_constraint = |anchor: &AnyObject, other: &AnyObject, mul: f64| -> Retained<NSLayoutConstraint> {
        unsafe { msg_send![anchor, constraintEqualToAnchor: other, multiplier: mul] }
    };

    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            red_zone.leadingAnchor().constraintEqualToAnchor(&bar.leadingAnchor()),
            red_zone.topAnchor().constraintEqualToAnchor(&bar.topAnchor()),
            red_zone.bottomAnchor().constraintEqualToAnchor(&bar.bottomAnchor()),
            mul_constraint(&red_zone.widthAnchor(), &bar.widthAnchor(), lock_f.max(0.02)),
            amber_zone.leadingAnchor().constraintEqualToAnchor(&red_zone.trailingAnchor()),
            amber_zone.topAnchor().constraintEqualToAnchor(&bar.topAnchor()),
            amber_zone.bottomAnchor().constraintEqualToAnchor(&bar.bottomAnchor()),
            mul_constraint(
                &amber_zone.widthAnchor(),
                &bar.widthAnchor(),
                (unlock_f - lock_f).max(0.02),
            ),
            green_zone.leadingAnchor().constraintEqualToAnchor(&amber_zone.trailingAnchor()),
            green_zone.trailingAnchor().constraintEqualToAnchor(&bar.trailingAnchor()),
            green_zone.topAnchor().constraintEqualToAnchor(&bar.topAnchor()),
            green_zone.bottomAnchor().constraintEqualToAnchor(&bar.bottomAnchor()),
        ],
    ));

    if let Some(rssi) = current_rssi {
        let dot_f = norm(rssi).clamp(0.02, 0.98);
        let lead = NSView::new(mtm);
        lead.setTranslatesAutoresizingMaskIntoConstraints(false);
        host.addSubview(&lead);

        let dot = NSView::new(mtm);
        dot.setTranslatesAutoresizingMaskIntoConstraints(false);
        dot.setWantsLayer(true);
        if let Some(layer) = dot.layer() {
            unsafe {
                let _: () = msg_send![&*layer, setCornerRadius: 7.0_f64];
                let _: () = msg_send![&*layer, setBorderWidth: 2.2_f64];
                let white = NSColor::whiteColor();
                let fill = NSColor::labelColor();
                layer.setBackgroundColor(Some(&fill.CGColor()));
                layer.setBorderColor(Some(&white.CGColor()));
            }
        }
        host.addSubview(&dot);
        let _ = NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                lead.leadingAnchor().constraintEqualToAnchor(&host.leadingAnchor()),
                lead.topAnchor().constraintEqualToAnchor(&host.topAnchor()),
                lead.bottomAnchor().constraintEqualToAnchor(&host.bottomAnchor()),
                mul_constraint(&lead.widthAnchor(), &host.widthAnchor(), dot_f),
                eq_const(&dot.widthAnchor(), 14.0),
                eq_const(&dot.heightAnchor(), 14.0),
                dot.centerYAnchor().constraintEqualToAnchor(&host.centerYAnchor()),
                dot.centerXAnchor().constraintEqualToAnchor(&lead.trailingAnchor()),
            ]),
        );
    }

    host
}

/// Creates a macOS 26 Liquid Glass container (`NSGlassEffectView` on macOS 26+,
/// falling back cleanly to a subtle frosted card on macOS 14–15).
pub fn liquid_glass_surface(mtm: MainThreadMarker, corner_radius: f64) -> Retained<NSView> {
    if let Some(cls) = AnyClass::get(c"NSGlassEffectView") {
        let view: Retained<NSView> = unsafe {
            let obj: *mut AnyObject = msg_send![cls, alloc];
            let raw: *mut NSView = msg_send![obj, init];
            Retained::from_raw(raw).expect("NSGlassEffectView init")
        };
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        unsafe {
            let _: () = msg_send![&*view, setCornerRadius: corner_radius];
            let _: () = msg_send![&*view, setStyle: 0_isize]; // NSGlassEffectViewStyleRegular
        }
        return view;
    }

    let fallback = NSVisualEffectView::new(mtm);
    fallback.setTranslatesAutoresizingMaskIntoConstraints(false);
    fallback.setMaterial(NSVisualEffectMaterial::Popover);
    fallback.setBlendingMode(NSVisualEffectBlendingMode::WithinWindow);
    fallback.setState(NSVisualEffectState::Active);
    fallback.setWantsLayer(true);
    if let Some(layer) = fallback.layer() {
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: corner_radius];
            let _: () = msg_send![&*layer, setMasksToBounds: true];
            let _: () = msg_send![&*layer, setBorderWidth: 0.5_f64];
            let border = with_alpha(&NSColor::whiteColor(), 0.25);
            layer.setBorderColor(Some(&border.CGColor()));
        }
    }
    unsafe { Retained::cast_unchecked::<NSView>(fallback) }
}

/// Wraps a `content` view inside a macOS 26 Liquid Glass surface via `contentView`.
pub fn set_glass_content(surface: &NSView, content: &NSView) {
    if AnyClass::get(c"NSGlassEffectView").is_some() {
        let is_glass: bool = unsafe {
            msg_send![surface, isKindOfClass: AnyClass::get(c"NSGlassEffectView").unwrap()]
        };
        if is_glass {
            unsafe {
                let _: () = msg_send![surface, setContentView: content];
            }
            return;
        }
    }
    surface.addSubview(content);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            content.topAnchor().constraintEqualToAnchor(&surface.topAnchor()),
            content.bottomAnchor().constraintEqualToAnchor(&surface.bottomAnchor()),
            content.leadingAnchor().constraintEqualToAnchor(&surface.leadingAnchor()),
            content.trailingAnchor().constraintEqualToAnchor(&surface.trailingAnchor()),
        ],
    ));
}

pub fn grouped_card(mtm: MainThreadMarker) -> (Retained<NSView>, Retained<NSStackView>) {
    solid_grouped_card(mtm)
}

/// Adds a uniformly padded horizontal row inside a `grouped_card`.
pub fn add_card_row(mtm: MainThreadMarker, card_stack: &NSStackView, add_sep: bool, content: &NSView) {
    if add_sep {
        let sep_wrap = NSView::new(mtm);
        sep_wrap.setTranslatesAutoresizingMaskIntoConstraints(false);
        let sep = separator(mtm);
        sep_wrap.addSubview(&sep);
        let _ = NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                sep.topAnchor().constraintEqualToAnchor(&sep_wrap.topAnchor()),
                sep.bottomAnchor().constraintEqualToAnchor(&sep_wrap.bottomAnchor()),
                eq_anchor_const(&sep.leadingAnchor(), &sep_wrap.leadingAnchor(), 14.0),
                eq_anchor_const(&sep.trailingAnchor(), &sep_wrap.trailingAnchor(), -14.0),
            ]),
        );
        card_stack.addArrangedSubview(&sep_wrap);
        pin_full_width(&sep_wrap, card_stack);
    }

    let row_wrap = inset_box(mtm, content, 12.0, 16.0, 12.0, 16.0);
    card_stack.addArrangedSubview(&row_wrap);
    pin_full_width(&row_wrap, card_stack);
}

/// Standard two-part form row: left label (+ optional subtitle), right control.
pub fn form_row(
    mtm: MainThreadMarker,
    title: &str,
    subtitle: Option<&str>,
    trailing: &NSView,
) -> Retained<NSStackView> {
    let row = hstack(mtm, 12.0);
    let left = vstack(mtm, 2.0);
    left.addArrangedSubview(&body_label(mtm, title));
    if let Some(sub) = subtitle {
        left.addArrangedSubview(&caption_label(mtm, sub));
    }
    row.addArrangedSubview(&left);
    row.addArrangedSubview(&spacer(mtm));
    row.addArrangedSubview(trailing);
    row
}

pub fn set_text_if_changed(lbl: &NSTextField, text: &str) {
    if lbl.stringValue().to_string() != text {
        lbl.setStringValue(&NSString::from_str(text));
    }
}

pub fn set_button_title_if_changed(btn: &NSButton, title: &str) {
    if btn.title().to_string() != title {
        btn.setTitle(&NSString::from_str(title));
    }
}

pub fn signal_level(rssi: i32) -> i32 {
    if rssi >= -55 {
        4
    } else if rssi >= -65 {
        3
    } else if rssi >= -75 {
        2
    } else if rssi >= -88 {
        1
    } else {
        0
    }
}

/// Simple visual RSSI signal bar (4 rounded bars), reusable via `update_signal_bars`.
pub fn reusable_signal_bars(mtm: MainThreadMarker) -> (Retained<NSStackView>, [Retained<NSView>; 4]) {
    let stack = hstack(mtm, 2.0);
    stack.setAlignment(NSLayoutAttribute::Bottom);
    let mut bars_vec = Vec::with_capacity(4);
    for i in 1..=4 {
        let bar = NSView::new(mtm);
        bar.setTranslatesAutoresizingMaskIntoConstraints(false);
        bar.setWantsLayer(true);
        if let Some(layer) = bar.layer() {
            unsafe {
                let _: () = msg_send![&*layer, setCornerRadius: 1.2_f64];
            }
        }
        let h = 4.0 + (i as f64) * 3.0;
        let _ = NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                eq_const(&bar.widthAnchor(), 3.5),
                eq_const(&bar.heightAnchor(), h),
            ]),
        );
        stack.addArrangedSubview(&bar);
        bars_vec.push(bar);
    }
    let bars: [Retained<NSView>; 4] = bars_vec.try_into().expect("4 bars");
    update_signal_bars(&bars, None);
    (stack, bars)
}

pub fn update_signal_bars(bars: &[Retained<NSView>; 4], rssi: Option<i32>) {
    let level = rssi.map(signal_level).unwrap_or(0);
    for (idx, bar) in bars.iter().enumerate() {
        let i = (idx + 1) as i32;
        if let Some(layer) = bar.layer() {
            let color = if i <= level {
                if level >= 3 {
                    NSColor::systemGreenColor()
                } else if level == 2 {
                    NSColor::systemOrangeColor()
                } else {
                    NSColor::systemRedColor()
                }
            } else {
                with_alpha(&NSColor::tertiaryLabelColor(), 0.35)
            };
            layer.setBackgroundColor(Some(&color.CGColor()));
        }
    }
}

/// Simple visual RSSI signal bar (4 rounded bars).
#[allow(dead_code)]
pub fn signal_bars(mtm: MainThreadMarker, rssi: i32) -> Retained<NSStackView> {
    let (stack, bars) = reusable_signal_bars(mtm);
    update_signal_bars(&bars, Some(rssi));
    stack
}

pub fn device_icon_name(name: &str, is_named: bool) -> &'static str {
    if !is_named {
        return "dot.radiowaves.left.and.right";
    }
    let lower = name.to_lowercase();
    if lower.contains("watch") {
        "applewatch"
    } else if lower.contains("iphone") {
        "iphone"
    } else if lower.contains("ipad") {
        "ipad"
    } else if lower.contains("airpods") {
        "airpodspro"
    } else if lower.contains("mac") {
        "laptopcomputer"
    } else {
        "dot.radiowaves.left.and.right"
    }
}

/// Resolves a bundled resource relative to `Contents/Resources/` (with source-tree fallback for dev runs).
fn resource_icon_path(rel_path: &str) -> Option<PathBuf> {
    let bundle = NSBundle::mainBundle();
    if let Some(res_url) = bundle.resourceURL() {
        if let Some(p) = res_url.path() {
            let full = PathBuf::from(p.to_string()).join(rel_path);
            if full.exists() {
                return Some(full);
            }
        }
    }
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../Resources")
        .join(rel_path);
    if dev.exists() {
        return Some(dev);
    }
    None
}

/// Loads and caches a bundled PNG `NSImage` on the main thread.
pub fn bundled_image(rel_path: &str) -> Option<Retained<NSImage>> {
    thread_local! {
        static CACHE: RefCell<HashMap<String, Retained<NSImage>>> = RefCell::new(HashMap::new());
    }
    if let Some(hit) = CACHE.with(|c| c.borrow().get(rel_path).cloned()) {
        return Some(hit);
    }
    let path = resource_icon_path(rel_path)?;
    let path_str = NSString::from_str(&path.to_string_lossy());
    let img = NSImage::initWithContentsOfFile(NSImage::alloc(), &path_str)?;
    CACHE.with(|c| {
        c.borrow_mut().insert(rel_path.to_string(), img.clone());
    });
    Some(img)
}

/// Maps a BLE device name to the bundled Apple-style realistic hardware image path.
pub fn device_asset_path(name: &str, is_named: bool) -> &'static str {
    if !is_named {
        return "icons/ui/generic-ble.png";
    }
    let lower = name.to_lowercase();
    if lower.contains("watch") {
        "icons/devices/watch.png"
    } else if lower.contains("iphone") {
        "icons/devices/iphone.png"
    } else if lower.contains("ipad") {
        "icons/devices/ipad.png"
    } else if lower.contains("airpods") {
        "icons/devices/airpods.png"
    } else if lower.contains("mac") {
        "icons/devices/macbook.png"
    } else {
        "icons/ui/generic-ble.png"
    }
}

/// Fixed-size `NSImageView` backed by a bundled resource PNG (proportionally scaled).
pub fn asset_image_view(
    mtm: MainThreadMarker,
    rel_path: &str,
    size: f64,
    fallback_symbol: Option<&str>,
    fallback_color: Option<&NSColor>,
) -> Retained<NSImageView> {
    let view = NSImageView::new(mtm);
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    // NSImageScaleProportionallyUpOrDown = 3
    unsafe {
        let _: () = msg_send![&*view, setImageScaling: 3_usize];
    }
    if let Some(img) = bundled_image(rel_path) {
        view.setImage(Some(&img));
    } else if let Some(sym) = fallback_symbol {
        let color = fallback_color
            .map(Retained::from)
            .unwrap_or_else(|| NSColor::secondaryLabelColor());
        return sf_icon(mtm, sym, size * 0.72, &color);
    }
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            eq_const(&view.widthAnchor(), size),
            eq_const(&view.heightAnchor(), size),
        ],
    ));
    view
}

/// Authentic macOS 26 System Settings colorful squircle icon tile for sidebar navigation.
pub fn nav_icon_tile(
    mtm: MainThreadMarker,
    icon_rel_path: &str,
    top_hex: (f64, f64, f64),
    bot_hex: (f64, f64, f64),
    fallback_symbol: &str,
) -> Retained<NSView> {
    let tile = NSView::new(mtm);
    tile.setTranslatesAutoresizingMaskIntoConstraints(false);
    tile.setWantsLayer(true);
    if let Some(layer) = tile.layer() {
        let mid = srgb(
            (top_hex.0 + bot_hex.0) * 0.5,
            (top_hex.1 + bot_hex.1) * 0.5,
            (top_hex.2 + bot_hex.2) * 0.5,
            1.0,
        );
        let border = with_alpha(&NSColor::whiteColor(), 0.28);
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: 6.0_f64];
            let _: () = msg_send![&*layer, setBorderWidth: 0.5_f64];
            let _: () = msg_send![&*layer, setMasksToBounds: true];
            layer.setBackgroundColor(Some(&mid.CGColor()));
            layer.setBorderColor(Some(&border.CGColor()));
        }
        set_continuous_curve(&layer);
        // Subtle vertical gradient sublayer matching macOS 26 icon tiles
        if let Some(grad_cls) = AnyClass::get(c"CAGradientLayer") {
            let top = srgb(top_hex.0, top_hex.1, top_hex.2, 1.0);
            let bot = srgb(bot_hex.0, bot_hex.1, bot_hex.2, 1.0);
            unsafe {
                let gl: *mut AnyObject = msg_send![grad_cls, layer];
                let _: () = msg_send![gl, setFrame: objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(0.0, 0.0), objc2_foundation::NSSize::new(22.0, 22.0))];
                let c1: *const AnyObject = msg_send![&*top, CGColor];
                let c2: *const AnyObject = msg_send![&*bot, CGColor];
                let objs = [c1, c2];
                let arr: Retained<objc2_foundation::NSArray<AnyObject>> =
                    msg_send![class!(NSArray), arrayWithObjects: objs.as_ptr(), count: objs.len()];
                let _: () = msg_send![gl, setColors: &*arr];
                let _: () = msg_send![&*layer, insertSublayer: gl, atIndex: 0_u32];
            }
        }
    }
    let glyph = asset_image_view(
        mtm,
        icon_rel_path,
        14.0,
        Some(fallback_symbol),
        Some(&NSColor::whiteColor()),
    );
    tile.addSubview(&glyph);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            eq_const(&tile.widthAnchor(), 22.0),
            eq_const(&tile.heightAnchor(), 22.0),
            glyph.centerXAnchor().constraintEqualToAnchor(&tile.centerXAnchor()),
            glyph.centerYAnchor().constraintEqualToAnchor(&tile.centerYAnchor()),
        ],
    ));
    tile
}

pub fn device_kind_zh(name: &str, is_named: bool) -> &'static str {
    if !is_named {
        return "未命名广播";
    }
    let lower = name.to_lowercase();
    if lower.contains("watch") {
        "Apple Watch"
    } else if lower.contains("iphone") {
        "iPhone"
    } else if lower.contains("ipad") {
        "iPad"
    } else if lower.contains("airpods") {
        "AirPods"
    } else if lower.contains("mac") {
        "Mac"
    } else {
        "蓝牙外设"
    }
}

pub fn signal_tier_zh(rssi: i32) -> &'static str {
    if rssi >= -55 {
        "信号极强"
    } else if rssi >= -65 {
        "信号良好"
    } else if rssi >= -75 {
        "信号一般"
    } else if rssi >= -88 {
        "信号较弱"
    } else {
        "信号极弱"
    }
}

/// Real device stage card thumbnail (clean soft container + authentic Apple device PNG + optional live status dot).
pub fn device_stage_badge(
    mtm: MainThreadMarker,
    device_name: &str,
    is_named: bool,
    box_size: f64,
    tint: Option<&NSColor>,
) -> Retained<NSView> {
    let rel_path = device_asset_path(device_name, is_named);
    let is_generic = rel_path == "icons/ui/generic-ble.png";
    let corner = if is_generic {
        (box_size * 0.5).round()
    } else {
        (box_size * 0.25).round()
    };
    let accent = NSColor::controlAccentColor();
    let base_tint = tint.unwrap_or(&accent);
    let bg = if tint.is_some() {
        with_alpha(base_tint, 0.12)
    } else if is_generic {
        srgb(0.23, 0.51, 0.96, 0.10)
    } else {
        with_alpha(&NSColor::labelColor(), 0.06)
    };
    let border = if tint.is_some() {
        Some(with_alpha(base_tint, 0.26))
    } else if is_generic {
        None
    } else {
        Some(with_alpha(&NSColor::separatorColor(), 0.24))
    };
    let stage = themed_custom_box(mtm, &bg, border.as_deref(), if border.is_some() { 0.75 } else { 0.0 }, corner);
    let content: Retained<NSView> = unsafe { msg_send![&*stage, contentView] };
    content.setTranslatesAutoresizingMaskIntoConstraints(false);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            content.topAnchor().constraintEqualToAnchor(&stage.topAnchor()),
            content.bottomAnchor().constraintEqualToAnchor(&stage.bottomAnchor()),
            content.leadingAnchor().constraintEqualToAnchor(&stage.leadingAnchor()),
            content.trailingAnchor().constraintEqualToAnchor(&stage.trailingAnchor()),
        ],
    ));
    let img_size = if is_generic {
        (box_size * 0.64).round()
    } else {
        (box_size * 0.78).round()
    };
    let img_view = asset_image_view(
        mtm,
        rel_path,
        img_size,
        Some(device_icon_name(device_name, is_named)),
        tint,
    );
    content.addSubview(&img_view);
    let _ = NSLayoutConstraint::activateConstraints(
        &objc2_foundation::NSArray::from_retained_slice(&[
            eq_const(&stage.widthAnchor(), box_size),
            eq_const(&stage.heightAnchor(), box_size),
            img_view.centerXAnchor().constraintEqualToAnchor(&content.centerXAnchor()),
            img_view.centerYAnchor().constraintEqualToAnchor(&content.centerYAnchor()),
        ]),
    );
    if let Some(dot_color) = tint {
        if box_size >= 56.0 {
            let border_color: Retained<NSColor> =
                unsafe { msg_send![class!(NSColor), controlBackgroundColor] };
            let dot = themed_custom_box(mtm, dot_color, Some(&border_color), 2.0, 7.0);
            let outer_wrap = NSView::new(mtm);
            outer_wrap.setTranslatesAutoresizingMaskIntoConstraints(false);
            outer_wrap.addSubview(&stage);
            outer_wrap.addSubview(&dot);
            let _ = NSLayoutConstraint::activateConstraints(
                &objc2_foundation::NSArray::from_retained_slice(&[
                    eq_const(&outer_wrap.widthAnchor(), box_size),
                    eq_const(&outer_wrap.heightAnchor(), box_size),
                    stage.centerXAnchor().constraintEqualToAnchor(&outer_wrap.centerXAnchor()),
                    stage.centerYAnchor().constraintEqualToAnchor(&outer_wrap.centerYAnchor()),
                    eq_const(&dot.widthAnchor(), 14.0),
                    eq_const(&dot.heightAnchor(), 14.0),
                    eq_anchor_const(&dot.trailingAnchor(), &outer_wrap.trailingAnchor(), -2.0),
                    eq_anchor_const(&dot.bottomAnchor(), &outer_wrap.bottomAnchor(), -2.0),
                ]),
            );
            return outer_wrap;
        }
    }
    stage
}

/// Creates an `NSBox` (`NSBoxCustom = 4`) whose `fillColor` / `borderColor` dynamically
/// track Light / Dark appearance changes without freezing a `CGColor` snapshot.
fn themed_custom_box(
    _mtm: MainThreadMarker,
    fill: &NSColor,
    border: Option<&NSColor>,
    border_width: f64,
    corner_radius: f64,
) -> Retained<NSView> {
    let obj: Retained<NSView> = unsafe {
        let raw: *mut AnyObject = msg_send![class!(NSBox), alloc];
        let v: *mut NSView = msg_send![raw, init];
        Retained::from_raw(v).expect("NSBox init")
    };
    obj.setTranslatesAutoresizingMaskIntoConstraints(false);
    unsafe {
        let _: () = msg_send![&*obj, setBoxType: 4_usize]; // NSBoxCustom
        let _: () = msg_send![&*obj, setTitlePosition: 0_usize]; // NSNoTitle
        let _: () = msg_send![&*obj, setBorderType: if border.is_some() { 1_usize } else { 0_usize }];
        let _: () = msg_send![&*obj, setBorderWidth: border_width];
        let _: () = msg_send![&*obj, setCornerRadius: corner_radius];
        let _: () = msg_send![&*obj, setTransparent: false];
        let _: () = msg_send![&*obj, setFillColor: fill];
        if let Some(bc) = border {
            let _: () = msg_send![&*obj, setBorderColor: bc];
        }
        let _: () = msg_send![&*obj, setContentViewMargins: objc2_foundation::NSSize::new(0.0, 0.0)];
    }
    obj
}

/// Clean macOS 26 neutral light/dark content backdrop (tracks appearance dynamically).
pub fn content_canvas_backdrop(mtm: MainThreadMarker) -> Retained<NSView> {
    let bg: Retained<NSColor> = unsafe {
        msg_send![class!(NSColor), underPageBackgroundColor]
    };
    let v = themed_custom_box(mtm, &bg, None, 0.0, 0.0);
    v
}

/// Concentric macOS 26 floating Liquid Glass container for sidebar navigation (control layer).
pub fn floating_glass_sidebar(mtm: MainThreadMarker, corner_radius: f64) -> Retained<NSView> {
    let view = liquid_glass_surface(mtm, corner_radius);
    if let Some(layer) = view.layer() {
        set_continuous_curve(&layer);
        unsafe {
            let _: () = msg_send![&*layer, setShadowOpacity: 0.08_f32];
            let _: () = msg_send![&*layer, setShadowRadius: 10.0_f64];
        }
    }
    view
}

/// Standard macOS 26 elevated grouped card for the content layer (ZERO nested Liquid Glass;
/// uses `NSBox` so fill & hairline border adapt cleanly between Light & Dark modes).
pub fn solid_grouped_card(mtm: MainThreadMarker) -> (Retained<NSView>, Retained<NSStackView>) {
    let bg: Retained<NSColor> = unsafe { msg_send![class!(NSColor), controlBackgroundColor] };
    let border = with_alpha(&NSColor::labelColor(), 0.10);
    let container = themed_custom_box(mtm, &bg, Some(&border), 0.75, 14.0);
    let inner = vstack(mtm, 0.0);
    let content: Retained<NSView> = unsafe { msg_send![&*container, contentView] };
    content.setTranslatesAutoresizingMaskIntoConstraints(false);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            content.topAnchor().constraintEqualToAnchor(&container.topAnchor()),
            content.bottomAnchor().constraintEqualToAnchor(&container.bottomAnchor()),
            content.leadingAnchor().constraintEqualToAnchor(&container.leadingAnchor()),
            content.trailingAnchor().constraintEqualToAnchor(&container.trailingAnchor()),
        ],
    ));
    content.addSubview(&inner);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            inner.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
            inner.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
            inner.leadingAnchor().constraintEqualToAnchor(&content.leadingAnchor()),
            inner.trailingAnchor().constraintEqualToAnchor(&content.trailingAnchor()),
        ],
    ));
    (container, inner)
}

/// Floating Liquid Glass pill badge for toolbar status/recent event readouts.
pub fn toolbar_status_pill(mtm: MainThreadMarker) -> (Retained<NSView>, Retained<NSView>, Retained<NSTextField>) {
    let pill = liquid_glass_surface(mtm, 14.0);
    let dot_slot = NSView::new(mtm);
    dot_slot.setTranslatesAutoresizingMaskIntoConstraints(false);
    let init_dot = status_dot(mtm, &NSColor::systemGreenColor(), 6.0);
    dot_slot.addSubview(&init_dot);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            eq_const(&dot_slot.widthAnchor(), 8.0),
            eq_const(&dot_slot.heightAnchor(), 8.0),
            init_dot.centerXAnchor().constraintEqualToAnchor(&dot_slot.centerXAnchor()),
            init_dot.centerYAnchor().constraintEqualToAnchor(&dot_slot.centerYAnchor()),
        ],
    ));
    let lbl = label(mtm, "监测已就绪", &system_font(11.5), &NSColor::secondaryLabelColor());
    lbl.setContentCompressionResistancePriority_forOrientation(
        750.0,
        NSLayoutConstraintOrientation::Horizontal,
    );
    let row = hstack(mtm, 6.0);
    row.addArrangedSubview(&dot_slot);
    row.addArrangedSubview(&lbl);
    let padded = inset_box(mtm, &row, 5.0, 12.0, 5.0, 12.0);
    set_glass_content(&pill, &padded);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[eq_const(&pill.heightAnchor(), 28.0)],
    ));
    (pill, dot_slot, lbl)
}

/// Native macOS 26 Liquid Glass capsule `NSSegmentedControl` (`NSSegmentStyleCapsule = 5`).
/// Falls back to `NSSegmentStyleRounded` (`1`) on macOS 14–15.
pub fn glass_segmented_picker(
    mtm: MainThreadMarker,
    labels: &[&str],
    selected_idx: Option<usize>,
    target: Option<&AnyObject>,
    action: Sel,
) -> Retained<objc2_app_kit::NSSegmentedControl> {
    let seg = objc2_app_kit::NSSegmentedControl::new(mtm);
    seg.setTranslatesAutoresizingMaskIntoConstraints(false);
    seg.setSegmentCount(labels.len() as isize);
    for (idx, lbl) in labels.iter().enumerate() {
        seg.setLabel_forSegment(&NSString::from_str(lbl), idx as isize);
    }
    seg.setTrackingMode(objc2_app_kit::NSSegmentSwitchTracking::SelectOne);
    seg.setControlSize(objc2_app_kit::NSControlSize::Regular);
    unsafe {
        let style: isize = if has_liquid_glass() { 5 } else { 1 };
        let _: () = msg_send![&*seg, setSegmentStyle: style];
        let sel_bs = objc2::sel!(setBorderShape:);
        let responds: bool = msg_send![&*seg, respondsToSelector: sel_bs];
        if responds {
            let _: () = msg_send![&*seg, setBorderShape: 1_isize];
        }
        seg.setTarget(target);
        seg.setAction(Some(action));
    }
    seg.setSelectedSegment(selected_idx.map(|i| i as isize).unwrap_or(-1));
    seg
}

pub fn set_segmented_selected(seg: &objc2_app_kit::NSSegmentedControl, selected_idx: Option<usize>) {
    let target_idx = selected_idx.map(|i| i as isize).unwrap_or(-1);
    if seg.selectedSegment() != target_idx {
        seg.setSelectedSegment(target_idx);
    }
}

/// Capsule segmented container backing macOS 26 preset pickers (kept for compatibility).
#[allow(dead_code)]
pub fn segmented_pill_bar(mtm: MainThreadMarker, buttons: &[Retained<NSButton>]) -> Retained<NSView> {
    let bg = with_alpha(&NSColor::labelColor(), 0.08);
    let bar = themed_custom_box(mtm, &bg, None, 0.0, 14.0);
    let row = hstack(mtm, 2.0);
    for b in buttons {
        row.addArrangedSubview(b);
    }
    let inner = inset_box(mtm, &row, 2.5, 2.5, 2.5, 2.5);
    let content: Retained<NSView> = unsafe { msg_send![&*bar, contentView] };
    content.setTranslatesAutoresizingMaskIntoConstraints(false);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            content.topAnchor().constraintEqualToAnchor(&bar.topAnchor()),
            content.bottomAnchor().constraintEqualToAnchor(&bar.bottomAnchor()),
            content.leadingAnchor().constraintEqualToAnchor(&bar.leadingAnchor()),
            content.trailingAnchor().constraintEqualToAnchor(&bar.trailingAnchor()),
        ],
    ));
    content.addSubview(&inner);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            inner.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
            inner.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
            inner.leadingAnchor().constraintEqualToAnchor(&content.leadingAnchor()),
            inner.trailingAnchor().constraintEqualToAnchor(&content.trailingAnchor()),
        ],
    ));
    bar
}

/// Soft accent status pill chip (e.g., "监测中", "已暂停").
pub fn status_chip(mtm: MainThreadMarker, text: &str, tint: &NSColor) -> (Retained<NSView>, Retained<NSTextField>) {
    let wrap = NSView::new(mtm);
    wrap.setTranslatesAutoresizingMaskIntoConstraints(false);
    wrap.setWantsLayer(true);
    if let Some(layer) = wrap.layer() {
        let bg = with_alpha(tint, 0.14);
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: 9.0_f64];
            layer.setBackgroundColor(Some(&bg.CGColor()));
        }
        set_continuous_curve(&layer);
    }
    let lbl = label(mtm, text, &semibold_font(10.5), tint);
    let padded = inset_box(mtm, &lbl, 2.0, 8.0, 2.0, 8.0);
    wrap.addSubview(&padded);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            padded.topAnchor().constraintEqualToAnchor(&wrap.topAnchor()),
            padded.bottomAnchor().constraintEqualToAnchor(&wrap.bottomAnchor()),
            padded.leadingAnchor().constraintEqualToAnchor(&wrap.leadingAnchor()),
            padded.trailingAnchor().constraintEqualToAnchor(&wrap.trailingAnchor()),
        ],
    ));
    (wrap, lbl)
}

/// Updates colors of a `status_chip`.
pub fn style_status_chip(wrap: &NSView, lbl: &NSTextField, text: &str, tint: &NSColor) {
    lbl.setStringValue(&NSString::from_str(text));
    lbl.setTextColor(Some(tint));
    if let Some(layer) = wrap.layer() {
        let bg = with_alpha(tint, 0.14);
        layer.setBackgroundColor(Some(&bg.CGColor()));
    }
}

/// Capsule button with optional bundled PNG icon on the left (e.g., calibration button).
pub fn capsule_asset_button(
    mtm: MainThreadMarker,
    title: &str,
    icon_rel_path: Option<&str>,
    target: Option<&AnyObject>,
    action: Sel,
) -> Retained<NSButton> {
    let btn = button(mtm, title, target, action);
    btn.setControlSize(objc2_app_kit::NSControlSize::Small);
    set_capsule_bezel(&btn);
    if let Some(path) = icon_rel_path {
        if let Some(img) = bundled_image(path) {
            img.setSize(objc2_foundation::NSSize::new(13.0, 13.0));
            btn.setImage(Some(&img));
            unsafe {
                let _: () = msg_send![&*btn, setImagePosition: 7_usize]; // NSImageLeading
            }
        }
    }
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[eq_const(&btn.heightAnchor(), 26.0)],
    ));
    btn
}

/// Small circular status dot for live indicators (sidebar footer, inline status).
pub fn status_dot(mtm: MainThreadMarker, color: &NSColor, size: f64) -> Retained<NSView> {
    let dot = NSView::new(mtm);
    dot.setTranslatesAutoresizingMaskIntoConstraints(false);
    dot.setWantsLayer(true);
    if let Some(layer) = dot.layer() {
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: size * 0.5];
        }
        layer.setBackgroundColor(Some(&color.CGColor()));
    }
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            eq_const(&dot.widthAnchor(), size),
            eq_const(&dot.heightAnchor(), size),
        ],
    ));
    dot
}

pub struct GlassCapsuleButton {
    pub view: Retained<NSView>,
    pub button: Retained<NSButton>,
    icon_view: Option<Retained<NSImageView>>,
    title_label: Retained<NSTextField>,
    point_size: f64,
}

impl GlassCapsuleButton {
    pub fn set_content(&self, title: &str, symbol: Option<&str>, fg_color: &NSColor) {
        set_text_if_changed(&self.title_label, title);
        self.title_label.setTextColor(Some(fg_color));
        if let (Some(iv), Some(sym)) = (&self.icon_view, symbol) {
            if let Some(img) = tinted_sf_symbol(sym, self.point_size, fg_color) {
                iv.setImage(Some(&img));
            }
        }
    }
}

fn tinted_sf_symbol(symbol: &str, point_size: f64, fg_color: &NSColor) -> Option<Retained<NSImage>> {
    let img = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(symbol),
        None,
    )?;
    let configured: Option<Retained<NSImage>> = unsafe {
        let cfg: Retained<NSImageSymbolConfiguration> = msg_send![
            class!(NSImageSymbolConfiguration),
            configurationWithPointSize: point_size,
            weight: NSFontWeightSemibold
        ];
        let tinted: Retained<NSImageSymbolConfiguration> = msg_send![
            class!(NSImageSymbolConfiguration),
            configurationWithHierarchicalColor: fg_color
        ];
        let merged: Retained<NSImageSymbolConfiguration> = msg_send![
            &*cfg,
            configurationByApplyingConfiguration: &*tinted
        ];
        msg_send![&*img, imageWithSymbolConfiguration: &*merged]
    };
    Some(configured.unwrap_or(img))
}

/// Native macOS 26 Liquid Glass capsule button (`NSGlassEffectView`) with a truly centered
/// `[SF Symbol + label]` `NSStackView` and a full-bounds invisible `NSButton` hit target.
/// Avoids AppKit `NSButtonCell.imagePosition` pushing icons to the leading bezel edge.
#[allow(clippy::too_many_arguments)]
pub fn glass_capsule_button(
    mtm: MainThreadMarker,
    title: &str,
    symbol: Option<&str>,
    fill_tint: Option<&NSColor>,
    border_color: Option<&NSColor>,
    fg_color: &NSColor,
    height: f64,
    corner_radius: f64,
    point_size: f64,
    font: &NSFont,
    target: Option<&AnyObject>,
    action: Sel,
) -> GlassCapsuleButton {
    let host = NSView::new(mtm);
    host.setTranslatesAutoresizingMaskIntoConstraints(false);
    host.setWantsLayer(true);
    if let Some(layer) = host.layer() {
        set_continuous_curve(&layer);
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: corner_radius];
            if let Some(tc) = fill_tint {
                layer.setBackgroundColor(Some(&tc.CGColor()));
                let bc = border_color
                    .map(Retained::from)
                    .unwrap_or_else(|| with_alpha(&NSColor::whiteColor(), 0.28));
                layer.setBorderColor(Some(&bc.CGColor()));
                let _: () = msg_send![&*layer, setBorderWidth: 0.75_f64];
            } else if let Some(bc) = border_color {
                layer.setBorderColor(Some(&bc.CGColor()));
                let _: () = msg_send![&*layer, setBorderWidth: 0.5_f64];
            }
        }
    }

    let center_row = hstack(mtm, 5.5);
    let icon_view = symbol.map(|sym| {
        let iv = NSImageView::new(mtm);
        iv.setTranslatesAutoresizingMaskIntoConstraints(false);
        if let Some(img) = tinted_sf_symbol(sym, point_size, fg_color) {
            iv.setImage(Some(&img));
        }
        let _ = NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                eq_const(&iv.widthAnchor(), point_size + 5.0),
                eq_const(&iv.heightAnchor(), point_size + 5.0),
            ]),
        );
        center_row.addArrangedSubview(&iv);
        iv
    });
    let title_label = label(mtm, title, font, fg_color);
    title_label.setAlignment(NSTextAlignment::Center);
    center_row.addArrangedSubview(&title_label);
    host.addSubview(&center_row);

    // Full-bounds transparent hit-target button on top of the centered stack.
    let click_btn = unsafe {
        NSButton::buttonWithTitle_target_action(&NSString::from_str(""), target, Some(action), mtm)
    };
    click_btn.setBordered(false);
    click_btn.setTranslatesAutoresizingMaskIntoConstraints(false);
    unsafe {
        let _: () = msg_send![&*click_btn, setTransparent: false];
    }
    host.addSubview(&click_btn);

    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            center_row.centerXAnchor().constraintEqualToAnchor(&host.centerXAnchor()),
            center_row.centerYAnchor().constraintEqualToAnchor(&host.centerYAnchor()),
            click_btn.topAnchor().constraintEqualToAnchor(&host.topAnchor()),
            click_btn.bottomAnchor().constraintEqualToAnchor(&host.bottomAnchor()),
            click_btn.leadingAnchor().constraintEqualToAnchor(&host.leadingAnchor()),
            click_btn.trailingAnchor().constraintEqualToAnchor(&host.trailingAnchor()),
        ],
    ));

    let view: Retained<NSView> = if has_liquid_glass() {
        let glass = liquid_glass_surface(mtm, corner_radius);
        unsafe {
            // NSGlassEffectViewStyleClear = 1 for tinted pills, Regular = 0 for neutral glass
            let style: isize = if fill_tint.is_some() { 1 } else { 0 };
            let _: () = msg_send![&*glass, setStyle: style];
        }
        set_glass_content(&glass, &host);
        let _ = NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[eq_const(
                &glass.heightAnchor(),
                height,
            )]),
        );
        glass
    } else {
        let fallback_bg = fill_tint
            .map(Retained::from)
            .unwrap_or_else(|| with_alpha(&NSColor::labelColor(), 0.08));
        let box_view = themed_custom_box(
            mtm,
            &fallback_bg,
            border_color,
            if border_color.is_some() { 0.75 } else { 0.0 },
            corner_radius,
        );
        let content: Retained<NSView> = unsafe { msg_send![&*box_view, contentView] };
        content.setTranslatesAutoresizingMaskIntoConstraints(false);
        content.addSubview(&host);
        let _ = NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                eq_const(&box_view.heightAnchor(), height),
                content.topAnchor().constraintEqualToAnchor(&box_view.topAnchor()),
                content.bottomAnchor().constraintEqualToAnchor(&box_view.bottomAnchor()),
                content.leadingAnchor().constraintEqualToAnchor(&box_view.leadingAnchor()),
                content.trailingAnchor().constraintEqualToAnchor(&box_view.trailingAnchor()),
                host.topAnchor().constraintEqualToAnchor(&content.topAnchor()),
                host.bottomAnchor().constraintEqualToAnchor(&content.bottomAnchor()),
                host.leadingAnchor().constraintEqualToAnchor(&content.leadingAnchor()),
                host.trailingAnchor().constraintEqualToAnchor(&content.trailingAnchor()),
            ]),
        );
        box_view
    };

    GlassCapsuleButton {
        view,
        button: click_btn,
        icon_view,
        title_label,
        point_size,
    }
}

/// Primary high-contrast action button (used for key action in Popover / wizard).
#[allow(dead_code)]
pub fn primary_icon_button(
    mtm: MainThreadMarker,
    title: &str,
    symbol: &str,
    target: Option<&AnyObject>,
    action: Sel,
) -> Retained<NSButton> {
    let btn = icon_button(mtm, title, symbol, target, action);
    set_capsule_bezel(&btn);
    unsafe {
        let accent = NSColor::controlAccentColor();
        let _: () = msg_send![&*btn, setBezelColor: &*accent];
        let _: () = msg_send![&*btn, setContentTintColor: &*NSColor::whiteColor()];
    }
    btn
}

/// Styled rounded pill button for distance presets and inline segmented choices.
#[allow(dead_code)]
pub fn preset_button(
    mtm: MainThreadMarker,
    title: &str,
    tag: isize,
    selected: bool,
    target: Option<&AnyObject>,
    action: Sel,
) -> Retained<NSButton> {
    let btn = button(mtm, title, target, action);
    btn.setControlSize(objc2_app_kit::NSControlSize::Small);
    btn.setTag(tag);
    style_preset_button(&btn, selected);
    pad_preset_button(&btn);
    btn
}

#[allow(dead_code)]
pub fn style_preset_button(btn: &NSButton, selected: bool) {
    btn.setBordered(false);
    btn.setAlignment(NSTextAlignment::Center);
    btn.setWantsLayer(true);
    if let Some(layer) = btn.layer() {
        set_continuous_curve(&layer);
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: 11.5_f64];
            let _: () = msg_send![&*layer, setMasksToBounds: true];
            if selected {
                let bg = with_alpha(&NSColor::controlAccentColor(), 0.22);
                layer.setBackgroundColor(Some(&bg.CGColor()));
                layer.setBorderColor(Some(&with_alpha(&NSColor::controlAccentColor(), 0.45).CGColor()));
                let _: () = msg_send![&*layer, setBorderWidth: 0.75_f64];
                let _: () = msg_send![btn, setContentTintColor: &*NSColor::controlAccentColor()];
            } else {
                layer.setBackgroundColor(None);
                layer.setBorderColor(None);
                let _: () = msg_send![&*layer, setBorderWidth: 0.0_f64];
                let _: () = msg_send![btn, setContentTintColor: &*NSColor::secondaryLabelColor()];
            }
        }
    }
    let font = if selected {
        semibold_font(11.5)
    } else {
        system_font(11.5)
    };
    btn.setFont(Some(&font));
}

/// Applies minimum pill padding constraints once when creating a `preset_button`.
#[allow(dead_code)]
fn pad_preset_button(btn: &NSButton) {
    let size = btn.fittingSize();
    let min_w = (size.width + 20.0).max(56.0);
    let ge_const: Retained<NSLayoutConstraint> =
        unsafe { msg_send![&*btn.widthAnchor(), constraintGreaterThanOrEqualToConstant: min_w] };
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[ge_const, eq_const(&btn.heightAnchor(), 23.0)],
    ));
}

pub fn set_row_selected(wrap: &NSView, selected: bool) {
    wrap.setWantsLayer(true);
    if let Some(layer) = wrap.layer() {
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: 10.0_f64];
        }
        if selected {
            let bg = with_alpha(&NSColor::controlAccentColor(), 0.10);
            layer.setBackgroundColor(Some(&bg.CGColor()));
        } else {
            layer.setBackgroundColor(None);
        }
    }
}

/// Wraps a device row in a rounded selectable pill highlight (used in onboarding & settings).
pub fn selectable_row_container(
    mtm: MainThreadMarker,
    content: &NSView,
    selected: bool,
) -> Retained<NSView> {
    let wrap = inset_box(mtm, content, 8.0, 12.0, 8.0, 12.0);
    set_row_selected(&wrap, selected);
    wrap
}

pub fn pin_full_width(view: &NSView, parent: &NSView) {
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            view.leadingAnchor().constraintEqualToAnchor(&parent.leadingAnchor()),
            view.trailingAnchor().constraintEqualToAnchor(&parent.trailingAnchor()),
        ],
    ));
}
