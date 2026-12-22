//! Lightweight native AppKit layout builders (rounded cards, labels, rows).

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{class, msg_send};
use objc2_app_kit::{
    NSBezelStyle, NSButton, NSColor, NSFont, NSLayoutAttribute, NSLayoutConstraint,
    NSLayoutConstraintOrientation, NSLayoutRelation, NSLineBreakMode, NSSecureTextField,
    NSStackView, NSStackViewDistribution, NSSwitch, NSTextField,
    NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{MainThreadMarker, NSEdgeInsets, NSString};

extern "C" {
    static NSFontWeightMedium: f64;
    static NSFontWeightSemibold: f64;
}

fn system_font(size: f64) -> Retained<NSFont> {
    unsafe { msg_send![class!(NSFont), systemFontOfSize: size] }
}

fn bold_system_font(size: f64) -> Retained<NSFont> {
    unsafe { msg_send![class!(NSFont), boldSystemFontOfSize: size] }
}

fn system_font_weight(size: f64, weight: f64) -> Retained<NSFont> {
    unsafe { msg_send![class!(NSFont), systemFontOfSize: size, weight: weight] }
}

fn monospaced_font(size: f64, weight: f64) -> Retained<NSFont> {
    unsafe { msg_send![class!(NSFont), monospacedSystemFontOfSize: size, weight: weight] }
}

pub fn label(mtm: MainThreadMarker, text: &str, font: &NSFont, color: &NSColor) -> Retained<NSTextField> {
    let tf = NSTextField::labelWithString(&NSString::from_str(text), mtm);
    tf.setFont(Some(font));
    tf.setTextColor(Some(color));
    tf.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
    tf.setTranslatesAutoresizingMaskIntoConstraints(false);
    tf
}

pub fn title_label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let font = bold_system_font(22.0);
    label(mtm, text, &font, &NSColor::labelColor())
}

pub fn subtitle_label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let font = system_font(12.5);
    label(mtm, text, &font, &NSColor::secondaryLabelColor())
}

pub fn headline_label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let font = system_font_weight(13.5, unsafe { NSFontWeightSemibold });
    label(mtm, text, &font, &NSColor::labelColor())
}

pub fn body_label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let font = system_font(12.5);
    label(mtm, text, &font, &NSColor::labelColor())
}

pub fn caption_label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let font = system_font(11.5);
    label(mtm, text, &font, &NSColor::secondaryLabelColor())
}

pub fn mono_caption(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let font = monospaced_font(11.0, 0.0);
    label(mtm, text, &font, &NSColor::secondaryLabelColor())
}

pub fn metric_value_label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let font = system_font_weight(16.0, unsafe { NSFontWeightMedium });
    label(mtm, text, &font, &NSColor::labelColor())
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

/// Creates a rounded native card view (`controlBackgroundColor` + subtle border)
/// containing a vertical stack of arranged subviews.
pub fn card(mtm: MainThreadMarker, title: &str) -> (Retained<NSView>, Retained<NSStackView>) {
    let container = NSView::new(mtm);
    container.setTranslatesAutoresizingMaskIntoConstraints(false);
    container.setWantsLayer(true);
    if let Some(layer) = container.layer() {
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: 12.0_f64];
            let _: () = msg_send![&*layer, setBorderWidth: 1.0_f64];
            let bg = NSColor::controlBackgroundColor();
            let border = NSColor::separatorColor();
            layer.setBackgroundColor(Some(&bg.CGColor()));
            layer.setBorderColor(Some(&border.CGColor()));
        }
    }

    let inner = vstack(mtm, 8.0);
    inner.setEdgeInsets(NSEdgeInsets {
        top: 14.0,
        left: 16.0,
        bottom: 14.0,
        right: 16.0,
    });
    let header = headline_label(mtm, title);
    inner.addArrangedSubview(&header);

    container.addSubview(&inner);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            inner.topAnchor().constraintEqualToAnchor(&container.topAnchor()),
            inner.bottomAnchor().constraintEqualToAnchor(&container.bottomAnchor()),
            inner.leadingAnchor().constraintEqualToAnchor(&container.leadingAnchor()),
            inner.trailingAnchor().constraintEqualToAnchor(&container.trailingAnchor()),
        ],
    ));
    let _ = (NSLayoutRelation::Equal, NSStackViewDistribution::Fill);
    (container, inner)
}

pub fn pin_full_width(view: &NSView, parent: &NSView) {
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            view.leadingAnchor().constraintEqualToAnchor(&parent.leadingAnchor()),
            view.trailingAnchor().constraintEqualToAnchor(&parent.trailingAnchor()),
        ],
    ));
}
