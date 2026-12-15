//! Sparkle's standard UI owns release notes, download, verification, install and relaunch.
use super::*;
use objc2::runtime::AnyClass;
use objc2_foundation::NSBundle;

impl AppDelegate {
    pub(crate) fn start_updater(&self) {
        // Load only the framework embedded in this bundle, not a system-wide copy.
        let Some(framework) = NSBundle::mainBundle()
            .privateFrameworksPath()
            .and_then(|path| NSBundle::bundleWithPath(&ns(&format!("{path}/Sparkle.framework"))))
        else {
            return;
        };
        unsafe {
            if !framework.load() {
                return;
            }
            let Some(class) = AnyClass::get(c"SPUStandardUpdaterController") else {
                return;
            };
            let allocated: objc2::rc::Allocated<AnyObject> = msg_send![class, alloc];
            let controller: Retained<AnyObject> = msg_send![allocated,
                initWithStartingUpdater: false,
                updaterDelegate: None::<&AnyObject>,
                userDriverDelegate: None::<&AnyObject>
            ];
            self.ivars().updater.set(controller.clone()).ok();
            self.sync_update_checks();
            let _: () = msg_send![&controller, startUpdater];
        }
    }

    pub(crate) fn sync_update_checks(&self) {
        if let Some(controller) = self.ivars().updater.get() {
            unsafe {
                let updater: Retained<AnyObject> = msg_send![controller, updater];
                let _: () = msg_send![&updater, setAutomaticallyChecksForUpdates: settings::flag(settings::CHECK_UPDATES)];
            }
        }
    }

    pub(crate) fn check_for_updates(&self) {
        if let Some(controller) = self.ivars().updater.get() {
            unsafe {
                let _: () = msg_send![controller, checkForUpdates: None::<&AnyObject>];
            }
        } else {
            self.show_notice("Updater unavailable. Reinstall DooTube from the official release.");
        }
    }
}
