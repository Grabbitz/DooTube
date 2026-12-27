//! A small floating window with YouTube Music's track and controls. While it is open, Music
//! keeps playing when the main window is closed, minimized, or hidden.
//!
//! Borderless and rounded, with the track above persistent controls. A thin bar shows and seeks
//! the position. Dropped anywhere, it glides to the nearest screen corner.

use super::*;
use objc2_app_kit::{
    NSAccessibility, NSAnimatablePropertyContainer, NSControlSize, NSFloatingWindowLevel,
    NSImageSymbolConfiguration, NSPanel, NSSlider, NSVisualEffectBlendingMode,
    NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView,
};
use objc2_quartz_core::kCAGravityResizeAspectFill;

const WIDTH: f64 = 360.;
const HEIGHT: f64 = 116.;
const ART: f64 = 84.;
const ART_RADIUS: f64 = 12.;
const CONTROL_HEIGHT: f64 = 30.;
const TRANSPORT_WIDTH: f64 = 34.;
const RESUME_WIDTH: f64 = 152.;
/// Gap kept between the Mini Player and the screen's edges when it settles in a corner.
const MARGIN: f64 = 16.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum MiniSource {
    YouTube,
    Music,
    ResumeMusic,
    Empty,
}

define_class!(
    /// The Mini Player's window: borderless, yet able to take clicks and key status.
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct MiniPanel;

    impl MiniPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }
    }
);

define_class!(
    /// Accept clicks even while the main window is inactive.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct MiniHost;

    impl MiniHost {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }
    }
);

pub(crate) struct MiniPlayer {
    pub panel: Retained<NSPanel>,
    host: Retained<NSView>,
    backdrop: Retained<NSView>,
    art: Retained<NSButton>,
    art_tile: Retained<NSBox>,
    title: Retained<NSTextField>,
    artist: Retained<NSTextField>,
    previous: Retained<NSButton>,
    play_pause: Retained<NSButton>,
    primary_width: Retained<NSLayoutConstraint>,
    next: Retained<NSButton>,
    speed: Retained<NSButton>,
    lyrics: Retained<NSButton>,
    time: Retained<NSTextField>,
    slider: Retained<NSSlider>,
    body: Retained<NSStackView>,
    progress: Retained<NSStackView>,
    progress_width: Retained<NSLayoutConstraint>,
    eq: Retained<NSStackView>,
    eq_bars: Vec<Retained<NSBox>>,
    /// Artwork identity, including which glyph stands in when no artwork is available.
    artwork_token: Cell<Option<(usize, bool)>>,
}

fn metadata_label(
    mtm: MainThreadMarker,
    size: f64,
    style: typography::Style,
    color: &NSColor,
    line_height: f64,
) -> Retained<NSTextField> {
    let field = NSTextField::labelWithString(ns_string!(""), mtm);
    field.setTranslatesAutoresizingMaskIntoConstraints(false);
    typography::set(&field, size, style);
    // The primary face's intrinsic height can be too small for Thai marks or fallback glyphs.
    field
        .heightAnchor()
        .constraintGreaterThanOrEqualToConstant(line_height)
        .setActive(true);
    field.setTextColor(Some(color));
    field.setMaximumNumberOfLines(1);
    field.setLineBreakMode(objc2_app_kit::NSLineBreakMode::ByTruncatingTail);
    field.setContentCompressionResistancePriority_forOrientation(
        1.,
        objc2_app_kit::NSLayoutConstraintOrientation::Horizontal,
    );
    field
}

fn glyph_button(
    mtm: MainThreadMarker,
    name: &str,
    description: &str,
    size: f64,
) -> Retained<NSButton> {
    let button = NSButton::new(mtm);
    button.setBordered(false);
    button.setTitle(ns_string!(""));
    button.setImage(ui::symbol(name, description).as_deref());
    button.setSymbolConfiguration(Some(
        &NSImageSymbolConfiguration::configurationWithPointSize_weight(size, unsafe {
            objc2_app_kit::NSFontWeightSemibold
        }),
    ));
    button.setContentTintColor(Some(&NSColor::whiteColor()));
    button.setToolTip(Some(&ns(description)));
    button.setAccessibilityLabel(Some(&ns(description)));
    button.setFocusRingType(objc2_app_kit::NSFocusRingType::Exterior);
    button.setTranslatesAutoresizingMaskIntoConstraints(false);
    ui::activate(&[button
        .heightAnchor()
        .constraintEqualToConstant(CONTROL_HEIGHT)]);
    button
}

/// Pins `view` to every edge of `parent`.
fn fill(view: &NSView, parent: &NSView) {
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    parent.addSubview(view);
    ui::activate(&[
        view.topAnchor()
            .constraintEqualToAnchor(&parent.topAnchor()),
        view.bottomAnchor()
            .constraintEqualToAnchor(&parent.bottomAnchor()),
        view.leadingAnchor()
            .constraintEqualToAnchor(&parent.leadingAnchor()),
        view.trailingAnchor()
            .constraintEqualToAnchor(&parent.trailingAnchor()),
    ]);
}

impl AppDelegate {
    fn mini_player(&self) -> &MiniPlayer {
        self.ivars().mini_player.get_or_init(|| {
            let mtm = self.mtm();
            let panel: Retained<MiniPanel> = unsafe {
                msg_send![
                    MiniPanel::alloc(mtm),
                    initWithContentRect: NSRect::new(NSPoint::new(0., 0.), NSSize::new(WIDTH, HEIGHT)),
                    styleMask: NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
                    backing: NSBackingStoreType::Buffered,
                    defer: false
                ]
            };
            let panel = panel.into_super();
            unsafe { panel.setReleasedWhenClosed(false) };
            panel.setTitle(ns_string!("Mini Player"));
            panel.setFloatingPanel(true);
            panel.setLevel(NSFloatingWindowLevel);
            panel.setBecomesKeyOnlyIfNeeded(false);
            panel.setHidesOnDeactivate(false);
            // Stays up when DooTube is hidden, like Picture in Picture.
            panel.setCanHide(false);
            panel.setMovableByWindowBackground(true);
            panel.setOpaque(false);
            panel.setBackgroundColor(Some(&NSColor::clearColor()));
            panel.setHasShadow(true);
            panel.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::FullScreenAuxiliary,
            );
            panel.setAppearance(
                NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }).as_deref(),
            );

            let host: Retained<MiniHost> = unsafe { msg_send![MiniHost::alloc(mtm), init] };
            let host = host.into_super();
            host.setWantsLayer(true);
            if let Some(layer) = host.layer() {
                layer.setCornerRadius(18.);
                layer.setMasksToBounds(true);
                layer.setBorderWidth(1.);
                layer.setBorderColor(Some(&cinema_bar::accent_alpha(0.35).CGColor()));
                layer.setBackgroundColor(Some(&cinema_bar::background_color().CGColor()));
            }

            // The artwork fills the window, blurred and dimmed behind the glass.
            let backdrop = NSView::new(mtm);
            backdrop.setWantsLayer(true);
            if let Some(layer) = backdrop.layer() {
                layer.setContentsGravity(unsafe { kCAGravityResizeAspectFill });
                layer.setOpacity(0.75);
            }
            fill(&backdrop, &host);
            let glass = NSVisualEffectView::new(mtm);
            glass.setMaterial(NSVisualEffectMaterial::HUDWindow);
            glass.setBlendingMode(NSVisualEffectBlendingMode::WithinWindow);
            glass.setState(NSVisualEffectState::Active);
            fill(&glass, &backdrop);
            let shade = ui::surface(mtm, 0., &NSColor::colorWithWhite_alpha(0., 0.36));
            shade.setBorderWidth(0.);
            fill(&shade, &backdrop);
            backdrop.setHidden(true);

            let art_tile = ui::surface(mtm, ART_RADIUS, &cinema_bar::floating_color());
            art_tile.setBorderWidth(0.);
            let art = NSButton::new(mtm);
            art.setBordered(false);
            art.setTitle(ns_string!(""));
            art.setImageScaling(NSImageScaling::ScaleNone);
            art.setFocusRingType(objc2_app_kit::NSFocusRingType::Exterior);
            art.setSymbolConfiguration(Some(
                &NSImageSymbolConfiguration::configurationWithPointSize_weight(26., unsafe {
                    objc2_app_kit::NSFontWeightMedium
                }),
            ));
            art.setToolTip(Some(ns_string!("Show YouTube Music")));
            art.setTranslatesAutoresizingMaskIntoConstraints(false);
            unsafe {
                art.setTarget(Some(self));
                art.setAction(Some(sel!(miniPlayerOpenSource:)));
            }
            let title = metadata_label(
                mtm,
                14.,
                typography::Style::Semibold,
                &NSColor::whiteColor(),
                22.,
            );
            let artist = metadata_label(
                mtm,
                12.,
                typography::Style::Regular,
                &NSColor::colorWithWhite_alpha(1., 0.65),
                19.,
            );
            let info = NSStackView::new(mtm);
            info.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
            info.setAlignment(objc2_app_kit::NSLayoutAttribute::Leading);
            info.setDetachesHiddenViews(true);
            info.setSpacing(2.);
            info.addArrangedSubview(&title);
            info.addArrangedSubview(&artist);
            info.setTranslatesAutoresizingMaskIntoConstraints(false);

            let previous = glyph_button(mtm, "backward.fill", "Previous", 14.);
            let play_pause = glyph_button(mtm, "play.fill", "Play", 13.);
            play_pause.setWantsLayer(true);
            if let Some(layer) = play_pause.layer() {
                layer.setCornerRadius(8.);
                layer.setBackgroundColor(Some(&cinema_bar::floating_color().CGColor()));
            }
            play_pause.setImageHugsTitle(true);
            typography::set(&play_pause, 12., typography::Style::Semibold);
            let primary_width = play_pause.widthAnchor().constraintEqualToConstant(TRANSPORT_WIDTH);
            primary_width.setActive(true);
            let next = glyph_button(mtm, "forward.fill", "Next", 14.);
            let speed = NSButton::new(mtm);
            speed.setBordered(false);
            speed.setTitle(ns_string!("1×"));
            typography::set(&speed, 12., typography::Style::NumericSemibold);
            speed.setContentTintColor(Some(&NSColor::whiteColor()));
            speed.setToolTip(Some(ns_string!("Cycle playback speed")));
            speed.setFocusRingType(objc2_app_kit::NSFocusRingType::Exterior);
            speed.setTranslatesAutoresizingMaskIntoConstraints(false);
            unsafe {
                speed.setTarget(Some(self));
                speed.setAction(Some(sel!(miniPlayerCycleSpeed:)));
            }
            ui::activate(&[
                speed.widthAnchor().constraintGreaterThanOrEqualToConstant(36.),
                speed.heightAnchor().constraintEqualToConstant(CONTROL_HEIGHT),
            ]);
            let lyrics = glyph_button(mtm, "quote.bubble", "Music Lyrics", 14.);
            let controls = NSStackView::new(mtm);
            controls.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
            controls.setAlignment(objc2_app_kit::NSLayoutAttribute::CenterY);
            // Detach hidden controls so their fixed sizes don't affect the row.
            controls.setDetachesHiddenViews(true);
            controls.setSpacing(4.);
            controls.setTranslatesAutoresizingMaskIntoConstraints(false);
            for (button, action) in [
                (&previous, sel!(miniPlayerPrevious:)),
                (&play_pause, sel!(miniPlayerPlayPause:)),
                (&next, sel!(miniPlayerNext:)),
                (&lyrics, sel!(openMusicLyrics:)),
            ] {
                unsafe {
                    button.setTarget(Some(self));
                    button.setAction(Some(action));
                }
                controls.addArrangedSubview(button);
            }
            controls.addArrangedSubview(&speed);
            for button in [&previous, &next, &lyrics] {
                button.widthAnchor().constraintEqualToConstant(32.).setActive(true);
            }

            let close = glyph_button(mtm, "xmark", "Close Mini Player", 10.);
            close.widthAnchor().constraintEqualToConstant(CONTROL_HEIGHT).setActive(true);
            close.setContentTintColor(Some(&NSColor::colorWithWhite_alpha(1., 0.7)));
            unsafe {
                close.setTarget(Some(self));
                close.setAction(Some(sel!(toggleMiniPlayer:)));
            }

            let time = NSTextField::labelWithString(ns_string!(""), mtm);
            typography::set(&time, 10.5, typography::Style::NumericMedium);
            time.setTextColor(Some(&NSColor::colorWithWhite_alpha(1., 0.65)));
            time.setAlignment(objc2_app_kit::NSTextAlignment::Right);
            time.setTranslatesAutoresizingMaskIntoConstraints(false);
            time.widthAnchor().constraintGreaterThanOrEqualToConstant(92.).setActive(true);

            let slider = NSSlider::new(mtm);
            slider.setMinValue(0.);
            slider.setMaxValue(1.);
            slider.setContinuous(false);
            slider.setControlSize(NSControlSize::Mini);
            slider.setTrackFillColor(Some(&cinema_bar::accent_alpha(1.)));
            slider.setToolTip(Some(ns_string!("Drag to seek")));
            slider.setAccessibilityLabel(Some(ns_string!("Playback position")));
            slider.setTranslatesAutoresizingMaskIntoConstraints(false);
            unsafe {
                slider.setTarget(Some(self));
                slider.setAction(Some(sel!(miniPlayerSeek:)));
            }

            let eq_bars: Vec<Retained<NSBox>> = (0..3)
                .map(|_| {
                    let bar = ui::surface(mtm, 1.5, &cinema_bar::accent_alpha(0.95));
                    bar.setBorderWidth(0.);
                    ui::activate(&[
                        bar.widthAnchor().constraintEqualToConstant(3.),
                        bar.heightAnchor().constraintEqualToConstant(13.),
                    ]);
                    bar
                })
                .collect();
            let eq = NSStackView::new(mtm);
            eq.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
            eq.setAlignment(objc2_app_kit::NSLayoutAttribute::Bottom);
            eq.setSpacing(2.);
            eq.setTranslatesAutoresizingMaskIntoConstraints(false);
            for bar in &eq_bars {
                eq.addArrangedSubview(bar);
            }
            controls.addArrangedSubview(&eq);
            eq.setHidden(true);

            let progress = NSStackView::new(mtm);
            progress.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
            progress.setAlignment(objc2_app_kit::NSLayoutAttribute::CenterY);
            progress.setTranslatesAutoresizingMaskIntoConstraints(false);
            progress.setSpacing(8.);
            progress.addArrangedSubview(&slider);
            progress.addArrangedSubview(&time);

            let body = NSStackView::new(mtm);
            body.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
            body.setAlignment(objc2_app_kit::NSLayoutAttribute::Leading);
            body.setSpacing(4.);
            body.setTranslatesAutoresizingMaskIntoConstraints(false);
            body.addArrangedSubview(&info);
            body.addArrangedSubview(&controls);
            body.addArrangedSubview(&progress);

            // Keep the tile above the backdrop and behind the artwork button.
            for view in [&art_tile as &NSView, &art, &body, &close] {
                host.addSubview(view);
            }
            ui::activate(&[
                art.leadingAnchor()
                    .constraintEqualToAnchor_constant(&host.leadingAnchor(), 12.),
                art.centerYAnchor().constraintEqualToAnchor(&host.centerYAnchor()),
                art.widthAnchor().constraintEqualToConstant(ART),
                art.heightAnchor().constraintEqualToConstant(ART),
                art_tile.leadingAnchor().constraintEqualToAnchor(&art.leadingAnchor()),
                art_tile.trailingAnchor().constraintEqualToAnchor(&art.trailingAnchor()),
                art_tile.topAnchor().constraintEqualToAnchor(&art.topAnchor()),
                art_tile.bottomAnchor().constraintEqualToAnchor(&art.bottomAnchor()),
                body.leadingAnchor().constraintEqualToAnchor_constant(&art.trailingAnchor(), 12.),
                body.trailingAnchor().constraintEqualToAnchor_constant(&host.trailingAnchor(), -16.),
                body.centerYAnchor().constraintEqualToAnchor(&host.centerYAnchor()),
                info.widthAnchor().constraintEqualToAnchor_constant(&body.widthAnchor(), -24.),
                close.topAnchor().constraintEqualToAnchor_constant(&host.topAnchor(), 4.),
                close.trailingAnchor().constraintEqualToAnchor_constant(&host.trailingAnchor(), -4.),
            ]);
            let progress_width = progress.widthAnchor().constraintEqualToAnchor(&body.widthAnchor());
            progress_width.setActive(true);
            panel.setContentView(Some(&host));
            panel.setAutorecalculatesKeyViewLoop(true);
            panel.setInitialFirstResponder(Some(&play_pause));
            panel.setFrameAutosaveName(ns_string!("DooTubeMiniPlayer.v2"));
            if !panel.setFrameUsingName(ns_string!("DooTubeMiniPlayer.v2")) {
                // First time: the bottom-right corner, like Picture in Picture.
                panel.setFrame_display(self.mini_player_corner(&panel, None), false);
            }
            panel.setDelegate(Some(ProtocolObject::from_ref(self)));
            MiniPlayer {
                panel,
                host,
                backdrop,
                art,
                art_tile,
                title,
                artist,
                previous,
                play_pause,
                primary_width,
                next,
                speed,
                lyrics,
                time,
                slider,
                body,
                progress,
                progress_width,
                eq,
                eq_bars,
                artwork_token: Cell::new(None),
            }
        })
    }

    pub(crate) fn mini_player_visible(&self) -> bool {
        self.ivars()
            .mini_player
            .get()
            .is_some_and(|mini| mini.panel.isVisible())
    }

    pub(crate) fn is_mini_player(&self, window: &AnyObject) -> bool {
        self.ivars()
            .mini_player
            .get()
            .is_some_and(|mini| std::ptr::eq(AsRef::<AnyObject>::as_ref(&*mini.panel), window))
    }

    pub(crate) fn toggle_mini_player(&self) {
        if self.mini_player_visible() {
            let panel = self.mini_player().panel.clone();
            let fading = panel.clone();
            motion::animate(
                0.14,
                false,
                move || fading.animator().setAlphaValue(0.),
                move || {
                    panel.close();
                    panel.setAlphaValue(1.);
                },
            );
            return;
        }
        if self.mini_source() == MiniSource::Empty {
            self.show_notice(
                "Play something in YouTube Music or enable Audio-Only Mode on a YouTube video.",
            );
            return;
        }
        let mini = self.mini_player();
        self.update_mini_player();
        mini.panel.makeKeyAndOrderFront(None);
        motion::scale_in(&mini.host, 0.94, 0., -10.);
    }

    fn mini_source(&self) -> MiniSource {
        let ivars = self.ivars();
        let audio_only = settings::flag(settings::AUDIO_ONLY);
        let yt_ready = audio_only && !ivars.youtube_playback.borrow().video_id.is_empty();
        let music_ready = !ivars.track.borrow().title.is_empty();
        let music_playing = ivars.track.borrow().playing;
        if yt_ready && (!music_playing || ivars.mode.get() == Mode::YouTube) {
            MiniSource::YouTube
        } else if music_ready {
            MiniSource::Music
        } else if self.last_music_track().borrow().is_some() {
            MiniSource::ResumeMusic
        } else {
            MiniSource::Empty
        }
    }

    pub(crate) fn mini_player_control(&self, action: &str) {
        if let Some(mini) = self.ivars().mini_player.get() {
            match action {
                "playPause" => motion::pop(&mini.play_pause),
                "previous" => motion::press(&mini.previous, false),
                "next" => motion::press(&mini.next, false),
                _ => {}
            }
        }
        match self.mini_source() {
            MiniSource::YouTube => {
                let mapped = match action {
                    "previous" => "rewind15",
                    "next" => "forward15",
                    other => other,
                };
                if let Some(pane) = self.pane(Mode::YouTube) {
                    run_js(&pane.web, &web::youtube_control_script(mapped));
                }
            }
            MiniSource::Music => self.music_control(action),
            MiniSource::ResumeMusic => self.continue_listening(),
            MiniSource::Empty => {}
        }
    }

    pub(crate) fn mini_player_cycle_speed(&self) {
        if self.mini_source() != MiniSource::YouTube {
            return;
        }
        if let Some(mini) = self.ivars().mini_player.get() {
            motion::pop(&mini.speed);
        }
        let Some(pane) = self.pane(Mode::YouTube) else {
            return;
        };
        let this = self.retain();
        let block = RcBlock::new(move |result: *mut AnyObject, _error: *mut NSError| {
            let rate = unsafe { result.as_ref() }
                .and_then(|v| v.downcast_ref::<NSNumber>())
                .map_or(0., |n| n.doubleValue());
            if rate > 0. {
                if power_prefs::speed_enabled()
                    && let Some(youtube) = this.pane(Mode::YouTube)
                    && power_prefs::set_number("speed", serde_json::json!(rate)).is_ok()
                {
                    power::update(&youtube.web, this.mtm());
                    this.refresh_settings();
                }
                this.show_notice(&format!("Speed {rate}×"));
            }
        });
        unsafe {
            pane.web.evaluateJavaScript_completionHandler(
                &ns(&web::youtube_control_script("speed")),
                Some(&block),
            );
        }
    }

    pub(crate) fn mini_player_open_source(&self) {
        match self.mini_source() {
            MiniSource::YouTube => {
                let app = NSApplication::sharedApplication(self.mtm());
                app.unhide(None);
                self.on_window_reopen();
                self.switch_mode(Mode::YouTube);
                app.activate();
            }
            MiniSource::Music => self.show_music_from_menu_bar(),
            MiniSource::ResumeMusic => self.continue_listening(),
            MiniSource::Empty => {}
        }
    }

    /// Shows the current track/video or offers to open the last track from a previous session.
    pub(crate) fn update_mini_player(&self) {
        let ivars = self.ivars();
        let Some(mini) = ivars.mini_player.get() else {
            return;
        };
        let source = self.mini_source();
        if source == MiniSource::Empty {
            if mini.panel.isVisible() {
                mini.panel.close();
            }
            return;
        }
        let resuming = source == MiniSource::ResumeMusic;
        let is_playing = match source {
            MiniSource::YouTube => ivars.youtube_playback.borrow().playing,
            MiniSource::Music => ivars.track.borrow().playing,
            MiniSource::ResumeMusic | MiniSource::Empty => false,
        };
        if is_playing == mini.eq.isHidden() {
            mini.eq.setHidden(!is_playing);
            self.sync_mini_motion();
        }
        let (title_text, artist_text, name, description, image) = match source {
            MiniSource::YouTube => {
                let pb = ivars.youtube_playback.borrow();
                let detail = if pb.channel.trim().is_empty() {
                    "YouTube Audio-Only".to_owned()
                } else {
                    format!("Audio-Only · {}", pb.channel)
                };
                let (name, description) = if pb.playing {
                    ("pause.fill", "Pause")
                } else {
                    ("play.fill", "Play")
                };
                let img = ivars
                    .youtube_artwork
                    .borrow()
                    .as_ref()
                    .map(|(_, image)| image.clone());
                (pb.title.clone(), detail, name, description, img)
            }
            MiniSource::Music => {
                let track = ivars.track.borrow();
                let (name, description) = if track.playing {
                    ("pause.fill", "Pause")
                } else {
                    ("play.fill", "Play")
                };
                let img = ivars
                    .artwork
                    .borrow()
                    .as_ref()
                    .map(|(_, image)| image.clone());
                (
                    track.title.clone(),
                    track.artist.clone(),
                    name,
                    description,
                    img,
                )
            }
            MiniSource::ResumeMusic => {
                let saved = self.last_music_track().borrow();
                let last = saved.as_ref().unwrap();
                (
                    last.title.clone(),
                    last.artist.clone(),
                    "play.fill",
                    "Continue Listening",
                    None,
                )
            }
            MiniSource::Empty => unreachable!(),
        };
        mini.title.setStringValue(&ns(&title_text));
        mini.artist.setStringValue(&ns(&artist_text));
        mini.artist.setHidden(artist_text.is_empty());
        mini.previous.setHidden(resuming);
        mini.next.setHidden(resuming);
        mini.lyrics.setHidden(source != MiniSource::Music);
        mini.speed.setHidden(source != MiniSource::YouTube);
        if resuming != (mini.primary_width.constant() == RESUME_WIDTH) {
            // Drop the cross-view width constraint before removing the progress row,
            // and restore it only after both views are back in the same hierarchy.
            if resuming {
                mini.progress_width.setActive(false);
                mini.progress.removeFromSuperview();
            } else {
                mini.body.addArrangedSubview(&mini.progress);
                mini.progress_width.setActive(true);
            }
            mini.primary_width.setConstant(if resuming {
                RESUME_WIDTH
            } else {
                TRANSPORT_WIDTH
            });
            mini.play_pause.setTitle(if resuming {
                ns_string!("Continue Listening")
            } else {
                ns_string!("")
            });
            mini.play_pause.setImagePosition(if resuming {
                objc2_app_kit::NSCellImagePosition::ImageLeading
            } else {
                objc2_app_kit::NSCellImagePosition::ImageOnly
            });
        }
        if source == MiniSource::YouTube {
            let pb = ivars.youtube_playback.borrow();
            let rate = if pb.rate > 0. { pb.rate } else { 1. };
            let rate_label = if (rate.fract()).abs() < 1e-6 {
                format!("{rate:.0}×")
            } else {
                format!("{rate}×")
            };
            mini.speed.setTitle(&ns(&rate_label));
            mini.previous
                .setImage(ui::symbol("gobackward.15", "Back 15 seconds").as_deref());
            mini.previous
                .setToolTip(Some(ns_string!("Back 15 seconds")));
            mini.previous
                .setAccessibilityLabel(Some(ns_string!("Back 15 seconds")));
            mini.next
                .setImage(ui::symbol("goforward.15", "Forward 15 seconds").as_deref());
            mini.next.setToolTip(Some(ns_string!("Forward 15 seconds")));
            mini.next
                .setAccessibilityLabel(Some(ns_string!("Forward 15 seconds")));
            mini.time
                .setStringValue(&ns(&format_time_pair(pb.position, pb.duration)));
        } else {
            mini.previous
                .setImage(ui::symbol("backward.fill", "Previous").as_deref());
            mini.previous.setToolTip(Some(ns_string!("Previous")));
            mini.previous
                .setAccessibilityLabel(Some(ns_string!("Previous")));
            mini.next
                .setImage(ui::symbol("forward.fill", "Next").as_deref());
            mini.next.setToolTip(Some(ns_string!("Next")));
            mini.next.setAccessibilityLabel(Some(ns_string!("Next")));
        }
        let tip = match source {
            MiniSource::YouTube => ns_string!("Show YouTube"),
            MiniSource::Music => ns_string!("Show YouTube Music"),
            MiniSource::ResumeMusic | MiniSource::Empty => ns_string!("Continue Listening"),
        };
        mini.art.setToolTip(Some(tip));
        mini.art.setAccessibilityLabel(Some(tip));
        mini.play_pause
            .setImage(ui::symbol(name, description).as_deref());
        mini.play_pause.setToolTip(Some(&ns(description)));
        mini.play_pause
            .setAccessibilityLabel(Some(&ns(description)));
        let token = image
            .as_deref()
            .map_or(0, |image| image as *const NSImage as usize);
        let token = Some((token, token == 0 && source == MiniSource::YouTube));
        if mini.artwork_token.replace(token) != token {
            let shown = match image.as_deref() {
                Some(image) => Some(ui::rounded_image(image, ART, ART_RADIUS)),
                None => ui::symbol(
                    if source == MiniSource::YouTube {
                        "waveform"
                    } else {
                        "music.note"
                    },
                    "No artwork",
                ),
            };
            mini.backdrop.setHidden(image.is_none());
            if mini.panel.isVisible() {
                motion::crossfade(&mini.art, 0.24);
                if image.is_some() {
                    motion::crossfade(&mini.backdrop, 0.36);
                }
            }
            mini.art.setImage(shown.as_deref());
            mini.art
                .setContentTintColor(Some(&NSColor::colorWithWhite_alpha(0.94, 0.8)));
            if let Some(layer) = mini.backdrop.layer() {
                let contents = image.as_deref().map(AsRef::<AnyObject>::as_ref);
                unsafe { layer.setContents(contents) };
            }
        }
    }

    pub(crate) fn tint_mini_player(&self, rgb: (f64, f64, f64)) {
        let Some(mini) = self.ivars().mini_player.get() else {
            return;
        };
        mini.slider.setTrackFillColor(Some(&motion::color(rgb, 1.)));
        let fill = cinema_bar::floating_color();
        mini.art_tile.setFillColor(&fill);
        if let Some(layer) = mini.play_pause.layer() {
            layer.setBackgroundColor(Some(&fill.CGColor()));
        }
        let border = motion::color(rgb, 0.35);
        motion::border_transition(&mini.host, &border, 0.38);
        if let Some(layer) = mini.host.layer() {
            layer.setBorderColor(Some(&border.CGColor()));
        }
        for bar in &mini.eq_bars {
            motion::fill_transition(bar, 0.38);
            bar.setFillColor(&motion::color(rgb, 0.95));
        }
    }

    pub(crate) fn sync_mini_motion(&self) {
        let Some(mini) = self.ivars().mini_player.get() else {
            return;
        };
        for (bar, period) in mini.eq_bars.iter().zip([0.85, 1.2, 0.72]) {
            if mini.eq.isHidden() || motion::reduced() {
                if let Some(layer) = bar.layer() {
                    layer.removeAnimationForKey(ns_string!("pulse"));
                }
            } else {
                motion::pulse_height(bar, 0.25, period);
            }
        }
    }

    /// Music's position, reported about once a second while it plays.
    pub(crate) fn on_music_progress(&self, position: f64, duration: f64) {
        if self.mini_source() != MiniSource::Music {
            return;
        }
        self.update_mini_slider(position, duration);
    }

    pub(crate) fn on_youtube_progress(&self, position: f64, duration: f64) {
        if self.mini_source() != MiniSource::YouTube {
            return;
        }
        self.update_mini_slider(position, duration);
    }

    fn update_mini_slider(&self, position: f64, duration: f64) {
        let Some(mini) = self.ivars().mini_player.get() else {
            return;
        };
        // Not while the knob is held, or the bar would pull it back.
        if !mini.panel.isVisible() || NSEvent::pressedMouseButtons() != 0 {
            return;
        }
        if duration.is_finite() && duration > 0. {
            let fraction = (position / duration).clamp(0., 1.);
            let advance = (fraction - mini.slider.doubleValue()) * duration;
            if !motion::reduced() && advance > 0. && advance <= 2. {
                let slider = mini.slider.clone();
                motion::animate(
                    0.32,
                    false,
                    move || slider.animator().setDoubleValue(fraction),
                    || {},
                );
            } else {
                mini.slider.setDoubleValue(fraction);
            }
            mini.time
                .setStringValue(&ns(&format_time_pair(position, duration)));
        } else {
            mini.slider.setDoubleValue(0.);
            mini.time.setStringValue(ns_string!(""));
        }
    }

    pub(crate) fn mini_player_seek(&self) {
        let Some(mini) = self.ivars().mini_player.get() else {
            return;
        };
        let fraction = mini.slider.doubleValue();
        match self.mini_source() {
            MiniSource::YouTube => {
                if let Some(pane) = self.pane(Mode::YouTube) {
                    run_js(&pane.web, &web::youtube_seek_script(fraction));
                }
            }
            MiniSource::Music => {
                if let Some(pane) = self.pane(Mode::Music) {
                    run_js(
                        &pane.web,
                        &format!("window.__dootubeSeek && window.__dootubeSeek({fraction})"),
                    );
                }
            }
            MiniSource::ResumeMusic | MiniSource::Empty => {}
        }
    }

    /// The nearest corner of `panel`'s screen to `from` (or the bottom right).
    fn mini_player_corner(&self, panel: &NSPanel, from: Option<NSRect>) -> NSRect {
        let frame = panel.frame();
        let Some(area) = panel
            .screen()
            .or_else(|| objc2_app_kit::NSScreen::mainScreen(self.mtm()))
            .map(|screen| screen.visibleFrame())
        else {
            return frame;
        };
        let (center_x, center_y) = from.map_or((f64::MAX, f64::MIN), |frame| {
            (
                frame.origin.x + frame.size.width / 2.,
                frame.origin.y + frame.size.height / 2.,
            )
        });
        let left = center_x < area.origin.x + area.size.width / 2.;
        let bottom = center_y < area.origin.y + area.size.height / 2.;
        NSRect::new(
            NSPoint::new(
                if left {
                    area.origin.x + MARGIN
                } else {
                    area.origin.x + area.size.width - frame.size.width - MARGIN
                },
                if bottom {
                    area.origin.y + MARGIN
                } else {
                    area.origin.y + area.size.height - frame.size.height - MARGIN
                },
            ),
            frame.size,
        )
    }

    /// The Mini Player moved: once it rests (and the mouse is up), it glides to a corner.
    pub(crate) fn on_mini_player_moved(&self) {
        unsafe {
            let _: () = msg_send![<NSObject as ClassType>::class(),
                cancelPreviousPerformRequestsWithTarget: self,
                selector: sel!(snapMiniPlayer:), object: Option::<&AnyObject>::None];
            let _: () = msg_send![self, performSelector: sel!(snapMiniPlayer:),
                withObject: Option::<&AnyObject>::None, afterDelay: 0.3f64];
        }
    }

    pub(crate) fn snap_mini_player(&self) {
        let Some(mini) = self.ivars().mini_player.get() else {
            return;
        };
        if NSEvent::pressedMouseButtons() != 0 {
            // Still being dragged: check again once it is let go.
            self.on_mini_player_moved();
            return;
        }
        let frame = mini.panel.frame();
        let corner = self.mini_player_corner(&mini.panel, Some(frame));
        if corner != frame {
            mini.panel.setFrame_display_animate(corner, true, true);
        }
    }

    /// The Mini Player closed: with the main window away, Music stops as it would have then.
    pub(crate) fn on_mini_player_close(&self) {
        let ivars = self.ivars();
        if ivars.app_hidden.get() || ivars.window_minimized.get() || ivars.window_closed.get() {
            self.pause_media(false);
        }
    }
}

pub(crate) fn format_time_pair(position: f64, duration: f64) -> String {
    if !position.is_finite() || !duration.is_finite() || duration <= 0. {
        return String::new();
    }
    let pos = position.max(0.).floor() as u64;
    let dur = duration.max(0.).floor() as u64;
    format!(
        "{} / {}",
        bookmarks::format_clock(pos),
        bookmarks::format_clock(dur)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_mini_player_elapsed_and_duration() {
        assert_eq!(format_time_pair(75.8, 3661.2), "1:15 / 1:01:01");
        assert_eq!(format_time_pair(0.0, 0.0), "");
        assert_eq!(format_time_pair(f64::NAN, 120.0), "");
    }
}
