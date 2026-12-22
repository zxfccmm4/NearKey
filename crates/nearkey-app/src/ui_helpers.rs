//! macOS System Settings–style native AppKit components.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{class, define_class, msg_send, MainThreadOnly};
use objc2_app_kit::{
    NSBezelStyle, NSButton, NSColor, NSFont, NSImage, NSImageSymbolConfiguration, NSImageView,
    NSLayoutAttribute, NSLayoutConstraint, NSLayoutConstraintOrientation, NSLineBreakMode,
    NSSecureTextField, NSStackView, NSSwitch, NSTextAlignment, NSTextField,
    NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{MainThreadMarker, NSObjectProtocol, NSString};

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
        let color = with_alpha(&NSColor::separatorColor(), 0.5);
        layer.setBackgroundColor(Some(&color.CGColor()));
    }
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[eq_const(&v.heightAnchor(), 1.0)],
    ));
    v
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
    btn.setBezelStyle(NSBezelStyle::Push);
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

/// System Settings–style grouped white/elevated box with subtle hairline border.
/// Returns `(card_view, content_stack)` where `content_stack` uses 0 spacing so
/// callers insert `separator()` between uniform padded `form_row`s.
pub fn grouped_card(mtm: MainThreadMarker) -> (Retained<NSView>, Retained<NSStackView>) {
    let container = NSView::new(mtm);
    container.setTranslatesAutoresizingMaskIntoConstraints(false);
    container.setWantsLayer(true);
    if let Some(layer) = container.layer() {
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: 12.0_f64];
            let _: () = msg_send![&*layer, setBorderWidth: 0.5_f64];
            let bg = NSColor::controlBackgroundColor();
            let border = with_alpha(&NSColor::separatorColor(), 0.28);
            layer.setBackgroundColor(Some(&bg.CGColor()));
            layer.setBorderColor(Some(&border.CGColor()));
        }
    }

    let inner = vstack(mtm, 0.0);
    container.addSubview(&inner);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            inner.topAnchor().constraintEqualToAnchor(&container.topAnchor()),
            inner.bottomAnchor().constraintEqualToAnchor(&container.bottomAnchor()),
            inner.leadingAnchor().constraintEqualToAnchor(&container.leadingAnchor()),
            inner.trailingAnchor().constraintEqualToAnchor(&container.trailingAnchor()),
        ],
    ));
    (container, inner)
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

    let row_wrap = inset_box(mtm, content, 11.0, 14.0, 11.0, 14.0);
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

/// Simple visual RSSI signal bar (4 rounded bars).
pub fn signal_bars(mtm: MainThreadMarker, rssi: i32) -> Retained<NSStackView> {
    let level = if rssi >= -55 {
        4
    } else if rssi >= -65 {
        3
    } else if rssi >= -75 {
        2
    } else if rssi >= -88 {
        1
    } else {
        0
    };
    let stack = hstack(mtm, 2.0);
    stack.setAlignment(NSLayoutAttribute::Bottom);
    for i in 1..=4 {
        let bar = NSView::new(mtm);
        bar.setTranslatesAutoresizingMaskIntoConstraints(false);
        bar.setWantsLayer(true);
        if let Some(layer) = bar.layer() {
            unsafe {
                let _: () = msg_send![&*layer, setCornerRadius: 1.2_f64];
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
        let h = 4.0 + (i as f64) * 3.0;
        let _ = NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                eq_const(&bar.widthAnchor(), 3.5),
                eq_const(&bar.heightAnchor(), h),
            ]),
        );
        stack.addArrangedSubview(&bar);
    }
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

/// Rounds a view with a subtle tinted pill background for hero status icons.
pub fn icon_badge(
    mtm: MainThreadMarker,
    symbol: &str,
    size: f64,
    tint: &NSColor,
) -> Retained<NSView> {
    let badge = NSView::new(mtm);
    badge.setTranslatesAutoresizingMaskIntoConstraints(false);
    badge.setWantsLayer(true);
    if let Some(layer) = badge.layer() {
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: size * 0.28];
            let bg = with_alpha(tint, 0.14);
            layer.setBackgroundColor(Some(&bg.CGColor()));
        }
    }
    let icon = sf_icon(mtm, symbol, size * 0.44, tint);
    badge.addSubview(&icon);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            eq_const(&badge.widthAnchor(), size),
            eq_const(&badge.heightAnchor(), size),
            icon.centerXAnchor().constraintEqualToAnchor(&badge.centerXAnchor()),
            icon.centerYAnchor().constraintEqualToAnchor(&badge.centerYAnchor()),
        ],
    ));
    badge
}

pub fn pin_full_width(view: &NSView, parent: &NSView) {
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            view.leadingAnchor().constraintEqualToAnchor(&parent.leadingAnchor()),
            view.trailingAnchor().constraintEqualToAnchor(&parent.trailingAnchor()),
        ],
    ));
}
