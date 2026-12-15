//! Named timestamps in YouTube watch videos, stored locally.

use super::*;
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
  if (!id || !details || details.videoId !== id || details.isLiveContent !== false || player.getVideoData?.()?.video_id !== id || !video || video.readyState === 0 || !Number.isFinite(video.duration) || video.duration <= 0 || !Number.isFinite(video.currentTime) || video.currentTime < 0 || video.currentTime > video.duration) return null;
  return JSON.stringify({ id, seconds: video.currentTime, title: details.title || '' });
})()"#;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Bookmark {
    pub name: String,
    pub url: String,
}

#[derive(Deserialize)]
struct Capture {
    id: String,
    seconds: f64,
    title: String,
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

fn saved() -> Result<Vec<Bookmark>, serde_json::Error> {
    NSUserDefaults::standardUserDefaults()
        .stringForKey(&ns(KEY))
        .map_or_else(
            || Ok(Vec::new()),
            |value| serde_json::from_str(&value.to_string()),
        )
}

pub(crate) fn all() -> Vec<Bookmark> {
    saved().unwrap_or_default()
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
            if this.ivars().mode.get() != Mode::YouTube
                || this.current_url().as_ref() != Some(&route)
            {
                return;
            }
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
            let data = serde_json::to_string(&bookmarks).expect("bookmarks contain only strings");
            unsafe {
                NSUserDefaults::standardUserDefaults().setObject_forKey(Some(&*ns(&data)), &ns(KEY))
            };
            this.show_notice("Timestamp bookmarked.");
        });
        unsafe {
            pane.web
                .evaluateJavaScript_completionHandler(&ns(CAPTURE_SCRIPT), Some(&reply))
        };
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
}
