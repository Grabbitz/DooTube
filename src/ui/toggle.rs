//! Animated sliding two-state AppKit toggle switch.
use objc2::{
    DefinedClass, MainThreadOnly,
    rc::Retained,
    runtime::{AnyObject, Sel},
};
use objc2_app_kit::{
    NSAccessibility, NSBezierPath, NSButton, NSColor, NSControl, NSControlStateValueOff,
    NSControlStateValueOn, NSResponder, NSView,
};
use objc2_foundation::{MainThreadMarker, NSObject, NSPoint, NSRect, NSSize};
use objc2_quartz_core::{CALayer, CAShapeLayer, kCALineCapRound, kCALineJoinRound};
use std::cell::Cell;

use super::{activate, add_hover_tracking, ns};
use crate::motion;

pub const TOGGLE_WIDTH: f64 = 44.;
const TOGGLE_HEIGHT: f64 = 24.;
const TOGGLE_PAD: f64 = 3.;
const TOGGLE_KNOB: f64 = TOGGLE_HEIGHT - TOGGLE_PAD * 2.;
/// The knob reaches toward its destination while held, keeping the outside edge fixed.
const TOGGLE_STRETCH: f64 = 4.;

pub(crate) struct ToggleLayers {
    track: Retained<CALayer>,
    fill: Retained<CALayer>,
    knob: Retained<CALayer>,
    /// The dash gives way to a drawn check, independent of accent color.
    dash: Retained<CALayer>,
    tick: Retained<CAShapeLayer>,
    hovered: Cell<bool>,
    pressed: Cell<bool>,
}

objc2::define_class!(
    /// An AppKit switch with a sliding, two-state thumb.
    #[unsafe(super(NSButton, NSControl, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ToggleLayers]
    pub(crate) struct ToggleSwitch;

    impl ToggleSwitch {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            // Drawn exclusively with Core Animation sublayers.
        }

        #[unsafe(method(setState:))]
        fn set_state(&self, state: objc2_foundation::NSInteger) {
            let _: () = unsafe { objc2::msg_send![super(self), setState: state] };
            self.sync_visuals(motion::SELECT);
        }

        // A click, Space, or performClick: flips the cell without calling `setState:`; this is the
        // first call that sees the new state.
        #[unsafe(method(sendAction:to:))]
        fn send_action(&self, action: Option<Sel>, target: Option<&AnyObject>) -> bool {
            self.ivars().pressed.set(false);
            self.sync_visuals(motion::SELECT);
            unsafe { objc2::msg_send![super(self), sendAction: action, to: target] }
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &objc2_app_kit::NSEvent) {
            self.ivars().hovered.set(true);
            self.sync_visuals(motion::PRESS);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &objc2_app_kit::NSEvent) {
            self.ivars().hovered.set(false);
            self.sync_visuals(motion::PRESS);
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &objc2_app_kit::NSEvent) {
            self.ivars().pressed.set(self.isEnabled());
            self.sync_visuals(motion::PRESS);
            let _: () = unsafe { objc2::msg_send![super(self), mouseDown: event] };
            // Still set when the pointer was let go outside, which sends no action.
            if self.ivars().pressed.replace(false) {
                self.sync_visuals(motion::PRESS);
            }
        }

        #[unsafe(method(intrinsicContentSize))]
        fn intrinsic_content_size(&self) -> NSSize {
            NSSize::new(TOGGLE_WIDTH, TOGGLE_HEIGHT)
        }
    }
);

impl ToggleSwitch {
    pub fn new(
        mtm: MainThreadMarker,
        title: &str,
        on: bool,
        target: Option<&AnyObject>,
        action: Option<Sel>,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ToggleLayers {
            track: CALayer::new(),
            fill: CALayer::new(),
            knob: CALayer::new(),
            dash: CALayer::new(),
            tick: CAShapeLayer::new(),
            hovered: Cell::new(false),
            pressed: Cell::new(false),
        });
        let frame = NSRect::new(
            NSPoint::new(0., 0.),
            NSSize::new(TOGGLE_WIDTH, TOGGLE_HEIGHT),
        );
        let switch: Retained<Self> = unsafe { objc2::msg_send![super(this), initWithFrame: frame] };
        switch.setButtonType(objc2_app_kit::NSButtonType::Switch);
        switch.setBordered(false);
        switch.setTitle(&ns(""));
        switch.setAccessibilityLabel(Some(&ns(title)));
        switch.setToolTip(Some(&ns(title)));
        unsafe {
            switch.setTarget(target);
            switch.setAction(action);
        }
        switch.setTranslatesAutoresizingMaskIntoConstraints(false);
        switch.setWantsLayer(true);

        let ToggleLayers {
            track,
            fill,
            knob,
            dash,
            tick,
            ..
        } = switch.ivars();
        track.setFrame(frame);
        track.setCornerRadius(TOGGLE_HEIGHT / 2.);
        track.setBorderWidth(1.);
        // Slide a fixed-size fill behind the thumb; the track clips both ends.
        track.setMasksToBounds(true);
        fill.setBounds(frame);
        fill.setCornerRadius(TOGGLE_HEIGHT / 2.);
        track.addSublayer(fill);
        let circle = NSRect::new(NSPoint::ZERO, NSSize::new(TOGGLE_KNOB, TOGGLE_KNOB));
        let center = NSPoint::new(TOGGLE_KNOB / 2., TOGGLE_KNOB / 2.);
        knob.setBounds(circle);
        knob.setCornerRadius(TOGGLE_KNOB / 2.);
        knob.setShadowPath(Some(
            &NSBezierPath::bezierPathWithOvalInRect(circle).CGPath(),
        ));
        knob.setShadowOpacity(0.22);
        knob.setShadowRadius(1.5);
        knob.setShadowOffset(NSSize::new(0., 1.));
        dash.setBounds(NSRect::new(NSPoint::ZERO, NSSize::new(7., 2.)));
        dash.setPosition(center);
        dash.setCornerRadius(1.);
        dash.setBackgroundColor(Some(&crate::cinema_bar::raised_color().CGColor()));
        knob.addSublayer(dash);
        let path = NSBezierPath::new();
        path.moveToPoint(NSPoint::new(5.2, 9.4));
        path.lineToPoint(NSPoint::new(7.9, 12.1));
        path.lineToPoint(NSPoint::new(12.9, 6.4));
        tick.setPath(Some(&path.CGPath()));
        tick.setBounds(circle);
        tick.setPosition(center);
        tick.setFillColor(None);
        tick.setLineWidth(2.);
        tick.setLineCap(unsafe { kCALineCapRound });
        tick.setLineJoin(unsafe { kCALineJoinRound });
        knob.addSublayer(tick);
        if let Some(root) = switch.layer() {
            root.setMasksToBounds(false);
            root.addSublayer(track);
            root.addSublayer(knob);
        }

        add_hover_tracking(&switch, &switch);
        activate(&[
            switch.widthAnchor().constraintEqualToConstant(TOGGLE_WIDTH),
            switch
                .heightAnchor()
                .constraintEqualToConstant(TOGGLE_HEIGHT),
        ]);
        switch.setState(if on {
            NSControlStateValueOn
        } else {
            NSControlStateValueOff
        });
        switch
    }

    fn sync_visuals(&self, duration: f64) {
        let ToggleLayers {
            track,
            fill,
            knob,
            dash,
            tick,
            hovered,
            pressed,
        } = self.ivars();
        let on = self.state() == NSControlStateValueOn;
        let accent = crate::cinema_bar::accent_alpha(1.);
        let hot = hovered.get() || pressed.get();
        let edge = if hot {
            accent.colorWithAlphaComponent(0.85)
        } else {
            NSColor::labelColor().colorWithAlphaComponent(0.12)
        };
        let rail = NSColor::labelColor().colorWithAlphaComponent(if hot { 0.34 } else { 0.22 });
        let thumb = if on {
            crate::cinema_bar::background_color()
        } else {
            NSColor::whiteColor()
        };
        let stretch = if pressed.get() && !motion::reduced() {
            TOGGLE_STRETCH
        } else {
            0.
        };
        let inset = (TOGGLE_HEIGHT + stretch) / 2.;
        let x = if on { TOGGLE_WIDTH - inset } else { inset };
        let duration = if self.window().is_some() {
            duration
        } else {
            0.
        };
        motion::layers(duration, || {
            track.setBackgroundColor(Some(&rail.CGColor()));
            track.setBorderColor(Some(&edge.CGColor()));
            fill.setBackgroundColor(Some(&accent.CGColor()));
            let fill_x = if on {
                TOGGLE_WIDTH / 2.
            } else {
                -TOGGLE_WIDTH / 2.
            };
            fill.setPosition(NSPoint::new(fill_x, TOGGLE_HEIGHT / 2.));
            knob.setBackgroundColor(Some(&thumb.CGColor()));
            knob.setPosition(NSPoint::new(x, TOGGLE_HEIGHT / 2.));
            motion::scale(knob, 1. + stretch / TOGGLE_KNOB, 1.);
            dash.setOpacity(if on { 0. } else { 0.65 });
            tick.setStrokeColor(Some(&accent.CGColor()));
            tick.setStrokeEnd(if on { 1. } else { 0. });
        });
    }

    pub(crate) fn finish_motion(&self) {
        let layers = self.ivars();
        for layer in [&layers.track, &layers.fill, &layers.knob, &layers.dash] {
            layer.removeAllAnimations();
        }
        layers.tick.removeAllAnimations();
    }
}

/// Refreshes the accent tint of `control` when it is a [`ToggleSwitch`].
pub fn sync_toggle_accent(control: &NSControl) {
    if let Some(switch) = control.downcast_ref::<ToggleSwitch>() {
        switch.sync_visuals(motion::SELECT);
    }
}
