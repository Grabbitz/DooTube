//! Shared floating side-drawer shell (scrim, glass panel, header, close button, and transitions).
use objc2::{
    rc::Retained,
    runtime::{AnyObject, Sel},
};
use objc2_app_kit::{
    NSAnimatablePropertyContainer, NSBox, NSBoxType, NSButton, NSColor, NSEventModifierFlags,
    NSLineBreakMode, NSTextField, NSTitlePosition, NSView,
};
use objc2_foundation::{MainThreadMarker, ns_string};
use std::cell::Cell;

use super::{activate, floating, ns, pin_edges, symbol};
use crate::{motion, typography};

pub struct DrawerConfig<'a> {
    pub width: f64,
    pub title: &'a str,
    pub title_size: f64,
    pub title_inset: f64,
    pub close_tooltip: &'a str,
    pub close_size: f64,
    pub close_action: Sel,
    pub constrain_title_trailing: bool,
}

pub struct DrawerShell {
    pub scrim: Retained<NSBox>,
    pub drawer: Retained<NSBox>,
    pub title: Retained<NSTextField>,
    pub close: Retained<NSButton>,
    pub open: Cell<bool>,
}

impl DrawerShell {
    pub fn new(
        mtm: MainThreadMarker,
        content: &NSView,
        container: &NSView,
        target: &AnyObject,
        config: DrawerConfig<'_>,
    ) -> Self {
        let scrim = NSBox::new(mtm);
        scrim.setBoxType(NSBoxType::Custom);
        scrim.setTitlePosition(NSTitlePosition::NoTitle);
        scrim.setBorderWidth(0.);
        scrim.setFillColor(&NSColor::colorWithWhite_alpha(0., 0.5));
        scrim.setCornerRadius(crate::window::PAGE_RADIUS);
        scrim.setTranslatesAutoresizingMaskIntoConstraints(false);
        let dismiss = NSButton::new(mtm);
        dismiss.setTitle(ns_string!(""));
        dismiss.setBordered(false);
        unsafe {
            dismiss.setTarget(Some(target));
            dismiss.setAction(Some(config.close_action));
        }
        scrim.addSubview(&dismiss);
        content.addSubview(&scrim);

        let drawer = floating(mtm, 18.);
        let title = NSTextField::labelWithString(&ns(config.title), mtm);
        title.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        typography::set(&title, config.title_size, typography::Style::Semibold);
        title.setTranslatesAutoresizingMaskIntoConstraints(false);

        let close = NSButton::new(mtm);
        close.setTitle(ns_string!(""));
        close.setImage(symbol("xmark", config.close_tooltip).as_deref());
        close.setBordered(false);
        close.setToolTip(Some(&ns(config.close_tooltip)));
        close.setKeyEquivalent(&ns("\u{1b}"));
        close.setKeyEquivalentModifierMask(NSEventModifierFlags::empty());
        close.setTranslatesAutoresizingMaskIntoConstraints(false);
        unsafe {
            close.setTarget(Some(target));
            close.setAction(Some(config.close_action));
        }

        drawer.addSubview(&title);
        drawer.addSubview(&close);
        content.addSubview(&drawer);

        pin_edges(&scrim, container);
        pin_edges(&dismiss, &scrim);
        let mut constraints = vec![
            drawer
                .topAnchor()
                .constraintEqualToAnchor_constant(&container.topAnchor(), 4.),
            drawer
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&container.trailingAnchor(), -10.),
            drawer
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&container.bottomAnchor(), -10.),
            drawer.widthAnchor().constraintEqualToConstant(config.width),
            title
                .topAnchor()
                .constraintEqualToAnchor_constant(&drawer.topAnchor(), config.title_inset),
            title
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&drawer.leadingAnchor(), config.title_inset),
            close
                .centerYAnchor()
                .constraintEqualToAnchor(&title.centerYAnchor()),
            close
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&drawer.trailingAnchor(), -8.),
            close
                .widthAnchor()
                .constraintEqualToConstant(config.close_size),
            close
                .heightAnchor()
                .constraintEqualToConstant(config.close_size),
        ];
        if config.constrain_title_trailing {
            constraints.push(
                title
                    .trailingAnchor()
                    .constraintLessThanOrEqualToAnchor_constant(&close.leadingAnchor(), -4.),
            );
        }
        activate(&constraints);

        drawer.setHidden(true);
        scrim.setHidden(true);

        Self {
            scrim,
            drawer,
            title,
            close,
            open: Cell::new(false),
        }
    }

    pub fn animate_open(&self, slide_dx: f64) {
        for view in [self.scrim.as_ref() as &NSView, self.drawer.as_ref()] {
            motion::reset(view);
            view.setAlphaValue(1.);
            view.setHidden(false);
        }
        motion::fade_in(&self.scrim, 0.18);
        motion::spring_in(&self.drawer, slide_dx, 0.);
    }

    pub fn animate_close(&self, slide_dx: f64, still_open: impl Fn() -> bool + 'static) {
        let scrim = self.scrim.clone();
        let drawer = self.drawer.clone();
        let fading_scrim = scrim.clone();
        let done_drawer = drawer.clone();
        motion::slide_out(drawer.as_ref(), slide_dx, 0., 0.14, move || {
            if !still_open() {
                scrim.setHidden(true);
                done_drawer.setHidden(true);
            }
            motion::reset(done_drawer.as_ref());
            scrim.setAlphaValue(1.);
            done_drawer.setAlphaValue(1.);
        });
        motion::animate(
            0.14,
            false,
            move || {
                fading_scrim.animator().setAlphaValue(0.);
            },
            || {},
        );
    }

    pub fn tint_border(&self, border: &NSColor) {
        motion::border_transition(&self.drawer, border, 0.38);
        self.drawer.setBorderColor(border);
    }
}
