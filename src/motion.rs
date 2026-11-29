//! Core Animation helpers for the native chrome's motion, and the image color sampling behind
//! its ambient glow. Animations only change how a layer is presented on the way to its model
//! value, so AppKit's own layout never fights them.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{NSAnimationContext, NSBitmapImageRep, NSColor, NSColorSpace, NSView};
use objc2_foundation::{NSData, NSNumber, NSRect, NSValue};
use objc2_quartz_core::{
    CABasicAnimation, CALayer, CAMediaTiming, CAMediaTimingFunction, CASpringAnimation,
    CATransaction, CATransform3DIdentity, CATransition, NSValueCATransform3DAdditions,
    kCAMediaTimingFunctionEaseInEaseOut, kCAMediaTimingFunctionEaseOut, kCATransitionFade,
};
use std::ptr::NonNull;

use crate::ui::ns;
use std::cell::Cell;

thread_local! {
    /// Settings → Reduce motion, or macOS's own Reduce motion: no springs, flights, or pulses.
    static REDUCED: Cell<bool> = const { Cell::new(false) };
}

pub fn set_reduced(reduced: bool) {
    REDUCED.with(|cell| cell.set(reduced));
}

fn reduced() -> bool {
    REDUCED.with(Cell::get)
}

fn layer(view: &NSView) -> Option<Retained<CALayer>> {
    view.setWantsLayer(true);
    view.layer()
}

/// A damped spring of `key` from `from` to its model value, `to`.
fn spring(layer: &CALayer, key: &str, from: f64, to: f64, velocity: f64) {
    let animation = CASpringAnimation::animationWithKeyPath(Some(&ns(key)));
    unsafe {
        animation.setFromValue(Some(&NSNumber::new_f64(from)));
        animation.setToValue(Some(&NSNumber::new_f64(to)));
    }
    animation.setMass(1.);
    animation.setStiffness(260.);
    animation.setDamping(18.);
    animation.setInitialVelocity(velocity);
    animation.setDuration(animation.settlingDuration());
    layer.addAnimation_forKey(&animation, Some(&ns(key)));
}

fn fade(layer: &CALayer, from: f64, to: f64, duration: f64) {
    let animation = CABasicAnimation::animationWithKeyPath(Some(&ns("opacity")));
    unsafe {
        animation.setFromValue(Some(&NSNumber::new_f64(from)));
        animation.setToValue(Some(&NSNumber::new_f64(to)));
    }
    animation.setDuration(duration);
    animation.setTimingFunction(Some(&CAMediaTimingFunction::functionWithName(unsafe {
        kCAMediaTimingFunctionEaseOut
    })));
    layer.addAnimation_forKey(&animation, Some(&ns("fade")));
}

/// Springs a view that just appeared in from `dx`, `dy` points away, fading it in.
pub fn spring_in(view: &NSView, dx: f64, dy: f64) {
    let Some(layer) = layer(view) else {
        return;
    };
    if reduced() {
        fade(&layer, 0., 1., 0.15);
        return;
    }
    if dx != 0. {
        spring(&layer, "transform.translation.x", dx, 0., 0.);
    }
    if dy != 0. {
        spring(&layer, "transform.translation.y", dy, 0., 0.);
    }
    fade(&layer, 0., 1., 0.18);
}

/// Fades a view in.
pub fn fade_in(view: &NSView, duration: f64) {
    if let Some(layer) = layer(view) {
        fade(&layer, 0., 1., duration);
    }
}

/// A short hop, as a count or button does when something lands in it.
pub fn bounce(view: &NSView) {
    if reduced() {
        return;
    }
    if let Some(layer) = layer(view) {
        // Layer-backed views have a bottom-left origin, so up is positive.
        spring(&layer, "transform.translation.y", 7., 0., 0.);
    }
}

/// Crossfades whatever `view` shows next with what it shows now.
pub fn crossfade(view: &NSView, duration: f64) {
    let Some(layer) = layer(view) else {
        return;
    };
    let transition = CATransition::new();
    transition.setType(unsafe { kCATransitionFade });
    transition.setDuration(duration);
    transition.setTimingFunction(Some(&CAMediaTimingFunction::functionWithName(unsafe {
        kCAMediaTimingFunctionEaseInEaseOut
    })));
    layer.addAnimation_forKey(&transition, Some(&ns("crossfade")));
}

/// Runs `changes` (made through views' `animator()` proxies, or layout passes) over `duration`,
/// then `done`. With `overshoot` the motion runs slightly past its end and settles back.
pub fn animate(
    duration: f64,
    overshoot: bool,
    changes: impl Fn() + 'static,
    done: impl Fn() + 'static,
) {
    let changes = RcBlock::new(move |context: NonNull<NSAnimationContext>| {
        let context = unsafe { context.as_ref() };
        context.setDuration(duration);
        context.setAllowsImplicitAnimation(true);
        let curve = if overshoot {
            CAMediaTimingFunction::functionWithControlPoints(0.34, 1.45, 0.64, 1.)
        } else {
            CAMediaTimingFunction::functionWithName(unsafe { kCAMediaTimingFunctionEaseInEaseOut })
        };
        context.setTimingFunction(Some(&curve));
        changes();
    });
    let done = RcBlock::new(done);
    NSAnimationContext::runAnimationGroup_completionHandler(&changes, Some(&done));
}

/// Shrinks `view`, laid out at `from`, onto `to` (both in its superview's coordinates) while it
/// fades, then runs `done`. Animates the layer transform only, so nothing relayouts mid-flight.
pub fn fly(view: &NSView, from: NSRect, to: NSRect, duration: f64, done: impl Fn() + 'static) {
    if reduced() {
        done();
        return;
    }
    view.setFrame(from);
    let Some(layer) = layer(view) else {
        done();
        return;
    };
    let scale = to.size.width / from.size.width.max(1.);
    // The transform pivots on the anchor point; place the scaled origin on `to`'s.
    let anchor = layer.anchorPoint();
    let (ax, ay) = (
        from.origin.x + anchor.x * from.size.width,
        from.origin.y + anchor.y * from.size.height,
    );
    let mut transform = unsafe { CATransform3DIdentity };
    transform.m11 = scale;
    transform.m22 = scale;
    transform.m41 = to.origin.x - ax - scale * (from.origin.x - ax);
    transform.m42 = to.origin.y - ay - scale * (from.origin.y - ay);
    let done = RcBlock::new(done);
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    unsafe { CATransaction::setCompletionBlock(Some(&done)) };
    layer.setTransform(transform);
    layer.setOpacity(0.3);
    let curve = CAMediaTimingFunction::functionWithControlPoints(0.55, 0., 0.75, 0.9);
    let shrink = CABasicAnimation::animationWithKeyPath(Some(&ns("transform")));
    unsafe {
        shrink.setFromValue(Some(&NSValue::valueWithCATransform3D(
            CATransform3DIdentity,
        )));
        shrink.setToValue(Some(&NSValue::valueWithCATransform3D(transform)));
    }
    let dim = CABasicAnimation::animationWithKeyPath(Some(&ns("opacity")));
    unsafe {
        dim.setFromValue(Some(&NSNumber::new_f64(1.)));
        dim.setToValue(Some(&NSNumber::new_f64(0.3)));
    }
    for (animation, key) in [(&shrink, "fly"), (&dim, "flyfade")] {
        animation.setDuration(duration);
        animation.setTimingFunction(Some(&curve));
        layer.addAnimation_forKey(animation, Some(&ns(key)));
    }
    CATransaction::commit();
}

/// Breathes a view's opacity between `low` and 1, forever, until [`stop`].
pub fn breathe(view: &NSView, low: f64) {
    if reduced() {
        return;
    }
    let Some(layer) = layer(view) else {
        return;
    };
    let animation = CABasicAnimation::animationWithKeyPath(Some(&ns("opacity")));
    unsafe {
        animation.setFromValue(Some(&NSNumber::new_f64(1.)));
        animation.setToValue(Some(&NSNumber::new_f64(low)));
    }
    animation.setDuration(1.1);
    animation.setAutoreverses(true);
    animation.setRepeatCount(f32::INFINITY);
    animation.setTimingFunction(Some(&CAMediaTimingFunction::functionWithName(unsafe {
        kCAMediaTimingFunctionEaseInEaseOut
    })));
    layer.addAnimation_forKey(&animation, Some(&ns("breathe")));
}

/// Bobs a view's height between `low` and full, every `period` seconds, until [`stop`].
pub fn pulse_height(view: &NSView, low: f64, period: f64) {
    if reduced() {
        return;
    }
    let Some(layer) = layer(view) else {
        return;
    };
    let animation = CABasicAnimation::animationWithKeyPath(Some(&ns("transform.scale.y")));
    unsafe {
        animation.setFromValue(Some(&NSNumber::new_f64(low)));
        animation.setToValue(Some(&NSNumber::new_f64(1.)));
    }
    animation.setDuration(period / 2.);
    animation.setAutoreverses(true);
    animation.setRepeatCount(f32::INFINITY);
    animation.setTimingFunction(Some(&CAMediaTimingFunction::functionWithName(unsafe {
        kCAMediaTimingFunctionEaseInEaseOut
    })));
    layer.addAnimation_forKey(&animation, Some(&ns("pulse")));
}

/// Ends every animation on a view.
pub fn stop(view: &NSView) {
    if let Some(layer) = view.layer() {
        layer.removeAllAnimations();
    }
}

/// The glow color for an image's encoded bytes (JPEG, PNG, …): see
/// [`crate::core::accent_from_samples`].
pub fn accent_from_image(bytes: &[u8]) -> Option<(f64, f64, f64)> {
    let rep = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(bytes))?;
    let (width, height) = (rep.pixelsWide(), rep.pixelsHigh());
    if width <= 0 || height <= 0 {
        return None;
    }
    let srgb = NSColorSpace::sRGBColorSpace();
    // ponytail: a 12×12 grid of single pixels; enough for a dominant hue, no scaling pass.
    let mut samples = Vec::with_capacity(144);
    for row in 0..12 {
        for column in 0..12 {
            let x = (column * 2 + 1) * width / 24;
            let y = (row * 2 + 1) * height / 24;
            if let Some(color) = rep
                .colorAtX_y(x, y)
                .and_then(|color| color.colorUsingColorSpace(&srgb))
            {
                samples.push((
                    color.redComponent(),
                    color.greenComponent(),
                    color.blueComponent(),
                ));
            }
        }
    }
    crate::core::accent_from_samples(&samples)
}

pub fn color(rgb: (f64, f64, f64), alpha: f64) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(rgb.0, rgb.1, rgb.2, alpha)
}
