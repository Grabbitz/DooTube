//! App-owned text keeps its native size and weight. Track controls weakly so a font
//! change can update existing views without rebuilding them or touching WebKit.
use std::{cell::RefCell, collections::HashMap};

use objc2::{
    AllocAnyThread, MainThreadOnly,
    rc::{Retained, Weak},
    runtime::AnyObject,
};
use objc2_app_kit::{
    NSControl, NSFont, NSFontAttributeName, NSFontDescriptorSystemDesignRounded,
    NSFontDescriptorSystemDesignSerif, NSFontManager, NSFontTraitMask, NSFontWeightMedium,
    NSFontWeightSemibold, NSMenu, NSMenuItem, NSPopUpButton,
};
use objc2_foundation::{
    MainThreadMarker, NSAttributedString, NSComparisonResult, NSDictionary, NSString,
};

use crate::{settings, ui::ns};

#[derive(Default, PartialEq, Eq)]
enum Selection {
    #[default]
    System,
    Rounded,
    Serif,
    Family(Retained<NSString>),
}

impl Selection {
    fn resolve(mtm: MainThreadMarker) -> Self {
        let value = settings::app_font();
        let family = match value.as_ref() {
            "system" => return Self::System,
            "rounded" => return Self::Rounded,
            "serif" => return Self::Serif,
            "sukhumvit" => "Sukhumvit Set",
            value => match settings::font_family(value) {
                Some(name) => name,
                None => return Self::System,
            },
        };
        let name = ns(family);
        // Only resolve installed families; importing a portable name never asks macOS to
        // download a font. Use the installed spelling for both AppKit and CSS.
        NSFontManager::sharedFontManager(mtm)
            .availableFontFamilies()
            .iter()
            .find(|family| family.caseInsensitiveCompare(&name) == NSComparisonResult::Same)
            .map_or(Self::System, Self::Family)
    }

    fn resolve_font(&self, role: Role, mtm: MainThreadMarker) -> Retained<NSFont> {
        let size = f64::from_bits(role.size);
        let style = role.style;
        if let Self::Family(family) = self {
            let manager = NSFontManager::sharedFontManager(mtm);
            let weight = match style {
                Style::Regular | Style::Menu => 5,
                Style::Medium | Style::NumericMedium => 6,
                Style::Semibold | Style::NumericSemibold => 8,
                Style::Bold => 9,
            };
            let in_family = |weight| {
                manager
                    .fontWithFamily_traits_weight_size(
                        family,
                        NSFontTraitMask::empty(),
                        weight,
                        size,
                    )
                    .filter(|font| font.familyName().as_deref() == Some(&**family))
            };
            if let Some(font) =
                in_family(weight).or_else(|| (weight != 5).then(|| in_family(5)).flatten())
            {
                return font;
            }
        }
        let system = match style {
            Style::Regular => NSFont::systemFontOfSize(size),
            Style::Medium => NSFont::systemFontOfSize_weight(size, unsafe { NSFontWeightMedium }),
            Style::Semibold => {
                NSFont::systemFontOfSize_weight(size, unsafe { NSFontWeightSemibold })
            }
            Style::Bold => NSFont::boldSystemFontOfSize(size),
            Style::NumericMedium => {
                NSFont::monospacedDigitSystemFontOfSize_weight(size, unsafe { NSFontWeightMedium })
            }
            Style::NumericSemibold => {
                NSFont::monospacedDigitSystemFontOfSize_weight(size, unsafe {
                    NSFontWeightSemibold
                })
            }
            Style::Menu => NSFont::menuFontOfSize(size),
        };
        let design = match self {
            Self::Rounded => unsafe { NSFontDescriptorSystemDesignRounded },
            Self::Serif => unsafe { NSFontDescriptorSystemDesignSerif },
            _ => return system,
        };
        // AppKit's normal glyph cascade supplies missing scripts (including Thai).
        system
            .fontDescriptor()
            .fontDescriptorWithDesign(design)
            .and_then(|descriptor| NSFont::fontWithDescriptor_size(&descriptor, system.pointSize()))
            .unwrap_or(system)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Style {
    Regular,
    Medium,
    Semibold,
    Bold,
    NumericMedium,
    NumericSemibold,
    Menu,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Role {
    size: u64,
    style: Style,
}

impl Role {
    fn new(size: f64, style: Style) -> Self {
        Self {
            size: size.to_bits(),
            style,
        }
    }
}

enum ControlStyle {
    Role(Role),
    Native(Option<Retained<NSFont>>),
}

#[derive(Default)]
struct Typography {
    selection: Selection,
    fonts: HashMap<Role, Retained<NSFont>>,
    controls: HashMap<*const NSControl, (Weak<NSControl>, ControlStyle)>,
    menus: Vec<Weak<NSMenu>>,
}

impl Typography {
    fn font(&mut self, role: Role, mtm: MainThreadMarker) -> Retained<NSFont> {
        self.fonts
            .entry(role)
            .or_insert_with(|| self.selection.resolve_font(role, mtm))
            .clone()
    }

    fn control_font(
        &mut self,
        style: &ControlStyle,
        mtm: MainThreadMarker,
    ) -> Option<Retained<NSFont>> {
        match style {
            ControlStyle::Role(role) => Some(self.font(*role, mtm)),
            ControlStyle::Native(original) if self.selection == Selection::System => {
                original.clone()
            }
            ControlStyle::Native(original) => {
                let size = original
                    .as_ref()
                    .map_or_else(NSFont::systemFontSize, |font| font.pointSize());
                Some(self.font(Role::new(size, Style::Regular), mtm))
            }
        }
    }

    fn menu_font(&mut self, mtm: MainThreadMarker) -> Option<Retained<NSFont>> {
        if self.selection == Selection::System {
            return None;
        }
        let size = NSFont::menuFontOfSize(0.).pointSize();
        Some(self.font(Role::new(size, Style::Menu), mtm))
    }

    fn prune_controls(&mut self) {
        if self.controls.len() == self.controls.capacity() {
            self.controls
                .retain(|_, (control, _)| control.load().is_some());
        }
    }
}

thread_local! {
    static TYPOGRAPHY: RefCell<Option<Typography>> = const { RefCell::new(None) };
}

fn with_typography<T>(mtm: MainThreadMarker, f: impl FnOnce(&mut Typography) -> T) -> T {
    TYPOGRAPHY.with_borrow_mut(|slot| {
        f(slot.get_or_insert_with(|| Typography {
            selection: Selection::resolve(mtm),
            ..Typography::default()
        }))
    })
}

fn apply(control: &NSControl, font: Option<&NSFont>) {
    control.setFont(font);
    // Update a live field editor in place; keep first responder, selection, and text intact.
    if let Some(editor) = control.currentEditor() {
        editor.setFont(font);
    }
}

pub(super) fn set(control: &NSControl, size: f64, style: Style) {
    let mtm = control.mtm();
    let role = Role::new(size, style);
    let font = with_typography(mtm, |state| {
        let key = std::ptr::from_ref(control);
        if let Some((weak, old)) = state.controls.get_mut(&key)
            && weak.load().is_some()
        {
            if matches!(old, ControlStyle::Role(previous) if *previous == role) {
                return None;
            }
            *old = ControlStyle::Role(role);
        } else {
            state.prune_controls();
            state
                .controls
                .insert(key, (Weak::new(control), ControlStyle::Role(role)));
        }
        Some(state.font(role, mtm))
    });
    if let Some(font) = font {
        apply(control, Some(&font));
    }
}

pub(super) fn regular(control: &NSControl, size: f64) {
    set(control, size, Style::Regular);
}

/// Use the control's original AppKit font size and restore it exactly under System.
pub(super) fn native(control: &NSControl) {
    let mtm = control.mtm();
    let font = with_typography(mtm, |state| {
        state.prune_controls();
        let style = ControlStyle::Native(control.font());
        let font = if state.selection == Selection::System {
            None
        } else {
            state.control_font(&style, mtm)
        };
        state
            .controls
            .insert(std::ptr::from_ref(control), (Weak::new(control), style));
        font
    });
    if let Some(font) = font {
        apply(control, Some(&font));
    }
}

pub(super) fn popup(popup: &NSPopUpButton) {
    native(popup);
    if let Some(items) = popup.menu() {
        menu(&items);
    }
}

pub(super) fn menu(menu: &NSMenu) {
    let mtm = menu.mtm();
    let font = with_typography(mtm, |state| {
        if state.menus.len() == state.menus.capacity() {
            state.menus.retain(|menu| menu.load().is_some());
        }
        state.menus.push(Weak::new(menu));
        state.menu_font(mtm)
    });
    if let Some(font) = font {
        // NSMenu's `font` is nullable-resettable; setting a font does not alter its items.
        unsafe { menu.setFont(Some(&font)) };
    }
}

/// Style just our item in a menu owned by WebKit, rather than altering WebKit's items.
pub(super) fn mixed_menu_item(item: &NSMenuItem) {
    if let Some(font) = with_typography(item.mtm(), |state| state.menu_font(item.mtm())) {
        let attrs =
            NSDictionary::from_slices(&[unsafe { NSFontAttributeName }], &[&font as &AnyObject]);
        let title = unsafe {
            NSAttributedString::initWithString_attributes(
                NSAttributedString::alloc(),
                &item.title(),
                Some(&attrs),
            )
        };
        item.setAttributedTitle(Some(&title));
    }
}

/// Refresh availability and apply a changed selection only to live app-owned objects.
pub(super) fn refresh(mtm: MainThreadMarker) -> bool {
    let selection = Selection::resolve(mtm);
    let changed = TYPOGRAPHY.with_borrow_mut(|slot| {
        let state = slot.get_or_insert_with(Typography::default);
        if state.selection == selection {
            return None;
        }
        state.selection = selection;
        state.fonts.clear();
        // Collect the controls first so AppKit can perform layout and field-editor work
        // outside the RefCell borrow, even if it calls into DooTube during the update.
        let mut controls = std::mem::take(&mut state.controls);
        let mut updates = Vec::with_capacity(controls.len());
        controls.retain(|_, (weak, style)| {
            if let Some(control) = weak.load() {
                updates.push((control, state.control_font(style, mtm)));
                true
            } else {
                false
            }
        });
        state.controls = controls;
        let mut menus = Vec::with_capacity(state.menus.len());
        state.menus.retain(|weak| {
            if let Some(menu) = weak.load() {
                menus.push(menu);
                true
            } else {
                false
            }
        });
        Some((updates, menus, state.menu_font(mtm)))
    });
    let Some((controls, menus, menu_font)) = changed else {
        return false;
    };
    for (control, font) in controls {
        apply(&control, font.as_deref());
    }
    for menu in menus {
        // Nil resets NSMenu to its system font.
        unsafe { menu.setFont(menu_font.as_deref()) };
    }
    true
}

pub(super) fn web_font(mtm: MainThreadMarker) -> Option<String> {
    with_typography(mtm, |state| match &state.selection {
        Selection::System => None,
        Selection::Rounded => Some("rounded".to_owned()),
        Selection::Serif => Some("serif".to_owned()),
        Selection::Family(name) => Some(format!("family:{name}")),
    })
}
