//! The chrome reacting to what plays: the ambient accent, the save flight, and haptics.

use super::*;
use objc2_app_kit::{
    NSHapticFeedbackManager, NSHapticFeedbackPattern, NSHapticFeedbackPerformanceTime,
    NSHapticFeedbackPerformer,
};

/// CSS custom properties are inherited by DooTube's tools, including their shadow roots.
/// Updating the accent must not reinstall scripts or reset the page's playback state.
pub(crate) fn tint_page_tools(web: &WKWebView) {
    let (r, g, b) = cinema_bar::accent();
    let [r, g, b] = [r, g, b].map(|c| (c * 255.).round() as u8);
    run_js(
        web,
        &format!(
            "if (location.origin === 'https://www.youtube.com') document.documentElement.style.setProperty('--dootube-accent', '{r} {g} {b}')"
        ),
    );
}

impl AppDelegate {
    /// The image the accent comes from: the open video's thumbnail in YouTube, otherwise Music's
    /// artwork while it has a track. `None` keeps the default cyan.
    fn accent_source(&self) -> Option<String> {
        let ivars = self.ivars();
        let video = (ivars.mode.get() == Mode::YouTube)
            .then(|| self.current_video_url())
            .flatten()
            .and_then(|url| core::video_thumbnail(&url));
        let track = ivars.track.borrow();
        video.or_else(|| {
            (!track.title.is_empty())
                .then(|| track.artwork_url())
                .flatten()
        })
    }

    /// Retints the chrome for what is on screen, downloading the source image the first time.
    pub(crate) fn update_accent(&self) {
        if let Some(color) = settings::accent_preset() {
            self.ivars().accent_source.borrow_mut().take();
            self.apply_accent(color);
            return;
        }
        let source = self.accent_source();
        *self.ivars().accent_source.borrow_mut() = source.clone();
        let Some(url) = source else {
            self.apply_accent(cinema_bar::BRAND_CYAN);
            return;
        };
        let cached = self.ivars().accents.borrow().get(&url).copied();
        match cached {
            Some(accent) => self.apply_accent(accent.unwrap_or(cinema_bar::BRAND_CYAN)),
            // ponytail: a repeat request may start before the first returns; both are tiny.
            None => load_image(url, AppDelegate::on_accent_image),
        }
    }

    /// Keeps the accent for a downloaded image, and shows it if that image is still the source.
    pub(crate) fn on_accent_image(&self, url: &str, bytes: Vec<u8>) {
        let accent = motion::accent_from_image(&bytes);
        self.ivars()
            .accents
            .borrow_mut()
            .insert(url.to_owned(), accent);
        if self.ivars().accent_source.borrow().as_deref() == Some(url) {
            self.apply_accent(accent.unwrap_or(cinema_bar::BRAND_CYAN));
        }
    }

    fn apply_accent(&self, rgb: Rgb) {
        let ivars = self.ivars();
        let changed = cinema_bar::accent() != rgb;
        if changed && let Some(bar) = ivars.bar.get() {
            bar.set_accent(rgb);
            if let Some(preview) = ivars.appearance_preview.get() {
                preview.update();
            }
            bar.set_saved(self.save_state_for_current());
            if let Some(pane) = self.pane(Mode::YouTube)
                && pane.loaded.get()
            {
                tint_page_tools(&pane.web);
            }
            if self.bookmarks_visible() {
                self.refresh_bookmarks_panel();
            }
            if self.lyrics_visible() {
                self.refresh_lyrics_panel();
            }
            if ivars
                .queue_panel
                .get()
                .is_some_and(|panel| !panel.isHidden())
            {
                self.reload_sidebar();
            }
        }
        self.tint_frame();
        ui::tint_floating();
        let border = motion::color(rgb, 0.38);
        if let Some(panel) = ivars.queue_panel.get() {
            motion::border_transition(panel, &border, 0.38);
            panel.setBorderColor(&border);
        }
        if let Some(panel) = ivars.bookmarks_panel.get() {
            motion::border_transition(&panel.drawer, &border, 0.38);
            panel.drawer.setBorderColor(&border);
        }
        if let Some(panel) = ivars.lyrics_panel.get() {
            motion::border_transition(&panel.drawer, &border, 0.38);
            panel.drawer.setBorderColor(&border);
        }
        self.tint_mini_player(rgb);
        if changed {
            for (_, control) in ivars.settings_controls.borrow().iter() {
                ui::sync_toggle_accent(control);
            }
        }
    }

    /// Washes the frame around the page with the accent, strongest behind the traffic lights.
    pub(crate) fn tint_frame(&self) {
        if let Some(backdrop) = self.ivars().backdrop.get() {
            let colors = [0.26, 0.07].map(|alpha| cinema_bar::accent_alpha(alpha).CGColor());
            let colors: Vec<&AnyObject> = colors.iter().map(|color| (**color).as_ref()).collect();
            motion::layers(motion::SLIDE, || unsafe {
                backdrop.setColors(Some(&NSArray::from_slice(&colors)));
            });
        }
    }

    /// Shows the section's page with a short crossfade from the other one.
    pub(crate) fn crossfade_panes(&self) {
        if let Some(container) = self.ivars().container.get() {
            motion::crossfade(container, 0.22);
        }
    }

    /// The page shrinks into the Up Next button, which hops as it lands.
    pub(crate) fn fly_to_queue(&self) {
        let ivars = self.ivars();
        let (Some(pane), Some(container), Some(bar), Some(content)) = (
            self.active(),
            ivars.container.get(),
            ivars.bar.get(),
            ivars.window.get().and_then(|window| window.contentView()),
        ) else {
            return;
        };
        // A hidden bar comes down to catch the video.
        self.peek_toolbar(1.4);
        let start = container.convertRect_toView(container.bounds(), Some(&content));
        let button = bar
            .queue
            .convertRect_toView(bar.queue.bounds(), Some(&content));
        // Lands as a small card of the page's own shape, centered on the button.
        let width = 44.;
        let height = width * start.size.height / start.size.width.max(1.);
        let end = NSRect::new(
            NSPoint::new(
                button.origin.x + (button.size.width - width) / 2.,
                button.origin.y + (button.size.height - height) / 2.,
            ),
            NSSize::new(width, height),
        );
        let this = self.retain();
        let bounds = pane.web.bounds();
        self.snapshot(&pane.web, bounds, 480., move |image| {
            let Some(bar) = this.ivars().bar.get() else {
                return;
            };
            let Some(image) = image else {
                bar.land();
                return;
            };
            let view = NSImageView::new(this.mtm());
            view.setImage(Some(image));
            view.setImageScaling(NSImageScaling::ScaleAxesIndependently);
            view.setWantsLayer(true);
            if let Some(layer) = view.layer() {
                layer.setCornerRadius(16.);
                layer.setMasksToBounds(true);
            }
            content.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Above, None);
            let landed = this.clone();
            let flying = view.clone();
            motion::fly(&view, start, end, 0.5, move || {
                flying.removeFromSuperview();
                if let Some(bar) = landed.ivars().bar.get() {
                    bar.land();
                }
            });
        });
    }

    /// A light tap on a Force Touch trackpad.
    pub(crate) fn haptic(&self, pattern: NSHapticFeedbackPattern) {
        NSHapticFeedbackManager::defaultPerformer()
            .performFeedbackPattern_performanceTime(pattern, NSHapticFeedbackPerformanceTime::Now);
    }

    /// While an Up Next row is dragged, each new gap it would drop into taps once.
    pub(crate) fn haptic_for_drop_row(&self, row: NSInteger) {
        if self.ivars().drop_row.replace(row) != row {
            self.haptic(NSHapticFeedbackPattern::Alignment);
        }
    }
}
