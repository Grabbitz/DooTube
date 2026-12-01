//! DooTube → Settings… (⌘,): every preference in one native window, saved in user defaults.
//! Menu toggles write the same keys, so both always agree.

use super::*;
use objc2_app_kit::{
    NSGridCellPlacement, NSGridRowAlignment, NSGridView, NSPopUpButton, NSTabViewController,
    NSTabViewControllerTabStyle, NSTabViewItem, NSUserInterfaceItemIdentification,
    NSViewController,
};
use objc2_foundation::NSUserDefaults;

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
const TOOLBAR_SPACING: &str = "ToolbarSpacing";
const TOOLBAR_HOME: &str = "ToolbarShowHome";
const TOOLBAR_NAVIGATION: &str = "ToolbarShowNavigation";
const TOOLBAR_VIDEO_ACTIONS: &str = "ToolbarShowVideoActions";
const TOOLBAR_QUEUE_COUNT: &str = "ToolbarShowQueueCount";
pub(crate) const REDUCE_MOTION: &str = "ReduceMotion";
pub(crate) const HIDE_SHORTS: &str = "HideShorts";
pub(crate) const FOCUS: &str = "FocusMode";
pub(crate) const SPONSORBLOCK: &str = "BetaSponsorBlock";
pub(crate) const LOOP: &str = "BetaLoop";
pub(crate) const CAPTURE: &str = "BetaCaptureFrame";
pub(crate) const GLOBAL_KEYS: &str = "BetaGlobalShortcuts";

pub(crate) enum Kind {
    Toggle(bool),
    /// Menu titles and stored values; the first is the default.
    Choice(&'static [(&'static str, &'static str)]),
}

pub(crate) struct Setting {
    pub key: &'static str,
    pub title: &'static str,
    pub detail: &'static str,
    pub kind: Kind,
}

const ACCENTS: [(&str, &str); 7] = [
    ("Ambient (from what's playing)", "ambient"),
    ("Teal", "teal"),
    ("Amber", "amber"),
    ("Violet", "violet"),
    ("Rose", "rose"),
    ("Ocean", "ocean"),
    ("Lime", "lime"),
];

/// A fixed accent color, or `None` for the ambient one.
pub(crate) fn accent_preset() -> Option<Rgb> {
    match choice(ACCENT) {
        "teal" => Some(cinema_bar::TEAL),
        "amber" => Some((0.961, 0.722, 0.294)),
        "violet" => Some((0.659, 0.533, 1.)),
        "rose" => Some((1., 0.42, 0.58)),
        "ocean" => Some((0.302, 0.62, 1.)),
        "lime" => Some((0.62, 0.902, 0.29)),
        _ => None,
    }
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
        detail: "Once a day DooTube asks GitHub for the latest release.",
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
];

const APPEARANCE: &[Setting] = &[
    Setting {
        key: ACCENT,
        title: "Accent color",
        detail: "Ambient takes the color of the video's thumbnail or the track's artwork.",
        kind: Kind::Choice(&ACCENTS),
    },
    Setting {
        key: TOOLBAR_SPACING,
        title: "Toolbar spacing",
        detail: "",
        kind: Kind::Choice(&[("Comfortable", "comfortable"), ("Compact", "compact")]),
    },
    Setting {
        key: TOOLBAR_HOME,
        title: "Show the Home logo",
        detail: "",
        kind: Kind::Toggle(true),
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
        title: "Hide Shorts shelves",
        detail: "In Home, Subscriptions, and search. The Shorts tab still opens them.",
        kind: Kind::Toggle(true),
    },
    Setting {
        key: FOCUS,
        title: "Focus Mode",
        detail: "Watch pages without comments, suggested videos, or end-screen cards (⇧⌘F).",
        kind: Kind::Toggle(false),
    },
];

const BETA: &[Setting] = &[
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
        detail: "Controls → Beta: mark a start (⌥⌘[) and an end (⌥⌘]) to repeat that part; \
                 ⌥⌘\\ clears it.",
        kind: Kind::Toggle(false),
    },
    Setting {
        key: CAPTURE,
        title: "Capture frame",
        detail: "Controls → Beta → Capture Frame (⌥⌘C) saves the video's current picture to \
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
];

/// The panes: title, SF Symbol, settings, and an optional note above them.
const PANES: [(&str, &str, &[Setting], &str); 4] = [
    ("General", "gearshape", GENERAL, ""),
    ("Playback", "play.rectangle", PLAYBACK, ""),
    ("Appearance", "paintpalette", APPEARANCE, ""),
    (
        "Beta",
        "flask",
        BETA,
        "Experimental. These may change, or stop working when YouTube changes its pages.",
    ),
];

fn setting(key: &str) -> Option<&'static Setting> {
    PANES
        .iter()
        .flat_map(|(_, _, settings, _)| settings.iter())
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

pub(crate) fn set_flag(key: &str, on: bool) {
    NSUserDefaults::standardUserDefaults().setBool_forKey(on, &ns(key));
}

pub(crate) fn set_choice(key: &str, value: &str) {
    unsafe {
        NSUserDefaults::standardUserDefaults().setObject_forKey(Some(&*ns(value)), &ns(key));
    }
}

fn secondary(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let field = NSTextField::wrappingLabelWithString(&ns(text), mtm);
    field.setFont(Some(&NSFont::systemFontOfSize(11.)));
    field.setTextColor(Some(&NSColor::secondaryLabelColor()));
    field.setPreferredMaxLayoutWidth(380.);
    field
}

impl AppDelegate {
    pub(crate) fn show_settings(&self) {
        let app = NSApplication::sharedApplication(self.mtm());
        if let Some(window) = self.ivars().settings_window.borrow().as_ref() {
            self.refresh_settings();
            window.makeKeyAndOrderFront(None);
            app.activate();
            return;
        }
        let mtm = self.mtm();
        let tabs = NSTabViewController::new(mtm);
        tabs.setTabStyle(NSTabViewControllerTabStyle::Toolbar);
        for (title, symbol, settings, note) in PANES {
            let controller = NSViewController::new(mtm);
            let view = self.settings_pane(settings, note);
            controller.setView(&view);
            controller.setTitle(Some(&ns(title)));
            controller.setPreferredContentSize(view.fittingSize());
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
    fn settings_pane(&self, settings: &[Setting], note: &str) -> Retained<NSView> {
        let mtm = self.mtm();
        let target: &AnyObject = self.as_ref();
        let mut rows = Vec::new();
        for setting in settings {
            let (label, control): (Retained<NSView>, Retained<NSControl>) = match setting.kind {
                Kind::Toggle(_) => {
                    let checkbox = unsafe {
                        NSButton::checkboxWithTitle_target_action(
                            &ns(setting.title),
                            Some(target),
                            Some(sel!(settingChanged:)),
                            mtm,
                        )
                    };
                    (NSView::new(mtm), checkbox.into_super())
                }
                Kind::Choice(options) => {
                    let popup = NSPopUpButton::new(mtm);
                    for (title, _) in options {
                        popup.addItemWithTitle(&ns(title));
                    }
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
            };
            control.setIdentifier(Some(&ns(setting.key)));
            self.ivars()
                .settings_controls
                .borrow_mut()
                .push((setting.key, control.clone()));
            let cell = NSStackView::new(mtm);
            cell.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
            cell.setAlignment(objc2_app_kit::NSLayoutAttribute::Leading);
            cell.setSpacing(3.);
            cell.addArrangedSubview(&control);
            if !setting.detail.is_empty() {
                let detail = secondary(mtm, setting.detail);
                // Lines up under the checkbox's title rather than its box.
                let indent = if matches!(setting.kind, Kind::Toggle(_)) {
                    20.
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
            rows.push(NSArray::from_retained_slice(&[label, cell.into_super()]));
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
        if !note.is_empty() {
            let banner = NSStackView::new(mtm);
            banner.setSpacing(8.);
            let flask = NSImageView::new(mtm);
            flask.setImage(ui::symbol("flask.fill", "Beta").as_deref());
            flask.setContentTintColor(Some(&cinema_bar::warm_color()));
            banner.addArrangedSubview(&flask);
            banner.addArrangedSubview(&secondary(mtm, note));
            view.addArrangedSubview(&banner);
        }
        view.addArrangedSubview(&grid);
        ui::activate(&[view
            .widthAnchor()
            .constraintGreaterThanOrEqualToConstant(560.)]);
        view.into_super()
    }

    /// Shows every control's current value (menus may have changed some).
    pub(crate) fn refresh_settings(&self) {
        for (key, control) in self.ivars().settings_controls.borrow().iter() {
            if let Some(popup) = control.downcast_ref::<NSPopUpButton>() {
                if let Some(Kind::Choice(options)) = setting(key).map(|setting| &setting.kind) {
                    let value = choice(key);
                    let index = options.iter().position(|(_, v)| *v == value).unwrap_or(0);
                    popup.selectItemAtIndex(index as NSInteger);
                }
            } else if let Some(checkbox) = control.downcast_ref::<NSButton>() {
                checkbox.setState(if flag(key) {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                });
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
        if let Some(popup) = control.downcast_ref::<NSPopUpButton>() {
            if let Kind::Choice(options) = setting.kind
                && let Some((_, value)) = usize::try_from(popup.indexOfSelectedItem())
                    .ok()
                    .and_then(|index| options.get(index))
            {
                set_choice(setting.key, value);
            }
        } else if let Some(checkbox) = control.downcast_ref::<NSButton>() {
            set_flag(setting.key, checkbox.state() == NSControlStateValueOn);
        }
        self.apply_setting(setting.key);
    }

    /// Makes a changed setting take effect now.
    pub(crate) fn apply_setting(&self, key: &str) {
        match key {
            RESUME | QUALITY | FOCUS | HIDE_SHORTS | SPONSORBLOCK | LOOP => self.apply_page_prefs(),
            MUSIC_MENU_BAR => self.update_music_status_item(),
            DOCK_BADGE => self.reload_sidebar(),
            ACCENT => self.update_accent(),
            TOOLBAR_SPACING
            | TOOLBAR_HOME
            | TOOLBAR_NAVIGATION
            | TOOLBAR_VIDEO_ACTIONS
            | TOOLBAR_QUEUE_COUNT => self.apply_toolbar_appearance(),
            REDUCE_MOTION => self.apply_reduced_motion(),
            GLOBAL_KEYS => self.update_global_shortcuts(),
            AUTO_NEXT if !flag(AUTO_NEXT) => self.cancel_auto_next(),
            _ => {}
        }
    }

    pub(crate) fn apply_toolbar_appearance(&self) {
        if let Some(bar) = self.ivars().bar.get() {
            bar.set_compact(choice(TOOLBAR_SPACING) == "compact");
            bar.set_visible_controls(
                flag(TOOLBAR_HOME),
                flag(TOOLBAR_NAVIGATION),
                flag(TOOLBAR_VIDEO_ACTIONS),
                flag(TOOLBAR_QUEUE_COUNT),
            );
        }
    }

    pub(crate) fn apply_reduced_motion(&self) {
        let system = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
        motion::set_reduced(flag(REDUCE_MOTION) || system);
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
