//! macOS System Settings–style native AppKit components.

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Sel};
use objc2::{class, define_class, msg_send, MainThreadOnly};
use objc2_app_kit::{
    NSBezelStyle, NSButton, NSColor, NSFont, NSImage, NSImageSymbolConfiguration, NSImageView,
    NSLayoutAttribute, NSLayoutConstraint, NSLayoutConstraintOrientation, NSLineBreakMode,
    NSSecureTextField, NSStackView, NSSwitch, NSTextAlignment, NSTextField,
    NSUserInterfaceLayoutOrientation, NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
    NSVisualEffectState, NSVisualEffectView,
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
            // NSImageLeading = 2
            let _: () = msg_send![&*btn, setImagePosition: 2_usize];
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
/// Full-window translucent backdrop matching macOS 26 Tahoe aesthetic.
pub fn glass_window_backdrop(mtm: MainThreadMarker) -> Retained<NSVisualEffectView> {
    let v = NSVisualEffectView::new(mtm);
    v.setTranslatesAutoresizingMaskIntoConstraints(false);
    v.setMaterial(NSVisualEffectMaterial::UnderWindowBackground);
    v.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    v.setState(NSVisualEffectState::Active);
    v
}

/// Frosted sidebar surface for macOS System Settings–style split window.
pub fn sidebar_backdrop(mtm: MainThreadMarker) -> Retained<NSVisualEffectView> {
    let v = NSVisualEffectView::new(mtm);
    v.setTranslatesAutoresizingMaskIntoConstraints(false);
    v.setMaterial(NSVisualEffectMaterial::Sidebar);
    v.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    v.setState(NSVisualEffectState::Active);
    v
}

/// Draws a visual 3-zone RSSI threshold bar (lock zone / hysteresis / unlock zone)
/// plus a live indicator dot when `smoothed_rssi` is available.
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

    let bar = NSView::new(mtm);
    bar.setTranslatesAutoresizingMaskIntoConstraints(false);
    bar.setWantsLayer(true);
    if let Some(layer) = bar.layer() {
        let bg = with_alpha(&NSColor::tertiaryLabelColor(), 0.16);
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: 6.0_f64];
            let _: () = msg_send![&*layer, setMasksToBounds: true];
            layer.setBackgroundColor(Some(&bg.CGColor()));
        }
    }
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[eq_const(&bar.heightAnchor(), 12.0)],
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

    let red_zone = make_zone(&with_alpha(&NSColor::systemRedColor(), 0.45));
    let amber_zone = make_zone(&with_alpha(&NSColor::systemOrangeColor(), 0.35));
    let green_zone = make_zone(&with_alpha(&NSColor::systemGreenColor(), 0.55));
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
        bar.addSubview(&lead);

        let dot = NSView::new(mtm);
        dot.setTranslatesAutoresizingMaskIntoConstraints(false);
        dot.setWantsLayer(true);
        if let Some(layer) = dot.layer() {
            unsafe {
                let _: () = msg_send![&*layer, setCornerRadius: 5.0_f64];
                let _: () = msg_send![&*layer, setBorderWidth: 1.5_f64];
                let white = NSColor::whiteColor();
                let fill = NSColor::labelColor();
                layer.setBackgroundColor(Some(&fill.CGColor()));
                layer.setBorderColor(Some(&white.CGColor()));
            }
        }
        bar.addSubview(&dot);
        let _ = NSLayoutConstraint::activateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&[
                lead.leadingAnchor().constraintEqualToAnchor(&bar.leadingAnchor()),
                lead.topAnchor().constraintEqualToAnchor(&bar.topAnchor()),
                lead.bottomAnchor().constraintEqualToAnchor(&bar.bottomAnchor()),
                mul_constraint(&lead.widthAnchor(), &bar.widthAnchor(), dot_f),
                eq_const(&dot.widthAnchor(), 10.0),
                eq_const(&dot.heightAnchor(), 10.0),
                dot.centerYAnchor().constraintEqualToAnchor(&bar.centerYAnchor()),
                dot.centerXAnchor().constraintEqualToAnchor(&lead.trailingAnchor()),
            ]),
        );
    }

    bar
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
    let container = liquid_glass_surface(mtm, 16.0);
    let inner = vstack(mtm, 0.0);
    set_glass_content(&container, &inner);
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

/// Circular tinted Liquid Glass badge for hero status icons.
pub fn icon_badge(
    mtm: MainThreadMarker,
    symbol: &str,
    size: f64,
    tint: &NSColor,
) -> Retained<NSView> {
    let badge = liquid_glass_surface(mtm, size * 0.5);
    let inner = NSView::new(mtm);
    inner.setTranslatesAutoresizingMaskIntoConstraints(false);
    inner.setWantsLayer(true);
    if let Some(layer) = inner.layer() {
        let bg = with_alpha(tint, 0.14);
        unsafe {
            let _: () = msg_send![&*layer, setCornerRadius: size * 0.5];
            layer.setBackgroundColor(Some(&bg.CGColor()));
        }
    }
    let icon = sf_icon(mtm, symbol, size * 0.42, tint);
    inner.addSubview(&icon);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            icon.centerXAnchor().constraintEqualToAnchor(&inner.centerXAnchor()),
            icon.centerYAnchor().constraintEqualToAnchor(&inner.centerYAnchor()),
        ],
    ));
    set_glass_content(&badge, &inner);
    let _ = NSLayoutConstraint::activateConstraints(&objc2_foundation::NSArray::from_retained_slice(
        &[
            eq_const(&badge.widthAnchor(), size),
            eq_const(&badge.heightAnchor(), size),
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
