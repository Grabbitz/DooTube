//! DooTube → Settings… (⌘,): every preference in one native window, saved in user defaults.
//! Menu toggles write the same keys, so both always agree.

mod color;
mod fonts;
mod store;
mod window;

pub(crate) use color::accent_preset;
pub(crate) use fonts::{app_font, font_family, web_font};
pub(crate) use store::{
    backup_native, choice, flag, load_json, save_json, set_choice, set_flag, validate_native,
};
pub(crate) use window::SettingsUiState;

use color::{ACCENTS, custom_accent, hex_color, parse_hex};
use fonts::{backup_font, valid_app_font};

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
pub(super) const CUSTOM_ACCENT: &str = "CustomAccent";
pub(super) const APP_FONT: &str = "AppFont";
pub(super) const LEGACY_MINI_PLAYER_FONT: &str = "MiniPlayerFont";
pub(crate) const TOOLBAR_HIDDEN: &str = "ToolbarHidden";
pub(super) const TOOLBAR_SPACING: &str = "ToolbarSpacing";
pub(super) const TOOLBAR_NAVIGATION: &str = "ToolbarShowNavigation";
pub(super) const TOOLBAR_VIDEO_ACTIONS: &str = "ToolbarShowVideoActions";
pub(super) const TOOLBAR_TOOLS: &str = "ToolbarShowTools";
pub(super) const TOOLBAR_QUEUE_COUNT: &str = "ToolbarShowQueueCount";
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

pub(super) const GENERAL: &[Setting] = &[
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

pub(super) const PLAYBACK: &[Setting] = &[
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
        kind: Kind::Choice(&crate::web::QUALITIES),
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

pub(super) const APPEARANCE: &[Setting] = &[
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

pub(super) const FEED: &[Setting] = &[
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

pub(super) const TOOLS: &[Setting] = &[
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

pub(super) const CONNECTIONS: &[Setting] = &[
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
pub(super) const PANES: [(&str, &str, &[Setting]); 6] = [
    ("General", "gearshape", GENERAL),
    ("Playback", "play.rectangle", PLAYBACK),
    ("Appearance", "paintpalette", APPEARANCE),
    ("Feed", "rectangle.stack", FEED),
    ("Tools", "wrench.and.screwdriver", TOOLS),
    ("Connections", "network", CONNECTIONS),
];

pub(super) fn setting(key: &str) -> Option<&'static Setting> {
    PANES
        .iter()
        .flat_map(|(_, _, settings)| settings.iter())
        .find(|setting| setting.key == key)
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
        assert_eq!(color::readable_accent(light), light);
        let (r, g, b) = color::readable_accent((0., 0., 0.));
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
