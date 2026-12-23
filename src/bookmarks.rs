//! Named timestamps in YouTube watch videos, YouTube chapters, and Markdown export.

use super::*;
use objc2_app_kit::{
    NSAnimatablePropertyContainer, NSControlSize, NSFontWeightMedium, NSFontWeightSemibold,
    NSPasteboard, NSPasteboardTypeString, NSScrollView, NSUserInterfaceItemIdentification,
};
use objc2_foundation::NSUserDefaults;
use serde::{Deserialize, Serialize};

const KEY: &str = "TimestampBookmarks";

// The route can move ahead of the player during YouTube's in-page navigation. Only capture
// when both player identities agree with it, and never capture an ad or a live stream.
const CAPTURE_SCRIPT: &str = r#"(() => {
  if (location.protocol !== 'https:' || !['www.youtube.com', 'youtube.com', 'm.youtube.com'].includes(location.hostname) || location.pathname !== '/watch') return null;
  const id = new URL(location.href).searchParams.get('v');
  const player = document.querySelector('#movie_player');
  if (!player || player.classList.contains('ad-showing') || player.classList.contains('ad-interrupting')) return null;
  const details = player.getPlayerResponse?.()?.videoDetails;
  const video = player.querySelector('video');
  if (!id || !details || details.videoId !== id || player.getVideoData?.()?.video_id !== id || details.isLive === true || player.getVideoData?.()?.isLive === true || !video || video.readyState === 0 || !Number.isFinite(video.duration) || video.duration <= 0 || !Number.isFinite(video.currentTime) || video.currentTime < 0 || video.currentTime > video.duration) return null;
  return JSON.stringify({ id, seconds: video.currentTime, title: details.title || '' });
})()"#;

const CHAPTERS_SCRIPT: &str = r#"(() => {
  if (location.protocol !== 'https:' || !['www.youtube.com', 'youtube.com', 'm.youtube.com'].includes(location.hostname) || location.pathname !== '/watch') return null;
  const id = new URL(location.href).searchParams.get('v');
  if (!id) return null;
  const player = document.querySelector('#movie_player');
  const details = player?.getPlayerResponse?.()?.videoDetails;
  const title = (details?.videoId === id ? details?.title : '') || document.querySelector('ytd-watch-metadata h1 yt-formatted-string, h1.ytd-watch-metadata yt-formatted-string')?.textContent?.trim() || document.title.replace(/ - YouTube$/, '').trim();
  const description = (details?.videoId === id ? details?.shortDescription : '') || '';
  const parseTime = (value) => {
    const parts = String(value || '').trim().split(':');
    if (parts.length < 2 || parts.length > 3 || parts.some(p => !/^\d+$/.test(p))) return null;
    const nums = parts.map(Number);
    if (nums.slice(1).some(n => n >= 60)) return null;
    return nums.reduce((acc, n) => acc * 60 + n, 0);
  };
  const chapters = [];
  const seen = new Set();
  for (const el of document.querySelectorAll('ytd-macro-markers-list-item-renderer, ytd-chapter-renderer')) {
    const label = el.querySelector('h4.macro-markers, #details h4, yt-formatted-string.macro-markers, #chapter-title')?.textContent?.trim();
    const timeText = el.querySelector('#time, .time')?.textContent?.trim();
    const seconds = parseTime(timeText);
    if (label && seconds !== null && !seen.has(seconds)) {
      seen.add(seconds);
      chapters.push({ title: label, seconds });
    }
  }
  const transcript = [];
  for (const row of document.querySelectorAll('ytd-transcript-segment-renderer, yt-transcript-segment-view-model, transcript-segment-view-model')) {
    if (row.closest('[hidden], [aria-hidden="true"], [visibility="ENGAGEMENT_PANEL_VISIBILITY_HIDDEN"]')) continue;
    const timestamp = row.querySelector('.segment-timestamp, .ytTranscriptSegmentViewModelTimestamp, .ytwTranscriptSegmentViewModelTimestamp')?.textContent?.trim();
    const text = row.querySelector('.segment-text, .ytTranscriptSegmentViewModelText, .ytAttributedStringHost[role="text"]')?.textContent?.replace(/\s+/g, ' ')?.trim();
    const seconds = parseTime(timestamp);
    if (timestamp && text && seconds !== null) {
      transcript.push({ timestamp, seconds, text });
    }
    if (transcript.length >= 2500) break;
  }
  return JSON.stringify({ id, title, description, chapters, transcript });
})()"#;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Bookmark {
    pub name: String,
    pub url: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Chapter {
    pub title: String,
    pub seconds: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct TranscriptLine {
    pub timestamp: String,
    pub seconds: u64,
    pub text: String,
}

#[derive(Deserialize)]
struct Capture {
    id: String,
    seconds: f64,
    title: String,
}

#[derive(Deserialize)]
struct PageContext {
    id: String,
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    chapters: Vec<Chapter>,
    #[serde(default)]
    transcript: Vec<TranscriptLine>,
}

const BOOKMARK_DELETE_ID: &str = "dootube.bookmark-delete";

define_class!(
    /// Bookmark/chapter row that illuminates on hover and slides its delete button in.
    #[unsafe(super(NSBox, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct BookmarkHoverRow;

    impl BookmarkHoverRow {
        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            motion::fill_transition(self, 0.14);
            self.setFillColor(&cinema_bar::accent_alpha(0.11));
            self.setBorderColor(&cinema_bar::accent_alpha(0.32));
            self.toggle_delete(true);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            motion::fill_transition(self, 0.16);
            self.setFillColor(&NSColor::colorWithWhite_alpha(1., 0.04));
            self.setBorderColor(&cinema_bar::hairline_color());
            self.toggle_delete(false);
        }
    }
);

impl BookmarkHoverRow {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        unsafe { msg_send![Self::alloc(mtm), init] }
    }

    fn toggle_delete(&self, shown: bool) {
        use objc2_app_kit::NSUserInterfaceItemIdentification;
        for view in self.subviews().iter() {
            if view
                .identifier()
                .is_some_and(|id| id.to_string() == BOOKMARK_DELETE_ID)
            {
                motion::reveal_action(&view, shown);
            }
        }
    }
}

pub(crate) struct BookmarksPanel {
    pub scrim: Retained<NSBox>,
    pub drawer: Retained<NSBox>,
    pub list: Retained<NSStackView>,
    pub subtitle: Retained<NSTextField>,
    pub context: RefCell<Option<VideoContext>>,
    pub open: Cell<bool>,
}

#[derive(Clone)]
pub(crate) struct VideoContext {
    pub id: String,
    pub title: String,
    pub chapters: Vec<Chapter>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct FlippedView;
    impl FlippedView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

pub(crate) fn format_clock(seconds: u64) -> String {
    if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

fn parse_clock_seconds(token: &str) -> Option<u64> {
    let trimmed = token
        .trim()
        .trim_matches(|c| matches!(c, '(' | ')' | '[' | ']'));
    let parts: Vec<&str> = trimmed.split(':').collect();
    if !(2..=3).contains(&parts.len())
        || parts
            .iter()
            .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let nums: Vec<u64> = parts.iter().filter_map(|p| p.parse().ok()).collect();
    if nums.len() != parts.len() || nums[1..].iter().any(|&n| n >= 60) {
        return None;
    }
    Some(nums.iter().fold(0u64, |acc, &n| acc * 60 + n))
}

pub(crate) fn parse_chapters_from_description(description: &str) -> Vec<Chapter> {
    let mut found = Vec::new();
    for line in description.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut tokens = trimmed.split_whitespace();
        let Some(first) = tokens.next() else {
            continue;
        };
        let (seconds, title_slice) = if let Some(sec) = parse_clock_seconds(first) {
            (sec, trimmed.strip_prefix(first).unwrap_or(""))
        } else {
            // Also support "Title - 1:23"
            let Some(last) = trimmed.split_whitespace().last() else {
                continue;
            };
            let Some(sec) = parse_clock_seconds(last) else {
                continue;
            };
            (sec, trimmed.strip_suffix(last).unwrap_or(""))
        };
        let title = title_slice
            .trim()
            .trim_matches(|c| matches!(c, '-' | '–' | '—' | '|' | ':' | '•'))
            .trim();
        if title.is_empty() {
            continue;
        }
        if let Some(prev) = found.last().map(|c: &Chapter| c.seconds)
            && seconds <= prev
        {
            continue;
        }
        found.push(Chapter {
            title: title.to_owned(),
            seconds,
        });
    }
    if found.len() >= 2 && found[0].seconds <= 5 {
        found
    } else {
        Vec::new()
    }
}

fn timestamp_url(id: &str, seconds: f64) -> Option<String> {
    if !core::is_plain_video_id(id)
        || !seconds.is_finite()
        || seconds < 0.0
        || seconds >= u64::MAX as f64
    {
        return None;
    }
    Some(format!(
        "https://www.youtube.com/watch?v={id}&t={}s",
        seconds.floor() as u64
    ))
}

pub(crate) fn bookmark_video_and_seconds(url: &str) -> Option<(String, u64)> {
    let parsed = Url::parse(url).ok()?;
    let id = video_id(&parsed)?;
    let seconds = parsed
        .query_pairs()
        .find(|(k, _)| k == "t")
        .and_then(|(_, v)| v.trim_end_matches('s').parse::<u64>().ok())
        .unwrap_or(0);
    Some((id, seconds))
}

pub(crate) fn deep_link(video_id: &str, seconds: Option<u64>) -> String {
    let base = format!("https://www.youtube.com/watch?v={video_id}");
    let encoded: String = url::form_urlencoded::byte_serialize(base.as_bytes()).collect();
    match seconds {
        Some(sec) => format!("dootube://open?url={encoded}&t={sec}s"),
        None => format!("dootube://open?url={encoded}"),
    }
}

fn saved() -> Result<Vec<Bookmark>, serde_json::Error> {
    NSUserDefaults::standardUserDefaults()
        .stringForKey(&ns(KEY))
        .map_or_else(
            || Ok(Vec::new()),
            |value| serde_json::from_str(&value.to_string()),
        )
}

fn store_bookmarks(bookmarks: &[Bookmark]) {
    let data = serde_json::to_string(bookmarks).expect("bookmarks contain only strings");
    unsafe { NSUserDefaults::standardUserDefaults().setObject_forKey(Some(&*ns(&data)), &ns(KEY)) };
}

pub(crate) fn all() -> Vec<Bookmark> {
    saved().unwrap_or_default()
}

pub(crate) fn replace_all(bookmarks: &[Bookmark]) {
    store_bookmarks(bookmarks);
}

pub(crate) fn validate_backup(value: &serde_json::Value) -> Result<Vec<Bookmark>, String> {
    let items = value.as_array().ok_or("Invalid bookmarks backup")?;
    if items.len() > 2000 {
        return Err("Too many bookmarks in backup".into());
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let obj = item.as_object().ok_or("Invalid bookmark entry")?;
        if obj.len() != 2 {
            return Err("Invalid bookmark entry".into());
        }
        let name = obj
            .get("name")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| {
                !s.is_empty() && s.chars().count() <= 200 && !s.chars().any(char::is_control)
            })
            .ok_or("Invalid bookmark name")?;
        let raw_url = obj
            .get("url")
            .and_then(serde_json::Value::as_str)
            .ok_or("Invalid bookmark URL")?;
        let parsed = Url::parse(raw_url).map_err(|_| "Invalid bookmark URL")?;
        if !is_supported_youtube_url(&parsed)
            || is_music_url(&parsed)
            || parsed.path() != "/watch"
            || bookmark_video_and_seconds(raw_url).is_none()
        {
            return Err("Invalid bookmark URL".into());
        }
        out.push(Bookmark {
            name: name.to_owned(),
            url: raw_url.to_owned(),
        });
    }
    Ok(out)
}

pub(crate) fn remove_at(index: usize) -> bool {
    let Ok(mut bookmarks) = saved() else {
        return false;
    };
    if index >= bookmarks.len() {
        return false;
    }
    bookmarks.remove(index);
    store_bookmarks(&bookmarks);
    true
}

fn matched_transcript_snippet(seconds: u64, transcript: &[TranscriptLine]) -> Option<String> {
    if transcript.is_empty() {
        return None;
    }
    let window: Vec<&str> = transcript
        .iter()
        .filter(|line| line.seconds.abs_diff(seconds) <= 15)
        .take(3)
        .map(|line| line.text.as_str())
        .collect();
    if !window.is_empty() {
        return Some(window.join(" "));
    }
    transcript
        .iter()
        .min_by_key(|line| line.seconds.abs_diff(seconds))
        .filter(|line| line.seconds.abs_diff(seconds) <= 45)
        .map(|line| line.text.clone())
}

pub(crate) fn format_markdown(
    title: &str,
    video_id: &str,
    chapters: &[Chapter],
    bookmarks: &[Bookmark],
    transcript: &[TranscriptLine],
) -> String {
    let heading = if title.trim().is_empty() {
        video_id
    } else {
        title.trim()
    };
    let mut out = String::new();
    out.push_str(&format!("# {heading}\n\n"));
    out.push_str(&format!(
        "- **YouTube:** https://www.youtube.com/watch?v={video_id}\n"
    ));
    out.push_str(&format!("- **DooTube:** {}\n", deep_link(video_id, None)));
    if !chapters.is_empty() {
        out.push_str("\n## Chapters\n\n");
        for chapter in chapters {
            out.push_str(&format!(
                "- [{}]({}) {}\n",
                format_clock(chapter.seconds),
                deep_link(video_id, Some(chapter.seconds)),
                chapter.title
            ));
        }
    }
    let matching: Vec<(u64, &Bookmark)> = bookmarks
        .iter()
        .filter_map(|bm| {
            let (bm_id, sec) = bookmark_video_and_seconds(&bm.url)?;
            (bm_id == video_id).then_some((sec, bm))
        })
        .collect();
    if !matching.is_empty() {
        out.push_str("\n## Timestamp Bookmarks\n\n");
        for (sec, bm) in matching {
            out.push_str(&format!(
                "- [{}]({}) **{}**\n",
                format_clock(sec),
                deep_link(video_id, Some(sec)),
                bm.name
            ));
            if let Some(snippet) = matched_transcript_snippet(sec, transcript) {
                out.push_str(&format!("  > {snippet}\n"));
            }
        }
    }
    out
}

impl AppDelegate {
    pub(crate) fn bookmark_timestamp(&self) {
        if self.ivars().mode.get() != Mode::YouTube {
            self.show_notice("Open a YouTube video to bookmark its timestamp.");
            return;
        }
        let Some(route) = self.current_url().filter(|url| {
            is_supported_youtube_url(url) && !is_music_url(url) && url.path() == "/watch"
        }) else {
            self.show_notice("Open a YouTube video to bookmark its timestamp.");
            return;
        };
        let Some(pane) = self.active() else { return };
        let this = self.retain();
        let reply = RcBlock::new(move |value: *mut AnyObject, _error: *mut NSError| {
            if this.ivars().mode.get() != Mode::YouTube
                || this.current_url().as_ref() != Some(&route)
            {
                return;
            }
            let capture = unsafe { value.as_ref() }
                .and_then(|value| value.downcast_ref::<NSString>())
                .and_then(|value| serde_json::from_str::<Capture>(&value.to_string()).ok());
            let Some(capture) =
                capture.filter(|capture| video_id(&route).as_deref() == Some(&capture.id))
            else {
                this.show_notice("A timestamp can't be bookmarked during an ad, live stream, or while the video is loading.");
                return;
            };
            let Some(url) = timestamp_url(&capture.id, capture.seconds) else {
                this.show_notice("This video timestamp couldn't be bookmarked.");
                return;
            };
            let Some(name) = lists::ask_name(
                this.mtm(),
                "Bookmark Timestamp",
                &capture.title,
                "Save",
                "Bookmark name",
            ) else {
                return;
            };
            let name = name.trim();
            if name.is_empty() {
                this.show_notice("Choose a name for the bookmark.");
                return;
            }
            let Ok(mut bookmarks) = saved() else {
                this.show_notice("Bookmarks couldn't be read.");
                return;
            };
            bookmarks.push(Bookmark {
                name: name.to_owned(),
                url,
            });
            store_bookmarks(&bookmarks);
            this.refresh_bookmarks_panel();
            this.show_notice("Timestamp bookmarked.");
        });
        unsafe {
            pane.web
                .evaluateJavaScript_completionHandler(&ns(CAPTURE_SCRIPT), Some(&reply))
        };
    }

    pub(crate) fn build_bookmarks_panel(
        &self,
        content: &NSView,
        container: &NSView,
    ) -> BookmarksPanel {
        let mtm = self.mtm();
        let scrim = NSBox::new(mtm);
        scrim.setBoxType(NSBoxType::Custom);
        scrim.setTitlePosition(NSTitlePosition::NoTitle);
        scrim.setBorderWidth(0.);
        scrim.setFillColor(&NSColor::colorWithWhite_alpha(0., 0.5));
        scrim.setCornerRadius(window::PAGE_RADIUS);
        scrim.setTranslatesAutoresizingMaskIntoConstraints(false);
        let dismiss = NSButton::new(mtm);
        dismiss.setTitle(ns_string!(""));
        dismiss.setBordered(false);
        dismiss.setTranslatesAutoresizingMaskIntoConstraints(false);
        unsafe {
            dismiss.setTarget(Some(self));
            dismiss.setAction(Some(sel!(toggleBookmarksDrawer:)));
        }
        scrim.addSubview(&dismiss);
        content.addSubview(&scrim);

        let drawer = ui::floating(mtm, 18.);
        let title = NSTextField::labelWithString(ns_string!("Chapters & Bookmarks"), mtm);
        title.setFont(Some(&NSFont::systemFontOfSize_weight(18., unsafe {
            NSFontWeightSemibold
        })));
        title.setTranslatesAutoresizingMaskIntoConstraints(false);

        let subtitle = NSTextField::labelWithString(ns_string!(""), mtm);
        subtitle.setFont(Some(&NSFont::systemFontOfSize(12.)));
        subtitle.setTextColor(Some(&NSColor::secondaryLabelColor()));
        subtitle.setLineBreakMode(objc2_app_kit::NSLineBreakMode::ByTruncatingTail);
        subtitle.setTranslatesAutoresizingMaskIntoConstraints(false);

        let close = NSButton::new(mtm);
        close.setTitle(ns_string!(""));
        close.setImage(ui::symbol("xmark", "Close Chapters & Bookmarks").as_deref());
        close.setBordered(false);
        close.setToolTip(Some(ns_string!("Close Chapters & Bookmarks")));
        close.setKeyEquivalent(&ns("\u{1b}"));
        close.setKeyEquivalentModifierMask(NSEventModifierFlags::empty());
        close.setTranslatesAutoresizingMaskIntoConstraints(false);
        unsafe {
            close.setTarget(Some(self));
            close.setAction(Some(sel!(toggleBookmarksDrawer:)));
        }

        let actions = NSStackView::new(mtm);
        actions.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
        actions.setSpacing(6.);
        actions.setTranslatesAutoresizingMaskIntoConstraints(false);
        for (label, action) in [
            ("+ Bookmark", sel!(bookmarkTimestamp:)),
            ("Copy Markdown", sel!(copyBookmarksMarkdown:)),
            ("Export .md…", sel!(exportBookmarksMarkdown:)),
        ] {
            let btn = unsafe {
                NSButton::buttonWithTitle_target_action(&ns(label), Some(self), Some(action), mtm)
            };
            btn.setControlSize(NSControlSize::Small);
            actions.addArrangedSubview(&btn);
        }

        let scroll = NSScrollView::new(mtm);
        scroll.setHasVerticalScroller(true);
        scroll.setDrawsBackground(false);
        scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
        let doc: Retained<FlippedView> = unsafe { msg_send![FlippedView::alloc(mtm), init] };
        let doc = doc.into_super();
        doc.setTranslatesAutoresizingMaskIntoConstraints(false);
        let list = NSStackView::new(mtm);
        list.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        list.setAlignment(objc2_app_kit::NSLayoutAttribute::Leading);
        list.setSpacing(6.);
        list.setTranslatesAutoresizingMaskIntoConstraints(false);
        doc.addSubview(&list);
        scroll.setDocumentView(Some(&doc));

        drawer.addSubview(&title);
        drawer.addSubview(&subtitle);
        drawer.addSubview(&close);
        drawer.addSubview(&actions);
        drawer.addSubview(&scroll);
        content.addSubview(&drawer);

        ui::activate(&[
            scrim
                .topAnchor()
                .constraintEqualToAnchor(&container.topAnchor()),
            scrim
                .leadingAnchor()
                .constraintEqualToAnchor(&container.leadingAnchor()),
            scrim
                .trailingAnchor()
                .constraintEqualToAnchor(&container.trailingAnchor()),
            scrim
                .bottomAnchor()
                .constraintEqualToAnchor(&container.bottomAnchor()),
            dismiss
                .topAnchor()
                .constraintEqualToAnchor(&scrim.topAnchor()),
            dismiss
                .leadingAnchor()
                .constraintEqualToAnchor(&scrim.leadingAnchor()),
            dismiss
                .trailingAnchor()
                .constraintEqualToAnchor(&scrim.trailingAnchor()),
            dismiss
                .bottomAnchor()
                .constraintEqualToAnchor(&scrim.bottomAnchor()),
            drawer
                .topAnchor()
                .constraintEqualToAnchor_constant(&container.topAnchor(), 4.),
            drawer
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&container.trailingAnchor(), -10.),
            drawer
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&container.bottomAnchor(), -10.),
            drawer.widthAnchor().constraintEqualToConstant(360.),
            title
                .topAnchor()
                .constraintEqualToAnchor_constant(&drawer.topAnchor(), 18.),
            title
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&drawer.leadingAnchor(), 18.),
            title
                .trailingAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&close.leadingAnchor(), -4.),
            close
                .centerYAnchor()
                .constraintEqualToAnchor(&title.centerYAnchor()),
            close
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&drawer.trailingAnchor(), -8.),
            close.widthAnchor().constraintEqualToConstant(40.),
            close.heightAnchor().constraintEqualToConstant(40.),
            subtitle
                .topAnchor()
                .constraintEqualToAnchor_constant(&title.bottomAnchor(), 4.),
            subtitle
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&drawer.leadingAnchor(), 18.),
            subtitle
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&drawer.trailingAnchor(), -18.),
            actions
                .topAnchor()
                .constraintEqualToAnchor_constant(&subtitle.bottomAnchor(), 10.),
            actions
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&drawer.leadingAnchor(), 18.),
            actions
                .trailingAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&drawer.trailingAnchor(), -18.),
            scroll
                .topAnchor()
                .constraintEqualToAnchor_constant(&actions.bottomAnchor(), 12.),
            scroll
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&drawer.leadingAnchor(), 16.),
            scroll
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&drawer.trailingAnchor(), -16.),
            scroll
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&drawer.bottomAnchor(), -16.),
            doc.widthAnchor()
                .constraintEqualToAnchor(&scroll.contentView().widthAnchor()),
            list.topAnchor().constraintEqualToAnchor(&doc.topAnchor()),
            list.leadingAnchor()
                .constraintEqualToAnchor(&doc.leadingAnchor()),
            list.trailingAnchor()
                .constraintEqualToAnchor(&doc.trailingAnchor()),
            list.bottomAnchor()
                .constraintEqualToAnchor(&doc.bottomAnchor()),
        ]);

        drawer.setHidden(true);
        scrim.setHidden(true);

        BookmarksPanel {
            scrim,
            drawer,
            list,
            subtitle,
            context: RefCell::new(None),
            open: Cell::new(false),
        }
    }

    pub(crate) fn bookmarks_visible(&self) -> bool {
        self.ivars()
            .bookmarks_panel
            .get()
            .is_some_and(|panel| panel.open.get())
    }

    pub(crate) fn set_bookmarks_visible(&self, visible: bool) {
        let Some(panel) = self.ivars().bookmarks_panel.get() else {
            return;
        };
        if visible == panel.open.get() {
            return;
        }
        if visible {
            self.set_queue_visible(false);
            self.set_lyrics_visible(false);
            self.hide_suggestions();
        }
        panel.open.set(visible);
        if visible {
            for view in [panel.scrim.as_ref() as &NSView, panel.drawer.as_ref()] {
                motion::reset(view);
                view.setAlphaValue(1.);
                view.setHidden(false);
            }
            motion::fade_in(&panel.scrim, 0.18);
            motion::spring_in(&panel.drawer, 36., 0.);
            self.refresh_bookmarks_panel();
            let rows: Vec<Retained<NSView>> = panel
                .list
                .arrangedSubviews()
                .iter()
                .map(|view| view.retain())
                .collect();
            motion::stagger_in(&rows, 10., 0., 0.022);
            self.fetch_video_context_for_panel();
        } else {
            let scrim = panel.scrim.clone();
            let drawer = panel.drawer.clone();
            let fading_scrim = scrim.clone();
            let done_drawer = drawer.clone();
            let this = self.retain();
            motion::slide_out(drawer.as_ref(), 24., 0., 0.14, move || {
                if !this.bookmarks_visible() {
                    scrim.setHidden(true);
                    done_drawer.setHidden(true);
                }
                motion::reset(done_drawer.as_ref());
                scrim.setAlphaValue(1.);
                done_drawer.setAlphaValue(1.);
            });
            motion::animate(
                0.14,
                false,
                move || {
                    fading_scrim.animator().setAlphaValue(0.);
                },
                || {},
            );
        }
    }

    fn fetch_video_context_for_panel(&self) {
        let Some(pane) = self.pane(Mode::YouTube) else {
            return;
        };
        let this = self.retain();
        let block = RcBlock::new(move |value: *mut AnyObject, _error: *mut NSError| {
            let parsed = unsafe { value.as_ref() }
                .and_then(|v| v.downcast_ref::<NSString>())
                .and_then(|s| serde_json::from_str::<PageContext>(&s.to_string()).ok());
            if let Some(panel) = this.ivars().bookmarks_panel.get() {
                *panel.context.borrow_mut() = parsed.map(|ctx| {
                    let chapters = if ctx.chapters.is_empty() {
                        parse_chapters_from_description(&ctx.description)
                    } else {
                        ctx.chapters
                    };
                    VideoContext {
                        id: ctx.id,
                        title: ctx.title,
                        chapters,
                    }
                });
                this.refresh_bookmarks_panel();
            }
        });
        unsafe {
            pane.web
                .evaluateJavaScript_completionHandler(&ns(CHAPTERS_SCRIPT), Some(&block));
        }
    }

    pub(crate) fn refresh_bookmarks_panel(&self) {
        let Some(panel) = self.ivars().bookmarks_panel.get() else {
            return;
        };
        let mtm = self.mtm();
        for view in panel.list.arrangedSubviews().iter() {
            panel.list.removeArrangedSubview(&view);
            view.removeFromSuperview();
        }
        let ctx = panel.context.borrow().clone();
        let active_id = self
            .current_url()
            .filter(|u| !is_music_url(u) && u.path() == "/watch")
            .and_then(|u| video_id(&u));
        let matching_ctx = ctx
            .as_ref()
            .filter(|c| active_id.as_deref() == Some(c.id.as_str()));
        panel.subtitle.setStringValue(&ns(matching_ctx
            .map(|c| c.title.as_str())
            .unwrap_or("Chapters from YouTube & local bookmarks")));

        let bookmarks = all();
        if let Some(video) = matching_ctx {
            let mut items: Vec<(u64, bool, String, Option<usize>)> = Vec::new();
            for chapter in &video.chapters {
                items.push((chapter.seconds, false, chapter.title.clone(), None));
            }
            for (idx, bm) in bookmarks.iter().enumerate() {
                if let Some((bm_id, sec)) = bookmark_video_and_seconds(&bm.url)
                    && bm_id == video.id
                {
                    items.push((sec, true, bm.name.clone(), Some(idx)));
                }
            }
            items.sort_by_key(|(sec, is_bm, _, _)| (*sec, *is_bm));

            self.add_section_header(&panel.list, "This Video");
            if items.is_empty() {
                self.add_empty_row(
                    &panel.list,
                    "No chapters or bookmarks on this video yet. Press ⌘B to add one.",
                );
            } else {
                for (sec, is_bm, title, bm_index) in items {
                    let row = self.make_bookmark_row(
                        &format_clock(sec),
                        &title,
                        is_bm,
                        bm_index,
                        Some((&video.id, sec)),
                        None,
                    );
                    panel.list.addArrangedSubview(&row);
                    ui::activate(&[row
                        .widthAnchor()
                        .constraintEqualToAnchor(&panel.list.widthAnchor())]);
                }
            }
        }

        self.add_section_header(&panel.list, "All Saved Bookmarks");
        if bookmarks.is_empty() {
            self.add_empty_row(
                &panel.list,
                "Press ⌘B on any YouTube video to save a timestamp bookmark.",
            );
        } else {
            for (idx, bm) in bookmarks.iter().enumerate().rev() {
                let clock = bookmark_video_and_seconds(&bm.url)
                    .map(|(_, s)| format_clock(s))
                    .unwrap_or_else(|| "0:00".into());
                let row =
                    self.make_bookmark_row(&clock, &bm.name, true, Some(idx), None, Some(&bm.url));
                panel.list.addArrangedSubview(&row);
                ui::activate(&[row
                    .widthAnchor()
                    .constraintEqualToAnchor(&panel.list.widthAnchor())]);
            }
        }
        let _ = mtm;
    }

    fn add_section_header(&self, list: &NSStackView, title: &str) {
        let label = NSTextField::labelWithString(&ns(title), self.mtm());
        label.setFont(Some(&NSFont::systemFontOfSize_weight(11., unsafe {
            NSFontWeightSemibold
        })));
        label.setTextColor(Some(&NSColor::secondaryLabelColor()));
        list.addArrangedSubview(&label);
    }

    fn add_empty_row(&self, list: &NSStackView, text: &str) {
        let label = NSTextField::wrappingLabelWithString(&ns(text), self.mtm());
        label.setFont(Some(&NSFont::systemFontOfSize(12.)));
        label.setTextColor(Some(&NSColor::secondaryLabelColor()));
        list.addArrangedSubview(&label);
    }

    fn make_bookmark_row(
        &self,
        time: &str,
        title: &str,
        is_bookmark: bool,
        delete_index: Option<usize>,
        seek: Option<(&str, u64)>,
        open_url: Option<&str>,
    ) -> Retained<NSBox> {
        let mtm = self.mtm();
        let row = BookmarkHoverRow::new(mtm);
        row.setBoxType(NSBoxType::Custom);
        row.setTitlePosition(NSTitlePosition::NoTitle);
        row.setCornerRadius(10.);
        row.setBorderWidth(1.);
        row.setBorderColor(&cinema_bar::hairline_color());
        row.setFillColor(&NSColor::colorWithWhite_alpha(1., 0.04));
        row.setContentViewMargins(NSSize::new(0., 0.));
        row.setTranslatesAutoresizingMaskIntoConstraints(false);
        let area = unsafe {
            objc2_app_kit::NSTrackingArea::initWithRect_options_owner_userInfo(
                objc2_app_kit::NSTrackingArea::alloc(),
                NSRect::ZERO,
                objc2_app_kit::NSTrackingAreaOptions::MouseEnteredAndExited
                    | objc2_app_kit::NSTrackingAreaOptions::ActiveInKeyWindow
                    | objc2_app_kit::NSTrackingAreaOptions::InVisibleRect,
                Some(&row),
                None,
            )
        };
        row.addTrackingArea(&area);
        let row = row.into_super();
        let badge = NSTextField::labelWithString(&ns(time), mtm);
        badge.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(
            11.,
            unsafe { NSFontWeightMedium },
        )));
        let badge_color = if is_bookmark {
            cinema_bar::highlight_color()
        } else {
            cinema_bar::accent_alpha(0.95)
        };
        badge.setTextColor(Some(&badge_color));
        badge.setTranslatesAutoresizingMaskIntoConstraints(false);

        let button = NSButton::new(mtm);
        button.setBordered(false);
        button.setTitle(&ns(title));
        button.setAlignment(objc2_app_kit::NSTextAlignment::Left);
        button.setFont(Some(&NSFont::systemFontOfSize(13.)));
        button.setLineBreakMode(objc2_app_kit::NSLineBreakMode::ByTruncatingTail);
        button.setTranslatesAutoresizingMaskIntoConstraints(false);
        if let Some((id, sec)) = seek {
            button.setIdentifier(Some(&ns(&format!("seek:{id}:{sec}"))));
        } else if let Some(url) = open_url {
            button.setIdentifier(Some(&ns(&format!("open:{url}"))));
        }
        unsafe {
            button.setTarget(Some(self));
            button.setAction(Some(sel!(bookmarkPanelActivate:)));
        }

        row.addSubview(&badge);
        row.addSubview(&button);

        if let Some(idx) = delete_index {
            let del = NSButton::new(mtm);
            del.setBordered(false);
            del.setTitle(ns_string!(""));
            del.setImage(ui::symbol("xmark.circle", "Delete bookmark").as_deref());
            del.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
            del.setToolTip(Some(ns_string!("Delete bookmark")));
            del.setTag(idx as NSInteger);
            del.setIdentifier(Some(ns_string!(BOOKMARK_DELETE_ID)));
            del.setAlphaValue(0.);
            del.setTranslatesAutoresizingMaskIntoConstraints(false);
            unsafe {
                del.setTarget(Some(self));
                del.setAction(Some(sel!(bookmarkPanelDelete:)));
            }
            row.addSubview(&del);
            ui::activate(&[
                del.centerYAnchor()
                    .constraintEqualToAnchor(&row.centerYAnchor()),
                del.trailingAnchor()
                    .constraintEqualToAnchor_constant(&row.trailingAnchor(), -8.),
                del.widthAnchor().constraintEqualToConstant(22.),
                del.heightAnchor().constraintEqualToConstant(22.),
                button
                    .trailingAnchor()
                    .constraintEqualToAnchor_constant(&del.leadingAnchor(), -4.),
            ]);
        } else {
            ui::activate(&[button
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&row.trailingAnchor(), -8.)]);
        }

        ui::activate(&[
            row.heightAnchor().constraintEqualToConstant(34.),
            badge
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&row.leadingAnchor(), 10.),
            badge
                .centerYAnchor()
                .constraintEqualToAnchor(&row.centerYAnchor()),
            button
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&badge.trailingAnchor(), 8.),
            button
                .centerYAnchor()
                .constraintEqualToAnchor(&row.centerYAnchor()),
        ]);
        badge.setContentHuggingPriority_forOrientation(
            750.,
            objc2_app_kit::NSLayoutConstraintOrientation::Horizontal,
        );
        button.setContentCompressionResistancePriority_forOrientation(
            1.,
            objc2_app_kit::NSLayoutConstraintOrientation::Horizontal,
        );
        row
    }

    pub(crate) fn bookmark_panel_activate(&self, sender: &NSControl) {
        let Some(ident) = sender.identifier().map(|s| s.to_string()) else {
            return;
        };
        if let Some(rest) = ident.strip_prefix("seek:")
            && let Some((id, sec_str)) = rest.split_once(':')
            && let Ok(sec) = sec_str.parse::<u64>()
        {
            let on_same = self.ivars().mode.get() == Mode::YouTube
                && self
                    .current_url()
                    .and_then(|u| video_id(&u))
                    .is_some_and(|cur| cur == id);
            if on_same && let Some(pane) = self.pane(Mode::YouTube) {
                let js = format!(
                    "(() => {{ const p = document.querySelector('#movie_player'); const v = p?.querySelector('video'); if (v && !p.classList.contains('ad-showing')) v.currentTime = {sec}; }})()"
                );
                run_js(&pane.web, &js);
            } else {
                self.open_link(&format!("https://www.youtube.com/watch?v={id}&t={sec}s"));
            }
        } else if let Some(url) = ident.strip_prefix("open:") {
            self.set_bookmarks_visible(false);
            self.open_link(url);
        }
    }

    pub(crate) fn bookmark_panel_delete(&self, sender: &NSControl) {
        let Ok(index) = usize::try_from(sender.tag()) else {
            return;
        };
        if !sender.isEnabled() {
            return;
        }
        sender.setEnabled(false);
        let row = unsafe { sender.superview() };
        if let Some(row) = row {
            let this = self.retain();
            motion::slide_out(&row, -20., 0., 0.16, move || {
                if remove_at(index) {
                    this.refresh_bookmarks_panel();
                    this.show_notice("Bookmark removed.");
                }
            });
            return;
        }
        if remove_at(index) {
            self.refresh_bookmarks_panel();
            self.show_notice("Bookmark removed.");
        }
    }

    fn with_current_markdown(&self, then: impl Fn(String, String) + 'static) {
        if self.ivars().mode.get() != Mode::YouTube {
            self.show_notice("Open a YouTube video to export chapters and bookmarks.");
            return;
        }
        let Some(route) = self.current_url().filter(|url| {
            is_supported_youtube_url(url) && !is_music_url(url) && url.path() == "/watch"
        }) else {
            self.show_notice("Open a YouTube video to export chapters and bookmarks.");
            return;
        };
        let Some(pane) = self.pane(Mode::YouTube) else {
            return;
        };
        let this = self.retain();
        let reply = RcBlock::new(move |value: *mut AnyObject, _error: *mut NSError| {
            let parsed = unsafe { value.as_ref() }
                .and_then(|v| v.downcast_ref::<NSString>())
                .and_then(|s| serde_json::from_str::<PageContext>(&s.to_string()).ok());
            let Some(ctx) = parsed else {
                this.show_notice("Couldn't read video chapters right now.");
                return;
            };
            let _ = &route;
            let chapters = if ctx.chapters.is_empty() {
                parse_chapters_from_description(&ctx.description)
            } else {
                ctx.chapters
            };
            let bookmarks = all();
            let markdown =
                format_markdown(&ctx.title, &ctx.id, &chapters, &bookmarks, &ctx.transcript);
            let title = if ctx.title.trim().is_empty() {
                ctx.id
            } else {
                ctx.title
            };
            then(title, markdown);
        });
        unsafe {
            pane.web
                .evaluateJavaScript_completionHandler(&ns(CHAPTERS_SCRIPT), Some(&reply));
        }
    }

    pub(crate) fn copy_bookmarks_markdown(&self) {
        let this = self.retain();
        self.with_current_markdown(move |_title, markdown| {
            let board = NSPasteboard::generalPasteboard();
            board.clearContents();
            if board.setString_forType(&ns(&markdown), unsafe { NSPasteboardTypeString }) {
                this.show_notice("Copied chapters & bookmarks as Markdown.");
            } else {
                this.show_notice("Couldn't write to the clipboard.");
            }
        });
    }

    pub(crate) fn export_bookmarks_markdown(&self) {
        let this = self.retain();
        self.with_current_markdown(move |title, markdown| {
            use objc2_app_kit::{NSModalResponseOK, NSSavePanel};
            let safe: String = title
                .chars()
                .map(|c| {
                    if matches!(c, '/' | '\\' | ':' | '\0') || c.is_control() {
                        '-'
                    } else {
                        c
                    }
                })
                .take(80)
                .collect();
            let file_name = format!(
                "{}.md",
                if safe.trim().is_empty() {
                    "DooTube Notes"
                } else {
                    safe.trim()
                }
            );
            let panel = NSSavePanel::savePanel(this.mtm());
            panel.setNameFieldStringValue(&ns(&file_name));
            if panel.runModal() != NSModalResponseOK {
                return;
            }
            if let Some(path) = panel.URL().and_then(|u| u.path()) {
                match std::fs::write(path.to_string(), markdown) {
                    Ok(()) => this.show_notice("Exported chapters & bookmarks as Markdown."),
                    Err(e) => this.show_notice(&format!("Couldn't export Markdown: {e}")),
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_urls_are_canonical_and_reject_invalid_values() {
        assert_eq!(
            timestamp_url("abcDe1234-_", 123.9).as_deref(),
            Some("https://www.youtube.com/watch?v=abcDe1234-_&t=123s")
        );
        assert_eq!(
            timestamp_url("id", 0.0).as_deref(),
            Some("https://www.youtube.com/watch?v=id&t=0s")
        );
        for (id, seconds) in [
            ("", 1.0),
            ("bad/id", 1.0),
            ("id", -1.0),
            ("id", f64::NAN),
            ("id", f64::INFINITY),
            ("id", u64::MAX as f64),
        ] {
            assert_eq!(timestamp_url(id, seconds), None);
        }
    }

    #[test]
    fn bookmarks_round_trip_as_json() {
        let bookmarks = vec![Bookmark {
            name: "A moment 🎬".into(),
            url: timestamp_url("abcDe1234-_", 65.5).unwrap(),
        }];
        let json = serde_json::to_string(&bookmarks).unwrap();
        assert_eq!(
            serde_json::from_str::<Vec<Bookmark>>(&json).unwrap(),
            bookmarks
        );
    }

    #[test]
    fn parses_chapters_from_video_description() {
        let desc = "Check out the repo!\n0:00 Intro\n01:15 - Architecture\n1:02:03 Deep Dive\nRandom line\n";
        let chapters = parse_chapters_from_description(desc);
        assert_eq!(
            chapters,
            vec![
                Chapter {
                    title: "Intro".into(),
                    seconds: 0
                },
                Chapter {
                    title: "Architecture".into(),
                    seconds: 75
                },
                Chapter {
                    title: "Deep Dive".into(),
                    seconds: 3723
                },
            ]
        );
        assert!(parse_chapters_from_description("1:00 Missing zero start\n2:00 End").is_empty());
    }

    #[test]
    fn formats_markdown_with_deep_links_chapters_and_transcript_context() {
        let chapters = vec![
            Chapter {
                title: "Intro".into(),
                seconds: 0,
            },
            Chapter {
                title: "Key Demo".into(),
                seconds: 65,
            },
        ];
        let bookmarks = vec![
            Bookmark {
                name: "Great point".into(),
                url: "https://www.youtube.com/watch?v=abcDe1234-_&t=70s".into(),
            },
            Bookmark {
                name: "Other video".into(),
                url: "https://www.youtube.com/watch?v=zzzzzzzzzzz&t=10s".into(),
            },
        ];
        let transcript = vec![TranscriptLine {
            timestamp: "1:10".into(),
            seconds: 70,
            text: "Here is the key benchmark result.".into(),
        }];
        let md = format_markdown(
            "Talk Title",
            "abcDe1234-_",
            &chapters,
            &bookmarks,
            &transcript,
        );
        assert!(md.contains("# Talk Title"));
        assert!(md.contains("[1:05](dootube://open?url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3DabcDe1234-_&t=65s) Key Demo"));
        assert!(md.contains("[1:10](dootube://open?url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3DabcDe1234-_&t=70s) **Great point**"));
        assert!(md.contains("> Here is the key benchmark result."));
        assert!(!md.contains("Other video"));
    }
}
