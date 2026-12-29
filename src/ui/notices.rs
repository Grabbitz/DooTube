//! Loading/error placeholders, floating notices, and auto-next countdown banners.
use objc2::rc::Retained;
use objc2_app_kit::{
    NSBox, NSButton, NSColor, NSFontWeightRegular, NSFontWeightSemibold, NSImageScaling,
    NSImageSymbolConfiguration, NSImageView, NSStackView, NSTextAlignment, NSTextField,
    NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::MainThreadMarker;
use objc2_quartz_core::CAMediaTiming;

use super::{activate, add_glass, app_icon, ns, rounded_image, surface, symbol};
use crate::{motion, typography};

/// Centered first-load and failure state shown before the YouTube page renders.
pub struct Placeholder {
    pub root: Retained<NSStackView>,
    /// The app icon, breathing in a soft glow while a section loads.
    logo: Retained<NSImageView>,
    icon: Retained<NSImageView>,
    title: Retained<NSTextField>,
    detail: Retained<NSTextField>,
    pub retry: Retained<NSButton>,
}

impl Placeholder {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let logo = NSImageView::new(mtm);
        if let Some(icon) = app_icon(mtm) {
            logo.setImage(Some(&rounded_image(&icon, 96., 0.)));
        }
        logo.setImageScaling(NSImageScaling::ScaleNone);
        logo.setWantsLayer(true);
        if let Some(layer) = logo.layer() {
            layer.setShadowColor(Some(&crate::cinema_bar::accent_alpha(1.).CGColor()));
            layer.setShadowOpacity(0.55);
            layer.setShadowRadius(28.);
            layer.setShadowOffset(objc2_foundation::NSSize::new(0., 0.));
        }
        let icon = NSImageView::new(mtm);
        let config = NSImageSymbolConfiguration::configurationWithPointSize_weight(34., unsafe {
            NSFontWeightRegular
        });
        icon.setSymbolConfiguration(Some(&config));
        icon.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
        let title = NSTextField::labelWithString(&ns(""), mtm);
        typography::set(&title, 17., typography::Style::Semibold);
        title.setAlignment(NSTextAlignment::Center);
        let detail = NSTextField::wrappingLabelWithString(&ns(""), mtm);
        typography::native(&detail);
        detail.setTextColor(Some(&NSColor::secondaryLabelColor()));
        detail.setAlignment(NSTextAlignment::Center);
        detail.setPreferredMaxLayoutWidth(320.);
        let retry =
            unsafe { NSButton::buttonWithTitle_target_action(&ns("Try Again"), None, None, mtm) };
        typography::native(&retry);
        let root = NSStackView::new(mtm);
        root.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        root.setSpacing(8.);
        root.setTranslatesAutoresizingMaskIntoConstraints(false);
        for view in [
            logo.as_ref() as &NSView,
            icon.as_ref(),
            title.as_ref(),
            detail.as_ref(),
            retry.as_ref(),
        ] {
            root.addArrangedSubview(view);
        }
        root.setCustomSpacing_afterView(12., &icon);
        root.setCustomSpacing_afterView(20., &detail);
        root.setCustomSpacing_afterView(18., &logo);
        let placeholder = Self {
            root,
            logo,
            icon,
            title,
            detail,
            retry,
        };
        placeholder.show_loading("Loading YouTube");
        placeholder
    }

    /// The breathing logo plus a single status line. No progress number — the page doesn't
    /// report one.
    pub fn show_loading(&self, title: &str) {
        for view in [
            self.icon.as_ref() as &NSView,
            self.detail.as_ref(),
            self.retry.as_ref(),
        ] {
            view.setHidden(true);
        }
        self.title.setStringValue(&ns(title));
        self.title.setHidden(false);
        self.title
            .setTextColor(Some(&NSColor::secondaryLabelColor()));
        if self.logo.isHidden() || self.root.isHidden() {
            self.logo.setHidden(false);
            motion::breathe(&self.logo, 0.45);
        }
        self.root.setHidden(false);
    }

    pub fn show_failure(&self, symbol_name: &str, title: &str, detail: &str) {
        motion::stop(&self.logo);
        self.logo.setHidden(true);
        self.title.setTextColor(Some(&NSColor::labelColor()));
        self.icon.setImage(symbol(symbol_name, title).as_deref());
        self.title.setStringValue(&ns(title));
        self.detail.setStringValue(&ns(detail));
        for view in [
            self.icon.as_ref() as &NSView,
            self.title.as_ref(),
            self.detail.as_ref(),
            self.retry.as_ref(),
        ] {
            view.setHidden(false);
        }
        self.root.setHidden(false);
    }

    pub fn hide(&self) {
        motion::stop(&self.logo);
        self.root.setHidden(true);
    }
}

/// Floating message near the bottom of the content area.
pub struct Notice {
    pub root: Retained<NSBox>,
    icon: Retained<NSImageView>,
    label: Retained<NSTextField>,
    pub undo: Retained<NSButton>,
    pub close: Retained<NSButton>,
}

/// The glyph and whether it is a warning (amber) for a notice's text.
pub fn notice_symbol(text: &str) -> (&'static str, bool) {
    let lower = text.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    if has(&[
        "couldn't",
        "can't",
        "didn't",
        "blocked",
        "isn't",
        "unreadable",
        "not supported",
        "only youtube",
        "not a valid",
    ]) {
        ("exclamationmark.triangle.fill", true)
    } else if has(&["skipped"]) {
        ("forward.end.fill", false)
    } else if has(&["loop"]) {
        ("repeat", false)
    } else if has(&["pictures"]) {
        ("camera.fill", false)
    } else if has(&["sleep"]) {
        ("moon.zzz.fill", false)
    } else if has(&["focus mode"]) {
        ("eye.slash.fill", false)
    } else if has(&["speed"]) {
        ("gauge.with.dots.needle.67percent", false)
    } else if has(&["available", "update", "latest version"]) {
        ("arrow.down.circle.fill", false)
    } else if has(&["added", "imported", "exported", "playing next", "saved"]) {
        ("checkmark.circle.fill", false)
    } else if has(&["browser"]) {
        ("safari.fill", false)
    } else {
        ("info.circle.fill", false)
    }
}

impl Notice {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let root = surface(mtm, 19., &crate::cinema_bar::floating_color());
        let label = NSTextField::wrappingLabelWithString(&ns(""), mtm);
        label.setPreferredMaxLayoutWidth(380.);
        // The empty glass behind pulls inward harder than wrapping text pushes out by default.
        label.setContentCompressionResistancePriority_forOrientation(
            750.,
            objc2_app_kit::NSLayoutConstraintOrientation::Horizontal,
        );
        typography::set(&label, 13., typography::Style::Medium);
        label.setTranslatesAutoresizingMaskIntoConstraints(false);
        let icon = NSImageView::new(mtm);
        icon.setSymbolConfiguration(Some(
            &NSImageSymbolConfiguration::configurationWithPointSize_weight(15., unsafe {
                NSFontWeightSemibold
            }),
        ));
        icon.setTranslatesAutoresizingMaskIntoConstraints(false);
        let close = unsafe { NSButton::buttonWithTitle_target_action(&ns(""), None, None, mtm) };
        close.setImage(symbol("xmark.circle.fill", "Dismiss").as_deref());
        close.setBordered(false);
        close.setContentTintColor(Some(&NSColor::tertiaryLabelColor()));
        close.setTranslatesAutoresizingMaskIntoConstraints(false);
        let undo = unsafe { NSButton::buttonWithTitle_target_action(&ns("Undo"), None, None, mtm) };
        typography::native(&undo);
        undo.setToolTip(Some(&ns("Restore the removed video")));
        undo.setHidden(true);
        let buttons = NSStackView::new(mtm);
        buttons.setSpacing(6.);
        buttons.setTranslatesAutoresizingMaskIntoConstraints(false);
        buttons.addArrangedSubview(&undo);
        buttons.addArrangedSubview(&close);
        let content = NSView::new(mtm);
        content.addSubview(&icon);
        content.addSubview(&label);
        content.addSubview(&buttons);
        root.setContentView(Some(&content));
        add_glass(mtm, &root);
        activate(&[
            icon.leadingAnchor()
                .constraintEqualToAnchor_constant(&content.leadingAnchor(), 14.),
            icon.centerYAnchor()
                .constraintEqualToAnchor(&content.centerYAnchor()),
            icon.widthAnchor().constraintEqualToConstant(20.),
            label
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&icon.trailingAnchor(), 10.),
            label
                .topAnchor()
                .constraintEqualToAnchor_constant(&content.topAnchor(), 10.),
            label
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&content.bottomAnchor(), -10.),
            buttons
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&label.trailingAnchor(), 10.),
            buttons
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&content.trailingAnchor(), -10.),
            buttons
                .centerYAnchor()
                .constraintEqualToAnchor(&content.centerYAnchor()),
        ]);
        root.setHidden(true);
        Self {
            root,
            icon,
            label,
            undo,
            close,
        }
    }

    /// Expand from the top edge; replace an existing message in place.
    pub fn show(&self, text: &str) {
        let (name, warning) = notice_symbol(text);
        self.icon.setImage(symbol(name, "").as_deref());
        let tint = if warning {
            crate::cinema_bar::warm_color()
        } else {
            crate::cinema_bar::accent_alpha(1.)
        };
        self.icon.setContentTintColor(Some(&tint));
        self.label.setStringValue(&ns(text));
        let appearing = self.root.isHidden() || self.root.alphaValue() < 1.;
        self.root.setAlphaValue(1.);
        self.root.setHidden(false);
        if appearing {
            self.root.layoutSubtreeIfNeeded();
            motion::scale_in(&self.root, 0.88, 0., 7.);
        } else {
            motion::crossfade(&self.root, 0.13);
        }
    }

    /// Fades the notice out.
    pub fn hide(&self) {
        if self.root.isHidden() {
            return;
        }
        motion::shrink_notice(&self.root);
        let (root, fading) = (self.root.clone(), self.root.clone());
        motion::animate(
            0.15,
            false,
            move || {
                use objc2_app_kit::NSAnimatablePropertyContainer;
                fading.animator().setAlphaValue(0.);
            },
            move || {
                // Shown again while fading out: `show` set it back to opaque.
                if root.alphaValue() == 0. {
                    root.setHidden(true);
                }
            },
        );
    }
}

/// A compact, actionable countdown above the page, away from the player's controls.
pub struct AutoNextNotice {
    pub root: Retained<NSBox>,
    label: Retained<NSTextField>,
    bar: Retained<NSBox>,
    pub play: Retained<NSButton>,
    pub cancel: Retained<NSButton>,
}

impl AutoNextNotice {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let root = surface(mtm, 14., &crate::cinema_bar::floating_color());
        let label = NSTextField::wrappingLabelWithString(&ns(""), mtm);
        typography::native(&label);
        label.setPreferredMaxLayoutWidth(350.);
        // The empty glass behind pulls inward harder than wrapping text pushes out by default.
        label.setContentCompressionResistancePriority_forOrientation(
            750.,
            objc2_app_kit::NSLayoutConstraintOrientation::Horizontal,
        );
        label.setTranslatesAutoresizingMaskIntoConstraints(false);
        let play =
            unsafe { NSButton::buttonWithTitle_target_action(&ns("Play Now"), None, None, mtm) };
        let cancel =
            unsafe { NSButton::buttonWithTitle_target_action(&ns("Cancel"), None, None, mtm) };
        cancel.setKeyEquivalent(&ns("\u{1b}"));
        cancel.setKeyEquivalentModifierMask(objc2_app_kit::NSEventModifierFlags::empty());
        for button in [&play, &cancel] {
            typography::native(button);
            button.setTranslatesAutoresizingMaskIntoConstraints(false);
        }
        let bar = surface(mtm, 1.5, &crate::cinema_bar::accent_alpha(0.95));
        bar.setBorderWidth(0.);
        let content = NSView::new(mtm);
        content.addSubview(&label);
        content.addSubview(&play);
        content.addSubview(&cancel);
        content.addSubview(&bar);
        root.setContentView(Some(&content));
        add_glass(mtm, &root);
        activate(&[
            label
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&content.leadingAnchor(), 14.),
            label
                .topAnchor()
                .constraintEqualToAnchor_constant(&content.topAnchor(), 10.),
            label
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&content.bottomAnchor(), -12.),
            play.leadingAnchor()
                .constraintEqualToAnchor_constant(&label.trailingAnchor(), 10.),
            play.centerYAnchor()
                .constraintEqualToAnchor(&content.centerYAnchor()),
            cancel
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&play.trailingAnchor(), 4.),
            cancel
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&content.trailingAnchor(), -10.),
            cancel
                .centerYAnchor()
                .constraintEqualToAnchor(&content.centerYAnchor()),
            bar.leadingAnchor()
                .constraintEqualToAnchor_constant(&content.leadingAnchor(), 8.),
            bar.trailingAnchor()
                .constraintEqualToAnchor_constant(&content.trailingAnchor(), -8.),
            bar.bottomAnchor()
                .constraintEqualToAnchor_constant(&content.bottomAnchor(), -3.),
            bar.heightAnchor().constraintEqualToConstant(3.),
        ]);
        root.setHidden(true);
        Self {
            root,
            label,
            bar,
            play,
            cancel,
        }
    }

    pub fn show(&self, title: &str, seconds: u8) {
        let appearing = self.root.isHidden();
        self.label
            .setStringValue(&ns(&format!("Playing {title} in {seconds} s")));
        self.bar
            .setFillColor(&crate::cinema_bar::accent_alpha(0.95));
        self.root.setHidden(false);
        if appearing {
            motion::scale_in(&self.root, 0.96, 0., -12.);
            self.start_countdown_bar(seconds);
        }
    }

    fn start_countdown_bar(&self, seconds: u8) {
        self.bar.setWantsLayer(true);
        let Some(layer) = self.bar.layer() else {
            return;
        };
        layer.removeAnimationForKey(&ns("countdown"));
        if motion::reduced() || seconds == 0 {
            return;
        }
        // Shrink horizontally from the leading edge cleanly in GPU coordinates.
        let scale = objc2_quartz_core::CABasicAnimation::animationWithKeyPath(Some(&ns(
            "transform.scale.x",
        )));
        unsafe {
            scale.setFromValue(Some(&objc2_foundation::NSNumber::new_f64(1.)));
            scale.setToValue(Some(&objc2_foundation::NSNumber::new_f64(0.)));
        }
        scale.setDuration(f64::from(seconds));
        scale.setTimingFunction(Some(
            &objc2_quartz_core::CAMediaTimingFunction::functionWithName(unsafe {
                objc2_quartz_core::kCAMediaTimingFunctionLinear
            }),
        ));
        scale.setRemovedOnCompletion(false);
        scale.setFillMode(unsafe { objc2_quartz_core::kCAFillModeForwards });
        layer.addAnimation_forKey(&scale, Some(&ns("countdown")));
    }

    pub fn hide(&self) {
        if let Some(layer) = self.bar.layer() {
            layer.removeAnimationForKey(&ns("countdown"));
        }
        self.root.setHidden(true);
    }
}
