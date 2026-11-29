//! Checks GitHub for a newer DooTube release: once a day at launch, or from the app menu.

use super::*;
use objc2_foundation::NSUserDefaults;

const LATEST_RELEASE_API: &str = "https://api.github.com/repos/Grabbitz/DooTube/releases/latest";
const LATEST_RELEASE_PAGE: &str = "https://github.com/Grabbitz/DooTube/releases/latest";
const LAST_CHECK_KEY: &str = "LastUpdateCheck";
const CHECK_INTERVAL_SECONDS: f64 = 24. * 60. * 60.;

fn now_seconds() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0., |elapsed| elapsed.as_secs_f64())
}

impl AppDelegate {
    pub(crate) fn check_for_updates_on_launch(&self) {
        if !settings::flag(settings::CHECK_UPDATES) {
            return;
        }
        let defaults = NSUserDefaults::standardUserDefaults();
        if now_seconds() - defaults.doubleForKey(&ns(LAST_CHECK_KEY)) >= CHECK_INTERVAL_SECONDS {
            self.check_for_updates(false);
        }
    }

    /// Asks GitHub for the latest release tag; `manual` checks also say when DooTube is current
    /// or GitHub couldn't be reached, and open the release page when there is an update.
    pub(crate) fn check_for_updates(&self, manual: bool) {
        if manual && self.ivars().update_available.borrow().is_some() {
            self.open_release_page();
            return;
        }
        // ponytail: one small request a day, so a plain blocking fetch on a worker thread.
        std::thread::spawn(move || {
            let tag = NSURL::URLWithString(&ns(LATEST_RELEASE_API))
                .and_then(|url| NSData::dataWithContentsOfURL(&url))
                .and_then(|data| serde_json::from_slice::<serde_json::Value>(&data.to_vec()).ok())
                .and_then(|release| release.get("tag_name")?.as_str().map(str::to_owned));
            on_main(move |this| this.on_latest_release(tag, manual));
        });
    }

    fn on_latest_release(&self, tag: Option<String>, manual: bool) {
        let current = env!("CARGO_PKG_VERSION");
        let Some(tag) = tag else {
            if manual {
                self.show_notice("Couldn't reach GitHub to check for updates.");
            }
            return;
        };
        NSUserDefaults::standardUserDefaults().setDouble_forKey(now_seconds(), &ns(LAST_CHECK_KEY));
        if !is_newer_version(&tag, current) {
            if manual {
                self.show_notice(&format!("DooTube {current} is the latest version."));
            }
            return;
        }
        let version = tag.trim_start_matches('v').to_owned();
        *self.ivars().update_available.borrow_mut() = Some(version.clone());
        if manual {
            self.open_release_page();
        } else {
            self.show_sticky_notice(&format!(
                "DooTube {version} is available. Choose DooTube → Download DooTube {version}… to get it."
            ));
        }
    }

    fn open_release_page(&self) {
        if let Some(url) = NSURL::URLWithString(&ns(LATEST_RELEASE_PAGE))
            && !NSWorkspace::sharedWorkspace().openURL(&url)
        {
            self.show_notice("Couldn't open your browser.");
        }
    }

    /// Title of the app menu's update item.
    pub(crate) fn update_menu_title(&self) -> String {
        match self.ivars().update_available.borrow().as_deref() {
            Some(version) => format!("Download DooTube {version}…"),
            None => "Check for Updates…".to_owned(),
        }
    }
}
