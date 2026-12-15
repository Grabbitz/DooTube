//! Local shortcuts to YouTube Music album and playlist pages.

use super::*;
use objc2_foundation::NSUserDefaults;
use serde::{Deserialize, Serialize};

const KEY: &str = "MusicPins";

// Read the collection heading once, when the user pins the page.
const TITLE_SCRIPT: &str = r#"Array.from(document.querySelectorAll(
        'ytmusic-responsive-header-renderer .title, ytmusic-detail-header-renderer .title'
    )).find(title => title.getClientRects().length && title.textContent.trim())
      ?.textContent.trim() || ''"#;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct MusicPin {
    pub url: String,
    pub title: String,
}

/// Keep only the collection identity, without sharing or tracking parameters.
fn collection_url(url: &Url) -> Option<Url> {
    if !is_music_url(url) {
        return None;
    }
    let valid_id = |id: &str| {
        !id.is_empty()
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    };
    let path = url.path().trim_end_matches('/');
    let mut pin = url.clone();
    pin.set_scheme("https").ok()?;
    pin.set_fragment(None);
    pin.set_query(None);
    pin.set_path(path);
    if path == "/playlist" {
        let (_, id) = url.query_pairs().find(|(key, _)| key == "list")?;
        if !valid_id(&id) {
            return None;
        }
        pin.query_pairs_mut().append_pair("list", &id);
    } else if !path.strip_prefix("/browse/MPREb_").is_some_and(valid_id) {
        return None;
    }
    Some(pin)
}

pub(crate) fn saved() -> Result<Vec<MusicPin>, serde_json::Error> {
    NSUserDefaults::standardUserDefaults()
        .stringForKey(&ns(KEY))
        .map_or_else(
            || Ok(Vec::new()),
            |value| serde_json::from_str(&value.to_string()),
        )
}

pub(crate) fn replace_all(pins: &[MusicPin]) {
    let data = serde_json::to_string(pins).expect("Music Pins contain only strings");
    unsafe {
        NSUserDefaults::standardUserDefaults().setObject_forKey(Some(&*ns(&data)), &ns(KEY));
    }
}

pub(crate) fn validate_backup(value: &serde_json::Value) -> Result<Vec<MusicPin>, String> {
    let items = value.as_array().ok_or("Invalid Music Pins backup")?;
    if items.len() > 500 {
        return Err("Too many Music Pins in backup".into());
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let obj = item.as_object().ok_or("Invalid Music Pin entry")?;
        if obj.len() != 2 {
            return Err("Invalid Music Pin entry".into());
        }
        let title = obj
            .get("title")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| {
                !s.is_empty() && s.chars().count() <= 200 && !s.chars().any(char::is_control)
            })
            .ok_or("Invalid Music Pin title")?;
        let raw_url = obj
            .get("url")
            .and_then(serde_json::Value::as_str)
            .ok_or("Invalid Music Pin URL")?;
        let canonical = Url::parse(raw_url)
            .ok()
            .and_then(|u| collection_url(&u))
            .ok_or("Invalid Music Pin URL")?;
        out.push(MusicPin {
            url: canonical.to_string(),
            title: title.to_owned(),
        });
    }
    Ok(out)
}

impl MusicPin {
    pub(crate) fn open_url(&self) -> Option<String> {
        collection_url(&Url::parse(&self.url).ok()?).map(Into::into)
    }
}

impl AppDelegate {
    fn current_music_collection(&self) -> Option<Url> {
        if self.ivars().mode.get() != Mode::Music {
            return None;
        }
        collection_url(&self.current_url()?)
    }

    pub(crate) fn validate_music_pin(&self, item: &NSMenuItem) -> bool {
        let current = self.current_music_collection();
        let pinned = current.as_ref().is_some_and(|url| {
            saved().is_ok_and(|pins| pins.iter().any(|pin| pin.url == url.as_str()))
        });
        item.setTitle(if pinned {
            ns_string!("Unpin Music Page")
        } else {
            ns_string!("Pin Music Page")
        });
        current.is_some()
    }

    pub(crate) fn toggle_music_pin(&self) {
        let Some(url) = self.current_music_collection() else {
            return;
        };
        let Ok(pins) = saved() else {
            self.show_notice("Music Pins couldn't be read.");
            return;
        };
        if pins.iter().any(|pin| pin.url == url.as_str()) {
            self.unpin_music(&url);
            return;
        }
        let Some(pane) = self.active() else {
            return;
        };
        let this = self.retain();
        let reply = RcBlock::new(move |value: *mut AnyObject, _error: *mut NSError| {
            if this.current_music_collection().as_ref() != Some(&url) {
                return;
            }
            let title = unsafe { value.as_ref() }
                .and_then(|value| value.downcast_ref::<NSString>())
                .and_then(|title| clean_page_title(&title.to_string()));
            let title = title
                .or_else(|| lists::ask_name(this.mtm(), "Pin Music Page", "", "Pin", "Pin name"));
            if let Some(title) = title {
                this.pin_music(&url, title);
            }
        });
        unsafe {
            pane.web
                .evaluateJavaScript_completionHandler(&ns(TITLE_SCRIPT), Some(&reply))
        };
    }

    fn pin_music(&self, url: &Url, title: String) {
        let title: String = title.trim().chars().take(200).collect();
        if title.is_empty() {
            return;
        }
        self.edit_music_pins(|pins| {
            if pins.iter().any(|pin| pin.url == url.as_str()) {
                return None;
            }
            pins.push(MusicPin {
                url: url.to_string(),
                title,
            });
            Some("Pinned to Music Pins. Press ⌘K to open.")
        });
    }

    fn unpin_music(&self, url: &Url) {
        self.edit_music_pins(|pins| {
            let index = pins.iter().position(|pin| pin.url == url.as_str())?;
            pins.remove(index);
            Some("Removed from Music Pins.")
        });
    }

    fn edit_music_pins(&self, edit: impl FnOnce(&mut Vec<MusicPin>) -> Option<&'static str>) {
        let Ok(mut pins) = saved() else {
            self.show_notice("Music Pins couldn't be read.");
            return;
        };
        if let Some(message) = edit(&mut pins) {
            let data = serde_json::to_string(&pins).expect("Music Pins contain only strings");
            unsafe {
                NSUserDefaults::standardUserDefaults().setObject_forKey(Some(&*ns(&data)), &ns(KEY))
            };
            self.show_notice(message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_keep_only_supported_music_collection_links() {
        for (input, expected) in [
            (
                "http://music.youtube.com/playlist/?si=share&list=OLAK5uy_a#section",
                Some("https://music.youtube.com/playlist?list=OLAK5uy_a"),
            ),
            (
                "https://music.youtube.com/browse/MPREb_album?si=share",
                Some("https://music.youtube.com/browse/MPREb_album"),
            ),
            ("https://music.youtube.com/playlist?list=PL_a%2Fb", None),
            ("https://music.youtube.com/playlist?list=", None),
            (
                "https://music.youtube.com/watch?v=track&list=PL_album",
                None,
            ),
            ("https://music.youtube.com/browse/FEmusic_library", None),
            ("https://www.youtube.com/playlist?list=PL_album", None),
            (
                "https://music.youtube.com.evil.test/playlist?list=PL_album",
                None,
            ),
        ] {
            let url = Url::parse(input).unwrap();
            assert_eq!(collection_url(&url).as_ref().map(Url::as_str), expected);
        }
    }
}
