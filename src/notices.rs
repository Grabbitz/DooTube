//! Notices.

use super::*;

impl AppDelegate {
    // Keep a displaced message below the page until the next notice, so typing
    // between suggestion replies never makes it jump back and forth.
    pub(crate) fn lower_notice(&self) {
        if let Some(bottom) = self.ivars().notice_bottom.get() {
            bottom.setActive(true);
        }
    }

    pub(crate) fn show_notice(&self, text: &str) {
        let short = text.chars().take(49).count() <= 48 && !ui::notice_symbol(text).1;
        self.present_notice(text, Some(if short { 2.6 } else { 5. }));
    }

    pub(crate) fn show_sticky_notice(&self, text: &str) {
        self.present_notice(text, None);
    }

    pub(crate) fn present_notice(&self, text: &str, hide_after: Option<f64>) {
        let Some(notice) = self.ivars().notice.get() else {
            return;
        };
        unsafe {
            let _: () = msg_send![
                <NSObject as ClassType>::class(),
                cancelPreviousPerformRequestsWithTarget: self,
                selector: sel!(hideNotice:),
                object: Option::<&AnyObject>::None
            ];
        }
        let ivars = self.ivars();
        if let Some(bottom) = ivars.notice_bottom.get() {
            bottom.setActive(
                ivars.auto_next.target.borrow().is_some()
                    || ivars
                        .suggestions
                        .get()
                        .is_some_and(|list| list.is_visible()),
            );
        }
        notice.undo.setHidden(true);
        notice.show(text);
        if let Some(delay) = hide_after {
            unsafe {
                let _: () = msg_send![
                    self,
                    performSelector: sel!(hideNotice:),
                    withObject: Option::<&AnyObject>::None,
                    afterDelay: delay
                ];
            }
        }
    }
}
