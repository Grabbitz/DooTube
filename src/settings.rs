//! DooTube → Settings… (⌘,): every preference in one native window, saved in user defaults.
//! Menu toggles write the same keys, so both always agree.

use super::*;
use objc2_app_kit::{
    NSAccessibility, NSColorSpace, NSColorWell, NSColorWellStyle, NSFontManager,
    NSGridCellPlacement, NSGridRowAlignment, NSGridView, NSPopUpButton, NSSecureTextField,
    NSTabViewController, NSTabViewControllerTabStyle, NSTabViewItem,
    NSUserInterfaceItemIdentification, NSViewController,
};
use objc2_foundation::NSUserDefaults;
use std::borrow::Cow;

pub(crate) const START_SECTION: &str = "StartSection";
pub(crate) const LAST_SECTION: &str = "LastSection";
pub(crate) const CHECK_UPDATES: &str = "CheckUpdatesAutomatically";
pub(crate) const DOCK_BADGE: &str = "ShowDockBadge";
pub(crate) const MUSIC_MENU_BAR: &str = "ShowMusicInMenuBar";
pub(crate) const RESUME: &str = "ResumeVideos";
pub(crate) const QUALITY: &str = "VideoQuality";
pub(crate) const AUTO_NEXT: &str = "PlayUpNextAutomatically";
pub(crate) const AUTO_NEXT_SECONDS: &str = "AutoNextSeconds";
pub(crate) const BACKGROUND: &str = "KeepPlayingInBackground";
pub(crate) const ACCENT: &str = "Accent";
const CUSTOM_ACCENT: &str = "CustomAccent";
const APP_FONT: &str = "AppFont";
const LEGACY_MINI_PLAYER_FONT: &str = "MiniPlayerFont";
pub(crate) const TOOLBAR_HIDDEN: &str = "ToolbarHidden";
const TOOLBAR_SPACING: &str = "ToolbarSpacing";
const TOOLBAR_NAVIGATION: &str = "ToolbarShowNavigation";
const TOOLBAR_VIDEO_ACTIONS: &str = "ToolbarShowVideoActions";
const TOOLBAR_TOOLS: &str = "ToolbarShowTools";
const TOOLBAR_QUEUE_COUNT: &str = "ToolbarShowQueueCount";
pub(crate) const REDUCE_MOTION: &str = "ReduceMotion";
pub(crate) const HIDE_SHORTS: &str = "HideShorts";
pub(crate) const FOCUS: &str = "FocusMode";
pub(crate) const SPONSORBLOCK: &str = "BetaSponsorBlock";
pub(crate) const LOOP: &str = "BetaLoop";
pub(crate) const CAPTURE: &str = "BetaCaptureFrame";
pub(crate) const GLOBAL_KEYS: &str = "BetaGlobalShortcuts";
pub(crate) const AUDIO_ONLY: &str = "AudioOnlyMode";
pub(crate) const EXTRA_LYRICS: &str = "ExtraMusicLyrics";

pub(crate) enum Kind {
    Toggle(bool),
    /// Menu titles and stored values; the first is the default.
    Choice(&'static [(&'static str, &'static str)]),
    Font,
    Color,
    Text(bool),
    Button(&'static str),
}

pub(crate) struct Setting {
    pub key: &'static str,
    pub title: &'static str,
    pub detail: &'static str,
    pub kind: Kind,
}

const ACCENTS: &[(&str, &str)] = &[
    ("Ambient (from what's playing)", "ambient"),
    ("Crystal Cyan", "cyan"),
    ("Cobalt", "cobalt"),
    ("Teal", "teal"),
    ("Amber", "amber"),
    ("Violet", "violet"),
    ("Rose", "rose"),
    ("Ocean", "ocean"),
    ("Lime", "lime"),
    ("Custom", "custom"),
];

fn parse_hex(text: &str) -> Option<Rgb> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let channel = |shift: u32| ((value >> shift) & 255) as f64 / 255.;
    Some((channel(16), channel(8), channel(0)))
}

fn hex_color(rgb: Rgb) -> String {
    let [r, g, b] = [rgb.0, rgb.1, rgb.2].map(|c| (c * 255.).round() as u8);
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn custom_accent() -> Rgb {
    NSUserDefaults::standardUserDefaults()
        .stringForKey(&ns(CUSTOM_ACCENT))
        .and_then(|s| parse_hex(&s.to_string()))
        .unwrap_or(cinema_bar::BRAND_CYAN)
}

/// Keep the original swatch and HEX value, but lift dark inks on the dark chrome.
fn readable_accent(rgb: Rgb) -> Rgb {
    let (r, g, b) = rgb;
    let linear = |c: f64| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (linear(r), linear(g), linear(b));
    let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    // At least 4.5:1 against the dark panel.
    if luminance >= 0.22 {
        return rgb;
    }
    let mix = (0.22 - luminance) / (1. - luminance);
    let lift = |c: f64| {
        let v = c * (1. - mix) + mix;
        if v <= 0.0031308 {
            12.92 * v
        } else {
            1.055 * v.powf(1. / 2.4) - 0.055
        }
    };
    (lift(r), lift(g), lift(b))
}

/// A fixed accent color, or `None` for the ambient one.
const PRESET_SWATCHES: &[(&str, &str, Rgb)] = &[
    ("cyan", "Crystal Cyan", cinema_bar::BRAND_CYAN),
    ("cobalt", "Cobalt", (0.184, 0.420, 1.0)),
    ("teal", "Teal", cinema_bar::TEAL),
    ("amber", "Amber", (0.961, 0.722, 0.294)),
    ("violet", "Violet", (0.659, 0.533, 1.)),
    ("rose", "Rose", (1., 0.42, 0.58)),
    ("ocean", "Ocean", (0.302, 0.62, 1.)),
    ("lime", "Lime", (0.62, 0.902, 0.29)),
];

pub(crate) fn accent_preset() -> Option<Rgb> {
    let key = choice(ACCENT);
    if key == "custom" {
        return Some(readable_accent(custom_accent()));
    }
    PRESET_SWATCHES
        .iter()
        .find(|(id, _, _)| *id == key)
        .map(|(_, _, rgb)| *rgb)
}

const GENERAL: &[Setting] = &[
    Setting {
        key: START_SECTION,
        title: "Open in",
        detail: "",
        kind: Kind::Choice(&[
            ("YouTube", "youtube"),
            ("YouTube Music", "music"),
            ("The last section used", "last"),
        ]),
    },
    Setting {
        key: MUSIC_MENU_BAR,
        title: "Show Music in the menu bar",
        detail: "Track, artwork, and controls while YouTube Music has a track.",
        kind: Kind::Toggle(true),
    },
    Setting {
        key: DOCK_BADGE,
        title: "Show the Up Next count on the Dock icon",
        detail: "",
        kind: Kind::Toggle(true),
    },
    Setting {
        key: CHECK_UPDATES,
        title: "Check for updates automatically",
        detail: "Check daily while DooTube is running. You choose when to install.",
        kind: Kind::Toggle(true),
    },
];

const PLAYBACK: &[Setting] = &[
    Setting {
        key: RESUME,
        title: "Resume videos where you left off",
        detail: "Remembers the last 300 videos. Links that name a time still start there.",
        kind: Kind::Toggle(true),
    },
    Setting {
        key: QUALITY,
        title: "Video quality",
        detail: "The best a video offers up to this; applies from the next video.",
        kind: Kind::Choice(&web::QUALITIES),
    },
    Setting {
        key: AUTO_NEXT,
        title: "Play Up Next automatically",
        detail: "When a saved video ends, a countdown offers the next one.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: AUTO_NEXT_SECONDS,
        title: "Countdown",
        detail: "",
        kind: Kind::Choice(&[("5 seconds", "5"), ("3 seconds", "3"), ("10 seconds", "10")]),
    },
    Setting {
        key: BACKGROUND,
        title: "Keep playing when the window is hidden",
        detail: "Otherwise playback pauses when you close, minimize, or hide DooTube.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: SPONSORBLOCK,
        title: "Skip sponsor segments (SponsorBlock)",
        detail: "Skips sponsor and self-promotion segments marked by the SponsorBlock community. \
                 Only the first four characters of a hash of the video's ID are sent.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: LOOP,
        title: "A–B loop",
        detail: "Controls menu: mark a start (⌥⌘[) and an end (⌥⌘]) to repeat that part; \
                 ⌥⌘\\ clears it.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: CAPTURE,
        title: "Capture frame",
        detail: "Controls → Capture Frame (⌥⌘C) saves the video's current picture to \
                 Pictures → DooTube and copies it.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: GLOBAL_KEYS,
        title: "Shortcuts that work in any app",
        detail: "⌃⌥⌘P plays or pauses, ⌃⌥⌘] skips, and ⌃⌥⌘[ goes back. Shortcuts control \
                 the section that's playing, or the open section when paused.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: AUDIO_ONLY,
        title: "Audio-Only / Podcast Mode",
        detail: "Collapses the video stage on YouTube watch pages and enables the compact Mini \
                 Player for podcasts and talks (⌥⌘A).",
        kind: Kind::Toggle(false),
    },
];

const FONT_PRESETS: &[(&str, &str)] = &[
    ("System", "system"),
    ("Rounded", "rounded"),
    ("Serif", "serif"),
    ("Sukhumvit Set (Thai)", "sukhumvit"),
];
const FONT_FAMILY_PREFIX: &str = "family:";

const APPEARANCE: &[Setting] = &[
    Setting {
        key: ACCENT,
        title: "Accent color",
        detail: "Ambient takes the color of the video's thumbnail or the track's artwork.",
        kind: Kind::Choice(ACCENTS),
    },
    Setting {
        key: CUSTOM_ACCENT,
        title: "Custom color",
        detail: "Pick a color or enter #RRGGBB and press Return. Dark colors are lightened for contrast.",
        kind: Kind::Color,
    },
    Setting {
        key: APP_FONT,
        title: "App font",
        detail: "Changes text throughout DooTube. Open the menu and type a font name to jump to it.",
        kind: Kind::Font,
    },
    Setting {
        key: TOOLBAR_HIDDEN,
        title: "Hide the toolbar",
        detail: "The page fills the window. Point at the top edge or press ⌘L to call the toolbar (⌥⌘T).",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: TOOLBAR_SPACING,
        title: "Toolbar spacing",
        detail: "",
        kind: Kind::Choice(&[("Comfortable", "comfortable"), ("Compact", "compact")]),
    },
    Setting {
        key: TOOLBAR_NAVIGATION,
        title: "Show Back and Forward buttons",
        detail: "",
        kind: Kind::Toggle(true),
    },
    Setting {
        key: TOOLBAR_VIDEO_ACTIONS,
        title: "Show Save and Picture in Picture buttons",
        detail: "",
        kind: Kind::Toggle(true),
    },
    Setting {
        key: TOOLBAR_TOOLS,
        title: "Show Audio-Only, Chapters, and Lyrics buttons",
        detail: "Shows section-specific tool buttons in the toolbar.",
        kind: Kind::Toggle(true),
    },
    Setting {
        key: TOOLBAR_QUEUE_COUNT,
        title: "Show the Up Next count in the toolbar",
        detail: "",
        kind: Kind::Toggle(true),
    },
    Setting {
        key: REDUCE_MOTION,
        title: "Reduce motion",
        detail: "No springs, flights, or pulsing. Also on when macOS reduces motion.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: HIDE_SHORTS,
        title: "Hide Shorts shelves and sidebar entry",
        detail: "In Home, Subscriptions, search, and the sidebar. Direct Shorts links still work.",
        kind: Kind::Toggle(true),
    },
    Setting {
        key: FOCUS,
        title: "Focus Mode",
        detail: "Watch pages without comments, suggested videos, or end-screen cards (⇧⌘F).",
        kind: Kind::Toggle(false),
    },
];

const FEED: &[Setting] = &[
    Setting {
        key: "PowerHideWatched",
        title: "Hide watched videos",
        detail: "Hide videos whose watched progress meets the threshold.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: "watchedThreshold",
        title: "Watched threshold (%)",
        detail: "From 1 to 100.",
        kind: Kind::Text(false),
    },
    Setting {
        key: "PowerFocusHome",
        title: "Hide the Home feed",
        detail: "",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: "PowerFocusRecs",
        title: "Hide suggested videos",
        detail: "",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: "PowerFocusComments",
        title: "Hide comments",
        detail: "",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: "PowerFocusEnd",
        title: "Hide end-screen cards",
        detail: "",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: "PowerCleanSearch",
        title: "Clean search results",
        detail: "Hide unrelated shelves in search results.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: "PowerFolders",
        title: "Subscription folders",
        detail: "Organize subscriptions into folders on YouTube.",
        kind: Kind::Toggle(false),
    },
];
const TOOLS: &[Setting] = &[
    Setting {
        key: EXTRA_LYRICS,
        title: "Look up missing Music lyrics",
        detail: "When Lyrics is open and YouTube Music has no lyrics, send the song title and artist to LRCLIB, then lyrics.ovh if needed.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: "PowerTranscript",
        title: "Transcript tools",
        detail: "Find and copy a video's transcript.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: "PowerSummary",
        title: "Transcript summaries",
        detail: "Send transcript text to the configured endpoint when requested.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: "PowerPlaylistTools",
        title: "Playlist tools",
        detail: "Manage playlists using your Google account.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: "PowerSpeed",
        title: "Remember playback speed",
        detail: "",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: "speed",
        title: "Playback speed",
        detail: "From 0.3 to 4.0, in 0.1 increments.",
        kind: Kind::Text(false),
    },
    Setting {
        key: "PowerScrollVolume",
        title: "Scroll to adjust volume",
        detail: "Scroll over the player to change its volume.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: "PowerDislikes",
        title: "Show estimated dislikes",
        detail: "Requests estimates from Return YouTube Dislike.",
        kind: Kind::Toggle(false),
    },
];
const CONNECTIONS: &[Setting] = &[
    Setting {
        key: "PowerDeArrow",
        title: "DeArrow anti-clickbait",
        detail: "Replaces clickbait titles and thumbnails with crowd-sourced DeArrow entries. \
                 Only a 4-character SHA-256 prefix of each video ID is sent for title lookups.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: "PresetOllama",
        title: "Local LLM preset",
        detail: "Sets the summary endpoint to http://localhost:11434/v1/chat/completions, sets \
                 model to llama3.2 if blank, and clears any API key.",
        kind: Kind::Button("Use Ollama (localhost:11434)"),
    },
    Setting {
        key: "endpoint",
        title: "Summary endpoint",
        detail: "HTTPS chat completions URL, or HTTP on localhost. Changing it clears the API key.",
        kind: Kind::Text(false),
    },
    Setting {
        key: "model",
        title: "Model",
        detail: "",
        kind: Kind::Text(false),
    },
    Setting {
        key: "PowerSummaryPromptPreset",
        title: "Summary prompt preset",
        detail: "Applies a template to Custom summary prompt below.",
        kind: Kind::Choice(&[
            ("Default", "default"),
            ("Bullet takeaways", "bullets"),
            ("Action items", "actions"),
            ("Technical & code", "code"),
            ("Custom", "custom"),
        ]),
    },
    Setting {
        key: "summaryPrompt",
        title: "Custom summary prompt",
        detail: "Custom instructions for transcript summaries. Leave blank for the default prompt.",
        kind: Kind::Text(false),
    },
    Setting {
        key: "key",
        title: "API key",
        detail: "Stored in macOS Keychain; never included in backups.",
        kind: Kind::Text(true),
    },
    Setting {
        key: "clientId",
        title: "OAuth desktop client ID",
        detail: "Optional Google desktop application client ID.",
        kind: Kind::Text(false),
    },
    Setting {
        key: "clientSecret",
        title: "OAuth client secret",
        detail: "Optional; stored in macOS Keychain and never included in backups.",
        kind: Kind::Text(true),
    },
];

/// The panes: title, SF Symbol, settings.
const PANES: [(&str, &str, &[Setting]); 6] = [
    ("General", "gearshape", GENERAL),
    ("Playback", "play.rectangle", PLAYBACK),
    ("Appearance", "paintpalette", APPEARANCE),
    ("Feed", "rectangle.stack", FEED),
    ("Tools", "wrench.and.screwdriver", TOOLS),
    ("Connections", "network", CONNECTIONS),
];

fn setting(key: &str) -> Option<&'static Setting> {
    PANES
        .iter()
        .flat_map(|(_, _, settings)| settings.iter())
        .find(|setting| setting.key == key)
}

/// A toggle's value, or its default until it is first changed.
pub(crate) fn flag(key: &str) -> bool {
    let defaults = NSUserDefaults::standardUserDefaults();
    let name = ns(key);
    if defaults.objectForKey(&name).is_some() {
        return defaults.boolForKey(&name);
    }
    matches!(
        setting(key).map(|setting| &setting.kind),
        Some(Kind::Toggle(true))
    )
}

/// A choice's stored value, or its default (the first) when unset or unknown.
pub(crate) fn choice(key: &str) -> &'static str {
    let Some(Kind::Choice(options)) = setting(key).map(|setting| &setting.kind) else {
        return "";
    };
    let stored = NSUserDefaults::standardUserDefaults()
        .stringForKey(&ns(key))
        .map(|value| value.to_string());
    options
        .iter()
        .find(|(_, value)| Some(*value) == stored.as_deref())
        .unwrap_or(&options[0])
        .1
}

fn valid_font_family(name: &str) -> bool {
    !name.starts_with('.')
        && name == name.trim()
        && name.chars().take(256).count() <= 255
        && name.chars().any(char::is_alphanumeric)
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '\u{2028}' | '\u{2029}'))
}

/// The installed-family form is namespaced so it cannot collide with a preset.
/// Validate its format, not whether the Mac importing a backup has that font.
pub(super) fn font_family(value: &str) -> Option<&str> {
    value
        .strip_prefix(FONT_FAMILY_PREFIX)
        .filter(|name| valid_font_family(name))
}

fn valid_app_font(value: &str) -> bool {
    FONT_PRESETS.iter().any(|(_, preset)| *preset == value) || font_family(value).is_some()
}

/// The stored preference, including portable family names not installed on this Mac.
pub(crate) fn app_font() -> Cow<'static, str> {
    let defaults = NSUserDefaults::standardUserDefaults();
    if let Some(value) = defaults
        .stringForKey(&ns(APP_FONT))
        .or_else(|| defaults.stringForKey(&ns(LEGACY_MINI_PLAYER_FONT)))
    {
        let value = value.to_string();
        if let Some((_, preset)) = FONT_PRESETS.iter().find(|(_, preset)| *preset == value) {
            return Cow::Borrowed(preset);
        }
        if font_family(&value).is_some() {
            return Cow::Owned(value);
        }
    }
    Cow::Borrowed("system")
}

/// The chosen available font only; never exposes the Mac's installed-font list to pages.
pub(crate) fn web_font(mtm: MainThreadMarker) -> Option<String> {
    typography::web_font(mtm)
}

fn backup_font(value: &serde_json::Value) -> Option<&str> {
    value
        .get(APP_FONT)
        .or_else(|| value.get(LEGACY_MINI_PLAYER_FONT))?
        .as_str()
}

pub(crate) fn set_flag(key: &str, on: bool) {
    NSUserDefaults::standardUserDefaults().setBool_forKey(on, &ns(key));
}

pub(crate) fn set_choice(key: &str, value: &str) {
    unsafe {
        NSUserDefaults::standardUserDefaults().setObject_forKey(Some(&*ns(value)), &ns(key));
    }
}

pub(crate) fn backup_native() -> serde_json::Value {
    let mut map = serde_json::Map::new();
    for setting in GENERAL.iter().chain(PLAYBACK).chain(APPEARANCE) {
        let value = match setting.kind {
            Kind::Toggle(_) => serde_json::json!(flag(setting.key)),
            Kind::Choice(_) => serde_json::json!(choice(setting.key)),
            Kind::Font => serde_json::json!(app_font()),
            Kind::Color => serde_json::Value::String(hex_color(custom_accent())),
            Kind::Text(_) | Kind::Button(_) => continue,
        };
        map.insert(setting.key.to_owned(), value);
    }
    serde_json::Value::Object(map)
}

pub(crate) fn validate_native(value: &serde_json::Value) -> Result<(), String> {
    let map = value.as_object().ok_or("Invalid native settings")?;
    // Older backups included the now-removed Home logo toggle. Restore only current settings.
    let legacy_home = map
        .get("ToolbarShowHome")
        .is_some_and(serde_json::Value::is_boolean);
    let missing_color = !map.contains_key(CUSTOM_ACCENT);
    // Older backups leave these preferences as they are.
    let missing_hidden = !map.contains_key(TOOLBAR_HIDDEN);
    let missing_app_font = !map.contains_key(APP_FONT);
    let legacy_font = map.contains_key(LEGACY_MINI_PLAYER_FONT);
    if legacy_font {
        if !value[LEGACY_MINI_PLAYER_FONT]
            .as_str()
            .is_some_and(valid_app_font)
        {
            return Err(format!("Invalid native setting: {LEGACY_MINI_PLAYER_FONT}"));
        }
        if !missing_app_font && value[APP_FONT] != value[LEGACY_MINI_PLAYER_FONT] {
            return Err("Conflicting app font settings".into());
        }
    }
    if map.len()
        + usize::from(missing_color)
        + usize::from(missing_hidden)
        + usize::from(missing_app_font)
        != GENERAL.len()
            + PLAYBACK.len()
            + APPEARANCE.len()
            + usize::from(legacy_home)
            + usize::from(legacy_font)
    {
        return Err("Incomplete native settings".into());
    }
    for setting in GENERAL.iter().chain(PLAYBACK).chain(APPEARANCE) {
        let valid = match setting.kind {
            Kind::Toggle(_) if missing_hidden && setting.key == TOOLBAR_HIDDEN => true,
            Kind::Toggle(_) => map
                .get(setting.key)
                .is_some_and(serde_json::Value::is_boolean),
            Kind::Choice(options) => map
                .get(setting.key)
                .and_then(serde_json::Value::as_str)
                .is_some_and(|value| options.iter().any(|(_, allowed)| *allowed == value)),
            Kind::Font => missing_app_font || value[APP_FONT].as_str().is_some_and(valid_app_font),
            // Backups from before custom colors have only the preset name.
            Kind::Color if missing_color => value[ACCENT] != "custom",
            Kind::Color => value[setting.key].as_str().and_then(parse_hex).is_some(),
            Kind::Text(_) | Kind::Button(_) => false,
        };
        if !valid {
            return Err(format!("Invalid native setting: {}", setting.key));
        }
    }
    Ok(())
}

impl AppDelegate {
    fn set_custom_accent(&self, hex: &str) {
        self.hex_feedback(false);
        set_choice(CUSTOM_ACCENT, hex);
        // The native picker can change the color while the HEX field still owns the editor.
        // Only an explicit color change should replace an in-progress edit.
        for (key, control) in self.ivars().settings_controls.borrow().iter() {
            if *key == CUSTOM_ACCENT
                && let Some(field) = control.downcast_ref::<NSTextField>()
            {
                field.setStringValue(&ns(hex));
                break;
            }
        }
    }

    pub(crate) fn restore_native_settings(&self, value: &serde_json::Value) {
        // Load the swatch before applying the active preset.
        if let Some(hex) = value[CUSTOM_ACCENT].as_str() {
            self.set_custom_accent(hex);
        }
        for setting in GENERAL.iter().chain(PLAYBACK).chain(APPEARANCE) {
            match setting.kind {
                Kind::Toggle(_) => match value[setting.key].as_bool() {
                    Some(on) => set_flag(setting.key, on),
                    None => continue,
                },
                Kind::Choice(_) => match value[setting.key].as_str() {
                    Some(selected) => set_choice(setting.key, selected),
                    None => continue,
                },
                Kind::Font => {
                    let Some(selected) = backup_font(value) else {
                        continue;
                    };
                    set_choice(APP_FONT, selected);
                    self.reload_font_picker();
                }
                Kind::Color | Kind::Text(_) | Kind::Button(_) => continue,
            }
            self.apply_setting(setting.key);
        }
    }
}

pub(crate) struct AppearancePreview {
    section: Retained<NSPopUpButton>,
    strip: Retained<NSStackView>,
    icons: Vec<Retained<NSImageView>>,
}

impl AppearancePreview {
    fn new(app: &AppDelegate) -> Self {
        let mtm = app.mtm();
        let section = NSPopUpButton::new(mtm);
        section.addItemWithTitle(ns_string!("YouTube"));
        section.addItemWithTitle(ns_string!("Music"));
        typography::popup(&section);
        section.setAccessibilityLabel(Some(ns_string!("Preview toolbar for")));
        unsafe {
            section.setTarget(Some(app));
            section.setAction(Some(sel!(previewSection:)));
        }
        let strip = NSStackView::new(mtm);
        strip.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
        strip.setEdgeInsets(objc2_foundation::NSEdgeInsets {
            top: 10.,
            left: 14.,
            bottom: 10.,
            right: 14.,
        });
        strip.setWantsLayer(true);
        let icons = [
            "chevron.left",
            "chevron.right",
            "house",
            "play.rectangle.fill",
            "music.note",
            "magnifyingglass",
            "plus.circle",
            "pip",
            "headphones",
            "book",
            "quote.bubble",
            "play.square.stack",
            "number",
        ]
        .into_iter()
        .map(|name| {
            let image = NSImageView::new(mtm);
            image.setImage(ui::symbol(name, "").as_deref());
            image.setAccessibilityElement(false);
            ui::activate(&[
                image.widthAnchor().constraintEqualToConstant(17.),
                image.heightAnchor().constraintEqualToConstant(18.),
            ]);
            strip.addArrangedSubview(&image);
            image
        })
        .collect();
        let preview = Self {
            strip,
            icons,
            section,
        };
        preview.set_mode(app.ivars().mode.get());
        preview
    }

    pub(crate) fn set_mode(&self, mode: Mode) {
        self.section
            .selectItemAtIndex(if mode == Mode::Music { 1 } else { 0 });
        self.update();
    }

    pub(crate) fn update(&self) {
        self.strip
            .setSpacing(if choice(TOOLBAR_SPACING) == "compact" {
                6.
            } else {
                12.
            });
        if let Some(layer) = self.strip.layer() {
            layer.setCornerRadius(10.);
            layer.setBackgroundColor(Some(&cinema_bar::floating_color().CGColor()));
        }
        let music = self.section.indexOfSelectedItem() == 1;
        for (i, icon) in self.icons.iter().enumerate() {
            let key = match i {
                0 | 1 => Some(TOOLBAR_NAVIGATION),
                6 | 7 => Some(TOOLBAR_VIDEO_ACTIONS),
                8..=10 => Some(TOOLBAR_TOOLS),
                12 => Some(TOOLBAR_QUEUE_COUNT),
                _ => None,
            };
            let wrong_section = matches!(i, 8 | 9) && music || i == 10 && !music;
            icon.setHidden(wrong_section || key.is_some_and(|k| !flag(k)));
            let tint = if i == 12 || i == (if music { 4 } else { 3 }) {
                cinema_bar::accent_alpha(1.)
            } else {
                NSColor::colorWithWhite_alpha(0.96, 0.85)
            };
            icon.setContentTintColor(Some(&tint));
        }
    }
}

fn secondary(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let field = NSTextField::wrappingLabelWithString(&ns(text), mtm);
    typography::regular(&field, 11.);
    field.setTextColor(Some(&NSColor::secondaryLabelColor()));
    field.setPreferredMaxLayoutWidth(380.);
    field
}

const MISSING_FONT_ITEM_TAG: NSInteger = 1;

fn add_font_item(popup: &NSPopUpButton, title: &NSString, value: &str) -> Retained<NSMenuItem> {
    // Let the popup configure its native item action, without replacing any item
    // whose title is also the name of a font family.
    popup.addItemWithTitle(ns_string!(":"));
    let item = popup.lastItem().expect("the popup just added an item");
    item.setTitle(title);
    unsafe { item.setRepresentedObject(Some(&ns(value))) };
    item
}

fn load_font_families(popup: &NSPopUpButton, mtm: MainThreadMarker) {
    popup.removeAllItems();
    for (title, value) in FONT_PRESETS {
        add_font_item(popup, &ns(title), value);
    }

    let manager = NSFontManager::sharedFontManager(mtm);
    let mut families: Vec<_> = manager.availableFontFamilies().iter().collect();
    families.sort_unstable_by(|a, b| a.localizedStandardCompare(b).into());
    families.dedup();
    let mut needs_separator = true;
    for family in families {
        let name = family.to_string();
        if !valid_font_family(&name) {
            continue;
        }
        if needs_separator {
            popup
                .menu()
                .expect("the popup has a menu")
                .addItem(&NSMenuItem::separatorItem(mtm));
            needs_separator = false;
        }
        let title = if FONT_PRESETS.iter().any(|(title, _)| *title == name) {
            ns(&format!("{name} (installed)"))
        } else {
            family
        };
        add_font_item(popup, &title, &format!("{FONT_FAMILY_PREFIX}{name}"));
    }
}

fn font_item_value(item: &NSMenuItem) -> Option<Retained<NSString>> {
    item.representedObject()?.downcast::<NSString>().ok()
}

fn sync_font_picker(popup: &NSPopUpButton, value: &str) {
    let missing = popup.indexOfItemWithTag(MISSING_FONT_ITEM_TAG);
    if missing >= 0 {
        popup.removeItemAtIndex(missing);
    }
    let effective = web_font(popup.mtm());
    let family = font_family(value);
    let selected = if family.is_some() {
        effective.as_deref()
    } else {
        Some(value)
    };
    let item = selected.and_then(|selected| {
        let name = ns(selected);
        popup
            .itemArray()
            .iter()
            .find(|item| font_item_value(item).as_deref() == Some(&*name))
    });
    let tooltip = if let Some(item) = item {
        popup.selectItem(Some(&item));
        if value == "sukhumvit" && effective.is_none() {
            Some(ns(
                "Sukhumvit Set isn’t available on this Mac. Using System.",
            ))
        } else {
            family.map(ns)
        }
    } else if let Some(family) = family {
        let item = add_font_item(popup, &ns(&format!("Unavailable: {family}")), value);
        item.setTag(MISSING_FONT_ITEM_TAG);
        popup.selectItem(Some(&item));
        Some(ns(&format!(
            "“{family}” isn’t available on this Mac. Using System."
        )))
    } else {
        None
    };
    popup.setToolTip(tooltip.as_deref());
    popup.setAccessibilityHelp(tooltip.as_deref());
}

impl AppDelegate {
    fn reload_font_picker(&self) {
        for (key, control) in self.ivars().settings_controls.borrow().iter() {
            if *key == APP_FONT
                && let Some(popup) = control.downcast_ref::<NSPopUpButton>()
            {
                load_font_families(popup, self.mtm());
                break;
            }
        }
    }

    fn fit_settings_font(&self) {
        let Some(tabs) = self
            .ivars()
            .settings_window
            .borrow()
            .as_ref()
            .and_then(|window| window.contentViewController())
            .and_then(|controller| controller.downcast::<NSTabViewController>().ok())
        else {
            return;
        };
        // The forms are scroll documents with explicit frames. Refit every tab, including
        // detached ones, without replacing their controls or scrolling the top out of view.
        for item in tabs.tabViewItems().iter() {
            let Some(scroll) = item
                .viewController(self.mtm())
                .and_then(|controller| controller.view().downcast::<NSScrollView>().ok())
            else {
                continue;
            };
            if let Some(view) = scroll.documentView() {
                let old = view.frame().size;
                let size = view.fittingSize();
                if size == old {
                    continue;
                }
                let clip = scroll.contentView();
                let origin = clip.bounds().origin;
                view.setFrameSize(size);
                clip.scrollToPoint(NSPoint::new(origin.x, origin.y + size.height - old.height));
                scroll.reflectScrolledClipView(&clip);
            }
        }
    }

    pub(crate) fn show_settings(&self) {
        let app = NSApplication::sharedApplication(self.mtm());
        // Refresh availability after fonts have been installed or removed in Font Book.
        if typography::refresh(self.mtm()) {
            self.fit_settings_font();
            self.apply_web_font();
        }
        if let Some(window) = self.ivars().settings_window.borrow().as_ref() {
            self.reload_font_picker();
            self.refresh_settings();
            window.makeKeyAndOrderFront(None);
            app.activate();
            return;
        }
        let mtm = self.mtm();
        let tabs = NSTabViewController::new(mtm);
        tabs.setTabStyle(NSTabViewControllerTabStyle::Toolbar);
        tabs.setTransitionOptions(objc2_app_kit::NSViewControllerTransitionOptions::Crossfade);
        for (title, symbol, settings) in PANES {
            let controller = NSViewController::new(mtm);
            let view = self.settings_pane(settings);
            let size = view.fittingSize();
            view.setFrameSize(size);
            let scroll = NSScrollView::new(mtm);
            scroll.setHasVerticalScroller(true);
            scroll.setDocumentView(Some(&view));
            scroll
                .contentView()
                .scrollToPoint(NSPoint::new(0., size.height));
            controller.setView(&scroll);
            controller.setTitle(Some(&ns(title)));
            controller.setPreferredContentSize(NSSize::new(600., size.height.min(480.)));
            let item = NSTabViewItem::tabViewItemWithViewController(&controller);
            item.setLabel(&ns(title));
            item.setImage(ui::symbol(symbol, title).as_deref());
            tabs.addTabViewItem(&item);
        }
        let window = NSWindow::windowWithContentViewController(&tabs);
        window.setToolbarStyle(NSWindowToolbarStyle::Preference);
        window.setStyleMask(NSWindowStyleMask::Titled | NSWindowStyleMask::Closable);
        unsafe { window.setReleasedWhenClosed(false) };
        window.center();
        window.setFrameAutosaveName(ns_string!("DooTubeSettings"));
        *self.ivars().settings_window.borrow_mut() = Some(window.clone());
        self.refresh_settings();
        window.makeKeyAndOrderFront(None);
        app.activate();
    }

    /// One pane: a two-column form, labels right-aligned, each control with its explanation.
    fn settings_pane(&self, settings: &[Setting]) -> Retained<NSView> {
        let mtm = self.mtm();
        let target: &AnyObject = self.as_ref();
        let mut rows = Vec::new();
        for setting in settings {
            let section = match setting.key {
                ACCENT => Some("Theme"),
                TOOLBAR_HIDDEN => Some("Toolbar"),
                REDUCE_MOTION => Some("Motion & viewing"),
                _ => None,
            };
            if let Some(section) = section {
                let heading = NSTextField::labelWithString(&ns(section), mtm);
                typography::set(&heading, 15., typography::Style::Bold);
                rows.push(NSArray::from_retained_slice(&[
                    NSView::new(mtm),
                    heading.into_super().into_super(),
                ]));
            }
            let (label, control): (Retained<NSView>, Retained<NSControl>) = match setting.kind {
                Kind::Toggle(_) => {
                    let switch = ui::ToggleSwitch::new(
                        mtm,
                        setting.title,
                        flag(setting.key),
                        Some(target),
                        Some(sel!(settingChanged:)),
                    );
                    let title = NSButton::new(mtm);
                    title.setBordered(false);
                    title.setTitle(&ns(setting.title));
                    typography::regular(&title, 13.);
                    title.setAlignment(objc2_app_kit::NSTextAlignment::Left);
                    title.setContentTintColor(Some(&NSColor::labelColor()));
                    title.setTranslatesAutoresizingMaskIntoConstraints(false);
                    unsafe {
                        title.setTarget(Some(&switch));
                        title.setAction(Some(sel!(performClick:)));
                    }
                    (
                        title.into_super().into_super(),
                        switch.into_super().into_super(),
                    )
                }
                Kind::Color => {
                    let well = NSColorWell::new(mtm);
                    well.setColorWellStyle(NSColorWellStyle::Expanded);
                    well.setSupportsAlpha(false);
                    well.setContinuous(false);
                    well.setAccessibilityLabel(Some(&ns(setting.title)));
                    unsafe {
                        well.setTarget(Some(target));
                        well.setAction(Some(sel!(settingChanged:)));
                    }
                    let label =
                        NSTextField::labelWithString(&ns(&format!("{}:", setting.title)), mtm);
                    (label.into_super().into_super(), well.into_super())
                }
                Kind::Text(secure) => {
                    let field: Retained<NSTextField> = if secure {
                        NSSecureTextField::new(mtm).into_super()
                    } else {
                        NSTextField::new(mtm)
                    };
                    unsafe {
                        field.setTarget(Some(target));
                        field.setAction(Some(sel!(settingChanged:)));
                    }
                    field.setPlaceholderString(Some(&ns(if secure {
                        "Unchanged — enter a replacement"
                    } else {
                        setting.title
                    })));
                    ui::activate(&[field.widthAnchor().constraintEqualToConstant(350.)]);
                    let label =
                        NSTextField::labelWithString(&ns(&format!("{}:", setting.title)), mtm);
                    (label.into_super().into_super(), field.into_super())
                }
                Kind::Choice(_) | Kind::Font => {
                    let popup = NSPopUpButton::new(mtm);
                    match setting.kind {
                        Kind::Choice(options) => {
                            for (title, _) in options {
                                popup.addItemWithTitle(&ns(title));
                            }
                        }
                        Kind::Font => {
                            popup.setAccessibilityLabel(Some(&ns(setting.title)));
                            popup
                                .setLineBreakMode(objc2_app_kit::NSLineBreakMode::ByTruncatingTail);
                            ui::activate(&[popup.widthAnchor().constraintEqualToConstant(224.)]);
                            load_font_families(&popup, mtm);
                        }
                        _ => unreachable!(),
                    }
                    typography::popup(&popup);
                    unsafe {
                        popup.setTarget(Some(target));
                        popup.setAction(Some(sel!(settingChanged:)));
                    }
                    let label =
                        NSTextField::labelWithString(&ns(&format!("{}:", setting.title)), mtm);
                    (
                        label.into_super().into_super(),
                        popup.into_super().into_super(),
                    )
                }
                Kind::Button(title) => {
                    let button = unsafe {
                        NSButton::buttonWithTitle_target_action(
                            &ns(title),
                            Some(target),
                            Some(sel!(settingChanged:)),
                            mtm,
                        )
                    };
                    let label =
                        NSTextField::labelWithString(&ns(&format!("{}:", setting.title)), mtm);
                    (label.into_super().into_super(), button.into_super())
                }
            };
            if let Some(field) = label.downcast_ref::<NSTextField>() {
                typography::native(field);
            }
            if matches!(setting.kind, Kind::Text(_) | Kind::Button(_)) {
                typography::native(&control);
            }
            control.setIdentifier(Some(&ns(setting.key)));
            self.ivars()
                .settings_controls
                .borrow_mut()
                .push((setting.key, control.clone()));
            let cell = NSStackView::new(mtm);
            cell.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
            cell.setAlignment(objc2_app_kit::NSLayoutAttribute::Leading);
            cell.setSpacing(3.);
            if matches!(setting.kind, Kind::Color) {
                let field = NSTextField::new(mtm);
                field.setIdentifier(Some(&ns(setting.key)));
                field.setPlaceholderString(Some(ns_string!("#RRGGBB")));
                typography::native(&field);
                field.setAccessibilityLabel(Some(ns_string!("Custom accent hex code")));
                unsafe {
                    field.setTarget(Some(target));
                    field.setAction(Some(sel!(settingChanged:)));
                }
                ui::activate(&[
                    control.widthAnchor().constraintEqualToConstant(60.),
                    control.heightAnchor().constraintEqualToConstant(26.),
                    field.widthAnchor().constraintEqualToConstant(104.),
                ]);
                let row = NSStackView::new(mtm);
                row.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
                row.setSpacing(8.);
                row.addArrangedSubview(&control);
                row.addArrangedSubview(&field);
                cell.addArrangedSubview(&row);
                let hint = secondary(mtm, setting.detail);
                cell.addArrangedSubview(&hint);
                self.ivars().hex_hint.set(hint).ok();
                let swatches = NSStackView::new(mtm);
                swatches.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
                swatches.setSpacing(8.);
                swatches.setEdgeInsets(objc2_foundation::NSEdgeInsets {
                    top: 4.,
                    left: 0.,
                    bottom: 2.,
                    right: 0.,
                });
                for (id, name, rgb) in PRESET_SWATCHES {
                    let btn = NSButton::new(mtm);
                    btn.setBordered(false);
                    btn.setTitle(ns_string!(""));
                    btn.setToolTip(Some(&ns(name)));
                    btn.setAccessibilityLabel(Some(&ns(name)));
                    btn.setIdentifier(Some(&ns(&format!("swatch:{id}"))));
                    btn.setTranslatesAutoresizingMaskIntoConstraints(false);
                    btn.setWantsLayer(true);
                    if let Some(layer) = btn.layer() {
                        layer.setCornerRadius(10.);
                        layer.setBackgroundColor(Some(&motion::color(*rgb, 1.).CGColor()));
                        layer.setBorderWidth(2.);
                        layer.setBorderColor(Some(&NSColor::clearColor().CGColor()));
                        layer.setShadowColor(Some(&motion::color(*rgb, 1.).CGColor()));
                        layer.setShadowOffset(NSSize::new(0., 0.));
                        layer.setShadowRadius(6.);
                        layer.setShadowOpacity(0.);
                    }
                    unsafe {
                        btn.setTarget(Some(target));
                        btn.setAction(Some(sel!(settingSwatchClicked:)));
                    }
                    ui::activate(&[
                        btn.widthAnchor().constraintEqualToConstant(20.),
                        btn.heightAnchor().constraintEqualToConstant(20.),
                    ]);
                    swatches.addArrangedSubview(&btn);
                    self.ivars()
                        .settings_controls
                        .borrow_mut()
                        .push((id, btn.into_super()));
                }
                cell.addArrangedSubview(&swatches);
                self.ivars()
                    .settings_controls
                    .borrow_mut()
                    .push((setting.key, field.into_super()));
            } else if matches!(setting.kind, Kind::Toggle(_)) {
                let row = NSStackView::new(mtm);
                row.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
                row.setAlignment(objc2_app_kit::NSLayoutAttribute::CenterY);
                row.setSpacing(10.);
                row.addArrangedSubview(&control);
                row.addArrangedSubview(&label);
                cell.addArrangedSubview(&row);
            } else {
                cell.addArrangedSubview(&control);
            }
            if !matches!(setting.kind, Kind::Color)
                && (!setting.detail.is_empty() || matches!(setting.kind, Kind::Text(_)))
            {
                let detail_text = if matches!(setting.kind, Kind::Text(_)) {
                    if matches!(setting.kind, Kind::Text(true)) {
                        format!(
                            "{} Press Return to replace; submit an empty field to clear.",
                            setting.detail
                        )
                    } else if setting.detail.is_empty() {
                        "Press Return to save.".to_owned()
                    } else {
                        format!("{} Press Return to save.", setting.detail)
                    }
                } else {
                    setting.detail.to_owned()
                };
                let detail = secondary(mtm, &detail_text);
                // Lines up under the switch's title label rather than the pill itself.
                let indent = if matches!(setting.kind, Kind::Toggle(_)) {
                    ui::TOGGLE_WIDTH + 10.
                } else {
                    2.
                };
                let row = NSStackView::new(mtm);
                row.setEdgeInsets(objc2_foundation::NSEdgeInsets {
                    top: 0.,
                    left: indent,
                    bottom: 0.,
                    right: 0.,
                });
                row.addArrangedSubview(&detail);
                cell.addArrangedSubview(&row);
            }
            let lead = if matches!(setting.kind, Kind::Toggle(_)) {
                NSView::new(mtm)
            } else {
                label
            };
            rows.push(NSArray::from_retained_slice(&[lead, cell.into_super()]));
        }
        let grid = NSGridView::gridViewWithViews(&NSArray::from_retained_slice(&rows), mtm);
        grid.setRowSpacing(14.);
        grid.setColumnSpacing(10.);
        grid.setRowAlignment(NSGridRowAlignment::FirstBaseline);
        grid.columnAtIndex(0)
            .setXPlacement(NSGridCellPlacement::Trailing);
        grid.setTranslatesAutoresizingMaskIntoConstraints(false);
        let view = NSStackView::new(mtm);
        view.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        view.setAlignment(objc2_app_kit::NSLayoutAttribute::Leading);
        view.setSpacing(18.);
        view.setEdgeInsets(objc2_foundation::NSEdgeInsets {
            top: 24.,
            left: 32.,
            bottom: 28.,
            right: 32.,
        });
        if settings.first().is_some_and(|s| s.key == ACCENT) {
            let preview = AppearancePreview::new(self);
            let row = NSStackView::new(mtm);
            row.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
            row.setSpacing(12.);
            row.addArrangedSubview(&preview.section);
            row.addArrangedSubview(&preview.strip);
            view.addArrangedSubview(&row);
            self.ivars().appearance_preview.set(preview).ok();
        }
        view.addArrangedSubview(&grid);
        ui::activate(&[view
            .widthAnchor()
            .constraintGreaterThanOrEqualToConstant(560.)]);
        view.into_super()
    }

    /// Shows every control's current value (menus may have changed some).
    pub(crate) fn refresh_settings(&self) {
        let active_accent = choice(ACCENT);
        for (key, control) in self.ivars().settings_controls.borrow().iter() {
            if let Some(ident) = control.identifier().map(|s| s.to_string())
                && let Some(swatch_id) = ident.strip_prefix("swatch:")
            {
                let selected = swatch_id == active_accent;
                let border = if selected {
                    NSColor::whiteColor()
                } else {
                    NSColor::clearColor()
                };
                motion::border_transition(control, &border, 0.2);
                if let Some(layer) = control.layer() {
                    layer.setBorderColor(Some(&border.CGColor()));
                    layer.setShadowOpacity(if selected { 0.7 } else { 0. });
                }
                continue;
            }
            if let Some(well) = control.downcast_ref::<NSColorWell>() {
                let color = motion::color(custom_accent(), 1.);
                if well.color() != color {
                    well.setColor(&color);
                }
            } else if let Some(field) = control.downcast_ref::<NSTextField>() {
                if *key == CUSTOM_ACCENT {
                    if field.currentEditor().is_none() && !self.ivars().hex_invalid.get() {
                        field.setStringValue(&ns(&hex_color(custom_accent())));
                    }
                    continue;
                }
                if field.currentEditor().is_none() {
                    field.setStringValue(&ns(&power_prefs::field_value(key)));
                }
                if matches!(setting(key).map(|s| &s.kind), Some(Kind::Text(true))) {
                    field.setPlaceholderString(Some(&ns(if power_prefs::has_secret(key) {
                        "Saved in Keychain — enter a replacement"
                    } else {
                        "Not set — enter a value"
                    })));
                }
            } else if let Some(popup) = control.downcast_ref::<NSPopUpButton>() {
                match setting(key).map(|setting| &setting.kind) {
                    Some(Kind::Font) => sync_font_picker(popup, &app_font()),
                    Some(Kind::Choice(options)) => {
                        let value = choice(key);
                        let index = options.iter().position(|(_, v)| *v == value).unwrap_or(0);
                        popup.selectItemAtIndex(index as NSInteger);
                    }
                    _ => {}
                }
            } else if let Some(checkbox) = control.downcast_ref::<NSButton>()
                && matches!(setting(key).map(|s| &s.kind), Some(Kind::Toggle(_)))
            {
                let state = if flag(key) {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                };
                if checkbox.state() != state {
                    checkbox.setState(state);
                }
            }
        }
    }

    /// A preset color swatch was clicked in Settings → Appearance.
    pub(crate) fn setting_swatch_clicked(&self, control: &NSControl) {
        let Some(ident) = control.identifier().map(|id| id.to_string()) else {
            return;
        };
        let Some(swatch_id) = ident.strip_prefix("swatch:") else {
            return;
        };
        motion::pop(control);
        unsafe {
            NSUserDefaults::standardUserDefaults()
                .setObject_forKey(Some(&ns(swatch_id)), &ns(ACCENT));
        }
        self.apply_setting(ACCENT);
        self.refresh_settings();
    }

    fn hex_feedback(&self, invalid: bool) {
        if self.ivars().hex_invalid.replace(invalid) == invalid {
            return;
        }
        let Some(hint) = self.ivars().hex_hint.get() else {
            return;
        };
        let message = if invalid {
            "Enter six hexadecimal digits (0–9, A–F), e.g. #38C7FF."
        } else {
            setting(CUSTOM_ACCENT).unwrap().detail
        };
        hint.setStringValue(&ns(message));
        let color = if invalid {
            NSColor::systemRedColor()
        } else {
            NSColor::secondaryLabelColor()
        };
        hint.setTextColor(Some(&color));
        for (key, control) in self.ivars().settings_controls.borrow().iter() {
            if *key == CUSTOM_ACCENT
                && let Some(field) = control.downcast_ref::<NSTextField>()
            {
                field.setAccessibilityHelp(invalid.then(|| ns(message)).as_deref());
            }
        }
    }

    /// A control in the Settings window changed: save it, then apply it.
    pub(crate) fn setting_changed(&self, control: &NSControl) {
        let Some(key) = control.identifier().map(|id| id.to_string()) else {
            return;
        };
        let Some(setting) = setting(&key) else {
            return;
        };
        if matches!(setting.kind, Kind::Color) {
            let rgb = if let Some(well) = control.downcast_ref::<NSColorWell>() {
                let Some(color) = well
                    .color()
                    .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                else {
                    return;
                };
                (
                    color.redComponent(),
                    color.greenComponent(),
                    color.blueComponent(),
                )
            } else if let Some(field) = control.downcast_ref::<NSTextField>() {
                let Some(rgb) = parse_hex(&field.stringValue().to_string()) else {
                    self.hex_feedback(true);
                    unsafe { field.selectText(None) };
                    return;
                };
                rgb
            } else {
                return;
            };
            self.set_custom_accent(&hex_color(rgb));
            set_choice(ACCENT, "custom");
        } else if let Some(field) = control.downcast_ref::<NSTextField>() {
            let value = field.stringValue().to_string();
            let result = if matches!(setting.key, "watchedThreshold" | "speed") {
                serde_json::from_str::<serde_json::Value>(&value)
                    .map_err(|_| "Enter a valid number.".to_owned())
                    .and_then(|value| power_prefs::set_number(setting.key, value))
            } else {
                power_prefs::set_connection_field(setting.key, &value)
            };
            if let Err(error) = result {
                self.show_notice(&format!("Couldn't save setting: {error}"));
                self.refresh_settings();
                return;
            }
            if matches!(setting.kind, Kind::Text(true)) {
                let label = if setting.key == "key" {
                    "API key"
                } else {
                    "OAuth client secret"
                };
                self.show_notice(&if value.is_empty() {
                    format!("Cleared {label} from Keychain.")
                } else {
                    format!("Saved {label} in Keychain.")
                });
                if let Some(window) = self.ivars().settings_window.borrow().as_ref() {
                    window.makeFirstResponder(None);
                }
                field.setStringValue(ns_string!(""));
            } else if setting.key == "summaryPrompt" {
                set_choice(
                    "PowerSummaryPromptPreset",
                    if value.trim().is_empty() {
                        "default"
                    } else {
                        "custom"
                    },
                );
            }
        } else if let Some(popup) = control.downcast_ref::<NSPopUpButton>() {
            if matches!(setting.kind, Kind::Font) {
                let Some(value) = popup
                    .selectedItem()
                    .and_then(|item| font_item_value(&item))
                    .map(|value| value.to_string())
                else {
                    return;
                };
                if app_font() != value {
                    set_choice(APP_FONT, &value);
                    self.apply_setting(APP_FONT);
                    sync_font_picker(popup, &value);
                }
                return;
            }
            if let Kind::Choice(options) = setting.kind
                && let Some((_, value)) = usize::try_from(popup.indexOfSelectedItem())
                    .ok()
                    .and_then(|index| options.get(index))
            {
                set_choice(setting.key, value);
                if setting.key == "PowerSummaryPromptPreset"
                    && let Some(prompt) = power_prefs::prompt_for_preset(value)
                {
                    let _ = power_prefs::set_connection_field("summaryPrompt", prompt);
                }
            }
        } else if matches!(setting.kind, Kind::Button(_)) {
            if setting.key == "PresetOllama" {
                match power_prefs::apply_ollama_preset() {
                    Ok(()) => {
                        self.show_notice(
                            "Configured Ollama local endpoint (http://localhost:11434/v1/chat/completions).",
                        );
                    }
                    Err(error) => {
                        self.show_notice(&format!("Couldn't apply preset: {error}"));
                    }
                }
                self.apply_page_prefs();
                return;
            }
        } else if let Some(checkbox) = control.downcast_ref::<NSButton>() {
            set_flag(setting.key, checkbox.state() == NSControlStateValueOn);
        }
        self.apply_setting(setting.key);
        if setting.key.starts_with("Power")
            || matches!(
                setting.key,
                "watchedThreshold" | "speed" | "endpoint" | "model" | "summaryPrompt" | "clientId"
            )
        {
            self.apply_page_prefs();
        } else if !matches!(setting.kind, Kind::Toggle(_)) {
            // Switches already show their new values.
            self.refresh_settings();
        }
    }

    /// Makes a changed setting take effect now.
    pub(crate) fn apply_setting(&self, key: &str) {
        match key {
            RESUME | QUALITY | FOCUS | HIDE_SHORTS | SPONSORBLOCK | LOOP => self.apply_page_prefs(),
            AUDIO_ONLY => {
                self.apply_page_prefs();
                self.apply_toolbar_appearance();
                self.update_mini_player();
            }
            EXTRA_LYRICS => {
                self.reset_lyrics();
                if self.lyrics_visible() {
                    self.request_music_lyrics(true);
                }
            }
            CHECK_UPDATES => self.sync_update_checks(),
            MUSIC_MENU_BAR => self.update_music_status_item(),
            DOCK_BADGE => self.reload_sidebar(),
            ACCENT | CUSTOM_ACCENT => self.update_accent(),
            APP_FONT => {
                if typography::refresh(self.mtm()) {
                    self.fit_settings_font();
                }
                self.apply_web_font();
            }
            TOOLBAR_SPACING
            | TOOLBAR_NAVIGATION
            | TOOLBAR_VIDEO_ACTIONS
            | TOOLBAR_TOOLS
            | TOOLBAR_QUEUE_COUNT => self.apply_toolbar_appearance(),
            TOOLBAR_HIDDEN => self.apply_toolbar_hidden(),
            REDUCE_MOTION => self.apply_reduced_motion(),
            GLOBAL_KEYS => self.update_global_shortcuts(),
            AUTO_NEXT if !flag(AUTO_NEXT) => self.cancel_auto_next(),
            _ => {}
        }
    }

    pub(crate) fn apply_toolbar_appearance(&self) {
        if let Some(preview) = self.ivars().appearance_preview.get() {
            preview.update();
        }
        if let Some(bar) = self.ivars().bar.get() {
            bar.set_compact(choice(TOOLBAR_SPACING) == "compact");
            bar.set_visible_controls(
                flag(TOOLBAR_NAVIGATION),
                flag(TOOLBAR_VIDEO_ACTIONS),
                flag(TOOLBAR_TOOLS),
                flag(TOOLBAR_QUEUE_COUNT),
            );
            bar.set_audio_only(flag(AUDIO_ONLY));
        }
    }

    pub(crate) fn apply_reduced_motion(&self) {
        let system = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
        let reduced = flag(REDUCE_MOTION) || system;
        if reduced == motion::reduced() {
            return;
        }
        motion::set_reduced(reduced);
        if reduced {
            for (_, control) in self.ivars().settings_controls.borrow().iter() {
                if let Some(switch) = control.downcast_ref::<ui::ToggleSwitch>() {
                    switch.finish_motion();
                }
            }
        }
        if let Some(bar) = self.ivars().bar.get() {
            bar.sync_motion();
        }
        self.sync_mini_motion();
    }

    /// The section to open at launch.
    pub(crate) fn start_mode(&self) -> Mode {
        let section = match choice(START_SECTION) {
            "last" => NSUserDefaults::standardUserDefaults()
                .stringForKey(&ns(LAST_SECTION))
                .map(|section| section.to_string())
                .unwrap_or_default(),
            section => section.to_owned(),
        };
        if section == "music" {
            Mode::Music
        } else {
            Mode::YouTube
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_color_round_trips_and_rejects_malformed_input() {
        for hex in ["#000000", "#FFFFFF", "#00B5F1", "#D40308"] {
            assert_eq!(hex_color(parse_hex(hex).unwrap()), hex);
        }
        assert_eq!(hex_color(parse_hex("  f78ca2 ").unwrap()), "#F78CA2");
        for bad in [
            "",
            "#abc",
            "+12345",
            "#AABBCCDD",
            "##FFFF00",
            "#AAสี",
            "#12gg45",
        ] {
            assert!(parse_hex(bad).is_none());
        }
        let light = parse_hex("#38C7FF").unwrap();
        assert_eq!(readable_accent(light), light);
        let (r, g, b) = readable_accent((0., 0., 0.));
        assert!(r > 0.5 && r == g && g == b);
    }

    #[test]
    fn validates_complete_native_backup_before_import() {
        let mut values = serde_json::Map::new();
        for item in GENERAL.iter().chain(PLAYBACK).chain(APPEARANCE) {
            let value = match item.kind {
                Kind::Toggle(default) => serde_json::json!(default),
                Kind::Choice(options) => serde_json::json!(options[0].1),
                Kind::Font => serde_json::json!("system"),
                Kind::Color => serde_json::json!("#39AABB"),
                Kind::Text(_) | Kind::Button(_) => unreachable!(),
            };
            values.insert(item.key.to_owned(), value);
        }
        let mut backup = serde_json::Value::Object(values);
        assert!(validate_native(&backup).is_ok());
        backup[ACCENT] = serde_json::json!("custom");
        assert!(validate_native(&backup).is_ok());
        backup[CUSTOM_ACCENT] = serde_json::json!("invalid");
        assert!(validate_native(&backup).is_err());
        backup.as_object_mut().unwrap().remove(CUSTOM_ACCENT);
        assert!(validate_native(&backup).is_err());
        backup[ACCENT] = serde_json::json!("ambient");
        assert!(validate_native(&backup).is_ok());
        backup["ToolbarShowHome"] = serde_json::json!(true);
        assert!(validate_native(&backup).is_ok());
        backup["ToolbarShowHome"] = serde_json::json!("true");
        assert!(validate_native(&backup).is_err());
        backup.as_object_mut().unwrap().remove("ToolbarShowHome");
        backup.as_object_mut().unwrap().remove(TOOLBAR_HIDDEN);
        assert!(validate_native(&backup).is_ok());
        backup[TOOLBAR_HIDDEN] = serde_json::json!("true");
        assert!(validate_native(&backup).is_err());
        backup.as_object_mut().unwrap().remove(TOOLBAR_HIDDEN);
        for font in [
            "system",
            "rounded",
            "serif",
            "sukhumvit",
            "family:system",
            "family:Helvetica Neue",
            "family:ฟอนต์ภาษาไทย",
            "family:Valid Family Not Installed Here",
        ] {
            backup[APP_FONT] = serde_json::json!(font);
            assert!(validate_native(&backup).is_ok(), "{font}");
            backup.as_object_mut().unwrap().remove(APP_FONT);
            backup[LEGACY_MINI_PLAYER_FONT] = serde_json::json!(font);
            assert!(validate_native(&backup).is_ok(), "legacy {font}");
            assert_eq!(backup_font(&backup), Some(font));
            backup[APP_FONT] = serde_json::json!("system");
            assert_eq!(validate_native(&backup).is_ok(), font == "system");
            backup
                .as_object_mut()
                .unwrap()
                .remove(LEGACY_MINI_PLAYER_FONT);
        }
        for invalid in [
            serde_json::json!("not-a-font"),
            serde_json::json!("Helvetica Neue"),
            serde_json::json!("family:"),
            serde_json::json!("family: Helvetica"),
            serde_json::json!("family:Helvetica "),
            serde_json::json!("family:.Hidden"),
            serde_json::json!("family:/tmp/Test.otf"),
            serde_json::json!("family:Name\nSecond Line"),
            serde_json::json!("family:Name\u{2028}Second Line"),
            serde_json::json!("family:Name\u{0}"),
            serde_json::json!("family:system:serif"),
            serde_json::json!(format!("family:{}", "ก".repeat(256))),
            serde_json::json!(false),
            serde_json::Value::Null,
        ] {
            backup[APP_FONT] = invalid.clone();
            assert_eq!(
                validate_native(&backup),
                Err(format!("Invalid native setting: {APP_FONT}"))
            );
            backup.as_object_mut().unwrap().remove(APP_FONT);
            backup[LEGACY_MINI_PLAYER_FONT] = invalid;
            assert_eq!(
                validate_native(&backup),
                Err(format!("Invalid native setting: {LEGACY_MINI_PLAYER_FONT}"))
            );
            backup
                .as_object_mut()
                .unwrap()
                .remove(LEGACY_MINI_PLAYER_FONT);
        }
        assert!(validate_native(&backup).is_ok());
        assert_eq!(backup_font(&backup), None);
        backup[QUALITY] = serde_json::json!("not-a-quality");
        assert!(validate_native(&backup).is_err());
        backup.as_object_mut().unwrap().remove(QUALITY);
        assert!(validate_native(&backup).is_err());
    }
}
