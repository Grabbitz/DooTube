//! App font selection, validation, and popup synchronization.
use objc2::MainThreadOnly;
use objc2_app_kit::{NSAccessibility, NSFontManager, NSMenuItem, NSPopUpButton};
use objc2_foundation::{MainThreadMarker, NSInteger, NSString, NSUserDefaults, ns_string};
use std::borrow::Cow;

use super::{APP_FONT, LEGACY_MINI_PLAYER_FONT};
use crate::{typography, ui::ns};

const FONT_PRESETS: &[(&str, &str)] = &[
    ("System", "system"),
    ("Rounded", "rounded"),
    ("Serif", "serif"),
    ("Sukhumvit Set (Thai)", "sukhumvit"),
];
const FONT_FAMILY_PREFIX: &str = "family:";
const MISSING_FONT_ITEM_TAG: NSInteger = 1;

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
pub(crate) fn font_family(value: &str) -> Option<&str> {
    value
        .strip_prefix(FONT_FAMILY_PREFIX)
        .filter(|name| valid_font_family(name))
}

pub(super) fn valid_app_font(value: &str) -> bool {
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

pub(super) fn backup_font(value: &serde_json::Value) -> Option<&str> {
    value
        .get(APP_FONT)
        .or_else(|| value.get(LEGACY_MINI_PLAYER_FONT))?
        .as_str()
}

fn add_font_item(
    popup: &NSPopUpButton,
    title: &NSString,
    value: &str,
) -> objc2::rc::Retained<NSMenuItem> {
    // Let the popup configure its native item action, without replacing any item
    // whose title is also the name of a font family.
    popup.addItemWithTitle(ns_string!(":"));
    let item = popup.lastItem().expect("the popup just added an item");
    item.setTitle(title);
    unsafe { item.setRepresentedObject(Some(&ns(value))) };
    item
}

pub(super) fn load_font_families(popup: &NSPopUpButton, mtm: MainThreadMarker) {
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

pub(super) fn font_item_value(item: &NSMenuItem) -> Option<objc2::rc::Retained<NSString>> {
    item.representedObject()?.downcast::<NSString>().ok()
}

pub(super) fn sync_font_picker(popup: &NSPopUpButton, value: &str) {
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
