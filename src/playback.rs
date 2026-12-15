//! Playback settings applied in the page (resume, focus, quality) and the sleep timer.

use super::*;
use objc2_foundation::NSUserDefaults;

const RESUME_KEY: &str = "ResumeVideos";
const FOCUS_KEY: &str = "FocusMode";
const QUALITY_KEY: &str = "VideoQuality";
/// Sleep timer choice that waits for the playing video or track to end.
pub(crate) const SLEEP_END_OF_TRACK: isize = -1;
/// Sleep timer menu choices: title and minutes (or [`SLEEP_END_OF_TRACK`]; 0 is off).
pub(crate) const SLEEP_CHOICES: [(&str, isize); 6] = [
    ("Off", 0),
    ("15 Minutes", 15),
    ("30 Minutes", 30),
    ("45 Minutes", 45),
    ("1 Hour", 60),
    ("End of Current Video or Track", SLEEP_END_OF_TRACK),
];

/// The page settings, from user defaults. Resume is on until turned off.
pub(crate) fn page_prefs() -> web::PagePrefs {
    let defaults = NSUserDefaults::standardUserDefaults();
    let resume = ns(RESUME_KEY);
    let quality = defaults
        .stringForKey(&ns(QUALITY_KEY))
        .map(|quality| quality.to_string())
        .unwrap_or_default();
    web::PagePrefs {
        resume: defaults.objectForKey(&resume).is_none() || defaults.boolForKey(&resume),
        focus: defaults.boolForKey(&ns(FOCUS_KEY)),
        quality: web::QUALITIES
            .iter()
            .map(|(_, level)| *level)
            .find(|level| *level == quality)
            .unwrap_or(""),
        hide_shorts: settings::flag(settings::HIDE_SHORTS),
        sponsorblock: settings::flag(settings::SPONSORBLOCK),
        ab_loop: settings::flag(settings::LOOP),
        default_speed: power_prefs::speed_enabled(),
        audio_only: settings::flag(settings::AUDIO_ONLY),
    }
}

/// Installs the document-start scripts, with the current settings, into the panes' shared
/// content controller.
pub(crate) fn install_page_scripts(controller: &WKUserContentController, mtm: MainThreadMarker) {
    unsafe {
        controller.removeAllUserScripts();
        let script = WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
            WKUserScript::alloc(mtm),
            &ns(&web::page_script(page_prefs())),
            WKUserScriptInjectionTime::AtDocumentStart,
            true,
        );
        controller.addUserScript(&script);
        power::install(controller, mtm);
        // All frames: parts of Google's sign-in render in iframes.
        let passkeys = WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
            WKUserScript::alloc(mtm),
            &ns(&web::sign_in_passkey_script()),
            WKUserScriptInjectionTime::AtDocumentStart,
            false,
        );
        controller.addUserScript(&passkeys);
    }
}

impl AppDelegate {
    /// Saves a changed setting, then applies it to open pages and to the pages opened next.
    pub(crate) fn apply_page_prefs(&self) {
        let Some(pane) = self.pane(Mode::YouTube) else {
            return;
        };
        let controller = unsafe { pane.web.configuration().userContentController() };
        install_page_scripts(&controller, self.mtm());
        power::update(&pane.web, self.mtm());
        self.refresh_settings();
        for mode in Mode::ALL {
            if let Some(pane) = self.pane(mode) {
                run_js(&pane.web, &web::set_prefs_script(page_prefs()));
            }
        }
    }

    pub(crate) fn toggle_resume(&self) {
        NSUserDefaults::standardUserDefaults()
            .setBool_forKey(!page_prefs().resume, &ns(RESUME_KEY));
        self.apply_page_prefs();
    }

    pub(crate) fn toggle_focus(&self) {
        let focus = !page_prefs().focus;
        NSUserDefaults::standardUserDefaults().setBool_forKey(focus, &ns(FOCUS_KEY));
        self.apply_page_prefs();
        self.show_notice(if focus {
            "Focus Mode: comments and suggested videos are hidden."
        } else {
            "Focus Mode is off."
        });
    }

    pub(crate) fn toggle_audio_only(&self) {
        let next = !settings::flag(settings::AUDIO_ONLY);
        settings::set_flag(settings::AUDIO_ONLY, next);
        self.apply_page_prefs();
        self.apply_toolbar_appearance();
        self.update_mini_player();
        if next
            && !self.mini_player_visible()
            && !self.ivars().youtube_playback.borrow().video_id.is_empty()
        {
            self.toggle_mini_player();
        }
        self.show_notice(if next {
            "Audio-Only Mode: YouTube video stage collapsed."
        } else {
            "Audio-Only Mode is off."
        });
    }

    /// Chooses [`web::QUALITIES`] entry `index`; it applies from the next video.
    pub(crate) fn set_quality(&self, index: isize) {
        let Some((title, level)) = usize::try_from(index)
            .ok()
            .and_then(|index| web::QUALITIES.get(index))
        else {
            return;
        };
        unsafe {
            NSUserDefaults::standardUserDefaults()
                .setObject_forKey(Some(&*ns(level)), &ns(QUALITY_KEY));
        }
        self.apply_page_prefs();
        self.show_notice(&if level.is_empty() {
            "YouTube chooses the video quality.".to_owned()
        } else {
            format!("Videos play at {title} or the best below it, from the next video.")
        });
    }

    pub(crate) fn quality_index(&self) -> isize {
        let quality = page_prefs().quality;
        web::QUALITIES
            .iter()
            .position(|(_, level)| *level == quality)
            .map_or(0, |index| index as isize)
    }

    /// Starts, changes, or (with 0) stops the sleep timer.
    pub(crate) fn set_sleep_timer(&self, choice: isize) {
        let ivars = self.ivars();
        self.cancel_sleep_timer_delay();
        ivars.sleep_choice.set(choice);
        // The track to wait out; `None` waits for the next one to start first.
        *ivars.sleep_track.borrow_mut() = Some(ivars.track.borrow().title.clone())
            .filter(|title| !title.is_empty() && ivars.track.borrow().playing);
        match choice {
            0 => self.show_notice("Sleep timer is off."),
            SLEEP_END_OF_TRACK => {
                self.show_notice("Playback pauses when this video or track ends.")
            }
            minutes => {
                unsafe {
                    let _: () = msg_send![self, performSelector: sel!(sleepTimerFired:),
                        withObject: Option::<&AnyObject>::None, afterDelay: minutes as f64 * 60.];
                }
                self.show_notice(&format!("Playback pauses in {}.", sleep_title(minutes)));
            }
        }
    }

    fn cancel_sleep_timer_delay(&self) {
        unsafe {
            let _: () = msg_send![<NSObject as ClassType>::class(),
                cancelPreviousPerformRequestsWithTarget: self,
                selector: sel!(sleepTimerFired:), object: Option::<&AnyObject>::None];
        }
    }

    /// Pauses both sections and stops YouTube's own autoplay countdown.
    pub(crate) fn sleep_timer_fired(&self) {
        let ivars = self.ivars();
        self.cancel_sleep_timer_delay();
        ivars.sleep_choice.set(0);
        ivars.sleep_track.borrow_mut().take();
        self.cancel_auto_next();
        // The autoplay card appears just after a video ends, so look for it a few times.
        let cancel_autoplay = r#"for (const delay of [0, 400, 1500]) setTimeout(() =>
  document.querySelector(".ytp-autonav-endscreen-upnext-cancel-button")?.click(), delay)"#;
        for mode in Mode::ALL {
            if let Some(pane) = self.pane(mode) {
                unsafe { pane.web.pauseAllMediaPlaybackWithCompletionHandler(None) };
                run_js(&pane.web, cancel_autoplay);
            }
        }
        self.show_notice("Sleep timer paused playback.");
    }

    /// A YouTube video ended: `true` when the end-of-video sleep timer paused playback, so Up
    /// Next shouldn't continue.
    pub(crate) fn sleep_at_video_end(&self) -> bool {
        let waiting = self.ivars().sleep_choice.get() == SLEEP_END_OF_TRACK;
        if waiting {
            self.sleep_timer_fired();
        }
        waiting
    }

    /// YouTube Music's player bar reported `title`: the end-of-track timer pauses once it moves
    /// on from the track that was playing.
    // ponytail: Music swaps tracks without an `ended` event, so this pauses a moment into the
    // next track; watching the player's progress would pause right at the end.
    pub(crate) fn sleep_at_track_change(&self, title: &str) {
        let ivars = self.ivars();
        if ivars.sleep_choice.get() != SLEEP_END_OF_TRACK || title.is_empty() {
            return;
        }
        let waited = ivars.sleep_track.borrow().clone();
        match waited {
            None => *ivars.sleep_track.borrow_mut() = Some(title.to_owned()),
            Some(waited) if waited != title => self.sleep_timer_fired(),
            Some(_) => {}
        }
    }
}

fn sleep_title(minutes: isize) -> String {
    SLEEP_CHOICES
        .iter()
        .find(|(_, choice)| *choice == minutes)
        .map_or_else(
            || format!("{minutes} minutes"),
            |(title, _)| title.to_lowercase(),
        )
}
