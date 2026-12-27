//! Core Animation helpers for the native chrome's motion, and the image color sampling behind
//! its ambient glow. Animations only change how a layer is presented on the way to its model
//! value, so AppKit's own layout never fights them.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{NSAnimationContext, NSBitmapImageRep, NSColor, NSColorSpace, NSView};
use objc2_foundation::{NSData, NSNumber, NSRect, NSValue};
use objc2_quartz_core::{
    CABasicAnimation, CACurrentMediaTime, CALayer, CAMediaTiming, CAMediaTimingFunction,
    CASpringAnimation, CATransaction, CATransform3DIdentity, CATransition,
    NSValueCATransform3DAdditions, kCAFillModeBackwards, kCAFillModeForwards,
    kCAMediaTimingFunctionEaseInEaseOut, kCATransitionFade,
};
use std::ptr::NonNull;

use crate::ui::ns;
use std::cell::Cell;

thread_local! {
    /// Settings → Reduce motion, or macOS's own Reduce motion: no springs, flights, or pulses.
    static REDUCED: Cell<bool> = const { Cell::new(false) };
}

/// Press and hover feedback leads the change of selection.
pub const PRESS: f64 = 0.14;
pub const SELECT: f64 = 0.24;
/// Larger movements, such as revealing the floating toolbar.
pub const SLIDE: f64 = 0.42;

pub fn set_reduced(reduced: bool) {
    REDUCED.with(|cell| cell.set(reduced));
}

pub fn reduced() -> bool {
    REDUCED.with(Cell::get)
}

fn layer(view: &NSView) -> Option<Retained<CALayer>> {
    view.setWantsLayer(true);
    view.layer()
}

/// Natural deceleration curve (ease-out-expo): crisp and decisive without bounce.
fn ease_out_expo() -> Retained<CAMediaTimingFunction> {
    CAMediaTimingFunction::functionWithControlPoints(0.16, 1., 0.3, 1.)
}

/// Slightly gentler deceleration curve (ease-out-quint) for exits and fades.
fn ease_out_quint() -> Retained<CAMediaTimingFunction> {
    CAMediaTimingFunction::functionWithControlPoints(0.22, 1., 0.36, 1.)
}

/// Applies `changes` to layers DooTube added itself. Core Animation glides each changed property
/// from where it is on screen, so a change mid-flight turns around without a jump.
pub fn layers(duration: f64, changes: impl FnOnce()) {
    CATransaction::begin();
    let instant = reduced() || duration == 0.;
    CATransaction::setDisableActions(instant);
    if !instant {
        CATransaction::setAnimationDuration(duration);
        CATransaction::setAnimationTimingFunction(Some(&ease_out_quint()));
    }
    changes();
    CATransaction::commit();
}

/// For our own layers, whose anchor is already at the center.
pub fn scale(layer: &CALayer, x: f64, y: f64) {
    let mut transform = unsafe { CATransform3DIdentity };
    transform.m11 = x;
    transform.m22 = y;
    layer.setTransform(transform);
}

/// A damped spring of `key` from `from` to its model value, `to`.
fn spring(layer: &CALayer, key: &str, from: f64, to: f64, stiffness: f64, damping: f64) {
    let animation = CASpringAnimation::animationWithKeyPath(Some(&ns(key)));
    unsafe {
        animation.setFromValue(Some(&NSNumber::new_f64(from)));
        animation.setToValue(Some(&NSNumber::new_f64(to)));
    }
    animation.setMass(1.);
    animation.setStiffness(stiffness);
    animation.setDamping(damping);
    animation.setInitialVelocity(0.);
    animation.setDuration(animation.settlingDuration().min(0.45));
    layer.addAnimation_forKey(&animation, Some(&ns(key)));
}

fn fade(layer: &CALayer, from: f64, to: f64, duration: f64, delay: f64) {
    let animation = CABasicAnimation::animationWithKeyPath(Some(&ns("opacity")));
    unsafe {
        animation.setFromValue(Some(&NSNumber::new_f64(from)));
        animation.setToValue(Some(&NSNumber::new_f64(to)));
    }
    animation.setDuration(duration);
    animation.setTimingFunction(Some(&ease_out_quint()));
    if delay > 0. {
        animation.setBeginTime(CACurrentMediaTime() + delay);
        animation.setFillMode(unsafe { kCAFillModeBackwards });
    }
    layer.addAnimation_forKey(&animation, Some(&ns("fade")));
}

/// Springs a view that just appeared in from `dx`, `dy` points away, fading it in.
pub fn spring_in(view: &NSView, dx: f64, dy: f64) {
    let Some(layer) = layer(view) else {
        return;
    };
    if reduced() {
        fade(&layer, 0., 1., 0.14, 0.);
        return;
    }
    // Nearly critically damped for crisp, futuristic settle without rubbery wobble.
    if dx != 0. {
        spring(&layer, "transform.translation.x", dx, 0., 380., 32.);
    }
    if dy != 0. {
        spring(&layer, "transform.translation.y", dy, 0., 380., 32.);
    }
    fade(&layer, 0., 1., 0.18, 0.);
}

/// Builds a scale transform pivoted on the layer's visual center without moving AppKit's anchor.
fn centered_scale_transform(layer: &CALayer, scale: f64) -> objc2_quartz_core::CATransform3D {
    let bounds = layer.bounds();
    let anchor = layer.anchorPoint();
    let cx = (0.5 - anchor.x) * bounds.size.width;
    let cy = (0.5 - anchor.y) * bounds.size.height;
    let mut t = unsafe { CATransform3DIdentity };
    t.m11 = scale;
    t.m22 = scale;
    t.m41 = cx * (1. - scale);
    t.m42 = cy * (1. - scale);
    t
}

/// Scales a view subtly up into place (`from` → 1.0) around its center while gliding and fading in.
pub fn scale_in(view: &NSView, from: f64, dx: f64, dy: f64) {
    let Some(layer) = layer(view) else {
        return;
    };
    if reduced() {
        fade(&layer, 0., 1., 0.12, 0.);
        return;
    }
    let start = centered_scale_transform(&layer, from);
    let scale = CABasicAnimation::animationWithKeyPath(Some(&ns("transform")));
    unsafe {
        scale.setFromValue(Some(&NSValue::valueWithCATransform3D(start)));
        scale.setToValue(Some(&NSValue::valueWithCATransform3D(
            CATransform3DIdentity,
        )));
    }
    scale.setDuration(0.24);
    scale.setTimingFunction(Some(&ease_out_expo()));
    layer.addAnimation_forKey(&scale, Some(&ns("scaleIn")));
    if dx != 0. {
        spring(&layer, "transform.translation.x", dx, 0., 400., 33.);
    }
    if dy != 0. {
        spring(&layer, "transform.translation.y", dy, 0., 400., 33.);
    }
    fade(&layer, 0., 1., 0.16, 0.);
}

/// Fades a view in.
pub fn fade_in(view: &NSView, duration: f64) {
    if let Some(layer) = layer(view) {
        let d = if reduced() {
            duration.min(0.1)
        } else {
            duration
        };
        fade(&layer, 0., 1., d, 0.);
    }
}

/// Gently reveals a list of views in sequence (capped delay so lists always stay snappy).
pub fn stagger_in(views: &[Retained<NSView>], dx: f64, dy: f64, step: f64) {
    if reduced() || views.is_empty() {
        return;
    }
    let now = CACurrentMediaTime();
    let max_animated = 8usize;
    for (index, view) in views.iter().take(max_animated).enumerate() {
        let Some(layer) = layer(view) else {
            continue;
        };
        let delay = (index as f64) * step;
        fade(&layer, 0., 1., 0.18, delay);
        for (axis, offset) in [
            ("transform.translation.x", dx),
            ("transform.translation.y", dy),
        ] {
            if offset == 0. {
                continue;
            }
            let move_anim = CABasicAnimation::animationWithKeyPath(Some(&ns(axis)));
            unsafe {
                move_anim.setFromValue(Some(&NSNumber::new_f64(offset)));
                move_anim.setToValue(Some(&NSNumber::new_f64(0.)));
            }
            move_anim.setDuration(0.24);
            move_anim.setTimingFunction(Some(&ease_out_expo()));
            if delay > 0. {
                move_anim.setBeginTime(now + delay);
                move_anim.setFillMode(unsafe { kCAFillModeBackwards });
            }
            layer.addAnimation_forKey(&move_anim, Some(&ns(axis)));
        }
    }
}

/// Slides a view along `dx`, `dy` while fading out, then runs `done` (faster than enter).
pub fn slide_out(view: &NSView, dx: f64, dy: f64, duration: f64, done: impl Fn() + 'static) {
    if reduced() {
        done();
        return;
    }
    let Some(layer) = layer(view) else {
        done();
        return;
    };
    let done = RcBlock::new(done);
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    unsafe { CATransaction::setCompletionBlock(Some(&done)) };
    let curve = ease_out_quint();
    let dim = CABasicAnimation::animationWithKeyPath(Some(&ns("opacity")));
    unsafe {
        dim.setFromValue(Some(&NSNumber::new_f64(view.alphaValue())));
        dim.setToValue(Some(&NSNumber::new_f64(0.)));
    }
    dim.setDuration(duration);
    dim.setTimingFunction(Some(&curve));
    dim.setRemovedOnCompletion(false);
    dim.setFillMode(unsafe { kCAFillModeForwards });
    layer.addAnimation_forKey(&dim, Some(&ns("slideOutFade")));
    for (axis, offset) in [
        ("transform.translation.x", dx),
        ("transform.translation.y", dy),
    ] {
        if offset == 0. {
            continue;
        }
        let slide = CABasicAnimation::animationWithKeyPath(Some(&ns(axis)));
        unsafe {
            slide.setFromValue(Some(&NSNumber::new_f64(0.)));
            slide.setToValue(Some(&NSNumber::new_f64(offset)));
        }
        slide.setDuration(duration);
        slide.setTimingFunction(Some(&curve));
        slide.setRemovedOnCompletion(false);
        slide.setFillMode(unsafe { kCAFillModeForwards });
        layer.addAnimation_forKey(&slide, Some(&ns(axis)));
    }
    CATransaction::commit();
}

/// Clears temporary exit animations left by [`slide_out`] before showing `view` again.
pub fn reset(view: &NSView) {
    if let Some(layer) = view.layer() {
        layer.removeAnimationForKey(&ns("slideOutFade"));
        layer.removeAnimationForKey(&ns("transform.translation.x"));
        layer.removeAnimationForKey(&ns("transform.translation.y"));
        layer.removeAnimationForKey(&ns("scaleOut"));
    }
}

/// A short hop, as a count or button does when something lands in it.
pub fn bounce(view: &NSView) {
    if reduced() {
        return;
    }
    if let Some(layer) = layer(view) {
        // Layer-backed views have a bottom-left origin, so up is positive.
        spring(&layer, "transform.translation.y", 4.5, 0., 420., 26.);
    }
}

/// A crisp tactile scale pop (`0.88` → `1.0`) around the view's center for confirmed actions.
pub fn pop(view: &NSView) {
    if reduced() {
        return;
    }
    let Some(layer) = layer(view) else {
        return;
    };
    let start = centered_scale_transform(&layer, 0.88);
    let anim = CASpringAnimation::animationWithKeyPath(Some(&ns("transform")));
    unsafe {
        anim.setFromValue(Some(&NSValue::valueWithCATransform3D(start)));
        anim.setToValue(Some(&NSValue::valueWithCATransform3D(
            CATransform3DIdentity,
        )));
    }
    anim.setMass(1.);
    anim.setStiffness(440.);
    anim.setDamping(26.);
    anim.setInitialVelocity(0.);
    anim.setDuration(anim.settlingDuration().min(0.35));
    layer.addAnimation_forKey(&anim, Some(&ns("pop")));
}

/// Pull the glyph and its highlight toward the entry point, without shifting hit testing.
pub fn magnetic_entry(view: &NSView, point: objc2_foundation::NSPoint) {
    if reduced() {
        return;
    }
    let Some(layer) = view.layer() else { return };
    let bounds = view.bounds().size;
    let mut offset = unsafe { CATransform3DIdentity };
    offset.m41 = (point.x - bounds.width / 2.) * 0.12;
    offset.m42 = (point.y - bounds.height / 2.) * 0.12;
    let anim = CABasicAnimation::animationWithKeyPath(Some(&ns("sublayerTransform")));
    unsafe {
        anim.setFromValue(Some(&NSValue::valueWithCATransform3D(offset)));
    }
    anim.setDuration(0.2);
    anim.setTimingFunction(Some(&ease_out_quint()));
    layer.addAnimation_forKey(&anim, Some(&ns("entry")));
}

pub fn shrink_notice(view: &NSView) {
    if reduced() {
        return;
    }
    let Some(layer) = view.layer() else { return };
    let anim = CABasicAnimation::animationWithKeyPath(Some(&ns("transform")));
    let end = centered_scale_transform(&layer, 0.9);
    unsafe {
        anim.setToValue(Some(&NSValue::valueWithCATransform3D(end)));
    }
    anim.setDuration(0.15);
    anim.setTimingFunction(Some(&ease_out_quint()));
    layer.addAnimation_forKey(&anim, Some(&ns("scaleIn")));
}

/// Sinks a button while it is held down, and lets it rise when released.
pub fn press(view: &NSView, down: bool) {
    let Some(layer) = layer(view) else {
        return;
    };
    let key = ns("press");
    if reduced() {
        layer.removeAnimationForKey(&key);
        return;
    }
    let (rest, held) = unsafe {
        (
            NSValue::valueWithCATransform3D(CATransform3DIdentity),
            NSValue::valueWithCATransform3D(centered_scale_transform(&layer, 0.92)),
        )
    };
    // Always rises from fully held, so even the quickest tap is seen.
    let (from, to) = if down { (rest, held) } else { (held, rest) };
    let anim = CABasicAnimation::animationWithKeyPath(Some(&ns("transform")));
    unsafe {
        anim.setFromValue(Some(&from));
        anim.setToValue(Some(&to));
    }
    anim.setDuration(if down { 0.09 } else { PRESS });
    anim.setTimingFunction(Some(&ease_out_expo()));
    if down {
        anim.setRemovedOnCompletion(false);
        anim.setFillMode(unsafe { kCAFillModeForwards });
    }
    layer.addAnimation_forKey(&anim, Some(&key));
}

/// Smoothly fades background fill changes on a view's backing layer.
pub fn fill_transition(view: &NSView, duration: f64) {
    if reduced() {
        return;
    }
    let Some(layer) = layer(view) else {
        return;
    };
    let transition = CATransition::new();
    transition.setType(unsafe { kCATransitionFade });
    transition.setDuration(duration);
    transition.setTimingFunction(Some(&ease_out_expo()));
    layer.addAnimation_forKey(&transition, Some(&ns("fillFade")));
}

/// Smoothly animates a view's horizontal shift + opacity (e.g. hover row actions).
pub fn reveal_action(view: &NSView, shown: bool) {
    let Some(layer) = layer(view) else {
        view.setAlphaValue(if shown { 1. } else { 0. });
        return;
    };
    if reduced() {
        view.setAlphaValue(if shown { 1. } else { 0. });
        return;
    }
    let current = view.alphaValue();
    let target = if shown { 1. } else { 0. };
    let duration = if shown { 0.18 } else { 0.13 };
    let offset_from = if shown { 8. } else { 0. };
    let offset_to = if shown { 0. } else { 6. };
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    view.setAlphaValue(target);
    let fade_anim = CABasicAnimation::animationWithKeyPath(Some(&ns("opacity")));
    unsafe {
        fade_anim.setFromValue(Some(&NSNumber::new_f64(current)));
        fade_anim.setToValue(Some(&NSNumber::new_f64(target)));
    }
    fade_anim.setDuration(duration);
    fade_anim.setTimingFunction(Some(&ease_out_expo()));
    layer.addAnimation_forKey(&fade_anim, Some(&ns("actionFade")));
    let shift = CABasicAnimation::animationWithKeyPath(Some(&ns("transform.translation.x")));
    unsafe {
        shift.setFromValue(Some(&NSNumber::new_f64(offset_from)));
        shift.setToValue(Some(&NSNumber::new_f64(offset_to)));
    }
    shift.setDuration(duration);
    shift.setTimingFunction(Some(&ease_out_expo()));
    layer.addAnimation_forKey(&shift, Some(&ns("actionShift")));
    CATransaction::commit();
}

/// Smoothly transitions an `NSBox` border color on its backing layer.
pub fn border_transition(view: &NSView, color: &NSColor, duration: f64) {
    let Some(layer) = layer(view) else {
        return;
    };
    if reduced() {
        layer.setBorderColor(Some(&color.CGColor()));
        return;
    }
    let transition = CATransition::new();
    transition.setType(unsafe { kCATransitionFade });
    transition.setDuration(duration);
    transition.setTimingFunction(Some(&ease_out_expo()));
    layer.addAnimation_forKey(&transition, Some(&ns("borderFade")));
    layer.setBorderColor(Some(&color.CGColor()));
}

/// Crossfades whatever `view` shows next with what it shows now.
pub fn crossfade(view: &NSView, duration: f64) {
    if reduced() {
        return;
    }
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
/// then `done`. Uses smooth ease-out-expo (or instant completion when Reduce Motion is enabled).
pub fn animate(
    duration: f64,
    _overshoot: bool,
    changes: impl Fn() + 'static,
    done: impl Fn() + 'static,
) {
    if reduced() {
        changes();
        done();
        return;
    }
    let changes = RcBlock::new(move |context: NonNull<NSAnimationContext>| {
        let context = unsafe { context.as_ref() };
        context.setDuration(duration);
        context.setAllowsImplicitAnimation(true);
        context.setTimingFunction(Some(&ease_out_expo()));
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
