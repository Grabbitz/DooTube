//! Optional playback extras, each off until turned on in Settings → Playback: SponsorBlock
//! skipping, an A–B loop, frame capture, and shortcuts that work in any app.

use super::*;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSPasteboard};
use objc2_foundation::NSDictionary;
use objc2_web_kit::WKMediaPlaybackState;
use std::sync::LazyLock;

static SPONSORBLOCK_HTTP: LazyLock<ureq::Agent> =
    LazyLock::new(|| power_services::http_agent(Duration::from_secs(5)));

// Carbon's hot keys: the one macOS API for app shortcuts that work while another app is active,
// without asking for Accessibility access.
#[repr(C)]
struct EventTypeSpec {
    class: u32,
    kind: u32,
}

#[repr(C)]
#[derive(Default)]
struct HotKeyId {
    signature: u32,
    id: u32,
}

type EventHandler = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: EventHandler,
        count: u32,
        types: *const EventTypeSpec,
        user_data: *mut c_void,
        out: *mut *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        code: u32,
        modifiers: u32,
        id: HotKeyId,
        target: *mut c_void,
        options: u32,
        out: *mut *mut c_void,
    ) -> i32;
    fn UnregisterEventHotKey(hot_key: *mut c_void) -> i32;
    fn GetEventParameter(
        event: *mut c_void,
        name: u32,
        kind: u32,
        actual_kind: *mut u32,
        size: usize,
        actual_size: *mut usize,
        data: *mut c_void,
    ) -> i32;
}

const fn four_cc(code: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*code)
}

/// ⌃⌥⌘ with P, ], and [ (virtual key codes): play/pause, next, previous.
const SHORTCUTS: [(u32, u32, &str); 3] =
    [(35, 1, "playpause"), (30, 2, "next"), (33, 3, "previous")];
const CONTROL_OPTION_COMMAND: u32 = 0x1000 | 0x0800 | 0x0100;

unsafe extern "C" fn on_hot_key(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
    let mut id = HotKeyId::default();
    let status = unsafe {
        GetEventParameter(
            event,
            four_cc(b"----"),
            four_cc(b"hkid"),
            std::ptr::null_mut(),
            size_of::<HotKeyId>(),
            std::ptr::null_mut(),
            (&raw mut id).cast(),
        )
    };
    let Some((_, _, action)) = SHORTCUTS.iter().find(|(_, number, _)| *number == id.id) else {
        return status;
    };
    // Carbon delivers application events on the main thread.
    if let Some(mtm) = MainThreadMarker::new()
        && let Some(delegate) = NSApplication::sharedApplication(mtm).delegate()
        && let Some(this) = AsRef::<AnyObject>::as_ref(&*delegate).downcast_ref::<AppDelegate>()
    {
        this.global_media_key(action);
    }
    0
}

/// Plays, pauses, or skips the YouTube video (the first or playing one).
fn video_control_script(action: &str) -> String {
    format!(
        r#"(() => {{
  const videos = [...document.querySelectorAll("video")].filter((video) => video.readyState > 0);
  const video = videos.find((video) => !video.paused) || videos[0];
  if (!video) return false;
  const action = {action:?};
  if (action === "playpause") video.paused ? video.play() : video.pause();
  else if (action === "next") document.querySelector(".ytp-next-button")?.click();
  else video.currentTime = Math.max(0, video.currentTime - 10);
  return true;
}})()"#
    )
}

impl AppDelegate {
    /// The page asks for `id`'s sponsor segments; they arrive later through `__dootubeSegments`.
    pub(crate) fn on_segments_request(&self, id: String) {
        if !settings::flag(settings::SPONSORBLOCK) || !core::is_plain_video_id(&id) {
            return;
        }
        let url = core::sponsorblock_url(&core::sha256_prefix4(&id));
        std::thread::spawn(move || {
            let Ok(mut response) = SPONSORBLOCK_HTTP.get(&url).call() else {
                return;
            };
            if !response.status().is_success() {
                return;
            }
            let Ok(bytes) = response
                .body_mut()
                .with_config()
                .limit(1_048_576)
                .read_to_vec()
            else {
                return;
            };
            on_main(move |this| {
                let segments = core::parse_skip_segments(&bytes, &id);
                let (Some(pane), Ok(id), Ok(list)) = (
                    this.pane(Mode::YouTube),
                    serde_json::to_string(&id),
                    serde_json::to_string(&segments),
                ) else {
                    return;
                };
                run_js(
                    &pane.web,
                    &format!("window.__dootubeSegments && window.__dootubeSegments({id}, {list})"),
                );
            });
        });
    }

    pub(crate) fn on_segment_skipped(&self, seconds: f64) {
        self.show_notice(&format!(
            "Skipped {} of sponsor content.",
            match seconds.round() as u64 {
                seconds @ 0..60 => format!("{seconds} seconds"),
                seconds => format!("{} min {} s", seconds / 60, seconds % 60),
            }
        ));
    }

    /// `a` marks the loop's start, `b` its end, `clear` ends the loop.
    pub(crate) fn loop_command(&self, command: &'static str) {
        let Some(pane) = self.active() else {
            return;
        };
        let this = self.retain();
        let block = RcBlock::new(move |result: *mut AnyObject, _error: *mut NSError| {
            let reply = unsafe { result.as_ref() }
                .and_then(|value| value.downcast_ref::<NSString>())
                .map(|value| value.to_string())
                .unwrap_or_default();
            let parts: Vec<f64> = reply
                .split(':')
                .skip(1)
                .filter_map(|part| part.parse().ok())
                .collect();
            let fmt = |s: f64| core::format_clock(s.max(0.) as u64);
            let text = match (reply.split(':').next(), parts.as_slice()) {
                (Some("a"), [a]) => format!("Loop starts at {}. Mark its end with ⌥⌘].", fmt(*a)),
                (Some("b"), [a, b]) => format!("Looping {}–{}. ⌥⌘\\ stops.", fmt(*a), fmt(*b)),
                (Some("needa"), _) => "Mark the loop's start first (⌥⌘[), then its end.".to_owned(),
                (Some("clear"), _) => "Loop cleared.".to_owned(),
                _ => "Open a video to loop part of it.".to_owned(),
            };
            this.show_notice(&text);
        });
        unsafe {
            pane.web.evaluateJavaScript_completionHandler(
                &ns(&format!(
                    "window.__dootubeLoop ? window.__dootubeLoop({command:?}) : ''"
                )),
                Some(&block),
            );
        }
    }

    /// Saves the playing video's picture as a PNG in Pictures/DooTube and copies it.
    pub(crate) fn capture_frame(&self) {
        let Some(pane) = self.active() else {
            return;
        };
        let script = r#"(() => {
  const videos = [...document.querySelectorAll("video")].filter((video) => video.readyState > 1);
  const video = videos.find((video) => !video.paused) || videos[0];
  if (!video) return "";
  const r = video.getBoundingClientRect();
  const title = (navigator.mediaSession && navigator.mediaSession.metadata && navigator.mediaSession.metadata.title) || document.title;
  return JSON.stringify({ x: r.left, y: r.top, width: r.width, height: r.height, title, time: video.currentTime });
})()"#;
        let this = self.retain();
        let web = pane.web.clone();
        let block = RcBlock::new(move |result: *mut AnyObject, _error: *mut NSError| {
            let info = unsafe { result.as_ref() }
                .and_then(|value| value.downcast_ref::<NSString>())
                .and_then(|value| {
                    serde_json::from_str::<serde_json::Value>(&value.to_string()).ok()
                });
            let Some(info) = info else {
                this.show_notice("Open a video to capture a frame.");
                return;
            };
            let number = |key: &str| info.get(key).and_then(|value| value.as_f64()).unwrap_or(0.);
            let rect = NSRect::new(
                NSPoint::new(number("x"), number("y")),
                NSSize::new(number("width"), number("height")),
            );
            if rect.size.width < 2. || rect.size.height < 2. {
                this.show_notice("Open a video to capture a frame.");
                return;
            }
            let title = info
                .get("title")
                .and_then(|title| title.as_str())
                .unwrap_or("");
            let name = core::frame_file_name(
                &clean_page_title(title).unwrap_or_else(|| title.to_owned()),
                number("time"),
            );
            let config = unsafe { WKSnapshotConfiguration::new(this.mtm()) };
            unsafe {
                config.setRect(rect);
                // Full resolution: one image point per page point, at the screen's scale.
                config.setSnapshotWidth(Some(&NSNumber::new_f64(rect.size.width)));
            }
            let saver = this.clone();
            let done = RcBlock::new(move |image: *mut NSImage, _error: *mut NSError| {
                match unsafe { image.as_ref() } {
                    Some(image) => saver.save_frame(image, &name),
                    None => saver.show_notice("Couldn't capture that frame."),
                }
            });
            unsafe { web.takeSnapshotWithConfiguration_completionHandler(Some(&config), &done) };
        });
        unsafe {
            pane.web
                .evaluateJavaScript_completionHandler(&ns(script), Some(&block));
        }
    }

    fn save_frame(&self, image: &NSImage, name: &str) {
        let png = image
            .TIFFRepresentation()
            .and_then(|tiff| NSBitmapImageRep::imageRepWithData(&tiff))
            .and_then(|rep| unsafe {
                rep.representationUsingType_properties(
                    NSBitmapImageFileType::PNG,
                    &NSDictionary::new(),
                )
            });
        let folder = std::env::var_os("HOME")
            .map(|home| std::path::PathBuf::from(home).join("Pictures/DooTube"));
        let (Some(png), Some(folder)) = (png, folder) else {
            self.show_notice("Couldn't capture that frame.");
            return;
        };
        let name = match core::write_frame(&folder, name, &png.to_vec()) {
            Ok(name) => name,
            Err(error) => {
                self.show_notice(&format!("Couldn't save the frame: {error}"));
                return;
            }
        };
        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard.clearContents();
        let copied =
            pasteboard.writeObjects(&NSArray::from_slice(&[ProtocolObject::from_ref(image)]));
        let detail = if copied { " and copied it" } else { "" };
        self.show_notice(&format!("Saved {name} to Pictures → DooTube{detail}."));
    }

    /// Registers or removes the any-app shortcuts to match Settings.
    pub(crate) fn update_global_shortcuts(&self) {
        let ivars = self.ivars();
        for hot_key in ivars.hot_keys.borrow_mut().drain(..) {
            unsafe { UnregisterEventHotKey(hot_key) };
        }
        if !settings::flag(settings::GLOBAL_KEYS) {
            return;
        }
        let target = unsafe { GetApplicationEventTarget() };
        if !ivars.hot_key_handler.replace(true) {
            let pressed = EventTypeSpec {
                class: four_cc(b"keyb"),
                kind: 5,
            };
            unsafe {
                InstallEventHandler(
                    target,
                    on_hot_key,
                    1,
                    &pressed,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
        }
        let mut taken = 0;
        for (code, number, _) in SHORTCUTS {
            let mut hot_key = std::ptr::null_mut();
            let id = HotKeyId {
                signature: four_cc(b"DooT"),
                id: number,
            };
            let status = unsafe {
                RegisterEventHotKey(code, CONTROL_OPTION_COMMAND, id, target, 0, &mut hot_key)
            };
            if status == 0 {
                ivars.hot_keys.borrow_mut().push(hot_key);
            } else {
                taken += 1;
            }
        }
        if taken > 0 {
            self.show_notice("Another app already uses some of the ⌃⌥⌘ shortcuts.");
        }
    }

    fn global_media_key(&self, action: &'static str) {
        let Some(youtube) = self.pane(Mode::YouTube) else {
            return;
        };
        let this = self.retain();
        let block = RcBlock::new(move |state| {
            let target = shortcut_target(
                this.ivars().mode.get(),
                state == WKMediaPlaybackState::Playing,
                this.ivars().media.track.borrow().playing,
            );
            match target {
                Mode::Music => this.music_control(action),
                Mode::YouTube => {
                    if let Some(pane) = this.pane(Mode::YouTube) {
                        run_js(&pane.web, &video_control_script(action));
                    }
                }
            }
        });
        unsafe {
            youtube
                .web
                .requestMediaPlaybackStateWithCompletionHandler(&block)
        };
    }
}

fn shortcut_target(active: Mode, youtube_playing: bool, music_playing: bool) -> Mode {
    match (youtube_playing, music_playing) {
        (true, false) => Mode::YouTube,
        (false, true) => Mode::Music,
        _ => active,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sponsorblock_hash_prefix_is_sha256() {
        // The published test vector: SHA-256("abc") = ba7816bf….
        assert_eq!(core::sha256_prefix4("abc"), "ba78");
    }

    #[test]
    fn shortcuts_follow_playback_then_the_open_section() {
        for active in Mode::ALL {
            assert_eq!(shortcut_target(active, true, false), Mode::YouTube);
            assert_eq!(shortcut_target(active, false, true), Mode::Music);
            assert_eq!(shortcut_target(active, false, false), active);
            assert_eq!(shortcut_target(active, true, true), active);
        }
    }
}
