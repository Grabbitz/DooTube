//! Native Settings window construction, typed control state, and live application.
use objc2_app_kit::{
    NSAccessibility, NSColorSpace, NSColorWell, NSColorWellStyle, NSGridCellPlacement,
    NSGridRowAlignment, NSGridView, NSPopUpButton, NSScrollView, NSSecureTextField,
    NSTabViewController, NSTabViewControllerTabStyle, NSTabViewItem,
    NSUserInterfaceItemIdentification, NSViewController,
};
use objc2_foundation::NSUserDefaults;

use super::{
    ACCENT, APP_FONT, AUDIO_ONLY, AUTO_NEXT, CHECK_UPDATES, CUSTOM_ACCENT, DOCK_BADGE,
    EXTRA_LYRICS, FOCUS, GLOBAL_KEYS, HIDE_SHORTS, Kind, LAST_SECTION, LOOP, MUSIC_MENU_BAR, PANES,
    QUALITY, REDUCE_MOTION, RESUME, SPONSORBLOCK, START_SECTION, Setting, TOOLBAR_HIDDEN,
    TOOLBAR_NAVIGATION, TOOLBAR_QUEUE_COUNT, TOOLBAR_SPACING, TOOLBAR_TOOLS, TOOLBAR_VIDEO_ACTIONS,
    app_font, choice,
    color::{PRESET_SWATCHES, custom_accent, hex_color, parse_hex},
    flag,
    fonts::{font_item_value, load_font_families, sync_font_picker},
    set_choice, set_flag, setting,
};
use crate::*;

pub(crate) enum SettingControl {
    Toggle {
        key: &'static str,
        switch: Retained<ui::ToggleSwitch>,
    },
    ColorWell(Retained<NSColorWell>),
    HexField(Retained<NSTextField>),
    Swatch {
        id: &'static str,
        button: Retained<NSButton>,
    },
    TextField {
        key: &'static str,
        secret: bool,
        field: Retained<NSTextField>,
    },
    FontPopup(Retained<NSPopUpButton>),
    ChoicePopup {
        key: &'static str,
        options: &'static [(&'static str, &'static str)],
        popup: Retained<NSPopUpButton>,
    },
}

#[derive(Default)]
pub(crate) struct SettingsUiState {
    pub window: RefCell<Option<Retained<NSWindow>>>,
    pub controls: RefCell<Vec<SettingControl>>,
    pub appearance_preview: OnceCell<AppearancePreview>,
    pub hex_hint: OnceCell<Retained<NSTextField>>,
    pub hex_invalid: Cell<bool>,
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

impl AppDelegate {
    pub(super) fn set_custom_accent(&self, hex: &str) {
        self.hex_feedback(false);
        set_choice(CUSTOM_ACCENT, hex);
        // The native picker can change the color while the HEX field still owns the editor.
        // Only an explicit color change should replace an in-progress edit.
        for control in self.ivars().settings_ui.controls.borrow().iter() {
            if let SettingControl::HexField(field) = control {
                field.setStringValue(&ns(hex));
                break;
            }
        }
    }

    pub(super) fn reload_font_picker(&self) {
        for control in self.ivars().settings_ui.controls.borrow().iter() {
            if let SettingControl::FontPopup(popup) = control {
                load_font_families(popup, self.mtm());
                break;
            }
        }
    }

    pub(crate) fn sync_settings_toggle_accents(&self) {
        for control in self.ivars().settings_ui.controls.borrow().iter() {
            if let SettingControl::Toggle { switch, .. } = control {
                ui::sync_toggle_accent(switch);
            }
        }
    }

    fn fit_settings_font(&self) {
        let Some(tabs) = self
            .ivars()
            .settings_ui
            .window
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
        if let Some(window) = self.ivars().settings_ui.window.borrow().as_ref() {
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
        *self.ivars().settings_ui.window.borrow_mut() = Some(window.clone());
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
            let (label, control): (Retained<NSView>, Retained<NSControl>) =
                match setting.kind {
                    Kind::Toggle(_) => {
                        let switch = ui::ToggleSwitch::new(
                            mtm,
                            setting.title,
                            flag(setting.key),
                            Some(target),
                            Some(sel!(settingChanged:)),
                        );
                        self.ivars().settings_ui.controls.borrow_mut().push(
                            SettingControl::Toggle {
                                key: setting.key,
                                switch: switch.clone(),
                            },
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
                        self.ivars()
                            .settings_ui
                            .controls
                            .borrow_mut()
                            .push(SettingControl::ColorWell(well.clone()));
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
                        self.ivars().settings_ui.controls.borrow_mut().push(
                            SettingControl::TextField {
                                key: setting.key,
                                secret: secure,
                                field: field.clone(),
                            },
                        );
                        let label =
                            NSTextField::labelWithString(&ns(&format!("{}:", setting.title)), mtm);
                        (label.into_super().into_super(), field.into_super())
                    }
                    Kind::Choice(options) => {
                        let popup = NSPopUpButton::new(mtm);
                        for (title, _) in options {
                            popup.addItemWithTitle(&ns(title));
                        }
                        typography::popup(&popup);
                        unsafe {
                            popup.setTarget(Some(target));
                            popup.setAction(Some(sel!(settingChanged:)));
                        }
                        self.ivars().settings_ui.controls.borrow_mut().push(
                            SettingControl::ChoicePopup {
                                key: setting.key,
                                options,
                                popup: popup.clone(),
                            },
                        );
                        let label =
                            NSTextField::labelWithString(&ns(&format!("{}:", setting.title)), mtm);
                        (
                            label.into_super().into_super(),
                            popup.into_super().into_super(),
                        )
                    }
                    Kind::Font => {
                        let popup = NSPopUpButton::new(mtm);
                        popup.setAccessibilityLabel(Some(&ns(setting.title)));
                        popup.setLineBreakMode(objc2_app_kit::NSLineBreakMode::ByTruncatingTail);
                        ui::activate(&[popup.widthAnchor().constraintEqualToConstant(224.)]);
                        load_font_families(&popup, mtm);
                        typography::popup(&popup);
                        unsafe {
                            popup.setTarget(Some(target));
                            popup.setAction(Some(sel!(settingChanged:)));
                        }
                        self.ivars()
                            .settings_ui
                            .controls
                            .borrow_mut()
                            .push(SettingControl::FontPopup(popup.clone()));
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
                self.ivars().settings_ui.hex_hint.set(hint).ok();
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
                        .settings_ui
                        .controls
                        .borrow_mut()
                        .push(SettingControl::Swatch { id, button: btn });
                }
                cell.addArrangedSubview(&swatches);
                self.ivars()
                    .settings_ui
                    .controls
                    .borrow_mut()
                    .push(SettingControl::HexField(field));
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
            self.ivars()
                .settings_ui
                .appearance_preview
                .set(preview)
                .ok();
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
        for control in self.ivars().settings_ui.controls.borrow().iter() {
            match control {
                SettingControl::Swatch { id, button } => {
                    let selected = *id == active_accent;
                    let border = if selected {
                        NSColor::whiteColor()
                    } else {
                        NSColor::clearColor()
                    };
                    motion::border_transition(button, &border, 0.2);
                    if let Some(layer) = button.layer() {
                        layer.setBorderColor(Some(&border.CGColor()));
                        layer.setShadowOpacity(if selected { 0.7 } else { 0. });
                    }
                }
                SettingControl::ColorWell(well) => {
                    let color = motion::color(custom_accent(), 1.);
                    if well.color() != color {
                        well.setColor(&color);
                    }
                }
                SettingControl::HexField(field) => {
                    if field.currentEditor().is_none()
                        && !self.ivars().settings_ui.hex_invalid.get()
                    {
                        field.setStringValue(&ns(&hex_color(custom_accent())));
                    }
                }
                SettingControl::TextField { key, secret, field } => {
                    if field.currentEditor().is_none() {
                        field.setStringValue(&ns(&power_prefs::field_value(key)));
                    }
                    if *secret {
                        field.setPlaceholderString(Some(&ns(if power_prefs::has_secret(key) {
                            "Saved in Keychain — enter a replacement"
                        } else {
                            "Not set — enter a value"
                        })));
                    }
                }
                SettingControl::FontPopup(popup) => sync_font_picker(popup, &app_font()),
                SettingControl::ChoicePopup {
                    key,
                    options,
                    popup,
                } => {
                    let value = choice(key);
                    let index = options.iter().position(|(_, v)| *v == value).unwrap_or(0);
                    popup.selectItemAtIndex(index as NSInteger);
                }
                SettingControl::Toggle { key, switch } => {
                    let state = if flag(key) {
                        NSControlStateValueOn
                    } else {
                        NSControlStateValueOff
                    };
                    if switch.state() != state {
                        switch.setState(state);
                    }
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
        set_choice(ACCENT, swatch_id);
        self.apply_setting(ACCENT);
        self.refresh_settings();
    }

    fn hex_feedback(&self, invalid: bool) {
        if self.ivars().settings_ui.hex_invalid.replace(invalid) == invalid {
            return;
        }
        let Some(hint) = self.ivars().settings_ui.hex_hint.get() else {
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
        for control in self.ivars().settings_ui.controls.borrow().iter() {
            if let SettingControl::HexField(field) = control {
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
                if let Some(window) = self.ivars().settings_ui.window.borrow().as_ref() {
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
        if let Some(preview) = self.ivars().settings_ui.appearance_preview.get() {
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
            for control in self.ivars().settings_ui.controls.borrow().iter() {
                if let SettingControl::Toggle { switch, .. } = control {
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
