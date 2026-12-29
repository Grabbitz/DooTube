//! The two web panes (YouTube and YouTube Music) and the script injected into them.
use objc2::rc::Retained;
use objc2_web_kit::WKWebView;
use serde::{Deserialize, Serialize};
use std::{
    cell::{Cell, RefCell},
    time::Instant,
};
use url::Url;

use crate::{
    core::is_music_url,
    google_domains::{GOOGLE_DOMAINS, GOOGLE_EXACT_HOSTS},
};

/// Name of the script message handler that reports audible playback.
pub const MESSAGE_HANDLER: &str = "dootube";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    YouTube,
    Music,
}

/// A provider-owned browse destination for one section.
pub struct Destination {
    pub title: &'static str,
    pub url: &'static str,
    /// Path prefix that marks this destination as current; `/` matches only the root.
    pub path: &'static str,
}

const YOUTUBE_DESTINATIONS: [Destination; 4] = [
    Destination {
        title: "Home",
        url: "https://www.youtube.com/",
        path: "/",
    },
    Destination {
        title: "Shorts",
        url: "https://www.youtube.com/shorts",
        path: "/shorts",
    },
    Destination {
        title: "Subscriptions",
        url: "https://www.youtube.com/feed/subscriptions",
        path: "/feed/subscriptions",
    },
    Destination {
        title: "History",
        url: "https://www.youtube.com/feed/history",
        path: "/feed/history",
    },
];

const MUSIC_DESTINATIONS: [Destination; 3] = [
    Destination {
        title: "Home",
        url: "https://music.youtube.com/",
        path: "/",
    },
    Destination {
        title: "Explore",
        url: "https://music.youtube.com/explore",
        path: "/explore",
    },
    Destination {
        title: "Library",
        url: "https://music.youtube.com/library",
        path: "/library",
    },
];

impl Mode {
    pub const ALL: [Mode; 2] = [Mode::YouTube, Mode::Music];

    pub fn index(self) -> usize {
        match self {
            Mode::YouTube => 0,
            Mode::Music => 1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::YouTube => "YouTube",
            Mode::Music => "YouTube Music",
        }
    }

    /// The pane a YouTube URL belongs in.
    pub fn for_url(url: &Url) -> Mode {
        if is_music_url(url) {
            Mode::Music
        } else {
            Mode::YouTube
        }
    }

    pub fn destinations(self) -> &'static [Destination] {
        match self {
            Mode::YouTube => &YOUTUBE_DESTINATIONS,
            Mode::Music => &MUSIC_DESTINATIONS,
        }
    }

    pub fn home(self) -> &'static str {
        self.destinations()[0].url
    }

    pub fn search_placeholder(self) -> &'static str {
        match self {
            Mode::YouTube => "Search or paste a link",
            Mode::Music => "Search Music",
        }
    }

    pub fn search_url(self, query: &str) -> String {
        let query = url::form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>();
        match self {
            Mode::YouTube => format!("https://www.youtube.com/results?search_query={query}"),
            Mode::Music => format!("https://music.youtube.com/search?q={query}"),
        }
    }

    /// The search text of a results page in this section.
    pub fn search_query(self, url: &Url) -> Option<String> {
        let (path, key) = match self {
            Mode::YouTube => ("/results", "search_query"),
            Mode::Music => ("/search", "q"),
        };
        (url.path() == path)
            .then(|| {
                url.query_pairs()
                    .find(|(name, _)| name == key)
                    .map(|(_, value)| value.into_owned())
            })
            .flatten()
    }

    /// The official Google sign-in page for YouTube, returning to this section afterwards.
    pub fn sign_in_url(self) -> String {
        let encode =
            |text: &str| url::form_urlencoded::byte_serialize(text.as_bytes()).collect::<String>();
        let next = encode(self.home());
        let continue_to = encode(&format!(
            "https://www.youtube.com/signin?action_handle_signin=true&app=desktop&next={next}"
        ));
        format!(
            "https://accounts.google.com/ServiceLogin?service=youtube&uilel=3&passive=true&continue={continue_to}"
        )
    }
}

/// One persistent web view per section, so each keeps its page and history while the other is shown.
pub struct Pane {
    pub web: Retained<WKWebView>,
    /// A page has committed at least once (and the web process has not ended since).
    pub loaded: Cell<bool>,
    /// The first load failed, or the web process ended again soon after a reload; shown instead
    /// of the spinner until a retry commits.
    pub failed: Cell<bool>,
    /// `failed` because the web process ended repeatedly, not because the network failed.
    pub stopped: Cell<bool>,
    /// When WebKit last ended this pane's web process, to tell a one-off from a reload loop.
    pub ended_at: Cell<Option<Instant>>,
    /// The web process ended while this section was in the background; reload when it is shown.
    pub reload_when_shown: Cell<bool>,
    /// Last page DooTube requested here; used to retry and to know whether the pane was ever opened.
    pub last_requested: RefCell<Option<String>>,
    /// Video ID of the page when the document title last changed, so a title is
    /// never attributed to a video that YouTube has not finished switching to.
    pub title_video: RefCell<Option<String>>,
    /// Title of the media most recently heard in this pane, from the page's Media Session metadata.
    pub now_playing: RefCell<Option<String>>,
    /// A video from this pane is in Picture in Picture, so it stays playing while the window is away.
    pub pip_active: Cell<bool>,
}

impl Pane {
    pub fn new(web: Retained<WKWebView>) -> Self {
        Self {
            web,
            loaded: Cell::new(false),
            failed: Cell::new(false),
            stopped: Cell::new(false),
            ended_at: Cell::new(None),
            reload_when_shown: Cell::new(false),
            last_requested: RefCell::new(None),
            title_video: RefCell::new(None),
            now_playing: RefCell::new(None),
            pip_active: Cell::new(false),
        }
    }
}

/// A rect in page viewport points, top-left origin.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct PageRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Messages posted by [`page_script`].
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum PageMessage {
    /// Media became audible; `title` is the page's Media Session title, if any.
    Audible {
        #[serde(default)]
        title: String,
    },
    /// The page requested (with the element's viewport rect) or exited video fullscreen.
    /// `id` names the request; a later request gets a new one.
    Fullscreen {
        active: bool,
        #[serde(default)]
        rect: Option<PageRect>,
        #[serde(default)]
        id: u64,
    },
    /// A video entered or left Picture in Picture.
    Pip { active: bool },
    /// Entering or leaving Picture in Picture was rejected; `reason` is the DOMException name.
    #[serde(rename = "pipfailed")]
    PipFailed {
        #[serde(default)]
        reason: String,
    },
    /// The account switcher response returned by YouTube's same-origin endpoint.
    #[serde(rename = "accountidentity")]
    AccountIdentity {
        #[serde(default)]
        response: String,
    },
    /// How far the watch page's video has played, sent every 15 s while it plays and when it
    /// pauses, ends, or the page navigates away. `url` is the page it played on.
    Progress {
        url: String,
        seconds: f64,
        duration: f64,
    },
    /// The main watch-page video ended, excluding ads and live streams.
    #[serde(rename = "video_ended")]
    VideoEnded { url: String },
    /// A context menu is opening over this link; `url` is empty when it isn't over a link.
    #[serde(rename = "contextlink")]
    ContextLink {
        #[serde(default)]
        url: String,
        #[serde(default)]
        title: String,
    },
    /// YouTube Music's player bar changed track or play state.
    #[serde(rename = "nowplaying")]
    NowPlaying(Track),
    /// The watch page started video `id`; DooTube answers with its SponsorBlock segments.
    Segments { id: String },
    /// A sponsor segment `seconds` long was skipped.
    Skipped { seconds: f64 },
    /// Where YouTube Music's track is, about once a second while it plays.
    #[serde(rename = "musicprogress")]
    MusicProgress { position: f64, duration: f64 },
    /// YouTube watch page playback state for Audio-Only Mini Player.
    #[serde(rename = "youtubenowplaying")]
    YouTubeNowPlaying(YouTubePlayback),
    /// YouTube Music lyrics panel text for the Lyrics Drawer.
    #[serde(rename = "lyrics")]
    Lyrics(LyricsReport),
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct LyricsReport {
    #[serde(default)]
    pub duration: u32,
    #[serde(default, rename = "videoId")]
    pub video_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub synced: bool,
    #[serde(default, rename = "activeLine")]
    pub active_line: Option<usize>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct YouTubePlayback {
    #[serde(default, rename = "videoId")]
    pub video_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub playing: bool,
    #[serde(default)]
    pub position: f64,
    #[serde(default)]
    pub duration: f64,
    #[serde(default)]
    pub rate: f64,
}

impl YouTubePlayback {
    pub fn thumbnail_url(&self) -> Option<String> {
        crate::core::is_plain_video_id(&self.video_id)
            .then(|| format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", self.video_id))
    }
}

/// What YouTube Music's player bar is on, from the page's Media Session metadata.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Track {
    #[serde(default, rename = "videoId")]
    pub video_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    /// Largest artwork URL the page offers; only Google image hosts are ever downloaded.
    #[serde(default)]
    pub artwork: String,
    #[serde(default)]
    pub playing: bool,
}

impl Track {
    /// Artwork to download: HTTPS on Google's image hosts only.
    pub fn artwork_url(&self) -> Option<String> {
        google_image_url(&self.artwork)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountIdentity {
    pub name: String,
    pub email: Option<String>,
    pub handle: Option<String>,
    /// Largest account photo YouTube offers, limited to Google's image hosts.
    pub photo: Option<String>,
}

/// Accepts only HTTPS image URLs on Google's avatar, artwork, and thumbnail hosts.
fn google_image_url(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    (parsed.scheme() == "https"
        && [".ggpht.com", ".googleusercontent.com", ".ytimg.com"]
            .iter()
            .any(|suffix| host.ends_with(suffix)))
    .then(|| url.to_owned())
}

/// Parses the active identity from a `/getAccountSwitcherEndpoint` response.
pub fn parse_account_identity(response: &str) -> Option<AccountIdentity> {
    fn run_text(value: Option<&serde_json::Value>) -> Option<&str> {
        let value = value?;
        value
            .get("simpleText")
            .and_then(|text| text.as_str())
            .or_else(|| {
                value
                    .get("runs")?
                    .as_array()?
                    .first()?
                    .get("text")?
                    .as_str()
            })
            .filter(|text| !text.trim().is_empty())
    }

    /// Name, handle, section email, and photo of the selected account.
    type Selected = (String, Option<String>, Option<String>, Option<String>);

    fn visit<'a>(
        value: &'a serde_json::Value,
        inherited_email: Option<&'a str>,
        selected: &mut Option<Selected>,
    ) {
        // A section's header applies to its contents, but never to sibling sections.
        let section_email = value
            .get("header")
            .and_then(|header| header.get("googleAccountHeaderRenderer"))
            .and_then(|header| run_text(header.get("email")))
            .or_else(|| {
                value
                    .get("googleAccountHeaderRenderer")
                    .and_then(|header| run_text(header.get("email")))
            })
            .or(inherited_email);
        if let Some(item) = value.get("accountItem") {
            if item.get("isSelected").and_then(|value| value.as_bool()) == Some(true) {
                if let Some(name) = run_text(item.get("accountName")) {
                    let handle = run_text(item.get("channelHandle")).map(str::to_owned);
                    let photo = item
                        .pointer("/accountPhoto/thumbnails")
                        .and_then(|thumbnails| thumbnails.as_array()?.last()?.get("url")?.as_str())
                        .and_then(google_image_url);
                    *selected = Some((
                        name.to_owned(),
                        handle,
                        section_email.map(str::to_owned),
                        photo,
                    ));
                }
            }
        }
        match value {
            serde_json::Value::Array(values) => {
                for value in values {
                    visit(value, section_email, selected);
                }
            }
            serde_json::Value::Object(values) => {
                for value in values.values() {
                    visit(value, section_email, selected);
                }
            }
            _ => {}
        }
    }

    let response = response.trim_start_matches(")]}'");
    let value: serde_json::Value = serde_json::from_str(response).ok()?;
    let mut selected = None;
    visit(&value, None, &mut selected);
    // Even a lone item is not necessarily the active account unless YouTube marks it selected.
    let (name, handle, email, photo) = selected?;
    Some(AccountIdentity {
        name,
        email,
        handle,
        photo,
    })
}

/// Fetches YouTube's active account from the page's own same-origin session.
pub fn account_identity_script() -> String {
    format!(
        r#"(() => {{
  const post = (response) => window.webkit.messageHandlers.{MESSAGE_HANDLER}.postMessage(
    JSON.stringify({{ type: "accountidentity", response }}));
  (async () => {{
    try {{
      if (location.origin !== "https://www.youtube.com") return post("");
      const response = await fetch("/getAccountSwitcherEndpoint", {{ credentials: "same-origin" }});
      if (!response.ok) return post("");
      post(await response.text());
    }} catch (_) {{ post(""); }}
  }})();
}})()"#
    )
}

/// Notice text for a rejected Picture-in-Picture request.
pub fn pip_failure_notice(reason: &str) -> String {
    match reason {
        "NotAllowedError" => {
            "macOS didn't allow Picture in Picture. Click the video to play it, then try again."
                .to_owned()
        }
        "NotSupportedError" | "InvalidStateError" => {
            "This video can't play in Picture in Picture.".to_owned()
        }
        "" => "Picture in Picture didn't start.".to_owned(),
        reason => format!("Picture in Picture didn't start ({reason})."),
    }
}

/// Toggles Picture in Picture for the playing (or first loaded) video; returns a status word.
/// The request itself settles later: a rejection is posted as a `pipfailed` page message.
/// Run only from a user's click or menu command; the Picture-in-Picture API expects a user gesture.
pub fn toggle_pip_script() -> String {
    format!(
        r#"(() => {{
  const failed = (error) => window.webkit.messageHandlers.{MESSAGE_HANDLER}.postMessage(
    JSON.stringify({{ type: "pipfailed", reason: (error && error.name) || "" }}));
  if (document.pictureInPictureElement) {{
    document.exitPictureInPicture().catch(failed);
    return "exit";
  }}
  const all = [...document.querySelectorAll("video")];
  const videos = all.filter((video) => video.readyState > 0);
  const video = videos.find((video) => !video.paused) || videos[0];
  if (!video) return all.length ? "notstarted" : "none";
  if (!document.pictureInPictureEnabled || video.disablePictureInPicture) return "unsupported";
  video.requestPictureInPicture().catch(failed);
  return "enter";
}})()"#
    )
}

/// Steps the playing (or first loaded) video's speed by `delta`, past YouTube's own 2× cap;
/// a `delta` of 0 resets to normal. Returns the new rate, or 0 when there is no video.
pub fn change_speed_script(delta: f64) -> String {
    format!(
        r#"(() => {{
  const videos = [...document.querySelectorAll("video")].filter((video) => video.readyState > 0);
  const video = videos.find((video) => !video.paused) || videos[0];
  if (!video) return 0;
  const delta = {delta};
  video.playbackRate = delta === 0 ? 1
    : Math.min(4, Math.max(0.25, Math.round((video.playbackRate + delta) * 4) / 4));
  // The page script reapplies this speed to each new video.
  if (video.playbackRate === 1) localStorage.removeItem("dootubeRate");
  else localStorage.setItem("dootubeRate", video.playbackRate);
  return video.playbackRate;
}})()"#
    )
}

/// Video quality choices for YouTube's player: menu title and the player's quality level
/// (empty for YouTube's own automatic choice).
pub const QUALITIES: [(&str, &str); 6] = [
    ("Auto", ""),
    ("2160p (4K)", "hd2160"),
    ("1440p", "hd1440"),
    ("1080p", "hd1080"),
    ("720p", "hd720"),
    ("480p", "large"),
];

/// Settings the page script applies, from DooTube's View and Controls menus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct PagePrefs {
    /// Start YouTube videos where they were left.
    pub resume: bool,
    /// Hide comments, suggested videos, and end-screen cards on watch pages.
    pub focus: bool,
    /// A [`QUALITIES`] level, or empty for automatic.
    pub quality: &'static str,
    /// Hide Shorts shelves in feeds and search.
    pub hide_shorts: bool,
    /// Ask DooTube for SponsorBlock segments and skip them.
    pub sponsorblock: bool,
    pub ab_loop: bool,
    pub default_speed: bool,
    pub audio_only: bool,
}

/// Applies changed settings to an open page; new pages get them from [`page_script`].
pub fn set_prefs_script(prefs: PagePrefs) -> String {
    let prefs = serde_json::to_string(&prefs).expect("prefs serialize");
    format!("window.__dootubeSetPrefs && window.__dootubeSetPrefs({prefs})")
}

const WEB_FONT_HOSTS: [&str; 4] = [
    "youtube.com",
    "www.youtube.com",
    "m.youtube.com",
    "music.youtube.com",
];

// YouTube's /signin endpoint hands off to the Google account flow.
const WEB_FONT_AUTH_ROUTES: [&str; 6] = [
    "signin",
    "signout",
    "logout",
    "login",
    "servicelogin",
    "account_login",
];

/// Only ordinary provider HTTPS pages can request the selected web font.
pub fn is_web_font_page(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url
            .host_str()
            .is_some_and(|host| WEB_FONT_HOSTS.contains(&host))
        && !url
            .path_segments()
            .and_then(|mut parts| parts.next())
            .is_some_and(|route| {
                WEB_FONT_AUTH_ROUTES
                    .iter()
                    .any(|auth| route.eq_ignore_ascii_case(auth))
            })
}

/// Apply at document start, before the provider renders its text.
pub fn web_font_script(font: Option<&str>) -> String {
    let scope = serde_json::to_string(&(WEB_FONT_HOSTS, WEB_FONT_AUTH_ROUTES))
        .expect("font scope serializes");
    let font = serde_json::to_string(&font).expect("web font serializes");
    format!("({})({scope}, {font})", include_str!("web_font.js"))
}

/// Refresh an existing document in the same isolated world as [`web_font_script`].
pub fn set_web_font_script(font: Option<&str>) -> String {
    let font = serde_json::to_string(&font).expect("web font serializes");
    format!("globalThis.__dootubeSetWebFont?.({font})")
}

/// Document-start script: hides the site chrome DooTube replaces and reports audible playback.
pub fn page_script(prefs: PagePrefs) -> String {
    let handler = serde_json::to_string(MESSAGE_HANDLER).expect("handler serializes");
    let prefs = serde_json::to_string(&prefs).expect("prefs serialize");
    let youtube_css = serde_json::to_string(include_str!("youtube_chrome.css")).expect("string");
    let music_css = serde_json::to_string(include_str!("music_chrome.css")).expect("string");
    let mut script = format!(
        "{}({handler}, {prefs}, {youtube_css}, {music_css});\n",
        include_str!("page_bridge.js")
    );
    script.push_str(&fullscreen_shim_script());
    script
        .push_str(&include_str!("music_player.js").replace("__DOOTUBE_HANDLER__", MESSAGE_HANDLER));
    script
}

/// Presses YouTube Music's own player-bar button for `action` (`playpause`, `next`, or
/// `previous`); see `music_player.js`.
pub fn music_control_script(action: &str) -> String {
    format!("window.__dootubeControl && window.__dootubeControl({action:?})")
}

pub fn music_lyrics_script(open_tab: bool) -> String {
    format!("window.__dootubeRequestLyrics && window.__dootubeRequestLyrics({open_tab})")
}

pub fn youtube_control_script(action: &str) -> String {
    format!("window.__dootubeYouTubeControl && window.__dootubeYouTubeControl({action:?})")
}

pub fn youtube_seek_script(fraction: f64) -> String {
    format!("window.__dootubeYouTubeSeek && window.__dootubeYouTubeSeek({fraction})")
}

/// Starts playback of the track (`id`) Continue Listening just restored: presses the player
/// bar's play/pause button while that track's media stays paused, retrying until it plays
/// or 15s pass. Every tick re-checks the deadline first and that the page still shows `id`
/// (by URL or player) — a same-document navigation to another track stops the loop instead
/// of toggling it.
pub fn music_restore_play_script(id: &str) -> String {
    format!(
        r##"(() => {{
  const expected = {id:?};
  const started = Date.now();
  let lastClick = 0;
  const currentIds = () => {{
    const ids = new Set();
    const fromUrl = new URL(location.href).searchParams.get("v");
    if (fromUrl) ids.add(fromUrl);
    try {{
      const fromPlayer = document.querySelector("#movie_player")?.getVideoData?.()?.video_id;
      if (fromPlayer) ids.add(fromPlayer);
    }} catch (_) {{}}
    return ids;
  }};
  const tick = () => {{
    if (Date.now() - started >= 15000) return;
    const ids = currentIds();
    if (ids.size && !ids.has(expected)) return;
    const media = document.querySelector("ytmusic-player video, video");
    if (media && !media.paused) return;
    if (ids.has(expected) && window.__dootubeControl && Date.now() - lastClick > 2000) {{
      lastClick = Date.now();
      window.__dootubeControl("playpause");
    }}
    setTimeout(tick, 400);
  }};
  tick();
}})()"##
    )
}

/// Keep page fullscreen events in the main app window instead of asking WebKit to create its
/// separate element-fullscreen window.
fn fullscreen_shim_script() -> String {
    let handler = serde_json::to_string(MESSAGE_HANDLER).expect("handler serializes");
    format!("{}({handler});\n", include_str!("fullscreen_shim.js"))
}

/// Keep its exact host rule aligned with `core::is_google_sign_in_url`; both are generated from
/// the shared Google domain and exact-host constants.
/// Passkey ceremonies in a `WKWebView` are only authorized for apps holding Apple's restricted
/// web-browser public-key-credential entitlement (or the site's associated domains), so every
/// request is rejected. Google's page still detects `PublicKeyCredential`, offers a passkey, and
/// dead-ends on a "check Bluetooth" error. Without the API, Google goes straight to password and
/// its other challenges. Scoped to Google sign-in hosts; YouTube pages keep WebKit's defaults.
pub fn sign_in_passkey_script() -> String {
    let domains = serde_json::to_string(GOOGLE_DOMAINS).expect("Google domains serialize to JSON");
    let exact_hosts =
        serde_json::to_string(GOOGLE_EXACT_HOSTS).expect("Google hosts serialize to JSON");
    format!(
        "{}({domains}, {exact_hosts});",
        include_str!("sign_in_passkey.js")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_fonts_only_sync_on_provider_content_pages() {
        let allowed = |url| is_web_font_page(&Url::parse(url).unwrap());
        assert!(allowed("https://www.youtube.com/watch?v=example"));
        assert!(allowed("https://music.youtube.com/library"));
        assert!(allowed("https://m.youtube.com/shorts"));
        assert!(allowed("https://youtube.com/"));
        assert!(!allowed("https://accounts.google.com/ServiceLogin"));
        assert!(!allowed(
            "https://www.youtube.com/signin?action_handle_signin=true"
        ));
        assert!(!allowed("https://www.youtube.com/SignIn/"));
        assert!(!allowed("https://www.youtube.com/logout"));
        assert!(!allowed("https://www.youtube.com.example.org/"));
        assert!(!allowed("https://www.youtube.com:444/"));
        assert!(!allowed("https://user@music.youtube.com/"));
        assert!(!allowed("http://music.youtube.com/"));
    }

    #[test]
    fn page_script_message_payloads_parse() {
        let parse = |json: &str| serde_json::from_str::<PageMessage>(json).unwrap();
        assert!(matches!(
            parse(r#"{"type":"pipfailed","reason":"NotAllowedError"}"#),
            PageMessage::PipFailed { reason } if reason == "NotAllowedError"
        ));
        assert!(matches!(
            parse(r#"{"type":"pip","active":true}"#),
            PageMessage::Pip { active: true }
        ));
        assert!(matches!(
            parse(
                r#"{"type":"fullscreen","active":true,"rect":{"x":24,"y":80.5,"width":854,"height":480},"id":3}"#
            ),
            PageMessage::Fullscreen {
                active: true,
                rect: Some(PageRect {
                    x: 24.,
                    y: 80.5,
                    width: 854.,
                    height: 480.
                }),
                id: 3
            }
        ));
        assert!(matches!(
            parse(r#"{"type":"fullscreen","active":false}"#),
            PageMessage::Fullscreen {
                active: false,
                rect: None,
                id: 0
            }
        ));
        assert!(
            matches!(parse(r#"{"type":"audible","title":"Song"}"#), PageMessage::Audible { title } if title == "Song")
        );
        assert!(matches!(
            parse(r#"{"type":"contextlink","url":"https://www.youtube.com/watch?v=a","title":"T"}"#),
            PageMessage::ContextLink { url, title } if url.ends_with("v=a") && title == "T"
        ));
        assert!(pip_failure_notice("NotAllowedError").contains("Click the video"));
        assert!(matches!(
            parse(r#"{"type":"progress","url":"https://www.youtube.com/watch?v=a","seconds":61.5,"duration":600}"#),
            PageMessage::Progress { url, seconds, duration }
                if url.ends_with("v=a") && seconds == 61.5 && duration == 600.
        ));
        let PageMessage::NowPlaying(track) = parse(
            r#"{"type":"nowplaying","title":"Song","artist":"Artist","artwork":"https://lh3.googleusercontent.com/a=w544","playing":true,"videoId":"abcde123456"}"#,
        ) else {
            panic!("nowplaying payload");
        };
        assert_eq!(
            track,
            Track {
                video_id: "abcde123456".into(),
                title: "Song".into(),
                artist: "Artist".into(),
                artwork: "https://lh3.googleusercontent.com/a=w544".into(),
                playing: true,
            }
        );
    }

    #[test]
    fn track_artwork_downloads_only_from_google_image_hosts() {
        let artwork = |url: &str| {
            Track {
                artwork: url.into(),
                ..Track::default()
            }
            .artwork_url()
        };
        assert!(artwork("https://i.ytimg.com/vi/x/sddefault.jpg").is_some());
        assert!(artwork("https://lh3.googleusercontent.com/a=w544").is_some());
        assert_eq!(artwork("http://i.ytimg.com/vi/x/sddefault.jpg"), None);
        assert_eq!(artwork("https://ytimg.com.example.org/a.jpg"), None);
        assert_eq!(artwork("https://example.com/i.ytimg.com.jpg"), None);
        assert_eq!(artwork(""), None);
    }

    #[test]
    fn account_menu_identity_parses_selected_account() {
        let response = r#")]}'
{"actions":[{"openPopupAction":{"popup":{"multiPageMenuRenderer":{"sections":[
  {"accountSectionListRenderer":{"header":{"googleAccountHeaderRenderer":{"email":{"runs":[{"text":"owner@example.com"}]}}},"contents":[{"accountItemSectionRenderer":{"contents":[
    {"accountItem":{"accountName":{"simpleText":"Personal"},"channelHandle":{"simpleText":"@personal"},"isSelected":false}},
    {"accountItem":{"accountName":{"simpleText":"Video Channel"},"channelHandle":{"simpleText":"@videos"},"isSelected":true}}
  ]}}]}}
]}}}}]}"#;
        assert_eq!(
            parse_account_identity(response),
            Some(AccountIdentity {
                name: "Video Channel".to_owned(),
                email: Some("owner@example.com".to_owned()),
                handle: Some("@videos".to_owned()),
                photo: None,
            })
        );
    }

    #[test]
    fn account_photo_uses_largest_google_hosted_thumbnail() {
        let with_photo = |url: &str| {
            format!(
                r#"{{"accountItem":{{"accountName":{{"simpleText":"Me"}},"isSelected":true,"accountPhoto":{{"thumbnails":[{{"url":"https://yt3.ggpht.com/small=s48"}},{{"url":"{url}"}}]}}}}}}"#
            )
        };
        let photo = |url: &str| parse_account_identity(&with_photo(url)).and_then(|id| id.photo);
        assert_eq!(
            photo("https://yt3.ggpht.com/big=s88").as_deref(),
            Some("https://yt3.ggpht.com/big=s88")
        );
        assert_eq!(photo("https://evil.example.com/a.png"), None);
        assert_eq!(photo("http://yt3.ggpht.com/big=s88"), None);
    }

    #[test]
    fn account_menu_identity_uses_selected_section_email() {
        let response = r#")]}'
{"actions":[{"openPopupAction":{"popup":{"multiPageMenuRenderer":{"sections":[
  {"accountSectionListRenderer":{"header":{"googleAccountHeaderRenderer":{"email":{"simpleText":"a@example.com"}}},"contents":[{"accountItemSectionRenderer":{"contents":[
    {"accountItem":{"accountName":{"simpleText":"First Channel"},"channelHandle":{"simpleText":"@first"},"isSelected":false}}
  ]}}]}},
  {"accountSectionListRenderer":{"header":{"googleAccountHeaderRenderer":{"email":{"runs":[{"text":"b@example.com"}]}}},"contents":[{"accountItemSectionRenderer":{"contents":[
    {"accountItem":{"accountName":{"runs":[{"text":"Second Channel"}]},"channelHandle":{"runs":[{"text":"@second"}]},"isSelected":true}}
  ]}}]}}
]}}}}]}"#;
        assert_eq!(
            parse_account_identity(response),
            Some(AccountIdentity {
                name: "Second Channel".to_owned(),
                email: Some("b@example.com".to_owned()),
                handle: Some("@second".to_owned()),
                photo: None,
            })
        );
    }

    #[test]
    fn account_menu_identity_requires_selected_account() {
        let response = r#")]}'
{"actions":[{"openPopupAction":{"popup":{"multiPageMenuRenderer":{"sections":[
  {"accountSectionListRenderer":{"header":{"googleAccountHeaderRenderer":{"email":{"simpleText":"owner@example.com"}}},"contents":[{"accountItemSectionRenderer":{"contents":[
    {"accountItem":{"accountName":{"simpleText":"Channel"},"channelHandle":{"simpleText":"@channel"},"isSelected":false}}
  ]}}]}}
]}}}}]}"#;
        assert_eq!(parse_account_identity(response), None);
    }

    #[test]
    fn account_menu_identity_allows_handle_or_name_only() {
        let handle_only = r#")]}'
{"data":{"actions":[{"getMultiPageMenuAction":{"menu":{"multiPageMenuRenderer":{"sections":[
  {"accountSectionListRenderer":{"contents":[{"accountItemSectionRenderer":{"contents":[
    {"accountItem":{"accountName":{"simpleText":"Creator"},"channelHandle":{"simpleText":"@creator"},"isSelected":true}}
  ]}}]}}
]}}}}]}}"#;
        assert_eq!(
            parse_account_identity(handle_only),
            Some(AccountIdentity {
                name: "Creator".to_owned(),
                email: None,
                handle: Some("@creator".to_owned()),
                photo: None,
            })
        );

        let name_only = r#"{"data":{"actions":[{"getMultiPageMenuAction":{"menu":{"multiPageMenuRenderer":{"sections":[
  {"accountSectionListRenderer":{"contents":[{"accountItemSectionRenderer":{"contents":[
    {"accountItem":{"accountName":{"simpleText":"Viewer"},"isSelected":true}}
  ]}}]}}
]}}}}]}}"#;
        assert_eq!(
            parse_account_identity(name_only),
            Some(AccountIdentity {
                name: "Viewer".to_owned(),
                email: None,
                handle: None,
                photo: None,
            })
        );
    }

    #[test]
    fn search_urls_keep_the_query_inside_one_parameter() {
        let query = "a&b=c #d ไทย";
        for mode in Mode::ALL {
            let url = Url::parse(&mode.search_url(query)).unwrap();
            assert_eq!(Mode::for_url(&url), mode);
            assert_eq!(url.query_pairs().count(), 1);
            assert_eq!(url.fragment(), None);
            assert_eq!(mode.search_query(&url).as_deref(), Some(query));
            let home = Url::parse(mode.home()).unwrap();
            assert_eq!(mode.search_query(&home), None);
        }
    }

    #[test]
    fn sign_in_returns_to_the_section_it_started_in() {
        let param = |url: &str, name: &str| {
            Url::parse(url)
                .unwrap()
                .query_pairs()
                .find(|(key, _)| key == name)
                .unwrap()
                .1
                .into_owned()
        };
        for mode in Mode::ALL {
            let start = mode.sign_in_url();
            assert!(crate::core::is_google_sign_in_url(
                &Url::parse(&start).unwrap()
            ));
            assert_eq!(param(&param(&start, "continue"), "next"), mode.home());
        }
    }
}
