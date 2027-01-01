use crate::google_domains::{GOOGLE_DOMAINS, GOOGLE_EXACT_HOSTS};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use url::Url;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Navigation {
    Search(String),
    Page(Url),
    Video(Url),
}

pub fn parse_input(input: &str) -> Result<Navigation, &'static str> {
    let value = input.trim();
    if value.is_empty() {
        return Err("Enter a search or YouTube link.");
    }
    let likely_url = value.contains("://")
        || value.starts_with("youtu.be/")
        || value.starts_with("youtube.com/")
        || value.starts_with("www.youtube.com/")
        || value.starts_with("m.youtube.com/")
        || value.starts_with("music.youtube.com/");
    if !likely_url {
        let scheme = value
            .split_once(':')
            .map(|(prefix, _)| prefix)
            .unwrap_or_default();
        // "data: science course" is a search; a link has no spaces.
        let spaced = value.contains(char::is_whitespace);
        if !spaced && is_link_scheme(scheme) {
            return Err("Only YouTube web links are supported.");
        }
        return Ok(Navigation::Search(value.to_owned()));
    }
    let candidate = if value.contains("://") {
        value.to_owned()
    } else {
        format!("https://{value}")
    };
    let mut url = Url::parse(&candidate).map_err(|_| "That link is not a valid YouTube URL.")?;
    if url.scheme() != "https" && url.scheme() != "http" {
        return Err("Only YouTube web links are supported.");
    }
    if url.scheme() == "http" {
        url.set_scheme("https")
            .map_err(|_| "Only secure YouTube web links are supported.")?;
    }
    if !url.username().is_empty() || url.password().is_some() || url.port().is_some() {
        return Err("YouTube links with credentials or custom ports are not supported.");
    }
    if !is_supported_youtube_url(&url) {
        return Err("Only YouTube links can be opened here.");
    }
    let host = url.host_str().unwrap_or_default();
    let host = host
        .strip_prefix("www.")
        .or_else(|| host.strip_prefix("m."))
        .unwrap_or(host);
    let path = url.path().trim_matches('/');
    let is_video = if host == "youtu.be" {
        !path.is_empty()
    } else if path == "watch" {
        url.query_pairs()
            .any(|(key, value)| key == "v" && !value.is_empty())
    } else {
        let mut segments = path.split('/');
        let (kind, id, rest) = (segments.next(), segments.next(), segments.next());
        matches!((kind,id,rest),(Some("shorts"|"embed"|"live"),Some(id),None) if !id.is_empty())
    };
    Ok(if is_video {
        Navigation::Video(url)
    } else {
        Navigation::Page(url)
    })
}

fn is_link_scheme(scheme: &str) -> bool {
    [
        "javascript",
        "file",
        "data",
        "mailto",
        "http",
        "https",
        "ftp",
    ]
    .iter()
    .any(|name| scheme.eq_ignore_ascii_case(name))
}

pub fn is_supported_youtube_url(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    let host = host
        .strip_prefix("www.")
        .or_else(|| host.strip_prefix("m."))
        .unwrap_or(host);
    matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && matches!(
            host,
            "youtube.com" | "music.youtube.com" | "youtu.be" | "youtube-nocookie.com"
        )
}

pub fn is_music_url(url: &Url) -> bool {
    is_supported_youtube_url(url) && url.host_str() == Some("music.youtube.com")
}

/// Google pages the official YouTube sign-in and sign-out flows pass through.
pub fn is_google_sign_in_url(url: &Url) -> bool {
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    if GOOGLE_EXACT_HOSTS.contains(&host) {
        return true;
    }
    if let Some(domain) = host.strip_prefix("accounts.") {
        return GOOGLE_DOMAINS.contains(&domain);
    }
    let domain = host.strip_prefix("www.").unwrap_or(host);
    url.path().starts_with("/accounts/") && GOOGLE_DOMAINS.contains(&domain)
}

/// Returns the YouTube video ID for watch, youtu.be, shorts, embed, and live links.
pub fn video_id(url: &Url) -> Option<String> {
    if !is_supported_youtube_url(url) {
        return None;
    }
    let host = url.host_str().unwrap_or_default();
    let host = host
        .strip_prefix("www.")
        .or_else(|| host.strip_prefix("m."))
        .unwrap_or(host);
    let mut segments = url.path().trim_matches('/').split('/');
    let id = match (host, segments.next(), segments.next(), segments.next()) {
        ("youtu.be", Some(id), None, None) => Some(id.to_owned()),
        (_, Some("watch"), None, None) => url
            .query_pairs()
            .find(|(key, _)| key == "v")
            .map(|(_, value)| value.into_owned()),
        (_, Some("shorts" | "embed" | "live"), Some(id), None) => Some(id.to_owned()),
        _ => None,
    };
    id.filter(|id| !id.is_empty())
}

/// Turns a YouTube or YouTube Music document title into a display title, or `None` for generic page titles.
pub fn clean_page_title(title: &str) -> Option<String> {
    let title = strip_notification_count(title.trim());
    let title = title
        .strip_suffix(" - YouTube Music")
        .or_else(|| title.strip_suffix(" - YouTube"))
        .unwrap_or(title)
        .trim();
    (!title.is_empty() && title != "YouTube" && title != "YouTube Music").then(|| title.to_owned())
}

/// Removes the unread-notification count YouTube prefixes to the document title for signed-in
/// accounts: `(1) `…`(99) ` or `(99+) `. Longer numbers, such as a year, belong to the title.
fn strip_notification_count(title: &str) -> &str {
    let Some((count, rest)) = title
        .strip_prefix('(')
        .and_then(|title| title.split_once(") "))
    else {
        return title;
    };
    let digits = count.strip_suffix('+').unwrap_or(count);
    if (1..=2).contains(&digits.len()) && digits.bytes().all(|byte| byte.is_ascii_digit()) {
        rest
    } else {
        title
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct QueueItem {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Where the video was left, in whole seconds; `None` to start from the beginning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<u32>,
    /// The video's length in whole seconds, once it has played.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<u32>,
}

/// Where to resume a video left at `seconds` of `duration`: `None` near the start, or near the
/// end where YouTube would only show the end screen.
pub fn resume_point(seconds: f64, duration: f64) -> Option<u32> {
    (seconds.is_finite() && duration.is_finite() && seconds >= 10. && duration - seconds >= 20.)
        .then_some(seconds as u32)
}

impl QueueItem {
    /// How far through the video it was left (0…1), when that is known.
    pub fn progress(&self) -> Option<f64> {
        let (position, duration) = (self.position?, self.duration?);
        (duration > 0).then(|| (f64::from(position) / f64::from(duration)).min(1.))
    }
    pub fn video_id(&self) -> Option<String> {
        Url::parse(&self.url).ok().as_ref().and_then(video_id)
    }
    /// Saved title, falling back to the video ID when the title was never captured.
    pub fn label(&self) -> String {
        self.title
            .clone()
            .or_else(|| self.video_id())
            .unwrap_or_else(|| "YouTube video".to_owned())
    }
    /// The link to open: YouTube watch links start at the saved position (replacing any `t` or
    /// `start` already in the link). Music, Shorts, and live links open as saved.
    pub fn resume_url(&self) -> String {
        let Some(position) = self.position else {
            return self.url.clone();
        };
        let Ok(mut url) = Url::parse(&self.url) else {
            return self.url.clone();
        };
        let host = url.host_str().unwrap_or_default();
        let watch = (host == "youtu.be" && video_id(&url).is_some())
            || (!is_music_url(&url) && url.path() == "/watch" && video_id(&url).is_some());
        if !watch {
            return self.url.clone();
        }
        let kept: Vec<(String, String)> = url
            .query_pairs()
            .filter(|(key, _)| key != "t" && key != "start")
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect();
        url.query_pairs_mut()
            .clear()
            .extend_pairs(kept)
            .append_pair("t", &format!("{position}s"));
        url.into()
    }
    /// YouTube's medium (320×180) thumbnail for the saved video, when its ID looks like one.
    pub fn thumbnail_url(&self) -> Option<String> {
        Url::parse(&self.url)
            .ok()
            .as_ref()
            .and_then(video_thumbnail)
    }
}

/// The same provider-owned thumbnail policy for live pages and saved queue items.
pub fn video_thumbnail(url: &Url) -> Option<String> {
    video_id(url)
        .filter(|id| {
            id.len() <= 32
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        })
        .map(|id| format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"))
}

/// Index of the item for the same video as `url` (or the same URL when it has no video ID).
fn index_in(items: &[QueueItem], url: &Url) -> Option<usize> {
    let id = video_id(url);
    items.iter().position(|item| match &id {
        Some(id) => item.video_id().as_ref() == Some(id),
        None => item.url == url.as_str(),
    })
}

/// Name shown for the list saved without one, as in every state file before lists existed.
pub const DEFAULT_LIST: &str = "Up Next";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AppState {
    /// The open list; every queue command acts on it.
    pub up_next: Vec<QueueItem>,
    /// Name of `up_next`; empty means [`DEFAULT_LIST`].
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub list_name: String,
    /// The other saved lists, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub other_lists: BTreeMap<String, Vec<QueueItem>>,
}

impl AppState {
    /// Index of the saved item for the same video (or the same URL when no video ID exists).
    pub fn position(&self, url: &Url) -> Option<usize> {
        index_in(&self.up_next, url)
    }
    /// The entry immediately after the saved video, in the current queue order.
    pub fn next_after(&self, url: &Url) -> Option<&QueueItem> {
        self.up_next.get(self.position(url)? + 1)
    }
    pub fn add(&mut self, url: &Url, title: Option<String>) -> bool {
        if self.position(url).is_some() {
            return false;
        }
        self.up_next.push(QueueItem {
            url: url.as_str().to_owned(),
            title,
            ..QueueItem::default()
        });
        true
    }
    pub fn remove(&mut self, index: usize) -> Option<QueueItem> {
        (index < self.up_next.len()).then(|| self.up_next.remove(index))
    }
    /// Records where the saved item for `url`'s video was left, and its length; `false` when it
    /// isn't saved or nothing changed.
    pub fn set_position(
        &mut self,
        url: &Url,
        position: Option<u32>,
        duration: Option<u32>,
    ) -> bool {
        match self.position(url).map(|index| &mut self.up_next[index]) {
            Some(item) if (item.position, item.duration) != (position, duration) => {
                item.position = position;
                item.duration = duration;
                true
            }
            _ => false,
        }
    }
    pub fn list_title(&self) -> &str {
        if self.list_name.is_empty() {
            DEFAULT_LIST
        } else {
            &self.list_name
        }
    }
    /// Every list's name, sorted.
    pub fn list_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.other_lists.keys().cloned().collect();
        names.push(self.list_title().to_owned());
        names.sort();
        names
    }
    /// A usable new name: trimmed, at most 60 characters, and not already a list's name.
    pub fn free_name(&self, name: &str) -> Option<String> {
        let name: String = name.trim().chars().take(60).collect();
        (!name.is_empty() && !self.list_names().contains(&name)).then_some(name)
    }
    /// Opens the list `name`, keeping the open one with the others.
    pub fn switch_list(&mut self, name: &str) -> bool {
        let Some(items) = self.other_lists.remove(name) else {
            return false;
        };
        let title = self.list_title().to_owned();
        let previous = std::mem::replace(&mut self.up_next, items);
        self.other_lists.insert(title, previous);
        self.list_name = name.to_owned();
        true
    }
    /// Opens a new, empty list.
    pub fn new_list(&mut self, name: &str) -> bool {
        let Some(name) = self.free_name(name) else {
            return false;
        };
        let title = self.list_title().to_owned();
        let previous = std::mem::take(&mut self.up_next);
        self.other_lists.insert(title, previous);
        self.list_name = name;
        true
    }
    pub fn rename_list(&mut self, name: &str) -> bool {
        let Some(name) = self.free_name(name) else {
            return false;
        };
        self.list_name = name;
        true
    }
    /// Deletes the open list and opens the first other one; the last list can't be deleted.
    pub fn delete_list(&mut self) -> bool {
        let Some((name, items)) = self.other_lists.pop_first() else {
            return false;
        };
        self.up_next = items;
        self.list_name = name;
        true
    }
    /// Adds every YouTube link in `other`'s lists to the list of the same name (creating it),
    /// skipping videos that list already has. Returns how many were added.
    pub fn merge(&mut self, other: AppState) -> usize {
        let title = other.list_title().to_owned();
        let mut added = 0;
        let mut created = Vec::new();
        for (name, items) in other
            .other_lists
            .into_iter()
            .chain([(title, other.up_next)])
        {
            let name: String = name.trim().chars().take(60).collect();
            let name = if name.is_empty() {
                DEFAULT_LIST.to_owned()
            } else {
                name
            };
            let list = if name == self.list_title() {
                &mut self.up_next
            } else {
                if !self.other_lists.contains_key(&name) {
                    created.push(name.clone());
                }
                self.other_lists.entry(name).or_default()
            };
            for item in items {
                // The file is untrusted: keep only YouTube links, as typed links are.
                let url = match parse_input(&item.url) {
                    Ok(Navigation::Video(url) | Navigation::Page(url)) => url,
                    _ => continue,
                };
                if index_in(list, &url).is_some() {
                    continue;
                }
                list.push(QueueItem {
                    url: url.into(),
                    title: item.title.map(|title| title.chars().take(200).collect()),
                    position: item.position,
                    duration: item.duration,
                });
                added += 1;
            }
        }
        // Lists the import named but gave no new links to aren't created.
        for name in created {
            if self.other_lists.get(&name).is_some_and(Vec::is_empty) {
                self.other_lists.remove(&name);
            }
        }
        added
    }
    /// Where item `from` lands when dropped in the gap before item `gap` (`len` is after the
    /// last). `None` when either is out of range or the item would stay where it is.
    pub fn drop_destination(&self, from: usize, gap: usize) -> Option<usize> {
        if from >= self.up_next.len() || gap > self.up_next.len() {
            return None;
        }
        // Removing the item first shifts every later gap up by one.
        let to = if gap > from { gap - 1 } else { gap };
        (to != from).then_some(to)
    }
    /// Saves `url` (if it isn't already) and puts it right after `current`'s entry, or first
    /// when `current` isn't saved. `false` when nothing changed.
    pub fn play_next(&mut self, url: &Url, title: Option<String>, current: Option<&Url>) -> bool {
        let added = self.add(url, title);
        let Some(from) = self.position(url) else {
            return added;
        };
        let gap = current
            .and_then(|current| self.position(current))
            .map_or(0, |index| index + 1);
        self.drop_destination(from, gap)
            .is_some_and(|to| self.move_item(from, to))
            || added
    }
    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        if from >= self.up_next.len() || to >= self.up_next.len() {
            return false;
        }
        let item = self.up_next.remove(from);
        self.up_next.insert(to, item);
        true
    }
}

pub fn state_path() -> Result<PathBuf, &'static str> {
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library/Application Support/DooTube/state.json"))
        .ok_or("Cannot locate your home folder; queue is not saved.")
}
pub fn load_state() -> Result<AppState, String> {
    let path = state_path().map_err(str::to_owned)?;
    load_state_at(&path)
}
fn load_state_at(path: &Path) -> Result<AppState, String> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| {
            format!(
                "Saved Up Next data at {} is unreadable and was left untouched: {error}",
                path.display()
            )
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(AppState::default()),
        Err(error) => Err(format!("Saved Up Next data could not be read: {error}")),
    }
}
pub fn save_state(state: &AppState) -> std::io::Result<()> {
    let path = state_path().map_err(std::io::Error::other)?;
    save_state_at(state, &path)
}
fn save_state_at(state: &AppState, path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(state).map_err(std::io::Error::other)?;
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, bytes)?;
    fs::rename(temp, path)
}

/// SponsorBlock's segments for every video whose SHA-256 starts with `prefix` (four hex digits),
/// so the service never learns which video is being watched.
pub fn sponsorblock_url(prefix: &str) -> String {
    format!(
        "https://sponsor.ajay.app/api/skipSegments/{prefix}?categories=%5B%22sponsor%22%2C%22selfpromo%22%5D"
    )
}

/// The (start, end) seconds to skip in `video` from a SponsorBlock hash-prefix reply.
pub fn parse_skip_segments(bytes: &[u8], video: &str) -> Vec<(f64, f64)> {
    let Ok(serde_json::Value::Array(videos)) = serde_json::from_slice(bytes) else {
        return Vec::new();
    };
    videos
        .iter()
        .filter(|entry| entry.get("videoID").and_then(|id| id.as_str()) == Some(video))
        .filter_map(|entry| entry.get("segments")?.as_array())
        .flatten()
        .filter_map(|segment| {
            let bounds = segment.get("segment")?.as_array()?;
            let (start, end) = (bounds.first()?.as_f64()?, bounds.get(1)?.as_f64()?);
            (start >= 0. && end > start && end.is_finite()).then_some((start, end))
        })
        .collect()
}

/// A video ID that is safe to hash, pass to a page script, or put in a file name.
pub fn is_plain_video_id(id: &str) -> bool {
    (1..=32).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// An exact 11-character YouTube video ID.
pub fn is_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// First four hex digits of `input`'s SHA-256 digest (used by SponsorBlock and DeArrow).
pub fn sha256_prefix4(input: &str) -> String {
    let digest = Sha256::digest(input.as_bytes());
    format!("{:02x}{:02x}", digest[0], digest[1])
}

/// Validates and parses an HTTPS (or loopback HTTP) service endpoint without credentials, query, or fragment.
pub fn parse_service_endpoint(value: &str) -> Result<Url, String> {
    if value != value.trim()
        || value.len() > 2048
        || value.contains(['?', '#'])
        || value.chars().any(char::is_control)
    {
        return Err("Invalid service endpoint.".into());
    }
    let authority = value
        .split_once("://")
        .map(|(_, rest)| rest.split('/').next().unwrap_or(""))
        .unwrap_or("");
    if authority.contains('@') {
        return Err("Service endpoint must use HTTPS or HTTP on loopback, without credentials, query, or fragment.".into());
    }
    let url = Url::parse(value).map_err(|_| "Invalid service endpoint.")?;
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.host_str().is_none()
        || !(url.scheme() == "https"
            || (url.scheme() == "http"
                && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))))
    {
        return Err("Service endpoint must use HTTPS or HTTP on loopback, without credentials, query, or fragment.".into());
    }
    Ok(url)
}

/// Formats whole seconds as `M:SS` or `H:MM:SS`.
pub fn format_clock(seconds: u64) -> String {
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

/// A file name for a captured frame of `title` at `seconds`: no path separators or other
/// characters Finder dislikes, at most 80 characters of title.
pub fn frame_file_name(title: &str, seconds: f64) -> String {
    let title: String = title
        .chars()
        .map(|c| {
            if matches!(c, '/' | ':' | '\\' | '\0') || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(80)
        .collect();
    // No hidden files, and no names that are only dots.
    let title = title.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let title = if title.is_empty() { "DooTube" } else { title };
    let seconds = if seconds.is_finite() {
        seconds.max(0.) as u64
    } else {
        0
    };
    format!("{title} {}-{:02}.png", seconds / 60, seconds % 60)
}

/// Keeps every capture, even when two writers choose the same name.
pub fn write_frame(folder: &Path, name: &str, bytes: &[u8]) -> std::io::Result<String> {
    use std::io::{ErrorKind, Write};
    fs::create_dir_all(folder)?;
    let stem = name.trim_end_matches(".png");
    let mut candidate = name.to_owned();
    let mut suffix = 2u64;
    loop {
        let path = folder.join(&candidate);
        match fs::File::create_new(&path) {
            Ok(mut file) => {
                if let Err(error) = file.write_all(bytes) {
                    let _ = fs::remove_file(path);
                    return Err(error);
                }
                return Ok(candidate);
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                candidate = format!("{stem}-{suffix}.png");
                suffix += 1;
            }
            Err(error) => return Err(error),
        }
    }
}

/// HSV (each 0…1) of an sRGB color.
fn hsv(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let delta = max - r.min(g).min(b);
    let hue = if delta <= 0. {
        0.
    } else if max == r {
        ((g - b) / delta).rem_euclid(6.) / 6.
    } else if max == g {
        ((b - r) / delta + 2.) / 6.
    } else {
        ((r - g) / delta + 4.) / 6.
    };
    let saturation = if max > 0. { delta / max } else { 0. };
    (hue, saturation, max)
}

fn rgb(h: f64, s: f64, v: f64) -> (f64, f64, f64) {
    let sector = (h.rem_euclid(1.) * 6.).floor();
    let f = h.rem_euclid(1.) * 6. - sector;
    let (p, q, t) = (v * (1. - s), v * (1. - s * f), v * (1. - s * (1. - f)));
    match sector as u8 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    }
}

/// A glow color for the chrome from an image's sampled sRGB pixels: the hue that most of the
/// image's vivid, bright pixels share, lifted so it reads on a dark background. `None` for a
/// mostly gray image.
pub fn accent_from_samples(samples: &[(f64, f64, f64)]) -> Option<(f64, f64, f64)> {
    const BINS: usize = 18;
    // Per hue bin: total weight, and weighted sums of hue, saturation, and value.
    let mut bins = [(0., 0., 0., 0.); BINS];
    for &(r, g, b) in samples {
        let (h, s, v) = hsv(r, g, b);
        let weight = s * v * v;
        let bin = &mut bins[((h * BINS as f64) as usize).min(BINS - 1)];
        bin.0 += weight;
        bin.1 += weight * h;
        bin.2 += weight * s;
        bin.3 += weight * v;
    }
    let (weight, h, s, v) = bins.into_iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
    // Too little color to call it the image's own: a black-and-white or gray picture.
    if weight <= 0.02 * samples.len() as f64 {
        return None;
    }
    let (h, s, v) = (h / weight, s / weight, v / weight);
    Some(rgb(h, s.clamp(0.45, 0.8), v.max(0.88)))
}

/// How well `query` matches `text`, case-insensitively: its characters must appear in order.
/// Higher is better; runs of adjacent characters and word starts score more. `None` when it
/// doesn't match. An empty query matches everything equally.
pub fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    let text: Vec<char> = text.to_lowercase().chars().collect();
    let mut score = 0;
    let mut at = 0;
    let mut previous: Option<usize> = None;
    for wanted in query.to_lowercase().chars().filter(|c| !c.is_whitespace()) {
        let found = at + text[at..].iter().position(|c| *c == wanted)?;
        score += 1;
        if previous.is_some_and(|previous| previous + 1 == found) {
            score += 6;
        } else if found == 0 || !text[found - 1].is_alphanumeric() {
            score += 4;
        }
        previous = Some(found);
        at = found + 1;
    }
    Some(score * 4 - text.len() as i32 / 8)
}

/// What a `dootube:` link asks to open, as search-field input: `dootube://open?url=<link>`,
/// `dootube://search?q=<text>`, or `dootube://<link>`. `None` for any other link.
pub fn dootube_link_input(link: &str) -> Option<String> {
    let rest = link.strip_prefix("dootube:")?.trim_start_matches('/');
    if let Ok(url) = Url::parse(&format!("dootube://{rest}"))
        && matches!(url.host_str(), Some("open" | "search"))
    {
        if url.host_str() == Some("search") {
            return url
                .query_pairs()
                .find(|(name, _)| name == "q")
                .map(|(_, value)| value.into_owned());
        }
        let target = url
            .query_pairs()
            .find(|(name, _)| name == "url")
            .map(|(_, value)| value.into_owned())?;
        if let Some((_, time)) = url.query_pairs().find(|(name, _)| name == "t")
            && !time.is_empty()
            && let Ok(mut parsed) = Url::parse(&target)
            && !parsed
                .query_pairs()
                .any(|(name, _)| name == "t" || name == "start")
        {
            parsed.query_pairs_mut().append_pair("t", &time);
            return Some(parsed.to_string());
        }
        return Some(target);
    }
    Some(rest.to_owned())
}

/// The text we may send to autocomplete. More conservative than submission: even
/// an unsupported URL or bare domain must stay local while the user is editing.
pub(crate) fn autocomplete_query(input: &str) -> Option<&str> {
    let query = input.trim();
    // Keep the IDNA dot variants inside tokens; for example, 例え。テスト is a host.
    let tokens = query.split(|ch: char| {
        ch.is_whitespace()
            || "\"'()<>{},;“”‘’«»‹›—–…、，；：！？（）［］｛｝「」『』〈〉《》【】".contains(ch)
    });
    (!query.is_empty()
        && !query.contains("://")
        && !tokens.filter(|token| !token.is_empty()).any(|token| {
            looks_like_link(token, token == query)
                // A colon can introduce a link in prose, not just a scheme or port.
                || token
                    .split_once(':')
                    .is_some_and(|(_, tail)| looks_like_link(tail, false))
        }))
    .then_some(query)
}

fn looks_like_link(token: &str, whole_query: bool) -> bool {
    if token
        .strip_prefix("//")
        .or_else(|| token.strip_prefix("\\\\"))
        .is_some_and(|rest| !rest.is_empty())
    {
        return true;
    }
    if let Some((scheme, rest)) = token.split_once(':')
        && scheme.starts_with(|ch: char| ch.is_ascii_alphabetic())
        && scheme
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(&byte))
        && (!rest.is_empty() || (whole_query && is_link_scheme(scheme)))
    {
        return true;
    }

    // Ignore userinfo, the port and the URL path when looking for a scheme-less host.
    let authority = token
        .split(['/', '\\', '?', '#'])
        .next()
        .unwrap_or_default();
    let host_port = authority.rsplit('@').next().unwrap_or_default();
    let host = if let Some((address, _)) = host_port.split_once(']')
        && address.starts_with('[')
        && address.contains(':')
    {
        &host_port[..=address.len()]
    } else {
        host_port
            .split(':')
            .next()
            .unwrap_or_default()
            .trim_matches(['[', ']'])
    };
    let host = host.trim_end_matches(['.', '。', '．', '｡']);
    host.eq_ignore_ascii_case("localhost")
        || (host.contains(['.', '[', '%', '。', '．', '｡'])
            && match url::Host::parse(host) {
                Ok(url::Host::Domain(name)) => name.trim_end_matches('.').contains('.'),
                Ok(url::Host::Ipv4(_)) => host.parse::<std::net::Ipv4Addr>().is_ok(),
                Ok(url::Host::Ipv6(_)) => true,
                Err(_) => false,
            })
}

/// YouTube's search suggestions for `query` (the public suggest service, as YouTube's own box uses).
pub fn suggestions_url(query: &str) -> Url {
    Url::parse_with_params(
        "https://suggestqueries.google.com/complete/search",
        [
            ("client", "firefox"),
            ("ds", "yt"),
            ("oe", "utf-8"),
            ("q", query),
        ],
    )
    .expect("static URL")
}

/// The query a suggest reply answers and its suggestions: `["query", ["a", "b", ...], ...]`.
pub fn parse_suggestions(bytes: &[u8]) -> Option<(String, Vec<String>)> {
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let query = value.get(0)?.as_str()?.to_owned();
    let items = value
        .get(1)?
        .as_array()?
        .iter()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect();
    Some((query, items))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_next_goes_after_the_open_video_or_first() {
        let url = |id: &str| Url::parse(&format!("https://www.youtube.com/watch?v={id}")).unwrap();
        let ids = |state: &AppState| {
            state
                .up_next
                .iter()
                .filter_map(QueueItem::video_id)
                .collect::<Vec<_>>()
                .join("")
        };
        let mut state = AppState::default();
        for id in ["a", "b", "c"] {
            state.add(&url(id), None);
        }
        assert!(state.play_next(&url("d"), None, Some(&url("a"))));
        assert_eq!(ids(&state), "adbc");
        assert!(state.play_next(&url("c"), None, Some(&url("a"))));
        assert_eq!(ids(&state), "acdb");
        assert!(state.play_next(&url("b"), None, None));
        assert_eq!(ids(&state), "bacd");
        assert!(!state.play_next(&url("a"), None, Some(&url("b"))));
        assert!(!state.play_next(&url("a"), None, Some(&url("a"))));
    }
    #[test]
    fn lists_switch_rename_delete_and_merge() {
        let url = |id: &str| Url::parse(&format!("https://www.youtube.com/watch?v={id}")).unwrap();
        let mut state = AppState::default();
        state.add(&url("a"), None);
        assert_eq!(state.list_title(), DEFAULT_LIST);
        assert!(!state.new_list(" Up Next "));
        assert!(state.new_list(" Learn "));
        assert_eq!(state.list_title(), "Learn");
        assert!(state.up_next.is_empty());
        state.add(&url("b"), None);
        assert_eq!(state.list_names(), ["Learn", "Up Next"]);
        assert!(state.switch_list("Up Next"));
        assert_eq!(state.up_next[0].video_id().as_deref(), Some("a"));
        assert!(!state.switch_list("Missing"));
        assert!(state.rename_list("Later"));
        assert_eq!(state.list_names(), ["Later", "Learn"]);
        assert!(state.delete_list());
        assert_eq!(state.list_title(), "Learn");
        assert!(!state.delete_list());

        let mut imported = AppState::default();
        imported.add(&url("b"), None);
        imported.add(&url("c"), Some("C".into()));
        imported.up_next.push(QueueItem {
            url: "https://example.com/watch?v=x".into(),
            title: None,
            position: None,
            duration: None,
        });
        imported.list_name = "Learn".into();
        imported.other_lists.insert(
            "Music".into(),
            vec![QueueItem {
                url: "https://music.youtube.com/watch?v=m".into(),
                title: None,
                position: None,
                duration: None,
            }],
        );
        imported.other_lists.insert("Empty".into(), vec![]);
        assert_eq!(state.merge(imported), 2);
        assert_eq!(state.up_next.len(), 2);
        assert_eq!(state.list_names(), ["Learn", "Music"]);
    }
    #[test]
    fn sponsor_segments_are_read_for_the_asked_video_only() {
        let reply = br#"[
          {"videoID":"other","segments":[{"segment":[1,2],"category":"sponsor"}]},
          {"videoID":"abc","segments":[
            {"segment":[10.5,40],"category":"sponsor"},
            {"segment":[50,45],"category":"sponsor"},
            {"segment":["x",3]},
            {"segment":[90,120],"category":"selfpromo"}]}
        ]"#;
        assert_eq!(
            parse_skip_segments(reply, "abc"),
            [(10.5, 40.), (90., 120.)]
        );
        assert!(parse_skip_segments(b"Not Found", "abc").is_empty());
        assert!(
            sponsorblock_url("1a2b").starts_with("https://sponsor.ajay.app/api/skipSegments/1a2b?")
        );
        assert!(is_plain_video_id("dQw4w9WgXcQ"));
        assert!(!is_plain_video_id("a/../b") && !is_plain_video_id(""));
    }
    #[test]
    fn frame_file_names_are_safe() {
        assert_eq!(
            frame_file_name("Me at the zoo", 75.9),
            "Me at the zoo 1-15.png"
        );
        assert_eq!(frame_file_name("a/b: c\nd", 5.), "a b c d 0-05.png");
        assert_eq!(frame_file_name("../..", 0.), "DooTube 0-00.png");
        assert_eq!(frame_file_name("", f64::NAN), "DooTube 0-00.png");
        assert!(frame_file_name(&"x".repeat(200), 1.).len() < 100);
    }
    #[test]
    fn accent_takes_the_dominant_vivid_hue() {
        // Mostly dark gray with a red patch and a smaller blue one: red wins, brightened.
        let mut samples = vec![(0.1, 0.1, 0.1); 40];
        samples.extend([(0.6, 0.05, 0.05); 12]);
        samples.extend([(0.1, 0.2, 0.9); 3]);
        let (r, g, b) = accent_from_samples(&samples).unwrap();
        assert!(r >= 0.88 && g < 0.6 && b < 0.6, "{r} {g} {b}");
        assert_eq!(accent_from_samples(&[(0.5, 0.5, 0.5); 30]), None);
        assert_eq!(accent_from_samples(&[]), None);
        let (h, s, v) = hsv(0.2, 0.6, 0.9);
        let (r, g, b) = rgb(h, s, v);
        assert!((r - 0.2).abs() < 1e-9 && (g - 0.6).abs() < 1e-9 && (b - 0.9).abs() < 1e-9);
    }
    #[test]
    fn fuzzy_matches_in_order_and_prefers_word_starts() {
        assert!(fuzzy_score("slp", "Sleep Timer").is_some());
        assert!(fuzzy_score("xyz", "Sleep Timer").is_none());
        assert!(fuzzy_score("ts", "Sleep Timer").is_none());
        assert!(
            fuzzy_score("sleep", "Sleep Timer").unwrap()
                > fuzzy_score("sleep", "Show Lyrics, Edit Every Page").unwrap()
        );
        assert!(
            fuzzy_score("pip", "Picture in Picture").unwrap()
                > fuzzy_score("pip", "Play Up Next Automatically").unwrap_or(i32::MIN)
        );
        assert!(fuzzy_score("", "Anything").is_some());
    }
    #[test]
    fn dootube_links_name_a_link_or_search() {
        assert_eq!(
            dootube_link_input("dootube://open?url=https%3A%2F%2Fyoutu.be%2Fabc").as_deref(),
            Some("https://youtu.be/abc")
        );
        assert_eq!(
            dootube_link_input(
                "dootube://open?url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3Dabc&t=123s"
            )
            .as_deref(),
            Some("https://www.youtube.com/watch?v=abc&t=123s")
        );
        assert_eq!(
            dootube_link_input("dootube://search?q=lo-fi+beats").as_deref(),
            Some("lo-fi beats")
        );
        assert_eq!(
            dootube_link_input("dootube://youtu.be/abc").as_deref(),
            Some("youtu.be/abc")
        );
        assert_eq!(dootube_link_input("dootube://open").as_deref(), None);
        assert_eq!(dootube_link_input("https://youtu.be/abc"), None);
        // Whatever it names still goes through the YouTube-only input checks.
        assert!(parse_input(&dootube_link_input("dootube://file:///etc/passwd").unwrap()).is_err());
    }
    #[test]
    fn parses_suggest_replies() {
        let reply = r#"["ไม่ทัน",["ไม่ทันแล","ไม่ทันบอกลา"],[],{"google:suggestsubtypes":[[3]]}]"#;
        assert_eq!(
            parse_suggestions(reply.as_bytes()),
            Some(("ไม่ทัน".into(), vec!["ไม่ทันแล".into(), "ไม่ทันบอกลา".into()]))
        );
        assert_eq!(parse_suggestions(b"<html>"), None);
        assert!(suggestions_url("a b&c").as_str().ends_with("q=a+b%26c"));
    }
    #[test]
    fn autocomplete_keeps_links_local_without_reinterpreting_searches() {
        for input in [
            "  https://alice:secret@youtube.com/watch?v=abc  ",
            "https://example.com/private?token=123",
            "ftp://example.net/file",
            "file:/private/notes",
            "data:text/plain,secret",
            "custom+scheme:private",
            "http:",
            "//youtu.be/abc?t=3",
            "M.YouTube.com/watch?v=abc",
            "www.youtube-nocookie.com/embed/abc",
            "youtu.be/abc",
            "YouTube.com",
            "example.test",
            "example.test:8443/private",
            "alice:secret@example.test/private",
            "alice@example.test/private",
            "例え。テスト/private",
            "127.0.0.1/path",
            "[::1]:8443/private",
            "localhost/private",
            "ดูคลิปนี้ youtu.be/abc",
            "ดูคลิปนี้:youtu.be/abc",
            "ดูคลิปนี้「youtu.be/abc」เลย",
            "ก่อนหน้า…“alice:secret@example.test:8443/private”",
            "ดู［ข้อมูล］：［例え。テスト/private］",
            "please open [example.test] later",
            "inspect [::1]:8443/private next",
            "open //youtu.be/abc next",
            "read file:/private/notes and reply",
            "send mailto:person@example.test later",
            " ",
        ] {
            assert_eq!(autocomplete_query(input), None, "sent {input:?}");
        }
        for (input, query) in [
            (" data: science ", "data: science"),
            ("File: the movie", "File: the movie"),
            ("http: status codes", "http: status codes"),
            ("version 3.14", "version 3.14"),
            ("3.14", "3.14"),
            ("ประมาณ 3.14 (pi)", "ประมาณ 3.14 (pi)"),
            ("ดูตอน 12:30", "ดูตอน 12:30"),
            ("learn data: science", "learn data: science"),
            ("คำค้น: แมวและสุนัข", "คำค้น: แมวและสุนัข"),
            ("AC/DC live", "AC/DC live"),
            ("cats and dogs", "cats and dogs"),
        ] {
            assert_eq!(autocomplete_query(input), Some(query));
            assert_eq!(parse_input(input), Ok(Navigation::Search(query.into())));
        }
        // Keeping embedded links out of autocomplete doesn't reinterpret Enter.
        for input in ["example.test", "ดูคลิปนี้ youtu.be/abc", "ดูคลิปนี้:youtu.be/abc"]
        {
            assert_eq!(parse_input(input), Ok(Navigation::Search(input.into())));
        }
    }

    #[test]
    fn accepts_search_and_supported_youtube_pages_and_video_links() {
        assert_eq!(
            parse_input("cats and dogs").unwrap(),
            Navigation::Search("cats and dogs".into())
        );
        assert_eq!(
            parse_input("Rust: ownership").unwrap(),
            Navigation::Search("Rust: ownership".into())
        );
        assert_eq!(
            parse_input("NASA: live").unwrap(),
            Navigation::Search("NASA: live".into())
        );
        assert!(matches!(
            parse_input("https://www.youtube.com/watch?v=abc").unwrap(),
            Navigation::Video(_)
        ));
        assert!(matches!(
            parse_input("youtu.be/abc?t=3").unwrap(),
            Navigation::Video(_)
        ));
        assert!(matches!(
            parse_input("https://youtube.com/shorts/abc").unwrap(),
            Navigation::Video(_)
        ));
        assert!(matches!(
            parse_input("https://www.youtube-nocookie.com/embed/abc").unwrap(),
            Navigation::Video(_)
        ));
        assert!(matches!(
            parse_input("https://youtube.com/results?search_query=cats").unwrap(),
            Navigation::Page(_)
        ));
        assert!(matches!(
            parse_input("https://youtube.com/playlist?list=PL123").unwrap(),
            Navigation::Page(_)
        ));
        let Navigation::Video(url) =
            parse_input("https://youtube.com/watch?v=abc&list=PL123&t=45").unwrap()
        else {
            panic!("video URL rejected")
        };
        assert_eq!(
            url.as_str(),
            "https://youtube.com/watch?v=abc&list=PL123&t=45"
        );
    }
    #[test]
    fn a_search_may_start_with_a_scheme_word() {
        for query in [
            "data: science course",
            "File: the movie",
            "http: status codes",
        ] {
            assert_eq!(parse_input(query), Ok(Navigation::Search(query.into())));
        }
        assert!(parse_input("data:text/html,x").is_err());
    }
    #[test]
    fn rejects_non_youtube_and_unsafe_schemes() {
        for input in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://example.com/watch?v=x",
            "https://youtube.com.evil.test/watch?v=x",
            "https://user@youtube.com/watch?v=x",
            "https://youtube.com:8443/watch?v=x",
        ] {
            assert!(parse_input(input).is_err(), "accepted {input}");
        }
        assert!(
            matches!(parse_input("http://youtube.com/watch?v=abc").unwrap(), Navigation::Video(url) if url.scheme()=="https")
        );
    }
    #[test]
    fn music_links_are_youtube_links_and_sign_in_hosts_are_exact() {
        let Navigation::Video(music) =
            parse_input("music.youtube.com/watch?v=abc&list=RD1").unwrap()
        else {
            panic!("music video link rejected")
        };
        assert!(is_music_url(&music));
        assert_eq!(video_id(&music).as_deref(), Some("abc"));
        assert!(!is_music_url(
            &Url::parse("https://www.youtube.com/watch?v=abc").unwrap()
        ));
        for url in [
            "https://accounts.google.com/ServiceLogin?service=youtube",
            "https://accounts.google.co.th/accounts/SetSID",
            "https://accounts.google.com.au/accounts/CheckCookie",
            "https://accounts.google.co.uk/accounts/SetSID",
            "https://accounts.google.de/accounts/SetSID",
            "https://www.google.co.th/accounts/SetSID",
            "https://google.com.au/accounts/CheckCookie",
            "https://accounts.youtube.com/",
            "https://consent.google.com/",
            "https://consent.youtube.com/",
            "https://gds.google.com/",
        ] {
            assert!(
                is_google_sign_in_url(&Url::parse(url).unwrap()),
                "rejected {url}"
            );
        }
        for url in [
            "http://accounts.google.com/ServiceLogin",
            "https://accounts.google.com.evil.test/",
            "https://accounts.google.co.th.evil.test/accounts/SetSID",
            "https://accounts.google.evil.com/accounts/SetSID",
            "https://accounts-google.com/accounts/SetSID",
            "https://www.google.com/search?q=x",
            "https://google.com/search?q=x",
            "https://user@accounts.google.com/",
            "https://accounts.google.com:8443/accounts/SetSID",
        ] {
            assert!(
                !is_google_sign_in_url(&Url::parse(url).unwrap()),
                "allowed {url}"
            );
        }
        // Typed input stays limited to YouTube; sign-in pages are reached only through the flow.
        assert!(parse_input("https://accounts.google.com/ServiceLogin").is_err());
    }
    #[test]
    fn regional_google_sign_in_hosts_use_the_published_allowlist() {
        for domain in ["google.com", "google.co.th", "google.com.au", "google.de"] {
            assert!(GOOGLE_DOMAINS.contains(&domain), "missing {domain}");
        }
        assert!(!GOOGLE_DOMAINS.contains(&"google.co.de"));
        assert!(!GOOGLE_DOMAINS.contains(&"google.com.de"));

        for url in [
            "https://accounts.google.com/accounts/SetSID",
            "https://accounts.google.co.th/accounts/SetSID",
            "https://accounts.google.com.au/accounts/SetSID",
            "https://accounts.google.de/accounts/SetSID",
            "https://www.google.co.th/accounts/SetSID",
        ] {
            assert!(
                is_google_sign_in_url(&Url::parse(url).unwrap()),
                "rejected {url}"
            );
        }
        for url in [
            "https://accounts.google.co.de/accounts/SetSID",
            "https://accounts.google.com.de/accounts/SetSID",
            "https://accounts.google.abc.de/accounts/SetSID",
            "https://accounts.google.xyz.io/accounts/SetSID",
            "https://accounts.google.org/accounts/SetSID",
            "https://www.google.foo/accounts/SetSID",
            "https://www.google.co.th/search",
            "https://accounts.google.co.th.evil.test/accounts/SetSID",
            "http://accounts.google.com/accounts/SetSID",
            "https://user@accounts.google.com/accounts/SetSID",
            "https://accounts.google.com:8443/accounts/SetSID",
        ] {
            assert!(
                !is_google_sign_in_url(&Url::parse(url).unwrap()),
                "allowed {url}"
            );
        }
    }
    #[test]
    fn queue_add_remove_and_reorder_are_bounded() {
        let a = Url::parse("https://youtube.com/watch?v=a").unwrap();
        let b = Url::parse("https://youtube.com/watch?v=b").unwrap();
        let mut state = AppState::default();
        assert!(state.add(&a, None));
        assert!(!state.add(&a, None));
        assert!(state.add(&b, None));
        assert!(state.move_item(0, 1));
        assert_eq!(state.up_next[0].url, b.as_str());
        assert!(state.remove(1).is_some());
        assert!(state.remove(4).is_none());
    }
    #[test]
    fn dropping_between_saved_rows_moves_to_that_gap() {
        let mut state = AppState::default();
        for id in ["a", "b", "c"] {
            state.add(
                &Url::parse(&format!("https://youtu.be/{id}")).unwrap(),
                None,
            );
        }
        // Gaps before and after the item itself leave it in place.
        assert_eq!(state.drop_destination(1, 1), None);
        assert_eq!(state.drop_destination(1, 2), None);
        assert_eq!(state.drop_destination(0, 3), Some(2));
        assert_eq!(state.drop_destination(2, 0), Some(0));
        assert_eq!(state.drop_destination(0, 2), Some(1));
        assert_eq!(state.drop_destination(3, 0), None);
        assert_eq!(state.drop_destination(0, 4), None);
        let to = state.drop_destination(0, 3).unwrap();
        assert!(state.move_item(0, to));
        let ids: Vec<_> = state
            .up_next
            .iter()
            .filter_map(QueueItem::video_id)
            .collect();
        assert_eq!(ids, ["b", "c", "a"]);
    }

    #[test]
    fn saved_videos_resume_where_they_were_left() {
        let mut state = AppState::default();
        let watch = Url::parse("https://www.youtube.com/watch?v=abc&list=PL1&t=5s").unwrap();
        assert!(state.add(&watch, None));
        assert_eq!(state.up_next[0].resume_url(), watch.as_str());
        let other_form = Url::parse("https://youtu.be/abc").unwrap();
        assert!(state.set_position(&other_form, Some(754), Some(900)));
        assert!(!state.set_position(&other_form, Some(754), Some(900)));
        assert_eq!(
            state.up_next[0].resume_url(),
            "https://www.youtube.com/watch?v=abc&list=PL1&t=754s"
        );
        assert!(!state.set_position(&Url::parse("https://youtu.be/zzz").unwrap(), Some(9), None));
        assert!((state.up_next[0].progress().unwrap() - 754. / 900.).abs() < 1e-9);

        let item = |url: &str| QueueItem {
            url: url.to_owned(),
            title: None,
            position: Some(60),
            duration: None,
        };
        assert_eq!(
            item("https://youtu.be/abc?start=3").resume_url(),
            "https://youtu.be/abc?t=60s"
        );
        for unchanged in [
            "https://music.youtube.com/watch?v=abc",
            "https://www.youtube.com/shorts/abc",
            "https://www.youtube.com/live/abc",
        ] {
            assert_eq!(item(unchanged).resume_url(), unchanged);
        }

        assert_eq!(resume_point(5., 600.), None);
        assert_eq!(resume_point(125.9, 600.), Some(125));
        assert_eq!(resume_point(590., 600.), None);
        assert_eq!(resume_point(f64::NAN, 600.), None);
        assert_eq!(resume_point(100., f64::INFINITY), None);
    }

    #[test]
    fn saved_videos_have_a_thumbnail_only_for_plain_video_ids() {
        let thumbnail = |url: &str| {
            QueueItem {
                url: url.to_owned(),
                title: None,
                position: None,
                duration: None,
            }
            .thumbnail_url()
        };
        assert_eq!(
            thumbnail("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=5").as_deref(),
            Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg")
        );
        assert_eq!(
            thumbnail("https://music.youtube.com/watch?v=abc_-123").as_deref(),
            Some("https://i.ytimg.com/vi/abc_-123/mqdefault.jpg")
        );
        assert_eq!(
            thumbnail("https://www.youtube.com/watch?v=a%2F..%2Fb"),
            None
        );
        assert_eq!(thumbnail("https://www.youtube.com/feed/history"), None);
    }

    #[test]
    fn next_after_uses_same_video_and_queue_order() {
        let mut state = AppState::default();
        for id in ["a", "b", "c"] {
            state.add(
                &Url::parse(&format!("https://youtu.be/{id}")).unwrap(),
                None,
            );
        }
        let watch = |id| Url::parse(&format!("https://www.youtube.com/watch?v={id}")).unwrap();
        assert_eq!(
            state.next_after(&watch("a")).unwrap().video_id().as_deref(),
            Some("b")
        );
        assert!(state.next_after(&watch("c")).is_none());
        assert!(state.next_after(&watch("missing")).is_none());
        state.move_item(2, 1);
        assert_eq!(
            state.next_after(&watch("a")).unwrap().video_id().as_deref(),
            Some("c")
        );
    }

    #[test]
    fn same_video_in_another_link_form_is_not_saved_twice() {
        let mut state = AppState::default();
        let watch = Url::parse("https://www.youtube.com/watch?v=abc&t=12").unwrap();
        assert!(state.add(&watch, Some("Clip".into())));
        for other in [
            "https://youtu.be/abc",
            "https://m.youtube.com/watch?list=PL1&v=abc",
        ] {
            assert_eq!(
                state.position(&Url::parse(other).unwrap()),
                Some(0),
                "{other}"
            );
        }
        let different = Url::parse("https://www.youtube.com/watch?v=abcd").unwrap();
        assert_eq!(state.position(&different), None);
        let page = Url::parse("https://www.youtube.com/watch").unwrap();
        assert_eq!(video_id(&page), None);
    }
    #[test]
    fn page_titles_drop_the_youtube_suffix_and_notification_count() {
        assert_eq!(
            clean_page_title("(2024) Me at the zoo - YouTube").as_deref(),
            Some("(2024) Me at the zoo")
        );
        assert_eq!(
            clean_page_title("Tutorial - YouTube Studio tips - YouTube").as_deref(),
            Some("Tutorial - YouTube Studio tips")
        );
        assert_eq!(
            clean_page_title("Song - YouTube Music").as_deref(),
            Some("Song")
        );
        assert_eq!(
            clean_page_title("(3) Me at the zoo - YouTube").as_deref(),
            Some("Me at the zoo")
        );
        assert_eq!(
            clean_page_title("(99+) (2024) Me at the zoo - YouTube").as_deref(),
            Some("(2024) Me at the zoo")
        );
        assert_eq!(clean_page_title("YouTube Music"), None);
        assert_eq!(clean_page_title("YouTube"), None);
        assert_eq!(clean_page_title("(1) YouTube"), None);
        assert_eq!(clean_page_title("  "), None);
    }
    #[test]
    fn saved_queue_round_trips_without_touching_user_home() {
        let path = test_state_path();
        let video = Url::parse("https://youtube.com/watch?v=abc&list=PL1&t=12").unwrap();
        let mut state = AppState::default();
        state.add(&video, Some("Clip".into()));
        save_state_at(&state, &path).unwrap();
        assert_eq!(load_state_at(&path).unwrap().up_next, state.up_next);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
    #[test]
    fn malformed_saved_queue_is_reported_and_left_untouched() {
        let path = test_state_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let corrupted = b"{not valid json";
        fs::write(&path, corrupted).unwrap();
        assert!(load_state_at(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), corrupted);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
    fn test_state_path() -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!(
                "dootube-state-test-{}-{unique}",
                std::process::id()
            ))
            .join("state.json")
    }

    #[test]
    fn captures_never_overwrite_an_existing_frame() {
        let folder = test_state_path();
        let name = frame_file_name("Clip", 10.);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(&name), b"original").unwrap();
        std::thread::scope(|scope| {
            let captures: Vec<_> = [1, 2, 3]
                .into_iter()
                .map(|byte| {
                    let (folder, name) = (&folder, &name);
                    scope.spawn(move || (write_frame(folder, name, &[byte]).unwrap(), byte))
                })
                .collect();
            let mut names = Vec::new();
            for capture in captures {
                let (name, byte) = capture.join().unwrap();
                assert_eq!(fs::read(folder.join(&name)).unwrap(), [byte]);
                names.push(name);
            }
            names.sort();
            assert_eq!(
                names,
                ["Clip 0-10-2.png", "Clip 0-10-3.png", "Clip 0-10-4.png"]
            );
        });
        assert_eq!(fs::read(folder.join(name)).unwrap(), b"original");
        fs::remove_dir_all(folder.parent().unwrap()).unwrap();
    }

    #[test]
    fn shared_validation_and_formatting_helpers() {
        assert_eq!(sha256_prefix4("abc"), "ba78");
        assert!(is_video_id("dQw4w9WgXcQ"));
        assert!(!is_video_id("short"));
        assert!(!is_video_id("dQw4w9WgXcQx"));
        assert!(!is_video_id("dQw4w9WgX/Q"));

        assert!(parse_service_endpoint("https://example.com/v1/chat/completions").is_ok());
        assert!(parse_service_endpoint("http://localhost:11434/v1/chat/completions").is_ok());
        assert!(parse_service_endpoint("http://127.0.0.1:8080/v1").is_ok());
        assert!(parse_service_endpoint("http://[::1]:8080/v1").is_ok());
        for bad in [
            "http://example.com",
            "https://user:pass@example.com",
            "https://@example.com",
            " https://example.com/v1 ",
            "https://example.com/v1?a=1",
            "https://example.com/v1#frag",
        ] {
            assert!(parse_service_endpoint(bad).is_err(), "{bad}");
        }

        assert_eq!(format_clock(0), "0:00");
        assert_eq!(format_clock(75), "1:15");
        assert_eq!(format_clock(3723), "1:02:03");
    }
}
