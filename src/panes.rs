//! Panes and sections.

use super::*;

impl AppDelegate {
    pub(crate) fn pane(&self, mode: Mode) -> Option<&Pane> {
        self.ivars().panes.get().map(|panes| &panes[mode.index()])
    }

    pub(crate) fn active(&self) -> Option<&Pane> {
        self.pane(self.ivars().mode.get())
    }

    /// Refresh both documents and the shared document-start scripts without reloading.
    pub(crate) fn apply_web_font(&self) {
        let Some(pane) = self.pane(Mode::YouTube) else {
            return;
        };
        let mtm = self.mtm();
        let controller = unsafe { pane.web.configuration().userContentController() };
        playback::install_page_scripts(&controller, mtm);
        let script = web::set_web_font_script(settings::web_font(mtm).as_deref());
        for mode in Mode::ALL {
            if let Some(pane) = self.pane(mode) {
                power::eval(&pane.web, &script, mtm);
            }
        }
    }

    pub(crate) fn mode_of(&self, web: &WKWebView) -> Option<Mode> {
        Mode::ALL.into_iter().find(|mode| {
            self.pane(*mode)
                .is_some_and(|pane| std::ptr::eq(&*pane.web, web))
        })
    }

    pub(crate) fn pane_of(&self, web: &WKWebView) -> Option<&Pane> {
        self.pane(self.mode_of(web)?)
    }

    pub(crate) fn is_active(&self, web: &WKWebView) -> bool {
        self.mode_of(web) == Some(self.ivars().mode.get())
    }

    /// Shows a section, opening its home page the first time it is shown.
    pub(crate) fn switch_mode(&self, mode: Mode) {
        if mode != self.ivars().mode.get() {
            self.cancel_auto_next();
        }
        if mode != self.ivars().mode.get() && self.ivars().fullscreen.mode.get().is_some() {
            self.exit_video_fullscreen(false);
        }
        let ivars = self.ivars();
        if ivars.mode.replace(mode) != mode
            && let Some(preview) = ivars.settings_ui.appearance_preview.get()
        {
            preview.set_mode(mode);
        }
        settings::set_choice(
            settings::LAST_SECTION,
            if mode == Mode::Music {
                "music"
            } else {
                "youtube"
            },
        );
        self.close_all_drawers();
        self.hide_suggestions();
        if let Some(bar) = ivars.bar.get() {
            bar.set_mode(mode, true);
            let field = &bar.search;
            let query = self
                .current_url()
                .and_then(|url| mode.search_query(&url))
                .unwrap_or_default();
            field.setStringValue(&ns(&query));
        }
        let never_opened = self
            .pane(mode)
            .is_some_and(|pane| pane.last_requested.borrow().is_none());
        if never_opened {
            self.load_in(mode, mode.home());
        } else if self
            .pane(mode)
            .is_some_and(|pane| pane.reload_when_shown.get())
        {
            self.reload_in(mode);
        }
        self.crossfade_panes();
        self.show_active_pane();
        self.reload_sidebar();
        self.update_window_title();
        self.update_backdrop();
        self.update_now_playing();
        self.update_accent();
    }

    /// YouTube Music's player bar changed: keep its track, fetch new artwork, refresh the card.
    pub(crate) fn on_now_playing(&self, track: web::Track) {
        let ivars = self.ivars();
        self.remember_music_track(&track);
        let artwork = track.artwork_url();
        let stale = ivars
            .media
            .artwork
            .borrow()
            .as_ref()
            .is_some_and(|(url, _)| Some(url) != artwork.as_ref());
        if stale {
            *ivars.media.artwork.borrow_mut() = None;
        }
        if let Some(url) = artwork
            && ivars.media.artwork.borrow().is_none()
        {
            load_image(url, AppDelegate::on_artwork);
        }
        let title = track.title.clone();
        let changed = {
            let old = ivars.media.track.borrow();
            old.video_id != track.video_id || old.title != track.title || old.artist != track.artist
        };
        if changed {
            self.reset_lyrics();
            ivars.media.lyrics_position.set(0);
        }
        *ivars.media.track.borrow_mut() = track;
        self.update_now_playing();
        self.update_accent();
        self.sleep_at_track_change(&title);
    }

    /// Shows downloaded artwork if it still belongs to the current track.
    pub(crate) fn on_artwork(&self, url: &str, bytes: Vec<u8>) {
        let ivars = self.ivars();
        if ivars.media.track.borrow().artwork_url().as_deref() != Some(url) {
            return;
        }
        let Some(image) = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(&bytes))
        else {
            return;
        };
        *ivars.media.artwork.borrow_mut() = Some((url.to_owned(), image));
        self.update_now_playing();
        self.on_accent_image(url, bytes);
    }

    pub(crate) fn on_youtube_now_playing(&self, playback: web::YouTubePlayback) {
        let ivars = self.ivars();
        let thumb = playback.thumbnail_url();
        let stale = ivars
            .media
            .youtube_artwork
            .borrow()
            .as_ref()
            .is_some_and(|(url, _)| Some(url) != thumb.as_ref());
        if stale {
            *ivars.media.youtube_artwork.borrow_mut() = None;
        }
        if let Some(url) = thumb
            && ivars.media.youtube_artwork.borrow().is_none()
        {
            load_image(url, AppDelegate::on_youtube_artwork);
        }
        let (position, duration) = (playback.position, playback.duration);
        *ivars.media.youtube_playback.borrow_mut() = playback;
        self.update_mini_player();
        self.on_youtube_progress(position, duration);
    }

    pub(crate) fn on_youtube_artwork(&self, url: &str, bytes: Vec<u8>) {
        let ivars = self.ivars();
        if ivars
            .media
            .youtube_playback
            .borrow()
            .thumbnail_url()
            .as_deref()
            != Some(url)
        {
            return;
        }
        let Some(image) = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(&bytes))
        else {
            return;
        };
        *ivars.media.youtube_artwork.borrow_mut() = Some((url.to_owned(), image));
        self.update_mini_player();
    }

    /// The sidebar card shows what Music is playing while the YouTube section is shown; in the
    /// Music section YouTube Music's own player bar is on screen.
    pub(crate) fn update_now_playing(&self) {
        self.update_music_status_item();
        self.update_mini_player();
        let ivars = self.ivars();
        if let Some(bar) = ivars.bar.get() {
            let track = ivars.media.track.borrow();
            bar.set_music_playing(track.playing && !track.title.is_empty());
        }
        let Some(card) = ivars.now_playing.get() else {
            return;
        };
        let track = ivars.media.track.borrow();
        if track.title.is_empty() || ivars.mode.get() == Mode::Music {
            card.hide();
            return;
        }
        let artwork = ivars.media.artwork.borrow();
        card.show(
            &track.title,
            &track.artist,
            track.playing,
            artwork.as_ref().map(|(_, image)| &**image),
        );
    }

    /// The Dock icon's menu: what YouTube Music is on, with its controls. `None` (only the
    /// standard Dock items) until Music has a track.
    pub(crate) fn music_dock_menu(&self) -> Option<Retained<NSMenu>> {
        let mtm = self.mtm();
        let track = self.ivars().media.track.borrow();
        if track.title.is_empty() {
            return None;
        }
        let menu = ui::menu(mtm, "DooTube");
        // Dock menus don't validate their items, so titles and states are set here.
        menu.setAutoenablesItems(false);
        let heading = if track.artist.is_empty() {
            track.title.clone()
        } else {
            format!("{} – {}", track.title, track.artist)
        };
        let now_playing = ui::menu_item(mtm, &heading, None, "", None);
        now_playing.setEnabled(false);
        menu.addItem(&now_playing);
        for (title, action) in [
            (
                if track.playing { "Pause" } else { "Play" },
                sel!(musicPlayPause:),
            ),
            ("Next", sel!(musicNext:)),
            ("Previous", sel!(musicPrevious:)),
        ] {
            menu.addItem(&ui::menu_item(mtm, title, Some(action), "", Some(self)));
        }
        Some(menu)
    }

    /// Presses YouTube Music's own player-bar button; the Music section keeps its page and
    /// player while the YouTube section is shown.
    pub(crate) fn music_control(&self, action: &str) {
        if let Some(pane) = self.pane(Mode::Music) {
            run_js(&pane.web, &web::music_control_script(action));
        }
    }

    /// Matches the content background, and with it the strip behind the toolbar, to the active page.
    pub(crate) fn update_backdrop(&self) {
        if let Some(layer) = self.ivars().container.get().and_then(|view| view.layer()) {
            let color = self
                .active()
                .map(|pane| unsafe { pane.web.underPageBackgroundColor() })
                .unwrap_or_else(cinema_bar::background_color);
            layer.setBackgroundColor(Some(&color.CGColor()));
        }
    }

    /// Shows the active pane's page, or its loading/failure state, and hides the other pane.
    pub(crate) fn show_active_pane(&self) {
        let active_mode = self.ivars().mode.get();
        let ivars = self.ivars();
        if let Some(root) = ivars.window.get().and_then(|window| window.contentView()) {
            root.layoutSubtreeIfNeeded();
        }
        for mode in Mode::ALL {
            if let Some(pane) = self.pane(mode) {
                if mode == active_mode
                    && let Some(container) = ivars.container.get()
                    && unsafe { pane.web.superview() }
                        .is_some_and(|parent| std::ptr::eq(&*parent, &**container))
                {
                    // Hidden provider panes can retain their initial zero-size viewport.
                    // The fullscreen stage owns its own geometry while the pane is detached.
                    let bounds = container.bounds();
                    if pane.web.frame() != bounds {
                        pane.web.setFrame(bounds);
                    }
                }
                pane.web
                    .setHidden(mode != active_mode || !pane.loaded.get());
            }
        }
        let (Some(pane), Some(placeholder)) = (self.active(), self.ivars().placeholder.get())
        else {
            return;
        };
        if pane.loaded.get() {
            placeholder.hide();
        } else if pane.failed.get() && pane.stopped.get() {
            placeholder.show_failure(
                "exclamationmark.triangle",
                "A Problem Repeatedly Occurred",
                &format!(
                    "{} stopped working more than once. Try again to reload it.",
                    active_mode.label()
                ),
            );
        } else if pane.failed.get() {
            placeholder.show_failure(
                "wifi.exclamationmark",
                &format!("Can't Reach {}", active_mode.label()),
                "Check your internet connection, then try again.",
            );
        } else {
            placeholder.show_loading(&format!("Loading {}", active_mode.label()));
        }
    }

    /// Pauses the other section when one starts making sound, so only one plays at a time.
    pub(crate) fn on_audible_playback(&self, web: &WKWebView, title: String) {
        let Some(mode) = self.mode_of(web) else {
            return;
        };
        if let Some(pane) = self.pane(mode) {
            *pane.now_playing.borrow_mut() = Some(title).filter(|title| !title.trim().is_empty());
        }
        for other in Mode::ALL.into_iter().filter(|other| *other != mode) {
            if let Some(pane) = self.pane(other) {
                unsafe { pane.web.pauseAllMediaPlaybackWithCompletionHandler(None) };
            }
        }
        if mode == self.ivars().mode.get() {
            self.update_window_title();
        }
    }

    /// Leaves Picture in Picture wherever it is active, otherwise floats the active section's video.
    pub(crate) fn toggle_picture_in_picture(&self) {
        let pane = Mode::ALL
            .into_iter()
            .filter_map(|mode| self.pane(mode))
            .find(|pane| pane.pip_active.get())
            .or_else(|| self.active());
        let Some(pane) = pane else {
            return;
        };
        let this = self.retain();
        let block = RcBlock::new(move |result: *mut AnyObject, error: *mut NSError| {
            if let Some(error) = unsafe { error.as_ref() } {
                this.show_notice(&format!(
                    "Picture in Picture didn't start: {}",
                    error.localizedDescription()
                ));
                return;
            }
            let status = unsafe { result.as_ref() }
                .and_then(|result| result.downcast_ref::<NSString>())
                .map(|status| status.to_string());
            match status.as_deref() {
                Some("none") => this.show_notice("Open a video to use Picture in Picture."),
                Some("notstarted") => {
                    this.show_notice("Start the video, then use Picture in Picture.")
                }
                Some("unsupported") => {
                    this.show_notice("This video can't play in Picture in Picture.")
                }
                // "enter"/"exit": the outcome arrives as a `pip` or `pipfailed` page message.
                _ => {}
            }
        });
        unsafe {
            pane.web
                .evaluateJavaScript_completionHandler(&ns(&web::toggle_pip_script()), Some(&block));
        }
    }

    /// Changes the active section's video speed and reports the new rate.
    pub(crate) fn change_speed(&self, delta: f64) {
        let Some(pane) = self.active() else {
            return;
        };
        let this = self.retain();
        let block = RcBlock::new(move |result: *mut AnyObject, _error: *mut NSError| {
            let rate = unsafe { result.as_ref() }
                .and_then(|result| result.downcast_ref::<NSNumber>())
                .map_or(0., |rate| rate.doubleValue());
            if rate > 0. {
                if this.ivars().mode.get() == Mode::YouTube
                    && power_prefs::speed_enabled()
                    && let Some(youtube) = this.pane(Mode::YouTube)
                    && power_prefs::set_number("speed", serde_json::json!(rate)).is_ok()
                {
                    power::update(&youtube.web, this.mtm());
                    this.refresh_settings();
                }
                this.show_notice(&format!("Speed {rate}×"));
            } else {
                this.show_notice("Open a video to change its speed.");
            }
        });
        unsafe {
            pane.web.evaluateJavaScript_completionHandler(
                &ns(&web::change_speed_script(delta)),
                Some(&block),
            );
        }
    }
}
