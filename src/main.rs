#![deny(unsafe_op_in_unsafe_fn)]
// The app delegate's `define_class!` recurses once per method.
#![recursion_limit = "256"]

mod account;
mod beta;
mod bookmarks;
mod cinema_bar;
mod core;
mod crash_log;
mod effects;
mod google_domains;
mod keychain;
mod lifecycle;
mod lists;
mod lyrics;
mod lyrics_sources;
mod mini_player;
mod motion;
mod music_pins;
mod music_resume;
mod navigation;
mod notices;
mod page_state;
mod palette;
mod panes;
mod playback;
mod power;
mod power_playlist;
mod power_prefs;
mod power_services;
mod queue;
mod settings;
mod sidebar;
mod status_item;
mod suggestions;
mod toolbar;
mod typography;
mod ui;
mod updates;
mod web;
mod window;

use block2::RcBlock;
use core::{
    AppState, DEFAULT_LIST, Navigation, clean_page_title, is_google_sign_in_url, is_music_url,
    is_supported_youtube_url, load_state, parse_input, resume_point, save_state, video_id,
};
use dispatch2::DispatchQueue;
use objc2::{
    AllocAnyThread, ClassType, DefinedClass, MainThreadOnly, Message, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject, Sel},
    sel,
};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameDarkAqua, NSApplication,
    NSApplicationActivationPolicy, NSApplicationDelegate, NSApplicationPresentationOptions,
    NSAutoresizingMaskOptions, NSBackingStoreType, NSBox, NSBoxType, NSButton, NSColor, NSControl,
    NSControlStateValueOff, NSControlStateValueOn, NSControlTextEditingDelegate, NSDragOperation,
    NSDraggingInfo, NSEvent, NSEventModifierFlags, NSEventType, NSImage, NSImageScaling,
    NSImageView, NSLayoutConstraint, NSMenu, NSMenuItem, NSPasteboardItem, NSPasteboardTypeURL,
    NSPasteboardWriting, NSResponder, NSScrollView, NSSearchFieldDelegate, NSStackView,
    NSTableColumn, NSTableColumnResizingOptions, NSTableView, NSTableViewColumnAutoresizingStyle,
    NSTableViewDataSource, NSTableViewDelegate, NSTableViewDropOperation, NSTableViewStyle, NSText,
    NSTextField, NSTextFieldDelegate, NSTitlePosition, NSToolbar, NSUserInterfaceLayoutOrientation,
    NSView, NSViewFrameDidChangeNotification, NSWindow, NSWindowCollectionBehavior,
    NSWindowDelegate, NSWindowOrderingMode, NSWindowStyleMask, NSWindowTitleVisibility,
    NSWindowToolbarStyle, NSWorkspace,
};
use objc2_foundation::{
    MainThreadMarker, NSArray, NSData, NSError, NSHTTPCookie, NSIndexSet, NSInteger,
    NSMutableIndexSet, NSNotification, NSNotificationCenter, NSNumber, NSObject, NSObjectProtocol,
    NSPoint, NSRect, NSSize, NSString, NSURL, NSURLRequest, NSValue, ns_string,
};
use objc2_quartz_core::{
    CABasicAnimation, CAGradientLayer, CAMediaTiming, CAMediaTimingFunction, CATransaction,
    CATransform3D, CATransform3DIdentity, NSValueCATransform3DAdditions,
    kCAMediaTimingFunctionEaseInEaseOut, kCAMediaTimingFunctionEaseOut,
};
use objc2_web_kit::{
    WKAudiovisualMediaTypes, WKContentWorld, WKHTTPCookieStore, WKHTTPCookieStoreObserver,
    WKNavigation, WKNavigationAction, WKNavigationActionPolicy, WKNavigationDelegate,
    WKNavigationType, WKScriptMessage, WKScriptMessageHandler, WKSnapshotConfiguration,
    WKUIDelegate, WKUserContentController, WKUserScript, WKUserScriptInjectionTime, WKWebView,
    WKWebViewConfiguration, WKWebsiteDataStore, WKWindowFeatures,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::HashMap,
    ffi::c_void,
    ptr::NonNull,
    time::{Duration, Instant},
};
use ui::ns;
use url::Url;
use web::{Mode, PageMessage, PageRect, Pane};

const SIGN_OUT_URL: &str = "https://www.youtube.com/logout";
/// Pasteboard type carrying the Up Next index of a row being dragged within the sidebar.
const UP_NEXT_DRAG_TYPE: &str = "com.dootube.up-next-index";
/// Tag for sidebar context-menu items, which act on the clicked row rather than the selection.
const CONTEXT_TAG: NSInteger = 1;
const OBSERVED_WEB_KEYS: [&str; 5] = [
    "URL",
    "title",
    "canGoBack",
    "canGoForward",
    "underPageBackgroundColor",
];
/// The HTTPS page URL of the main frame that posted `message`; `None` for subframes.
fn main_frame_url(message: &WKScriptMessage) -> Option<Url> {
    let frame = unsafe { message.frameInfo() };
    if !unsafe { frame.isMainFrame() } {
        return None;
    }
    let request = unsafe { frame.request() };
    request
        .URL()
        .and_then(|url| url.absoluteString())
        .and_then(|text| Url::parse(&text.to_string()).ok())
        .filter(|url| url.scheme() == "https")
}
fn is_youtube_main_frame(message: &WKScriptMessage) -> bool {
    main_frame_url(message).is_some_and(|url| url.host_str() == Some("www.youtube.com"))
}
fn is_music_main_frame(message: &WKScriptMessage) -> bool {
    main_frame_url(message).is_some_and(|url| url.host_str() == Some("music.youtube.com"))
}
fn is_video_fullscreen_main_frame(message: &WKScriptMessage) -> bool {
    main_frame_url(message).is_some_and(|url| {
        matches!(
            url.host_str(),
            Some("youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com")
        )
    })
}

fn exit_fullscreen_js(id: u64) -> String {
    format!("window.__dootubeExitFullscreen && window.__dootubeExitFullscreen({id})")
}
fn apply_fullscreen_js(ok: bool, id: u64) -> String {
    format!("window.__dootubeApplyFullscreen && window.__dootubeApplyFullscreen({ok}, {id})")
}

fn run_js(web: &WKWebView, script: &str) {
    unsafe { web.evaluateJavaScript_completionHandler(&ns(script), None) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Saved(usize),
    EmptyHint,
}

/// An sRGB color, each channel 0…1.
type Rgb = (f64, f64, f64);

/// Saved Up Next state. `Err` means the file was unreadable: it is left untouched and edits are blocked.
type Queue = Result<AppState, String>;

struct AppIvars {
    window: OnceCell<Retained<NSWindow>>,
    /// YouTube and YouTube Music panes, indexed by [`Mode::index`].
    panes: OnceCell<[Pane; 2]>,
    mode: Cell<Mode>,
    bar: OnceCell<cinema_bar::CinemaBar>,
    /// Where the bar and the page start below the window's top edge.
    toolbar_tops: OnceCell<[Retained<NSLayoutConstraint>; 2]>,
    /// The hidden bar is floating over the page for now.
    toolbar_peeking: Cell<bool>,
    suggestions: OnceCell<suggestions::Suggestions>,
    settings_ui: settings::SettingsUiState,
    toolbar_grip: OnceCell<Retained<NSBox>>,
    notice_bottom: OnceCell<Retained<NSLayoutConstraint>>,
    queue_drawer: OnceCell<ui::DrawerShell>,
    account: AccountState,
    fullscreen: lifecycle::FullscreenState,
    container: OnceCell<Retained<NSView>>,
    /// The accent-tinted frame around the page.
    backdrop: OnceCell<Retained<CAGradientLayer>>,
    sidebar: OnceCell<Retained<NSTableView>>,
    placeholder: OnceCell<ui::Placeholder>,
    notice: OnceCell<ui::Notice>,
    auto_next_notice: OnceCell<ui::AutoNextNotice>,
    /// The video link under the last right-click in a page, with its title if the page had one.
    context_link: RefCell<Option<(Url, Option<String>)>>,
    auto_next: AutoNextState,
    media: MediaState,
    now_playing: OnceCell<ui::NowPlayingCard>,
    music_status_item: RefCell<Option<Retained<objc2_app_kit::NSStatusItem>>>,
    /// Up Next thumbnails by URL, kept for the session; `None` while loading or after a failed
    /// download, so each is fetched at most once.
    thumbnails: RefCell<HashMap<String, Option<Retained<NSImage>>>>,
    syncing_selection: Cell<bool>,
    app_hidden: Cell<bool>,
    window_minimized: Cell<bool>,
    window_closed: Cell<bool>,
    queue: RefCell<Queue>,
    removed_video: RefCell<Option<(usize, core::QueueItem)>>,
    /// Up Next → Lists, rebuilt whenever the lists change.
    lists_menu: OnceCell<Retained<NSMenu>>,
    /// Links handed to DooTube before its window was built.
    pending_links: RefCell<Vec<String>>,
    mini_player: OnceCell<mini_player::MiniPlayer>,
    updater: OnceCell<Retained<AnyObject>>,
    /// The image the chrome's accent comes from, and accents found so far by image URL
    /// (`None` for a gray image).
    accent_source: RefCell<Option<String>>,
    accents: RefCell<HashMap<String, Option<Rgb>>>,
    /// The gap a dragged Up Next row was last over, for one haptic tap per gap.
    drop_row: Cell<NSInteger>,
    bookmarks_panel: OnceCell<bookmarks::BookmarksPanel>,
    lyrics_panel: OnceCell<lyrics::LyricsPanel>,
    palette: OnceCell<palette::Palette>,
    /// Carbon hot keys for the any-app shortcuts, and whether their handler is installed.
    hot_keys: RefCell<Vec<*mut c_void>>,
    hot_key_handler: Cell<bool>,
}

#[derive(Default)]
struct AccountState {
    menu: RefCell<Option<Retained<NSMenu>>>,
    /// `None` until the cookie store has been read once.
    signed_in: Cell<Option<bool>>,
    identity: RefCell<Option<web::AccountIdentity>>,
    /// The active account's photo, once downloaded.
    photo: RefCell<Option<Retained<NSImage>>>,
    lookup_pending: Cell<bool>,
    lookup_attempted: Cell<bool>,
}

#[derive(Default)]
struct AutoNextState {
    target: RefCell<Option<(String, String)>>,
    fallback: RefCell<Option<(Url, String)>>,
    generation: Cell<u64>,
    seconds: Cell<u8>,
}

#[derive(Default)]
struct MediaState {
    /// YouTube Music's player-bar track; an empty title means nothing is loaded.
    track: RefCell<web::Track>,
    last_music_track: OnceCell<RefCell<Option<music_resume::LastMusicTrack>>>,
    /// A Music track restored by Continue Listening, to play once its page finishes loading.
    pending_music_play: RefCell<Option<String>>,
    /// Downloaded artwork for `track`, with the URL it came from.
    artwork: RefCell<Option<(String, Retained<NSImage>)>>,
    youtube_playback: RefCell<web::YouTubePlayback>,
    youtube_artwork: RefCell<Option<(String, Retained<NSImage>)>>,
    lyrics: RefCell<lyrics::LyricsState>,
    lyrics_generation: Cell<u64>,
    lyrics_position: Cell<u64>,
    /// The sleep timer: 0 off, minutes, or [`playback::SLEEP_END_OF_TRACK`].
    sleep_choice: Cell<isize>,
    /// The Music track the end-of-track timer waits out.
    sleep_track: RefCell<Option<String>>,
}

define_class!(
    /// Window that doesn't beep for keys a web page already acted on.
    #[unsafe(super(NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    pub(crate) struct QuietWindow;

    impl QuietWindow {
        // WebKit hands every key the page didn't cancel back up the responder chain; YouTube acts
        // on T, F, and other player keys without cancelling them, so AppKit would beep for each.
        #[unsafe(method(noResponderFor:))]
        fn no_responder_for(&self, selector: Sel) {
            let mut view = self
                .firstResponder()
                .and_then(|responder| responder.downcast::<NSView>().ok());
            while let Some(current) = view {
                if current.isKindOfClass(WKWebView::class()) {
                    if selector == sel!(keyDown:) {
                        return;
                    }
                    break;
                }
                view = unsafe { current.superview() };
            }
            unsafe { msg_send![super(self), noResponderFor: selector] }
        }
    }
);

define_class!(
    /// Provider web view whose context menu also offers DooTube's Up Next commands.
    #[unsafe(super(WKWebView, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct PageWebView;

    impl PageWebView {
        #[unsafe(method(willOpenMenu:withEvent:))]
        fn will_open_menu(&self, menu: &NSMenu, event: &NSEvent) {
            let _: () = unsafe { msg_send![super(self), willOpenMenu: menu, withEvent: event] };
            if let Some(delegate) = NSApplication::sharedApplication(self.mtm()).delegate() {
                let _: () = unsafe { msg_send![&*delegate, extendPageMenu: menu] };
            }
        }
    }
);

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = AppIvars]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _notification: &NSNotification) {
            self.apply_reduced_motion();
            self.build_window();
            self.update_global_shortcuts();
            self.update_music_status_item();
            let app = NSApplication::sharedApplication(self.mtm());
            let _: () = unsafe { msg_send![&app, setServicesProvider: self] };
            self.start_updater();
        }
        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _app: &NSApplication, urls: &NSArray<NSURL>) {
            for url in urls.iter() {
                if let Some(text) = url.absoluteString() {
                    self.open_link(&text.to_string());
                }
            }
        }
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn should_reopen(&self, _app: &NSApplication, _visible: bool) -> bool {
            self.on_window_reopen();
            true
        }
        #[unsafe(method_id(applicationDockMenu:))]
        fn dock_menu(&self, _app: &NSApplication) -> Option<Retained<NSMenu>> {
            self.music_dock_menu()
        }
        #[unsafe(method(applicationDidHide:))]
        fn did_hide(&self, _notification: &NSNotification) {
            self.on_application_hide();
        }
        #[unsafe(method(applicationDidUnhide:))]
        fn did_unhide(&self, _notification: &NSNotification) {
            self.on_application_unhide();
        }
    }

    unsafe impl WKUIDelegate for AppDelegate {
        #[unsafe(method_id(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
        unsafe fn create_web_view(
            &self,
            web_view: &WKWebView,
            _configuration: &WKWebViewConfiguration,
            action: &WKNavigationAction,
            _window_features: &WKWindowFeatures,
        ) -> Option<Retained<WKWebView>> {
            let request = unsafe { action.request() };
            let parsed = request
                .URL()
                .and_then(|url| url.absoluteString())
                .and_then(|text| Url::parse(&text.to_string()).ok());
            if let Some(url) = parsed.as_ref()
                && (is_google_sign_in_url(url) || is_supported_youtube_url(url))
            {
                unsafe { web_view.loadRequest(&request) };
            } else if unsafe { action.navigationType() } == WKNavigationType::LinkActivated
                && let (Some(target), Some(url)) = (request.URL(), parsed.as_ref())
                && matches!(url.scheme(), "http" | "https")
                && url.username().is_empty()
                && url.password().is_none()
                && url.port().is_none()
            {
                if NSWorkspace::sharedWorkspace().openURL(&target) {
                    self.show_notice("Opened in your browser.");
                } else {
                    self.show_notice("Couldn't open that link in your browser.");
                }
            } else {
                self.show_notice("Links that open a new window aren't supported in DooTube.");
            }
            None
        }
    }

    unsafe impl WKNavigationDelegate for AppDelegate {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        unsafe fn decide_navigation(
            &self,
            web_view: &WKWebView,
            action: &WKNavigationAction,
            decision: &block2::DynBlock<dyn Fn(WKNavigationActionPolicy)>,
        ) {
            let policy = self.navigation_policy(web_view, action);
            decision.call((policy,));
        }
        #[unsafe(method(webView:didCommitNavigation:))]
        fn did_commit_navigation(&self, web_view: &WKWebView, _navigation: Option<&WKNavigation>) {
            if self.ivars().fullscreen.mode.get().is_some()
                && self.ivars().fullscreen.mode.get() == self.mode_of(web_view)
            {
                self.exit_video_fullscreen(false);
            }
            if let Some(pane) = self.pane_of(web_view) {
                pane.loaded.set(true);
                pane.failed.set(false);
                if self.mode_of(web_view) == Some(Mode::YouTube) {
                    effects::tint_page_tools(web_view);
                }
                self.show_active_pane();
            }
        }
        #[unsafe(method(webView:didFinishNavigation:))]
        fn did_finish_navigation(&self, web_view: &WKWebView, _navigation: Option<&WKNavigation>) {
            self.refresh_sign_in_state();
            self.maybe_fetch_account_identity_in(web_view);
            if self.mode_of(web_view) == Some(Mode::Music) {
                let url = unsafe { web_view.URL() }
                    .and_then(|url| url.absoluteString())
                    .and_then(|text| Url::parse(&text.to_string()).ok());
                let loaded = url.as_ref().and_then(video_id);
                // A watch page finished loading: consume a pending restore for it, if any.
                if let Some(id) = loaded
                    && self.ivars().media.pending_music_play.borrow_mut().take() == Some(id.clone())
                {
                    run_js(web_view, &web::music_restore_play_script(&id));
                }
            }
        }
        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn did_fail_provisional(
            &self,
            web_view: &WKWebView,
            _navigation: Option<&WKNavigation>,
            error: &NSError,
        ) {
            self.on_load_error(web_view, error);
        }
        #[unsafe(method(webView:didFailNavigation:withError:))]
        fn did_fail_navigation(
            &self,
            web_view: &WKWebView,
            _navigation: Option<&WKNavigation>,
            error: &NSError,
        ) {
            self.on_load_error(web_view, error);
        }
        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn web_content_process_terminated(&self, web_view: &WKWebView) {
            self.on_web_process_ended(web_view);
        }
    }

    unsafe impl WKScriptMessageHandler for AppDelegate {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn did_receive_script_message(
            &self,
            _controller: &WKUserContentController,
            message: &WKScriptMessage,
        ) {
            let (Some(web), body) = (unsafe { message.webView() }, unsafe { message.body() }) else {
                return;
            };
            if unsafe { message.name() }.isEqualToString(ns_string!("dootubeTools")) {
                self.on_power_request(message, &web, &body);
                return;
            }
            if self.mode_of(&web).is_none() {
                return;
            }
            let report = body
                .downcast_ref::<NSString>()
                .and_then(|text| serde_json::from_str::<PageMessage>(&text.to_string()).ok());
            match report {
                Some(PageMessage::Fullscreen { active, rect, id })
                    if is_video_fullscreen_main_frame(message) =>
                {
                    self.on_video_fullscreen_message(&web, active, rect, id);
                }
                Some(PageMessage::Audible { title }) => self.on_audible_playback(&web, title),
                Some(PageMessage::PipFailed { reason }) => {
                    self.show_notice(&web::pip_failure_notice(&reason));
                }
                Some(PageMessage::Pip { active }) => {
                    if let Some(pane) = self.pane_of(&web) {
                        pane.pip_active.set(active);
                    }
                }
                Some(PageMessage::AccountIdentity { response })
                    if self.mode_of(&web).is_some()
                        && is_youtube_main_frame(message)
                        && self.ivars().account.signed_in.get() == Some(true)
                        && self.ivars().account.lookup_pending.get() =>
                {
                    self.ivars().account.lookup_pending.set(false);
                    let identity = web::parse_account_identity(&response);
                    let photo = identity.as_ref().and_then(|identity| identity.photo.clone());
                    *self.ivars().account.identity.borrow_mut() = identity;
                    *self.ivars().account.photo.borrow_mut() = None;
                    self.update_account_ui();
                    if let Some(url) = photo {
                        load_image(url, AppDelegate::on_account_photo);
                    }
                }
                Some(PageMessage::Progress { url, seconds, duration })
                    if self.mode_of(&web) == Some(Mode::YouTube) && is_youtube_main_frame(message) =>
                {
                    self.on_video_progress(&url, seconds, duration);
                }
                Some(PageMessage::VideoEnded { url })
                    if self.mode_of(&web) == Some(Mode::YouTube) && is_youtube_main_frame(message) =>
                {
                    if !self.sleep_at_video_end() {
                        self.on_video_ended(&url);
                    }
                }
                Some(PageMessage::ContextLink { url, title })
                    if is_youtube_main_frame(message) || is_music_main_frame(message) =>
                {
                    self.on_context_link(&url, title);
                }
                Some(PageMessage::NowPlaying(track))
                    if self.mode_of(&web) == Some(Mode::Music) && is_music_main_frame(message) =>
                {
                    self.on_now_playing(track);
                }
                Some(PageMessage::Segments { id })
                    if self.mode_of(&web) == Some(Mode::YouTube) && is_youtube_main_frame(message) =>
                {
                    self.on_segments_request(id);
                }
                Some(PageMessage::Skipped { seconds })
                    if self.mode_of(&web) == Some(Mode::YouTube) && is_youtube_main_frame(message) =>
                {
                    self.on_segment_skipped(seconds);
                }
                Some(PageMessage::MusicProgress { position, duration })
                    if self.mode_of(&web) == Some(Mode::Music) && is_music_main_frame(message) =>
                {
                    self.advance_lyrics(position);
                    self.on_music_progress(position, duration);
                }
                Some(PageMessage::YouTubeNowPlaying(playback))
                    if self.mode_of(&web) == Some(Mode::YouTube) && is_youtube_main_frame(message) =>
                {
                    self.on_youtube_now_playing(playback);
                }
                Some(PageMessage::Lyrics(report))
                    if self.mode_of(&web) == Some(Mode::Music) && is_music_main_frame(message) =>
                {
                    self.on_lyrics_message(report);
                }
                Some(PageMessage::AccountIdentity { .. })
                | Some(PageMessage::ContextLink { .. })
                | Some(PageMessage::Fullscreen { .. })
                | Some(PageMessage::NowPlaying(_))
                | Some(PageMessage::MusicProgress { .. })
                | Some(PageMessage::YouTubeNowPlaying(_))
                | Some(PageMessage::Lyrics(_))
                | Some(PageMessage::Segments { .. })
                | Some(PageMessage::Skipped { .. })
                | Some(PageMessage::Progress { .. })
                | Some(PageMessage::VideoEnded { .. })
                | None => {}
            }
        }
    }

    unsafe impl WKHTTPCookieStoreObserver for AppDelegate {
        #[unsafe(method(cookiesDidChangeInCookieStore:))]
        fn cookies_did_change(&self, _store: &WKHTTPCookieStore) {
            // Cookie changes arrive in bursts while pages load; read the store once things settle.
            unsafe {
                let _: () = msg_send![
                    <NSObject as ClassType>::class(),
                    cancelPreviousPerformRequestsWithTarget: self,
                    selector: sel!(refreshSignIn:),
                    object: Option::<&AnyObject>::None
                ];
                let _: () = msg_send![
                    self,
                    performSelector: sel!(refreshSignIn:),
                    withObject: Option::<&AnyObject>::None,
                    afterDelay: 0.5f64
                ];
            }
        }
    }

    unsafe impl NSWindowDelegate for AppDelegate {
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, notification: &NSNotification) {
            if notification.object().is_some_and(|window| self.is_mini_player(&window)) {
                self.on_mini_player_close();
            } else {
                self.on_window_close();
            }
        }
        #[unsafe(method(windowDidMove:))]
        fn window_did_move(&self, notification: &NSNotification) {
            if notification.object().is_some_and(|window| self.is_mini_player(&window)) {
                self.on_mini_player_moved();
            }
        }
        #[unsafe(method(windowDidResize:))]
        fn window_did_resize(&self, notification: &NSNotification) {
            let ivars = self.ivars();
            if let Some(window) = ivars.window.get()
                && notification.object().is_some_and(|object| {
                    std::ptr::eq(AsRef::<AnyObject>::as_ref(&**window), &*object)
                })
                && let Some(bar) = ivars.bar.get()
                && let Some(content) = window.contentView()
            {
                bar.set_window_width(content.bounds().size.width);
            }
        }
        #[unsafe(method(windowDidMiniaturize:))]
        fn window_did_miniaturize(&self, _notification: &NSNotification) {
            self.on_window_minimize();
        }
        #[unsafe(method(windowDidDeminiaturize:))]
        fn window_did_deminiaturize(&self, _notification: &NSNotification) {
            self.on_window_restore();
        }
        #[unsafe(method(windowWillEnterFullScreen:))]
        fn window_will_enter_full_screen(&self, _notification: &NSNotification) {
            self.ivars().fullscreen.native_fullscreen.set(true);
            self.prepare_window_fullscreen();
        }
        #[unsafe(method(windowDidExitFullScreen:))]
        fn window_did_exit_full_screen(&self, _notification: &NSNotification) {
            self.ivars().fullscreen.native_fullscreen.set(false);
            self.finish_window_fullscreen();
            self.exit_video_fullscreen_from_external_transition();
        }
        #[unsafe(method(window:willUseFullScreenPresentationOptions:))]
        fn window_will_use_full_screen_presentation_options(
            &self,
            _window: &NSWindow,
            _proposed_options: NSApplicationPresentationOptions,
        ) -> NSApplicationPresentationOptions {
            NSApplicationPresentationOptions::FullScreen
                | NSApplicationPresentationOptions::AutoHideToolbar
                | NSApplicationPresentationOptions::AutoHideMenuBar
        }
        #[unsafe(method(windowDidFailToEnterFullScreen:))]
        fn window_did_fail_to_enter_full_screen(&self, _window: &NSWindow) {
            self.ivars().fullscreen.native_fullscreen.set(false);
            self.finish_window_fullscreen();
            self.exit_video_fullscreen_from_external_transition();
        }
        #[unsafe(method(windowDidFailToExitFullScreen:))]
        fn window_did_fail_to_exit_full_screen(&self, _window: &NSWindow) {
            self.ivars().fullscreen.native_fullscreen.set(true);
            self.prepare_window_fullscreen();
        }
    }


    unsafe impl NSTableViewDataSource for AppDelegate {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn number_of_rows(&self, _table: &NSTableView) -> NSInteger {
            self.with_state(|state| state.up_next.len()).unwrap_or(0).max(1) as NSInteger
        }
        #[unsafe(method_id(tableView:pasteboardWriterForRow:))]
        fn pasteboard_writer(
            &self,
            _table: &NSTableView,
            row: NSInteger,
        ) -> Option<Retained<ProtocolObject<dyn NSPasteboardWriting>>> {
            self.saved_row_pasteboard_item(row)
                .map(ProtocolObject::from_retained)
        }
        #[unsafe(method(tableView:validateDrop:proposedRow:proposedDropOperation:))]
        fn validate_drop(
            &self,
            table: &NSTableView,
            info: &ProtocolObject<dyn NSDraggingInfo>,
            row: NSInteger,
            _operation: NSTableViewDropOperation,
        ) -> NSDragOperation {
            match self.drop_target(table, info, row) {
                Some(_) => {
                    self.haptic_for_drop_row(row);
                    // Always a gap between rows, never onto a row.
                    table.setDropRow_dropOperation(row, NSTableViewDropOperation::Above);
                    NSDragOperation::Move
                }
                None => NSDragOperation::None,
            }
        }
        #[unsafe(method(tableView:acceptDrop:row:dropOperation:))]
        fn accept_drop(
            &self,
            table: &NSTableView,
            info: &ProtocolObject<dyn NSDraggingInfo>,
            row: NSInteger,
            _operation: NSTableViewDropOperation,
        ) -> bool {
            self.ivars().drop_row.set(-1);
            match self.drop_target(table, info, row) {
                Some((from, to)) => {
                    self.haptic(objc2_app_kit::NSHapticFeedbackPattern::LevelChange);
                    self.change_queue(|state| state.move_item(from, to))
                }
                None => false,
            }
        }
    }

    unsafe impl NSControlTextEditingDelegate for AppDelegate {
        #[unsafe(method(controlTextDidBeginEditing:))]
        fn editing_started(&self, note: &NSNotification) {
            if let Some(bar) = self.ivars().bar.get()
                && note.object().is_some_and(|field| {
                    std::ptr::eq(AsRef::<AnyObject>::as_ref(&*bar.search), &*field)
                })
            {
                self.search_field_focused();
                self.show_recent_searches();
            }
        }
        #[unsafe(method(controlTextDidChange:))]
        fn control_text_did_change(&self, notification: &NSNotification) {
            if notification.object().is_some_and(|field| self.is_palette_field(&field)) {
                self.filter_command_palette();
            } else if notification.object().is_some_and(|field| self.is_lyrics_field(&field)) {
                self.refresh_lyrics_panel();
            } else if let Some(bar) = self.ivars().bar.get() {
                self.search_text_changed(bar.search.stringValue().to_string());
            }
        }
        #[unsafe(method(controlTextDidEndEditing:))]
        fn control_text_did_end_editing(&self, _notification: &NSNotification) {
            self.hide_suggestions();
        }
        // NSTextView in AppKit's declaration; only its pointer passes through here.
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn control_do_command(&self, control: &NSControl, _text_view: &NSText, command: Sel) -> bool {
            if self.is_palette_field(control.as_ref()) {
                self.command_palette_command(command)
            } else if self.is_lyrics_field(control.as_ref()) {
                if command == sel!(cancelOperation:) {
                    self.set_lyrics_visible(false);
                    true
                } else {
                    false
                }
            } else {
                self.search_command(command)
            }
        }
    }

    unsafe impl NSTextFieldDelegate for AppDelegate {}

    unsafe impl NSSearchFieldDelegate for AppDelegate {}

    unsafe impl NSTableViewDelegate for AppDelegate {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view_for_row(
            &self,
            _table: &NSTableView,
            _column: Option<&NSTableColumn>,
            row: NSInteger,
        ) -> Option<Retained<NSView>> {
            self.sidebar_view(row)
        }
        #[unsafe(method(tableView:heightOfRow:))]
        fn height_of_row(&self, table: &NSTableView, row: NSInteger) -> f64 {
            match self.row_at(row) {
                Some(Row::Saved(_)) => ui::SAVED_ROW_HEIGHT,
                Some(Row::EmptyHint) => ui::EMPTY_ROW_HEIGHT,
                _ => table.rowHeight(),
            }
        }
        #[unsafe(method(tableView:shouldSelectRow:))]
        fn should_select_row(&self, _table: &NSTableView, row: NSInteger) -> bool {
            matches!(self.row_at(row), Some(Row::Saved(_)))
        }
        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selection_did_change(&self, _notification: &NSNotification) {
            if self.ivars().syncing_selection.get() {
                return;
            }
            // Mouse clicks are handled by the table action so re-clicking a row also works.
            let mouse = NSApplication::sharedApplication(self.mtm())
                .currentEvent()
                .is_some_and(|event| {
                    matches!(event.r#type(), NSEventType::LeftMouseDown | NSEventType::LeftMouseUp)
                });
            if !mouse && let Some(table) = self.ivars().sidebar.get() {
                self.open_row(table.selectedRow());
            }
        }
    }

    impl AppDelegate {
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observe_value(
            &self,
            key_path: Option<&NSString>,
            object: Option<&AnyObject>,
            _change: Option<&AnyObject>,
            _context: *mut c_void,
        ) {
            let Some(web) = object.and_then(|object| object.downcast_ref::<WKWebView>()) else {
                return;
            };
            match key_path.map(|key| key.to_string()).as_deref() {
                Some("title") => self.on_page_title_changed(web),
                Some("underPageBackgroundColor") if self.is_active(web) => self.update_backdrop(),
                Some(_) if self.is_active(web) => {
                    if key_path.is_some_and(|key| key.to_string() == "URL") {
                        self.on_page_url_changed();
                    } else {
                        self.update_toolbar();
                    }
                }
                _ => {}
            }
        }
        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            self.validate(item)
        }
        #[unsafe(method(bookmarkTimestamp:))]
        fn action_bookmark_timestamp(&self, _sender: Option<&AnyObject>) {
            self.bookmark_timestamp();
        }
        #[unsafe(method(toggleBookmarksDrawer:))]
        fn action_toggle_bookmarks_drawer(&self, _sender: Option<&AnyObject>) {
            self.set_bookmarks_visible(!self.bookmarks_visible());
        }
        #[unsafe(method(bookmarkPanelActivate:))]
        fn action_bookmark_panel_activate(&self, sender: &NSControl) {
            self.bookmark_panel_activate(sender);
        }
        #[unsafe(method(bookmarkPanelDelete:))]
        fn action_bookmark_panel_delete(&self, sender: &NSControl) {
            self.bookmark_panel_delete(sender);
        }
        #[unsafe(method(copyBookmarksMarkdown:))]
        fn action_copy_bookmarks_markdown(&self, _sender: Option<&AnyObject>) {
            self.copy_bookmarks_markdown();
        }
        #[unsafe(method(exportBookmarksMarkdown:))]
        fn action_export_bookmarks_markdown(&self, _sender: Option<&AnyObject>) {
            self.export_bookmarks_markdown();
        }
        #[unsafe(method(toggleMusicPin:))]
        fn action_toggle_music_pin(&self, _sender: Option<&AnyObject>) {
            self.toggle_music_pin();
        }
        #[unsafe(method(searchSubmitted:))]
        fn action_search(&self, sender: &NSControl) {
            let text = sender.stringValue().to_string();
            self.hide_suggestions();
            if text.trim().is_empty() {
                return;
            }
            if self.navigate(&text)
                && let (Some(window), Some(pane)) = (self.ivars().window.get(), self.active())
            {
                if let Ok(Navigation::Search(query)) = parse_input(&text)
                    && let Some(list) = self.ivars().suggestions.get()
                {
                    list.remember(query);
                }
                window.makeFirstResponder(Some(&pane.web));
            }
        }
        #[unsafe(method(requestSuggestions:))]
        fn request_suggestions(&self, _sender: Option<&AnyObject>) {
            self.fetch_suggestions();
        }
        #[unsafe(method(suggestionClicked:))]
        fn action_suggestion(&self, sender: &NSButton) {
            self.open_suggestion(sender.tag() as usize);
        }
        #[unsafe(method(focusSearch:))]
        fn action_focus_search(&self, _sender: Option<&AnyObject>) {
            if let (Some(bar), Some(window)) = (self.ivars().bar.get(), self.ivars().window.get()) {
                self.search_field_focused();
                if self.toolbar_tucked() {
                    self.peek_toolbar(0.3);
                }
                // Also selects the text already there.
                window.makeFirstResponder(Some(&bar.search));
                self.show_recent_searches();
            }
        }
        #[unsafe(method(showYouTube:))]
        fn action_show_youtube(&self, _sender: Option<&AnyObject>) {
            self.switch_mode(Mode::YouTube);
        }
        #[unsafe(method(showMusic:))]
        fn action_show_music(&self, _sender: Option<&AnyObject>) {
            self.switch_mode(Mode::Music);
        }
        #[unsafe(method(resumeMusic:))]
        fn action_resume_music(&self, _sender: Option<&AnyObject>) {
            self.switch_mode(Mode::Music);
        }
        #[unsafe(method(continueListening:))]
        fn action_continue_listening(&self, _sender: Option<&AnyObject>) {
            self.continue_listening();
        }
        #[unsafe(method(toggleMusicMenuBar:))]
        fn action_toggle_music_menu_bar(&self, _sender: Option<&AnyObject>) {
            self.toggle_music_menu_bar();
        }
        #[unsafe(method(showMusicFromMenuBar:))]
        fn action_show_music_from_menu_bar(&self, _sender: Option<&AnyObject>) {
            self.show_music_from_menu_bar();
        }
        #[unsafe(method(toggleQueue:))]
        fn action_toggle_queue(&self, _sender: Option<&AnyObject>) {
            self.set_queue_visible(!self.queue_visible());
        }
        #[unsafe(method(toggleToolbar:))]
        fn action_toggle_toolbar(&self, _sender: Option<&AnyObject>) {
            self.toggle_toolbar();
        }
        #[unsafe(method(tuckToolbar:))]
        fn action_tuck_toolbar(&self, _sender: Option<&AnyObject>) {
            self.tuck_toolbar();
        }
        // The window's top edge is the only tracking area DooTube's delegate owns.
        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            self.toolbar_edge_entered();
        }
        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {}
        #[unsafe(method(toggleLyrics:))]
        fn action_toggle_lyrics(&self, _sender: Option<&AnyObject>) {
            self.set_lyrics_visible(!self.lyrics_visible());
        }
        #[unsafe(method(refreshLyrics:))]
        fn action_refresh_lyrics(&self, _sender: Option<&AnyObject>) {
            self.request_music_lyrics(true);
        }
        #[unsafe(method(copyLyrics:))]
        fn action_copy_lyrics(&self, _sender: Option<&AnyObject>) {
            self.copy_lyrics();
        }
        #[unsafe(method(openMusicLyrics:))]
        fn action_open_music_lyrics(&self, _sender: Option<&AnyObject>) {
            self.show_music_from_menu_bar();
            self.set_lyrics_visible(true);
        }
        #[unsafe(method(showAccountMenu:))]
        fn action_account_menu(&self, _sender: Option<&AnyObject>) {
            let menu = self.ivars().account.menu.borrow().clone();
            if let (Some(menu), Some(bar)) = (menu, self.ivars().bar.get()) {
                menu.popUpMenuPositioningItem_atLocation_inView(
                    None, NSPoint::new(0., 0.), Some(&bar.account),
                );
            }
        }
        #[unsafe(method(toggleAutoNext:))]
        fn action_toggle_auto_next(&self, _sender: Option<&AnyObject>) {
            self.toggle_auto_next();
        }
        #[unsafe(method(playAutoNext:))]
        fn action_play_auto_next(&self, _sender: Option<&AnyObject>) {
            self.play_auto_next();
        }
        #[unsafe(method(cancelAutoNext:))]
        fn action_cancel_auto_next(&self, _sender: Option<&AnyObject>) {
            self.cancel_auto_next();
        }
        #[unsafe(method(tickAutoNext:))]
        fn action_tick_auto_next(&self, _sender: Option<&AnyObject>) {
            self.tick_auto_next();
        }
        #[unsafe(method(checkAutoNextFallback:))]
        fn action_check_auto_next_fallback(&self, _sender: Option<&AnyObject>) {
            self.check_auto_next_fallback();
        }
        #[unsafe(method(musicPlayPause:))]
        fn action_music_play_pause(&self, _sender: Option<&AnyObject>) {
            self.music_control("playpause");
        }
        #[unsafe(method(speedUp:))]
        fn action_speed_up(&self, _sender: Option<&AnyObject>) {
            self.change_speed(0.25);
        }
        #[unsafe(method(slowDown:))]
        fn action_slow_down(&self, _sender: Option<&AnyObject>) {
            self.change_speed(-0.25);
        }
        #[unsafe(method(normalSpeed:))]
        fn action_normal_speed(&self, _sender: Option<&AnyObject>) {
            self.change_speed(0.);
        }
        #[unsafe(method(musicNext:))]
        fn action_music_next(&self, _sender: Option<&AnyObject>) {
            self.music_control("next");
        }
        #[unsafe(method(musicPrevious:))]
        fn action_music_previous(&self, _sender: Option<&AnyObject>) {
            self.music_control("previous");
        }
        #[unsafe(method(sidebarClicked:))]
        fn action_sidebar_clicked(&self, sender: &NSTableView) {
            self.open_row(sender.clickedRow());
        }
        #[unsafe(method(saveCurrentVideo:))]
        fn action_save(&self, _sender: Option<&AnyObject>) {
            self.save_current_video();
        }
        #[unsafe(method(extendPageMenu:))]
        fn extend_page_menu_action(&self, menu: &NSMenu) {
            self.extend_page_menu(menu);
        }
        #[unsafe(method(addLinkToUpNext:))]
        fn action_add_link(&self, _sender: Option<&AnyObject>) {
            self.add_context_link(false);
        }
        #[unsafe(method(playLinkNext:))]
        fn action_play_link_next(&self, _sender: Option<&AnyObject>) {
            self.add_context_link(true);
        }
        #[unsafe(method(openSaved:))]
        fn action_open_saved(&self, sender: Option<&AnyObject>) {
            if let Some(index) = self.target_saved_index(sender) {
                self.open_row(self.row_index(Row::Saved(index)));
            }
        }
        #[unsafe(method(showSettings:))]
        fn action_show_settings(&self, _sender: Option<&AnyObject>) {
            self.show_settings();
        }
        #[unsafe(method(settingChanged:))]
        fn action_setting_changed(&self, sender: &NSControl) {
            self.setting_changed(sender);
        }
        #[unsafe(method(settingSwatchClicked:))]
        fn action_setting_swatch_clicked(&self, sender: &NSControl) {
            self.setting_swatch_clicked(sender);
        }
        #[unsafe(method(loopStart:))]
        fn action_loop_start(&self, _sender: Option<&AnyObject>) {
            self.loop_command("a");
        }
        #[unsafe(method(loopEnd:))]
        fn action_loop_end(&self, _sender: Option<&AnyObject>) {
            self.loop_command("b");
        }
        #[unsafe(method(loopClear:))]
        fn action_loop_clear(&self, _sender: Option<&AnyObject>) {
            self.loop_command("clear");
        }
        #[unsafe(method(captureFrame:))]
        fn action_capture_frame(&self, _sender: Option<&AnyObject>) {
            self.capture_frame();
        }
        #[unsafe(method(previewSection:))]
        fn preview_section(&self, sender: &objc2_app_kit::NSPopUpButton) {
            if let Some(preview) = self.ivars().settings_ui.appearance_preview.get() {
                preview.set_mode(if sender.indexOfSelectedItem() == 0 { Mode::YouTube } else { Mode::Music });
            }
        }
        #[unsafe(method(miniPlayerSeek:))]
        fn action_mini_player_seek(&self, _sender: Option<&AnyObject>) {
            self.mini_player_seek();
        }
        #[unsafe(method(snapMiniPlayer:))]
        fn action_snap_mini_player(&self, _sender: Option<&AnyObject>) {
            self.snap_mini_player();
        }
        #[unsafe(method(showCommandPalette:))]
        fn action_show_command_palette(&self, _sender: Option<&AnyObject>) {
            self.show_command_palette();
        }
        #[unsafe(method(hideCommandPalette:))]
        fn action_hide_command_palette(&self, _sender: Option<&AnyObject>) {
            self.hide_command_palette();
        }
        #[unsafe(method(commandPaletteClicked:))]
        fn action_command_palette_clicked(&self, sender: &NSButton) {
            self.run_command_palette_row(sender.tag() as usize);
        }
        #[unsafe(method(rowPlay:))]
        fn action_row_play(&self, sender: &NSView) {
            if let Some(index) = self.saved_index_of(sender) {
                self.open_row(self.row_index(Row::Saved(index)));
            }
        }
        #[unsafe(method(rowRemove:))]
        fn action_row_remove(&self, sender: &NSView) {
            if let Some(index) = self.saved_index_of(sender) {
                self.remove_saved(index);
            }
        }
        #[unsafe(method(removeSaved:))]
        fn action_remove_saved(&self, sender: Option<&AnyObject>) {
            if let Some(index) = self.target_saved_index(sender) {
                self.remove_saved(index);
            }
        }
        #[unsafe(method(undoRemoval:))]
        fn action_undo_removal(&self, _sender: Option<&AnyObject>) {
            self.undo_removal();
        }
        #[unsafe(method(moveSavedUp:))]
        fn action_move_up(&self, sender: Option<&AnyObject>) {
            self.move_saved(sender, -1);
        }
        #[unsafe(method(moveSavedDown:))]
        fn action_move_down(&self, sender: Option<&AnyObject>) {
            self.move_saved(sender, 1);
        }
        #[unsafe(method(goBack:))]
        fn action_back(&self, _sender: Option<&AnyObject>) {
            self.cancel_auto_next();
            self.set_queue_visible(false);
            if let Some(pane) = self.active() {
                unsafe { pane.web.goBack() };
            }
            self.show_active_pane();
        }
        #[unsafe(method(goForward:))]
        fn action_forward(&self, _sender: Option<&AnyObject>) {
            self.cancel_auto_next();
            self.set_queue_visible(false);
            if let Some(pane) = self.active() {
                unsafe { pane.web.goForward() };
            }
            self.show_active_pane();
        }
        #[unsafe(method(goHome:))]
        fn action_home(&self, _sender: Option<&AnyObject>) {
            let mode = self.ivars().mode.get();
            self.load_in(mode, mode.home());
        }
        #[unsafe(method(reloadPage:))]
        fn action_reload(&self, _sender: Option<&AnyObject>) {
            self.reload_page();
        }
        #[unsafe(method(openBrowser:))]
        fn action_open_browser(&self, _sender: Option<&AnyObject>) {
            self.open_in_browser();
        }
        #[unsafe(method(togglePictureInPicture:))]
        fn action_toggle_pip(&self, _sender: Option<&AnyObject>) {
            self.toggle_picture_in_picture();
        }
        #[unsafe(method(signIn:))]
        fn action_sign_in(&self, _sender: Option<&AnyObject>) {
            self.clear_account_identity();
            let mode = self.ivars().mode.get();
            self.load_in(mode, &mode.sign_in_url());
        }
        #[unsafe(method(signOut:))]
        fn action_sign_out(&self, _sender: Option<&AnyObject>) {
            // YouTube's own sign-out ends on youtube.com, so run it in the YouTube pane.
            self.load_in(Mode::YouTube, SIGN_OUT_URL);
        }
        #[unsafe(method(refreshSignIn:))]
        fn action_refresh_sign_in(&self, _sender: Option<&AnyObject>) {
            self.refresh_sign_in_state();
        }
        #[unsafe(method(sidebarResized:))]
        fn action_sidebar_resized(&self, _notification: &NSNotification) {
            if let Some(table) = self.ivars().sidebar.get() {
                table.sizeLastColumnToFit();
            }
        }
        #[unsafe(method(openInDooTube:userData:error:))]
        fn service_open(
            &self,
            pasteboard: &objc2_app_kit::NSPasteboard,
            _user_data: Option<&NSString>,
            _error: *mut *mut NSString,
        ) {
            let text = unsafe {
                pasteboard
                    .stringForType(NSPasteboardTypeURL)
                    .or_else(|| pasteboard.stringForType(objc2_app_kit::NSPasteboardTypeString))
            };
            if let Some(text) = text {
                NSApplication::sharedApplication(self.mtm()).activate();
                self.open_link(&text.to_string());
            }
        }
        #[unsafe(method(toggleResume:))]
        fn action_toggle_resume(&self, _sender: Option<&AnyObject>) {
            self.toggle_resume();
        }
        #[unsafe(method(toggleFocus:))]
        fn action_toggle_focus(&self, _sender: Option<&AnyObject>) {
            self.toggle_focus();
        }
        #[unsafe(method(toggleAudioOnly:))]
        fn action_toggle_audio_only(&self, _sender: Option<&AnyObject>) {
            self.toggle_audio_only();
        }
        #[unsafe(method(miniPlayerPlayPause:))]
        fn action_mini_player_play_pause(&self, _sender: Option<&AnyObject>) {
            self.mini_player_control("playpause");
        }
        #[unsafe(method(miniPlayerNext:))]
        fn action_mini_player_next(&self, _sender: Option<&AnyObject>) {
            self.mini_player_control("next");
        }
        #[unsafe(method(miniPlayerPrevious:))]
        fn action_mini_player_previous(&self, _sender: Option<&AnyObject>) {
            self.mini_player_control("previous");
        }
        #[unsafe(method(miniPlayerOpenSource:))]
        fn action_mini_player_open_source(&self, _sender: Option<&AnyObject>) {
            self.mini_player_open_source();
        }
        #[unsafe(method(miniPlayerCycleSpeed:))]
        fn action_mini_player_cycle_speed(&self, _sender: Option<&AnyObject>) {
            self.mini_player_cycle_speed();
        }
        #[unsafe(method(setQuality:))]
        fn action_set_quality(&self, sender: &NSMenuItem) {
            self.set_quality(sender.tag());
        }
        #[unsafe(method(setSleepTimer:))]
        fn action_set_sleep_timer(&self, sender: &NSMenuItem) {
            self.set_sleep_timer(sender.tag());
        }
        #[unsafe(method(sleepTimerFired:))]
        fn action_sleep_timer_fired(&self, _sender: Option<&AnyObject>) {
            self.sleep_timer_fired();
        }
        #[unsafe(method(toggleMiniPlayer:))]
        fn action_toggle_mini_player(&self, _sender: Option<&AnyObject>) {
            self.toggle_mini_player();
        }
        #[unsafe(method(checkForUpdates:))]
        fn action_check_for_updates(&self, _sender: Option<&AnyObject>) {
            self.check_for_updates();
        }
        #[unsafe(method(switchList:))]
        fn action_switch_list(&self, sender: Option<&AnyObject>) {
            self.switch_list(sender);
        }
        #[unsafe(method(newList:))]
        fn action_new_list(&self, _sender: Option<&AnyObject>) {
            self.new_list();
        }
        #[unsafe(method(renameList:))]
        fn action_rename_list(&self, _sender: Option<&AnyObject>) {
            self.rename_list();
        }
        #[unsafe(method(deleteList:))]
        fn action_delete_list(&self, _sender: Option<&AnyObject>) {
            self.delete_list();
        }
        #[unsafe(method(importPowerSettings:))]
        fn action_import_power_settings(&self, _sender: Option<&AnyObject>) {
            self.import_power_settings();
        }
        #[unsafe(method(exportPowerSettings:))]
        fn action_export_power_settings(&self, _sender: Option<&AnyObject>) {
            self.export_power_settings();
        }
        #[unsafe(method(importLists:))]
        fn action_import_lists(&self, _sender: Option<&AnyObject>) {
            self.import_lists();
        }
        #[unsafe(method(exportLists:))]
        fn action_export_lists(&self, _sender: Option<&AnyObject>) {
            self.export_lists();
        }
        #[unsafe(method(hideNotice:))]
        fn action_hide_notice(&self, _sender: Option<&AnyObject>) {
            if let Some(notice) = self.ivars().notice.get() {
                notice.hide();
            }
        }
    }
);

impl AppDelegate {
    pub(crate) fn search_field_focused(&self) {
        self.close_drawers_for_search();
    }

    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(AppIvars {
            window: OnceCell::new(),
            panes: OnceCell::new(),
            mode: Cell::new(Mode::YouTube),
            bar: OnceCell::new(),
            suggestions: OnceCell::new(),
            settings_ui: settings::SettingsUiState::default(),
            toolbar_grip: OnceCell::new(),
            notice_bottom: OnceCell::new(),
            queue_drawer: OnceCell::new(),
            toolbar_tops: OnceCell::new(),
            toolbar_peeking: Cell::new(false),
            account: AccountState::default(),
            fullscreen: lifecycle::FullscreenState::default(),
            container: OnceCell::new(),
            backdrop: OnceCell::new(),
            sidebar: OnceCell::new(),
            placeholder: OnceCell::new(),
            notice: OnceCell::new(),
            auto_next_notice: OnceCell::new(),
            context_link: RefCell::new(None),
            auto_next: AutoNextState::default(),
            media: MediaState::default(),
            now_playing: OnceCell::new(),
            music_status_item: RefCell::new(None),
            thumbnails: RefCell::new(HashMap::new()),
            syncing_selection: Cell::new(false),
            app_hidden: Cell::new(false),
            window_minimized: Cell::new(false),
            window_closed: Cell::new(false),
            queue: RefCell::new(load_state()),
            removed_video: RefCell::default(),
            lists_menu: OnceCell::new(),
            pending_links: RefCell::new(Vec::new()),
            mini_player: OnceCell::new(),
            updater: OnceCell::new(),
            accent_source: RefCell::new(None),
            accents: RefCell::new(HashMap::new()),
            drop_row: Cell::new(-1),
            bookmarks_panel: OnceCell::new(),
            lyrics_panel: OnceCell::new(),
            palette: OnceCell::new(),
            hot_keys: RefCell::new(Vec::new()),
            hot_key_handler: Cell::new(false),
        });
        unsafe { msg_send![super(this), init] }
    }
}

static IMAGE_HTTP: std::sync::LazyLock<ureq::Agent> = std::sync::LazyLock::new(|| {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(15)))
        .max_redirects(3)
        .http_status_as_error(false)
        .build()
        .into()
});

/// Downloads a small image off the main thread, then hands a successful result to
/// `done` on the app delegate.
fn load_image(url: String, done: impl FnOnce(&AppDelegate, &str, Vec<u8>) + Send + 'static) {
    std::thread::spawn(move || {
        let Ok(mut response) = IMAGE_HTTP.get(&url).call() else {
            return;
        };
        if !response.status().is_success() {
            return;
        }
        let Ok(bytes) = response
            .body_mut()
            .with_config()
            .limit(10 * 1024 * 1024)
            .read_to_vec()
        else {
            return;
        };
        on_main(move |this| done(this, &url, bytes));
    });
}

/// Runs `then` on the main thread with the app delegate.
fn on_main(then: impl FnOnce(&AppDelegate) + Send + 'static) {
    DispatchQueue::main().exec_async(move || {
        let mtm = MainThreadMarker::new().expect("main queue runs on the main thread");
        let delegate = NSApplication::sharedApplication(mtm).delegate();
        if let Some(this) = delegate
            .as_deref()
            .and_then(|delegate| AsRef::<AnyObject>::as_ref(delegate).downcast_ref::<AppDelegate>())
        {
            then(this);
        }
    });
}

fn main() {
    crash_log::install();
    let mtm = MainThreadMarker::new().expect("AppKit requires main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    if let Some(icon) = ui::bundled_app_icon() {
        unsafe { app.setApplicationIconImage(Some(&icon)) };
    }
    let delegate = AppDelegate::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    app.run();
}
