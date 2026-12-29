//! `NSUserDefaults` helpers and native backup validation/restore.
use objc2_foundation::NSUserDefaults;

use super::{
    ACCENT, APP_FONT, APPEARANCE, CUSTOM_ACCENT, GENERAL, Kind, LEGACY_MINI_PLAYER_FONT, PLAYBACK,
    TOOLBAR_HIDDEN, app_font, backup_font, custom_accent, hex_color, parse_hex, setting,
    valid_app_font,
};
use crate::{AppDelegate, ui::ns};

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

pub(crate) fn set_flag(key: &str, on: bool) {
    NSUserDefaults::standardUserDefaults().setBool_forKey(on, &ns(key));
}

pub(crate) fn set_choice(key: &str, value: &str) {
    unsafe {
        NSUserDefaults::standardUserDefaults().setObject_forKey(Some(&*ns(value)), &ns(key));
    }
}

pub(crate) fn load_json<T: serde::de::DeserializeOwned>(
    key: &str,
) -> Result<Option<T>, serde_json::Error> {
    let Some(raw) = NSUserDefaults::standardUserDefaults().stringForKey(&ns(key)) else {
        return Ok(None);
    };
    serde_json::from_str(&raw.to_string()).map(Some)
}

pub(crate) fn save_json<T: serde::Serialize + ?Sized>(key: &str, value: &T) {
    let data = serde_json::to_string(value).expect("preferences serialize to JSON");
    unsafe {
        NSUserDefaults::standardUserDefaults().setObject_forKey(Some(&*ns(&data)), &ns(key));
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
