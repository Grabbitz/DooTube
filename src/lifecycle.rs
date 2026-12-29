//! Lifecycle.

use super::*;

/// Seconds for the video zoom into and out of fullscreen.
const STAGE_ZOOM_SECONDS: f64 = 0.32;

define_class!(
    /// Borderless screen-sized window that shows only the video during page fullscreen.
    #[unsafe(super(QuietWindow, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct StageWindow;

    impl StageWindow {
        // Borderless windows refuse key status by default, which would drop Escape and player keys.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }
        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            true
        }
    }
);

/// The video fullscreen stage: its window, the black backdrop that fades in behind the video, and
/// a snapshot that stands in for the page in the main window while the web view is on stage.
pub(crate) struct Stage {
    window: Retained<StageWindow>,
    backdrop: Retained<NSBox>,
    /// Layer-backed parent of the web view; the zoom animates only its layer transform, so
    /// WebKit never relayouts mid-animation.
    host: Retained<NSView>,
    snapshot: Retained<NSImageView>,
    /// The video's frame as the zoom-out ended, laid over `snapshot` at the player's spot so the
    /// page doesn't flash back to the frame from when full screen began.
    frame: Retained<NSImageView>,
}

impl Stage {
    /// Transform that shrinks the full-size stage so its video sits exactly over `target`,
    /// the player's rect on the page (both in stage coordinates).
    fn zoom_transform(&self, target: NSRect) -> CATransform3D {
        let size = self.host.bounds().size;
        let Some(layer) = self.host.layer() else {
            return unsafe { CATransform3DIdentity };
        };
        // The fullscreen video is letterboxed or pillarboxed to the player's aspect ratio.
        let aspect = target.size.width / target.size.height.max(1.);
        let video_width = if size.width / size.height.max(1.) > aspect {
            size.height * aspect
        } else {
            size.width
        };
        let scale = target.size.width / video_width.max(1.);
        let anchor = layer.anchorPoint();
        let (ax, ay) = (anchor.x * size.width, anchor.y * size.height);
        let mut transform = unsafe { CATransform3DIdentity };
        transform.m11 = scale;
        transform.m22 = scale;
        transform.m41 =
            target.origin.x + target.size.width / 2. - ax - scale * (size.width / 2. - ax);
        transform.m42 =
            target.origin.y + target.size.height / 2. - ay - scale * (size.height / 2. - ay);
        transform
    }

    /// Zooms the video in (to full screen) or out (to `start`, the player's rect) on the GPU,
    /// fading the backdrop with it, then runs `done`. Without `from` it continues from wherever an
    /// interrupted zoom is now, taking only the remaining share of the duration, so quick repeated
    /// toggles reverse smoothly.
    fn zoom(
        &self,
        start: CATransform3D,
        zoom_in: bool,
        from: Option<CATransform3D>,
        done: Option<&block2::DynBlock<dyn Fn()>>,
    ) {
        let (Some(host), Some(backdrop)) = (self.host.layer(), self.backdrop.layer()) else {
            if let Some(done) = done {
                done.call(());
            }
            return;
        };
        let identity = unsafe { CATransform3DIdentity };
        let (to, backdrop_to) = if zoom_in { (identity, 1.) } else { (start, 0.) };
        let current = from.unwrap_or_else(|| {
            unsafe { host.presentationLayer() }
                .map_or_else(|| host.transform(), |layer| layer.transform())
        });
        let current_opacity = if from.is_some() {
            1. - backdrop_to
        } else {
            unsafe { backdrop.presentationLayer() }
                .map_or_else(|| backdrop.opacity(), |layer| layer.opacity()) as f64
        };
        // 0 = at the player's rect, 1 = full screen.
        let span = 1. - start.m11;
        let progress = if span.abs() < 1e-6 {
            1.
        } else {
            ((current.m11 - start.m11) / span).clamp(0., 1.)
        };
        let remaining = if zoom_in { 1. - progress } else { progress };
        let duration = (STAGE_ZOOM_SECONDS * remaining).max(0.06);
        // A fresh zoom eases in and out; a reversal is already moving, so it only eases out.
        let curve = CAMediaTimingFunction::functionWithName(unsafe {
            if from.is_some() {
                kCAMediaTimingFunctionEaseInEaseOut
            } else {
                kCAMediaTimingFunctionEaseOut
            }
        });
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        unsafe { CATransaction::setCompletionBlock(done) };
        host.setTransform(to);
        self.backdrop.setAlphaValue(backdrop_to);
        backdrop.setOpacity(backdrop_to as f32);
        let zoom = CABasicAnimation::animationWithKeyPath(Some(ns_string!("transform")));
        unsafe {
            zoom.setFromValue(Some(&NSValue::valueWithCATransform3D(current)));
            zoom.setToValue(Some(&NSValue::valueWithCATransform3D(to)));
        }
        let fade = CABasicAnimation::animationWithKeyPath(Some(ns_string!("opacity")));
        unsafe {
            fade.setFromValue(Some(&NSNumber::new_f64(current_opacity)));
            fade.setToValue(Some(&NSNumber::new_f64(backdrop_to)));
        }
        for (layer, animation, key) in [
            (&host, &zoom, ns_string!("zoom")),
            (&backdrop, &fade, ns_string!("fade")),
        ] {
            animation.setDuration(duration);
            animation.setTimingFunction(Some(&curve));
            layer.addAnimation_forKey(animation, Some(key));
        }
        CATransaction::commit();
    }

    fn reset_zoom(&self) {
        if let Some(host) = self.host.layer() {
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            host.removeAllAnimations();
            host.setTransform(unsafe { CATransform3DIdentity });
            CATransaction::commit();
        }
        self.host.setAlphaValue(1.);
    }
}

#[derive(Default)]
pub(crate) struct FullscreenState {
    /// Pane whose video is entering, in, or leaving fullscreen.
    pub mode: Cell<Option<Mode>>,
    /// The web view has moved onto the stage window.
    pub stage_shown: Cell<bool>,
    pub stage_leaving: Cell<bool>,
    /// The page's id for the current full-screen request; replies carry it.
    pub id: Cell<u64>,
    /// Bumped by every zoom, so an interrupted zoom-out's completion doesn't end full screen.
    pub zoom_generation: Cell<u64>,
    /// Where the video sat on the page, in stage coordinates; the zoom starts and ends here.
    pub stage_start: Cell<NSRect>,
    /// Where the video sat on the page, in the main window's container; the video's last frame
    /// is laid there while the page returns from full screen.
    pub stage_player: Cell<NSRect>,
    /// Presentation options to restore; set only when the stage hid the Dock and menu bar.
    pub saved_presentation: Cell<Option<NSApplicationPresentationOptions>>,
    pub stage: OnceCell<Stage>,
    pub native_fullscreen: Cell<bool>,
}

impl AppDelegate {
    /// Pauses and suspends media while the window is away, except a video in Picture in Picture,
    /// which stays visible in its own floating window, and Music while the Mini Player is open.
    pub(crate) fn pause_web(&self) {
        if settings::flag(settings::BACKGROUND) {
            return;
        }
        self.pause_media(self.mini_player_visible());
    }

    pub(crate) fn pause_media(&self, keep_mini: bool) {
        let keep_music = keep_mini;
        let keep_youtube = keep_mini && settings::flag(settings::AUDIO_ONLY);
        for mode in Mode::ALL {
            if let Some(pane) = self.pane(mode)
                && !pane.pip_active.get()
                && !(keep_music && mode == Mode::Music)
                && !(keep_youtube && mode == Mode::YouTube)
            {
                unsafe {
                    pane.web.pauseAllMediaPlaybackWithCompletionHandler(None);
                    pane.web
                        .setAllMediaPlaybackSuspended_completionHandler(true, None);
                }
            }
        }
    }

    pub(crate) fn resume_web_controls(&self) {
        let ivars = self.ivars();
        if ivars.app_hidden.get() || ivars.window_minimized.get() || ivars.window_closed.get() {
            return;
        }
        for mode in Mode::ALL {
            if let Some(pane) = self.pane(mode) {
                unsafe {
                    pane.web
                        .setAllMediaPlaybackSuspended_completionHandler(false, None)
                };
            }
        }
    }

    /// The page asked to enter (with the player's rect) or leave video fullscreen.
    pub(crate) fn on_video_fullscreen_message(
        &self,
        web: &WKWebView,
        active: bool,
        rect: Option<PageRect>,
        id: u64,
    ) {
        let Some(mode) = self.mode_of(web) else {
            return;
        };
        let fs = &self.ivars().fullscreen;
        let current = fs.mode.get() == Some(mode) && fs.id.get() == id;
        if !active {
            if current {
                self.exit_video_fullscreen(true);
            } else {
                run_js(web, &exit_fullscreen_js(id));
            }
            return;
        }
        if current {
            self.resume_stage(mode);
            return;
        }
        self.cancel_auto_next();
        // A new request replaces any other one still on screen.
        self.exit_video_fullscreen(false);
        let Some(rect) = rect.filter(|_| self.ivars().mode.get() == mode) else {
            run_js(web, &apply_fullscreen_js(false, id));
            return;
        };
        fs.mode.set(Some(mode));
        fs.id.set(id);
        // Snapshot the page first: it stands in for the web view in the main window while on stage.
        let this = self.retain();
        let bounds = web.bounds();
        self.snapshot(web, bounds, bounds.size.width, move |image| {
            this.prepare_stage(mode, rect, id, image);
        });
    }

    /// Snapshots `rect` of the web view for display `shown_width` points wide, at standard
    /// (not Retina) resolution. WebKit paints snapshots in the page's process, which then stalls
    /// YouTube; at Retina resolution that took 0.5 s with a 60 fps video, at standard ~0.1 s.
    /// The images only stand in for a moment while full screen begins or ends.
    pub(crate) fn snapshot(
        &self,
        web: &WKWebView,
        rect: NSRect,
        shown_width: f64,
        then: impl Fn(Option<&NSImage>) + 'static,
    ) {
        let scale = web
            .window()
            .map_or(1., |window| window.backingScaleFactor());
        let config = unsafe { WKSnapshotConfiguration::new(self.mtm()) };
        unsafe {
            config.setRect(rect);
            config.setSnapshotWidth(Some(&NSNumber::new_f64(shown_width / scale)));
        }
        let block = RcBlock::new(move |image: *mut NSImage, _error: *mut NSError| {
            then(unsafe { image.as_ref() });
        });
        unsafe { web.takeSnapshotWithConfiguration_completionHandler(Some(&config), &block) };
    }

    pub(crate) fn prepare_stage(
        &self,
        mode: Mode,
        rect: PageRect,
        id: u64,
        image: Option<&NSImage>,
    ) {
        let ivars = self.ivars();
        let fs = &ivars.fullscreen;
        let (Some(pane), Some(window), Some(container)) =
            (self.pane(mode), ivars.window.get(), ivars.container.get())
        else {
            return;
        };
        if fs.mode.get() != Some(mode) || fs.id.get() != id {
            run_js(&pane.web, &apply_fullscreen_js(false, id));
            return;
        }
        let stage = self.stage();
        let Some(content) = stage.window.contentView() else {
            return;
        };
        let screen = window
            .screen()
            .map_or_else(|| window.frame(), |screen| screen.frame());
        let player = NSRect::new(
            NSPoint::new(rect.x, rect.y),
            NSSize::new(rect.width, rect.height),
        );
        let on_screen = window.convertRectToScreen(pane.web.convertRect_toView(player, None));
        fs.stage_start.set(NSRect::new(
            NSPoint::new(
                on_screen.origin.x - screen.origin.x,
                on_screen.origin.y - screen.origin.y,
            ),
            on_screen.size,
        ));
        fs.stage_player
            .set(pane.web.convertRect_toView(player, Some(container)));
        stage.frame.removeFromSuperview();
        stage.frame.setImage(None);
        // The snapshot stands in for the page in the main window while the web view is on stage.
        stage.snapshot.setImage(image);
        stage.snapshot.setFrame(container.bounds());
        container.addSubview(&stage.snapshot);
        // Move the web view onto the stage at full size but invisible, so the page can lay out
        // and paint as fullscreen before the zoom shows it.
        stage.window.setFrame_display(screen, false);
        stage.host.setFrame(content.bounds());
        stage.host.setAlphaValue(0.);
        stage.backdrop.setAlphaValue(0.);
        let web = &pane.web;
        web.removeFromSuperview();
        web.setFrame(stage.host.bounds());
        stage.host.addSubview(web);
        if !fs.native_fullscreen.get() {
            let app = NSApplication::sharedApplication(self.mtm());
            fs.saved_presentation.set(Some(app.presentationOptions()));
            app.setPresentationOptions(
                NSApplicationPresentationOptions::HideDock
                    | NSApplicationPresentationOptions::HideMenuBar,
            );
        }
        stage.window.makeKeyAndOrderFront(None);
        stage.window.makeFirstResponder(Some(web));
        fs.stage_shown.set(true);
        let this = self.retain();
        self.run_js_after_paint(
            web,
            &format!("{};", apply_fullscreen_js(true, id)),
            move || {
                this.zoom_onto_stage(mode, id);
            },
        );
    }

    pub(crate) fn zoom_onto_stage(&self, mode: Mode, id: u64) {
        let fs = &self.ivars().fullscreen;
        let Some(stage) = fs.stage.get() else {
            return;
        };
        if fs.mode.get() != Some(mode) || fs.id.get() != id || !fs.stage_shown.get() {
            return;
        }
        if fs.stage_leaving.get() {
            self.finish_stage(mode);
            return;
        }
        let start = stage.zoom_transform(fs.stage_start.get());
        stage.host.setAlphaValue(1.);
        self.run_zoom(mode, true, Some(start));
    }

    /// The page asked for full screen again while zooming out: turn around and zoom back in.
    pub(crate) fn resume_stage(&self, mode: Mode) {
        let fs = &self.ivars().fullscreen;
        // Before the zoom-in started, clearing the flag is enough; it starts once painted.
        if fs.stage_leaving.replace(false)
            && fs
                .stage
                .get()
                .is_some_and(|stage| stage.host.alphaValue() != 0.)
        {
            self.run_zoom(mode, true, None);
        }
    }

    pub(crate) fn run_zoom(&self, mode: Mode, zoom_in: bool, from: Option<CATransform3D>) {
        let fs = &self.ivars().fullscreen;
        let Some(stage) = fs.stage.get() else {
            return;
        };
        let generation = fs.zoom_generation.get().wrapping_add(1);
        fs.zoom_generation.set(generation);
        let start = stage.zoom_transform(fs.stage_start.get());
        let this = self.retain();
        let done = RcBlock::new(move || {
            if this.ivars().fullscreen.zoom_generation.get() == generation {
                this.finish_after_zoom_out(mode, generation);
            }
        });
        stage.zoom(start, zoom_in, from, (!zoom_in).then_some(&*done));
    }

    /// Zoomed back out: captures the video's current frame for the main window, then leaves the
    /// stage. Without it, the page snapshot would show the frame from when full screen began
    /// until the page has laid out again.
    pub(crate) fn finish_after_zoom_out(&self, mode: Mode, generation: u64) {
        let Some(pane) = self.pane(mode) else {
            return;
        };
        // The video is letterboxed or pillarboxed to the player's aspect ratio on the stage.
        let size = pane.web.bounds().size;
        let player = self.ivars().fullscreen.stage_player.get().size;
        let aspect = player.width / player.height.max(1.);
        let video = if size.width / size.height.max(1.) > aspect {
            let width = size.height * aspect;
            NSRect::new(
                NSPoint::new((size.width - width) / 2., 0.),
                NSSize::new(width, size.height),
            )
        } else {
            let height = size.width / aspect;
            NSRect::new(
                NSPoint::new(0., (size.height - height) / 2.),
                NSSize::new(size.width, height),
            )
        };
        let this = self.retain();
        self.snapshot(&pane.web, video, player.width, move |image| {
            let fs = &this.ivars().fullscreen;
            // A quick toggle turned the zoom around, or the stage already closed.
            if fs.zoom_generation.get() != generation {
                return;
            }
            if let Some(stage) = fs.stage.get() {
                stage.frame.setImage(image);
            }
            this.finish_stage(mode);
        });
    }

    /// Leaves video fullscreen, zooming the video back into the page when `animated`.
    pub(crate) fn exit_video_fullscreen(&self, animated: bool) {
        let fs = &self.ivars().fullscreen;
        let Some(mode) = fs.mode.get() else {
            return;
        };
        if !fs.stage_shown.get() {
            // Still snapshotting; the pending step sees the cleared mode and stops.
            fs.mode.set(None);
            if let Some(pane) = self.pane(mode) {
                run_js(&pane.web, &exit_fullscreen_js(fs.id.get()));
            }
            return;
        }
        let Some(stage) = fs.stage.get() else {
            return;
        };
        if !animated {
            self.finish_stage(mode);
            return;
        }
        if fs.stage_leaving.replace(true) {
            return;
        }
        // Not zoomed in yet (the page is still painting its full-screen layout): the pending
        // zoom-in sees `stage_leaving` and puts it back, unless a quick toggle resumes first.
        if stage.host.alphaValue() != 0. {
            self.run_zoom(mode, false, None);
        }
    }

    pub(crate) fn finish_stage(&self, mode: Mode) {
        let ivars = self.ivars();
        let fs = &ivars.fullscreen;
        if !fs.stage_shown.replace(false) {
            return;
        }
        fs.zoom_generation
            .set(fs.zoom_generation.get().wrapping_add(1));
        fs.stage_leaving.set(false);
        fs.mode.set(None);
        let (Some(pane), Some(stage), Some(container), Some(window)) = (
            self.pane(mode),
            fs.stage.get(),
            ivars.container.get(),
            ivars.window.get(),
        ) else {
            return;
        };
        let web = &pane.web;
        web.removeFromSuperview();
        web.setFrame(container.bounds());
        // Below the snapshot, so the page repaints at its normal size before it is revealed.
        container.addSubview_positioned_relativeTo(
            web,
            NSWindowOrderingMode::Below,
            Some(&stage.snapshot),
        );
        if stage.frame.image().is_some() {
            stage.frame.setFrame(fs.stage_player.get());
            container.addSubview_positioned_relativeTo(
                &stage.frame,
                NSWindowOrderingMode::Above,
                Some(&stage.snapshot),
            );
        }
        stage.window.orderOut(None);
        stage.reset_zoom();
        if let Some(options) = fs.saved_presentation.take() {
            NSApplication::sharedApplication(self.mtm()).setPresentationOptions(options);
        }
        if !ivars.window_closed.get() && !ivars.window_minimized.get() {
            window.makeKeyAndOrderFront(None);
        }
        window.makeFirstResponder(Some(web));
        let this = self.retain();
        let exit = format!("{};", exit_fullscreen_js(fs.id.get()));
        self.run_js_after_paint(web, &exit, move || {
            let fs = &this.ivars().fullscreen;
            if fs.mode.get().is_none()
                && let Some(stage) = fs.stage.get()
            {
                stage.snapshot.removeFromSuperview();
                stage.snapshot.setImage(None);
                stage.frame.removeFromSuperview();
                stage.frame.setImage(None);
            }
        });
    }

    /// Runs `script` in the page, then calls `then` once the page has painted the result (or after
    /// 120 ms, since WebKit may pause animation frames while the stage is still invisible).
    pub(crate) fn run_js_after_paint(
        &self,
        web: &WKWebView,
        script: &str,
        then: impl Fn() + 'static,
    ) {
        let body = format!(
            "{script}\nawait new Promise((resolve) => {{ requestAnimationFrame(() => requestAnimationFrame(resolve)); setTimeout(resolve, 120); }});"
        );
        let block = RcBlock::new(move |_result: *mut AnyObject, _error: *mut NSError| then());
        unsafe {
            web.callAsyncJavaScript_arguments_inFrame_inContentWorld_completionHandler(
                &ns(&body),
                None,
                None,
                &WKContentWorld::pageWorld(self.mtm()),
                Some(&block),
            );
        }
    }

    pub(crate) fn stage(&self) -> &Stage {
        self.ivars().fullscreen.stage.get_or_init(|| {
            let mtm = self.mtm();
            let window: Retained<StageWindow> = unsafe {
                msg_send![
                    StageWindow::alloc(mtm),
                    initWithContentRect: NSRect::ZERO,
                    styleMask: NSWindowStyleMask::Borderless,
                    backing: NSBackingStoreType::Buffered,
                    defer: false
                ]
            };
            unsafe { window.setReleasedWhenClosed(false) };
            window.setOpaque(false);
            window.setBackgroundColor(Some(&NSColor::clearColor()));
            window.setHasShadow(false);
            window.setCollectionBehavior(
                NSWindowCollectionBehavior::FullScreenAuxiliary
                    | NSWindowCollectionBehavior::MoveToActiveSpace,
            );
            let sizable = NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable;
            let backdrop = NSBox::new(mtm);
            backdrop.setBoxType(NSBoxType::Custom);
            backdrop.setBorderWidth(0.);
            backdrop.setTitlePosition(NSTitlePosition::NoTitle);
            backdrop.setFillColor(&NSColor::blackColor());
            backdrop.setAutoresizingMask(sizable);
            backdrop.setWantsLayer(true);
            if let Some(content) = window.contentView() {
                backdrop.setFrame(content.bounds());
                content.addSubview(&backdrop);
            }
            let host = NSView::new(mtm);
            host.setWantsLayer(true);
            if let Some(content) = window.contentView() {
                content.setWantsLayer(true);
                content.addSubview(&host);
            }
            let snapshot = NSImageView::new(mtm);
            snapshot.setImageScaling(NSImageScaling::ScaleAxesIndependently);
            snapshot.setAutoresizingMask(sizable);
            let frame = NSImageView::new(mtm);
            frame.setImageScaling(NSImageScaling::ScaleAxesIndependently);
            Stage {
                window,
                backdrop,
                host,
                snapshot,
                frame,
            }
        })
    }

    /// Native window fullscreen changed independently of the page (green button, keyboard, or system).
    pub(crate) fn exit_video_fullscreen_from_external_transition(&self) {
        self.exit_video_fullscreen(false);
    }

    pub(crate) fn on_window_close(&self) {
        self.cancel_auto_next();
        self.exit_video_fullscreen(false);
        self.ivars().window_closed.set(true);
        self.pause_web();
    }

    pub(crate) fn on_window_reopen(&self) {
        self.ivars().window_closed.set(false);
        self.ivars().app_hidden.set(false);
        if let Some(window) = self.ivars().window.get() {
            window.makeKeyAndOrderFront(None);
        }
        self.resume_web_controls();
    }

    pub(crate) fn on_window_minimize(&self) {
        self.cancel_auto_next();
        self.exit_video_fullscreen(false);
        self.ivars().window_minimized.set(true);
        self.pause_web();
    }

    pub(crate) fn on_window_restore(&self) {
        self.ivars().window_minimized.set(false);
        self.resume_web_controls();
    }

    pub(crate) fn on_application_hide(&self) {
        self.cancel_auto_next();
        self.ivars().app_hidden.set(true);
        self.pause_web();
    }

    pub(crate) fn on_application_unhide(&self) {
        self.ivars().app_hidden.set(false);
        self.resume_web_controls();
    }

    /// Keep transient fullscreen geometry from replacing the user's saved window frame.
    pub(crate) fn prepare_window_fullscreen(&self) {
        if let Some(window) = self.ivars().window.get() {
            window.setFrameAutosaveName(ns_string!("DooTubeMainWindow.FullScreen"));
        }
    }

    pub(crate) fn finish_window_fullscreen(&self) {
        if let Some(window) = self.ivars().window.get() {
            window.setFrameAutosaveName(ns_string!("DooTubeMainWindow"));
        }
    }
}
