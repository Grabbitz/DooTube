//! Accent color presets, hex parsing, and contrast lifting.
use objc2_foundation::NSUserDefaults;

use super::{ACCENT, CUSTOM_ACCENT, choice};
use crate::{Rgb, cinema_bar, ui::ns};

pub(super) const ACCENTS: &[(&str, &str)] = &[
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

pub(super) const PRESET_SWATCHES: &[(&str, &str, Rgb)] = &[
    ("cyan", "Crystal Cyan", cinema_bar::BRAND_CYAN),
    ("cobalt", "Cobalt", (0.184, 0.420, 1.0)),
    ("teal", "Teal", cinema_bar::TEAL),
    ("amber", "Amber", (0.961, 0.722, 0.294)),
    ("violet", "Violet", (0.659, 0.533, 1.)),
    ("rose", "Rose", (1., 0.42, 0.58)),
    ("ocean", "Ocean", (0.302, 0.62, 1.)),
    ("lime", "Lime", (0.62, 0.902, 0.29)),
];

pub(super) fn parse_hex(text: &str) -> Option<Rgb> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let channel = |shift: u32| ((value >> shift) & 255) as f64 / 255.;
    Some((channel(16), channel(8), channel(0)))
}

pub(super) fn hex_color(rgb: Rgb) -> String {
    let [r, g, b] = [rgb.0, rgb.1, rgb.2].map(|c| (c * 255.).round() as u8);
    format!("#{r:02X}{g:02X}{b:02X}")
}

pub(super) fn custom_accent() -> Rgb {
    NSUserDefaults::standardUserDefaults()
        .stringForKey(&ns(CUSTOM_ACCENT))
        .and_then(|s| parse_hex(&s.to_string()))
        .unwrap_or(cinema_bar::BRAND_CYAN)
}

/// Keep the original swatch and HEX value, but lift dark inks on the dark chrome.
pub(super) fn readable_accent(rgb: Rgb) -> Rgb {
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
