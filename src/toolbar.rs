//! Hiding the toolbar: the page fills the window, and the bar floats down over it when the
//! pointer touches the window's top edge.

use super::*;
use objc2_app_kit::{NSAnimatablePropertyContainer, NSWindowButton};

/// Page margin inside the window, and the height of the edge that calls a hidden bar.
pub(crate) const FRAME: f64 = 8.;

impl AppDelegate {
    pub(crate) fn toggle_toolbar(&self) {
        let hidden = !settings::flag(settings::TOOLBAR_HIDDEN);
        settings::set_flag(settings::TOOLBAR_HIDDEN, hidden);
        self.apply_toolbar_hidden();
        self.refresh_settings();
    }

    /// Follows Settings → Appearance → Hide the toolbar.
    pub(crate) fn apply_toolbar_hidden(&self) {
        self.ivars().toolbar_peeking.set(false);
        self.place_toolbar();
    }

    /// The bar is out of sight: hidden, and not called from the edge.
    pub(crate) fn toolbar_tucked(&self) -> bool {
        settings::flag(settings::TOOLBAR_HIDDEN) && !self.ivars().toolbar_peeking.get()
    }

    /// Floats a hidden bar over the page for at least `seconds`, then until nothing holds it.
    pub(crate) fn peek_toolbar(&self, seconds: f64) {
        if !settings::flag(settings::TOOLBAR_HIDDEN) {
            return;
        }
        if !self.ivars().toolbar_peeking.replace(true) {
            self.place_toolbar();
        }
        self.schedule_tuck(seconds);
    }

    /// The pointer reached the window's top edge. An open drawer keeps its place there.
    pub(crate) fn toolbar_edge_entered(&self) {
        if self.toolbar_tucked()
            && !self.ivars().queue_open.get()
            && !self.bookmarks_visible()
            && !self.lyrics_visible()
        {
            self.peek_toolbar(0.3);
        }
    }

    fn schedule_tuck(&self, seconds: f64) {
        unsafe {
            let _: () = msg_send![<NSObject as ClassType>::class(),
                cancelPreviousPerformRequestsWithTarget: self,
                selector: sel!(tuckToolbar:), object: Option::<&AnyObject>::None];
            let _: () = msg_send![self, performSelector: sel!(tuckToolbar:),
                withObject: Option::<&AnyObject>::None, afterDelay: seconds];
        }
    }

    /// Puts a peeking bar away once the pointer has left it and the search field is not in use.
    pub(crate) fn tuck_toolbar(&self) {
        let ivars = self.ivars();
        let (Some(window), Some(bar)) = (ivars.window.get(), ivars.bar.get()) else {
            return;
        };
        if !ivars.toolbar_peeking.get() {
            return;
        }
        let pointer = bar
            .root
            .convertPoint_fromView(window.mouseLocationOutsideOfEventStream(), None);
        let pointed =
            NSEvent::pressedMouseButtons() != 0 || ui::contains(bar.root.bounds(), pointer);
        if pointed || bar.search.currentEditor().is_some() {
            self.schedule_tuck(0.25);
        } else {
            ivars.toolbar_peeking.set(false);
            self.place_toolbar();
        }
    }

    fn place_toolbar(&self) {
        let ivars = self.ivars();
        let (Some(window), Some(bar), Some([bar_top, page_top])) = (
            ivars.window.get(),
            ivars.bar.get(),
            ivars.toolbar_tops.get(),
        ) else {
            return;
        };
        let tucked = self.toolbar_tucked();
        let hidden = settings::flag(settings::TOOLBAR_HIDDEN);
        let lights: Vec<_> = [
            NSWindowButton::CloseButton,
            NSWindowButton::MiniaturizeButton,
            NSWindowButton::ZoomButton,
        ]
        .into_iter()
        .filter_map(|kind| window.standardWindowButton(kind))
        .collect();
        bar.set_floating(hidden);
        if let Some(grip) = ivars.toolbar_grip.get() {
            grip.setHidden(!tucked);
        }
        if !tucked {
            bar.root.setHidden(false);
            for light in &lights {
                light.setHidden(false);
            }
        }
        bar_top.setConstant(if tucked { -cinema_bar::HEIGHT } else { 0. });
        page_top.setConstant(if hidden { FRAME } else { cinema_bar::HEIGHT });
        let content = window.contentView();
        let fading = lights.clone();
        let this = self.retain();
        motion::animate(
            if tucked { 0.18 } else { 0.26 },
            false,
            move || {
                if let Some(content) = &content {
                    content.layoutSubtreeIfNeeded();
                }
                for light in &fading {
                    light.animator().setAlphaValue(if tucked { 0. } else { 1. });
                }
            },
            move || {
                // Out of reach of the keyboard and VoiceOver too, unless it was called back.
                if this.toolbar_tucked() {
                    if let Some(bar) = this.ivars().bar.get() {
                        bar.root.setHidden(true);
                    }
                    for light in &lights {
                        light.setHidden(true);
                    }
                }
            },
        );
    }
}
