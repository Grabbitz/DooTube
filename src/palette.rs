//! ⌘K: one box for commands, Music Pins, bookmarks, and saved videos and lists.

use super::*;
use objc2_app_kit::{NSAnimatablePropertyContainer, NSFontWeightMedium, NSStackViewGravity};

const MAX_ROWS: usize = 9;
const ROW_HEIGHT: f64 = 40.;

enum Action {
    /// A main-menu item, run through its menu so validation and tags apply as when clicked.
    Command(Retained<NSMenuItem>),
    Open(String),
    List(String),
    Lyrics(String),
}

struct Entry {
    title: String,
    detail: String,
    symbol: &'static str,
    action: Action,
}

pub(crate) struct Palette {
    scrim: Retained<NSBox>,
    card: Retained<NSBox>,
    pub field: Retained<NSTextField>,
    stack: Retained<NSStackView>,
    rows: RefCell<Vec<Retained<NSBox>>>,
    /// Every entry, and the indices of the ones shown, best match first.
    entries: RefCell<Vec<Entry>>,
    shown: RefCell<Vec<usize>>,
    selected: Cell<usize>,
    open: Cell<bool>,
}

/// A menu item's shortcut as macOS shows it, such as ⌃⌘S.
fn shortcut(item: &NSMenuItem) -> String {
    let key = item.keyEquivalent().to_string();
    if key.is_empty() {
        return String::new();
    }
    let mods = item.keyEquivalentModifierMask();
    let shifted = key.chars().any(char::is_uppercase);
    let mut text = String::new();
    for (flag, glyph) in [
        (NSEventModifierFlags::Control, "⌃"),
        (NSEventModifierFlags::Option, "⌥"),
        (NSEventModifierFlags::Shift, "⇧"),
        (NSEventModifierFlags::Command, "⌘"),
    ] {
        if mods.contains(flag) || (glyph == "⇧" && shifted) {
            text.push_str(glyph);
        }
    }
    text.push_str(&match key.as_str() {
        "\u{F700}" => "↑".to_owned(),
        "\u{F701}" => "↓".to_owned(),
        "\u{F702}" => "←".to_owned(),
        "\u{F703}" => "→".to_owned(),
        "\u{8}" => "⌫".to_owned(),
        key => key.to_uppercase(),
    });
    text
}

/// Every enabled command under `menu`, titled with its menu path.
fn collect_commands(menu: &NSMenu, path: &str, out: &mut Vec<Entry>) {
    // Runs validation, so disabled commands (and checkmarks) are current.
    menu.update();
    for item in menu.itemArray().iter() {
        if item.isSeparatorItem() || item.isHidden() {
            continue;
        }
        let title = item.title().to_string();
        let full = if path.is_empty() {
            title.clone()
        } else {
            format!("{path} › {title}")
        };
        if let Some(submenu) = item.submenu() {
            match (path.is_empty(), title.as_str()) {
                // Text editing and window commands would act on the palette itself.
                (true, "Edit" | "Window") => {}
                // The app menu's title is the app's name; its commands read better without it.
                (true, "DooTube") => collect_commands(&submenu, "", out),
                _ => collect_commands(&submenu, &full, out),
            }
            continue;
        }
        let action = item.action();
        if action.is_none()
            || !item.isEnabled()
            || action == Some(sel!(showCommandPalette:))
            || action == Some(sel!(terminate:))
        {
            continue;
        }
        let checked = item.state() == NSControlStateValueOn;
        out.push(Entry {
            title: full,
            detail: shortcut(&item),
            symbol: if checked {
                "checkmark.circle.fill"
            } else {
                "command"
            },
            action: Action::Command(item.clone()),
        });
    }
}

impl AppDelegate {
    fn palette(&self) -> Option<&Palette> {
        if let Some(palette) = self.ivars().palette.get() {
            return Some(palette);
        }
        let mtm = self.mtm();
        let container = self.ivars().container.get()?;
        let content = self.ivars().window.get()?.contentView()?;
        let scrim = NSBox::new(mtm);
        scrim.setBoxType(NSBoxType::Custom);
        scrim.setTitlePosition(NSTitlePosition::NoTitle);
        scrim.setBorderWidth(0.);
        scrim.setFillColor(&NSColor::colorWithWhite_alpha(0., 0.45));
        scrim.setTranslatesAutoresizingMaskIntoConstraints(false);
        let dismiss = NSButton::new(mtm);
        dismiss.setTitle(ns_string!(""));
        dismiss.setBordered(false);
        dismiss.setTranslatesAutoresizingMaskIntoConstraints(false);
        unsafe {
            dismiss.setTarget(Some(self));
            dismiss.setAction(Some(sel!(hideCommandPalette:)));
        }
        scrim.addSubview(&dismiss);

        let card = ui::surface(mtm, 18., &cinema_bar::raised_color());
        card.setBorderColor(&cinema_bar::accent_alpha(0.4));
        let glyph = NSImageView::new(mtm);
        glyph.setImage(ui::symbol("sparkle.magnifyingglass", "Find").as_deref());
        glyph.setContentTintColor(Some(&cinema_bar::accent_alpha(1.)));
        glyph.setTranslatesAutoresizingMaskIntoConstraints(false);
        let field = NSTextField::new(mtm);
        field.setBezeled(false);
        field.setDrawsBackground(false);
        field.setFocusRingType(objc2_app_kit::NSFocusRingType::None);
        field.setFont(Some(&NSFont::systemFontOfSize_weight(19., unsafe {
            NSFontWeightMedium
        })));
        field.setPlaceholderString(Some(ns_string!(
            "Search commands, pins, bookmarks, and videos"
        )));
        field.setTranslatesAutoresizingMaskIntoConstraints(false);
        unsafe { field.setDelegate(Some(ProtocolObject::from_ref(self))) };
        let rule = NSBox::new(mtm);
        rule.setBoxType(NSBoxType::Custom);
        rule.setTitlePosition(NSTitlePosition::NoTitle);
        rule.setBorderWidth(0.);
        rule.setFillColor(&cinema_bar::hairline_color());
        rule.setTranslatesAutoresizingMaskIntoConstraints(false);
        let stack = NSStackView::new(mtm);
        stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        stack.setSpacing(2.);
        stack.setTranslatesAutoresizingMaskIntoConstraints(false);
        for view in [&glyph as &NSView, &field, &rule, &stack] {
            card.addSubview(view);
        }
        for view in [&scrim, &card] {
            content.addSubview_positioned_relativeTo(view, NSWindowOrderingMode::Above, None);
        }
        ui::activate(&[
            scrim
                .topAnchor()
                .constraintEqualToAnchor(&content.topAnchor()),
            scrim
                .bottomAnchor()
                .constraintEqualToAnchor(&content.bottomAnchor()),
            scrim
                .leadingAnchor()
                .constraintEqualToAnchor(&content.leadingAnchor()),
            scrim
                .trailingAnchor()
                .constraintEqualToAnchor(&content.trailingAnchor()),
            dismiss
                .topAnchor()
                .constraintEqualToAnchor(&scrim.topAnchor()),
            dismiss
                .bottomAnchor()
                .constraintEqualToAnchor(&scrim.bottomAnchor()),
            dismiss
                .leadingAnchor()
                .constraintEqualToAnchor(&scrim.leadingAnchor()),
            dismiss
                .trailingAnchor()
                .constraintEqualToAnchor(&scrim.trailingAnchor()),
            card.topAnchor()
                .constraintEqualToAnchor_constant(&container.topAnchor(), 64.),
            card.centerXAnchor()
                .constraintEqualToAnchor(&container.centerXAnchor()),
            card.widthAnchor().constraintEqualToConstant(600.),
            glyph
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&card.leadingAnchor(), 18.),
            glyph
                .centerYAnchor()
                .constraintEqualToAnchor(&field.centerYAnchor()),
            field
                .topAnchor()
                .constraintEqualToAnchor_constant(&card.topAnchor(), 16.),
            field
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&glyph.trailingAnchor(), 10.),
            field
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&card.trailingAnchor(), -18.),
            rule.topAnchor()
                .constraintEqualToAnchor_constant(&field.bottomAnchor(), 14.),
            rule.leadingAnchor()
                .constraintEqualToAnchor(&card.leadingAnchor()),
            rule.trailingAnchor()
                .constraintEqualToAnchor(&card.trailingAnchor()),
            rule.heightAnchor().constraintEqualToConstant(1.),
            stack
                .topAnchor()
                .constraintEqualToAnchor_constant(&rule.bottomAnchor(), 8.),
            stack
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&card.leadingAnchor(), 8.),
            stack
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&card.trailingAnchor(), -8.),
            stack
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&card.bottomAnchor(), -8.),
        ]);
        scrim.setHidden(true);
        card.setHidden(true);
        let palette = Palette {
            scrim,
            card,
            field,
            stack,
            rows: RefCell::new(Vec::new()),
            entries: RefCell::new(Vec::new()),
            shown: RefCell::new(Vec::new()),
            selected: Cell::new(0),
            open: Cell::new(false),
        };
        self.ivars().palette.set(palette).ok();
        self.ivars().palette.get()
    }

    pub(crate) fn palette_visible(&self) -> bool {
        self.ivars()
            .palette
            .get()
            .is_some_and(|palette| palette.open.get())
    }

    pub(crate) fn is_palette_field(&self, control: &AnyObject) -> bool {
        self.ivars().palette.get().is_some_and(|palette| {
            std::ptr::eq(AsRef::<AnyObject>::as_ref(&*palette.field), control)
        })
    }

    pub(crate) fn show_command_palette(&self) {
        if self.palette_visible() {
            self.hide_command_palette();
            return;
        }
        self.set_queue_visible(false);
        self.set_bookmarks_visible(false);
        self.set_lyrics_visible(false);
        self.hide_suggestions();
        // Gathered before the palette takes focus, so commands validate against the page.
        let mut entries = Vec::new();
        if let Ok(pins) = music_pins::saved() {
            for pin in pins.into_iter().rev() {
                if let Some(url) = pin.open_url() {
                    entries.push(Entry {
                        title: pin.title,
                        detail: "Music Pins".to_owned(),
                        symbol: "pin.fill",
                        action: Action::Open(url),
                    });
                }
            }
        }
        for bookmark in crate::bookmarks::all().into_iter().rev() {
            let seconds = Url::parse(&bookmark.url)
                .ok()
                .and_then(|url| {
                    url.query_pairs()
                        .find(|(key, _)| key == "t")
                        .and_then(|(_, value)| value.trim_end_matches('s').parse::<u64>().ok())
                })
                .unwrap_or(0);
            let time = if seconds >= 3600 {
                format!(
                    "{}:{:02}:{:02}",
                    seconds / 3600,
                    seconds / 60 % 60,
                    seconds % 60
                )
            } else {
                format!("{}:{:02}", seconds / 60, seconds % 60)
            };
            entries.push(Entry {
                title: bookmark.name,
                detail: format!("Bookmark · {time}"),
                symbol: "bookmark.fill",
                action: Action::Open(bookmark.url),
            });
        }
        self.with_state(|state| {
            let open = state.list_title().to_owned();
            let lists = std::iter::once((open.clone(), &state.up_next)).chain(
                state
                    .other_lists
                    .iter()
                    .map(|(name, items)| (name.clone(), items)),
            );
            for (name, items) in lists {
                for item in items {
                    let music = Url::parse(&item.url).is_ok_and(|url| is_music_url(&url));
                    entries.push(Entry {
                        title: item.label(),
                        detail: name.clone(),
                        symbol: if music {
                            "music.note"
                        } else {
                            "play.rectangle.fill"
                        },
                        action: Action::Open(item.resume_url()),
                    });
                }
                if name != open {
                    entries.push(Entry {
                        title: format!("Open List “{name}”"),
                        detail: format!("{} videos", items.len()),
                        symbol: "list.bullet.rectangle",
                        action: Action::List(name),
                    });
                }
            }
        });
        let lyrics_state = self.ivars().lyrics.borrow().clone();
        if !lyrics_state.text.trim().is_empty() {
            let song = if lyrics_state.title.is_empty() {
                "Current Song".to_owned()
            } else {
                lyrics_state.title.clone()
            };
            entries.push(Entry {
                title: format!("Lyrics: {song}"),
                detail: "Music Lyrics".to_owned(),
                symbol: "quote.bubble",
                action: Action::Lyrics(String::new()),
            });
        }
        if let Some(menu) = NSApplication::sharedApplication(self.mtm()).mainMenu() {
            collect_commands(&menu, "", &mut entries);
        }
        if !lyrics_state.text.trim().is_empty() {
            let song = if lyrics_state.title.is_empty() {
                "Current Song".to_owned()
            } else {
                lyrics_state.title.clone()
            };
            let mut seen = std::collections::HashSet::new();
            for line in lyrics_state.text.lines() {
                let line = line.trim();
                if line.is_empty() || !seen.insert(line.to_owned()) {
                    continue;
                }
                entries.push(Entry {
                    title: line.to_owned(),
                    detail: format!("Lyrics · {song}"),
                    symbol: "quote.bubble",
                    action: Action::Lyrics(line.to_owned()),
                });
                if seen.len() >= 40 {
                    break;
                }
            }
        }
        let Some(palette) = self.palette() else {
            return;
        };
        *palette.entries.borrow_mut() = entries;
        palette.field.setStringValue(ns_string!(""));
        palette.open.set(true);
        for view in [palette.scrim.as_ref() as &NSView, palette.card.as_ref()] {
            motion::reset(view);
            view.setAlphaValue(1.);
            view.setHidden(false);
        }
        motion::fade_in(&palette.scrim, 0.16);
        motion::scale_in(&palette.card, 0.96, 0., 12.);
        self.filter_command_palette();
        let rows: Vec<Retained<NSView>> = palette
            .rows
            .borrow()
            .iter()
            .map(|row| row.clone().into_super())
            .collect();
        motion::stagger_in(&rows, 0., 6., 0.018);
        if let Some(window) = self.ivars().window.get() {
            window.makeFirstResponder(Some(&palette.field));
        }
    }

    pub(crate) fn hide_command_palette(&self) {
        let Some(palette) = self.ivars().palette.get() else {
            return;
        };
        if !palette.open.replace(false) {
            return;
        }
        palette.entries.borrow_mut().clear();
        let scrim = palette.scrim.clone();
        let card = palette.card.clone();
        let fading_scrim = scrim.clone();
        let done_card = card.clone();
        let this = self.retain();
        motion::slide_out(card.as_ref(), 0., 8., 0.12, move || {
            if !this.palette_visible() {
                scrim.setHidden(true);
                done_card.setHidden(true);
            }
            motion::reset(done_card.as_ref());
            scrim.setAlphaValue(1.);
            done_card.setAlphaValue(1.);
        });
        motion::animate(
            0.12,
            false,
            move || {
                fading_scrim.animator().setAlphaValue(0.);
            },
            || {},
        );
        if let (Some(window), Some(pane)) = (self.ivars().window.get(), self.active()) {
            window.makeFirstResponder(Some(&pane.web));
        }
    }

    /// Shows the entries matching the typed text, best first.
    pub(crate) fn filter_command_palette(&self) {
        let Some(palette) = self.ivars().palette.get() else {
            return;
        };
        let query = palette.field.stringValue().to_string();
        let entries = palette.entries.borrow();
        let mut scored: Vec<(i32, usize)> = entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| {
                // Nothing typed yet: pins, bookmarks, saved videos, then menus.
                if query.trim().is_empty() {
                    return Some((0, index));
                }
                core::fuzzy_score(&query, &entry.title)
                    .or_else(|| core::fuzzy_score(&query, &entry.detail).map(|score| score - 40))
                    .map(|score| (score, index))
            })
            .collect();
        // Stable, so ties keep their order.
        scored.sort_by_key(|(score, _)| -score);
        let shown: Vec<usize> = scored
            .into_iter()
            .take(MAX_ROWS)
            .map(|(_, index)| index)
            .collect();
        let mtm = self.mtm();
        for row in palette.rows.borrow_mut().drain(..) {
            row.removeFromSuperview();
        }
        let mut rows = Vec::new();
        for (position, index) in shown.iter().enumerate() {
            let entry = &entries[*index];
            let row = NSBox::new(mtm);
            row.setBoxType(NSBoxType::Custom);
            row.setTitlePosition(NSTitlePosition::NoTitle);
            row.setBorderWidth(0.);
            row.setCornerRadius(10.);
            row.setTranslatesAutoresizingMaskIntoConstraints(false);
            let icon = NSImageView::new(mtm);
            icon.setImage(ui::symbol(entry.symbol, "").as_deref());
            icon.setContentTintColor(Some(&cinema_bar::accent_alpha(0.9)));
            let title = NSTextField::labelWithString(&ns(&entry.title), mtm);
            title.setFont(Some(&NSFont::systemFontOfSize(14.)));
            title.setLineBreakMode(objc2_app_kit::NSLineBreakMode::ByTruncatingTail);
            title.setContentCompressionResistancePriority_forOrientation(
                1.,
                objc2_app_kit::NSLayoutConstraintOrientation::Horizontal,
            );
            let detail = NSTextField::labelWithString(&ns(&entry.detail), mtm);
            detail.setFont(Some(&NSFont::systemFontOfSize(12.)));
            detail.setTextColor(Some(&NSColor::secondaryLabelColor()));
            let line = NSStackView::new(mtm);
            line.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
            line.setSpacing(10.);
            line.addView_inGravity(&icon, NSStackViewGravity::Leading);
            line.addView_inGravity(&title, NSStackViewGravity::Leading);
            line.addView_inGravity(&detail, NSStackViewGravity::Trailing);
            line.setTranslatesAutoresizingMaskIntoConstraints(false);
            // Clicking runs the row without taking focus from the field.
            let click = NSButton::new(mtm);
            click.setTitle(ns_string!(""));
            click.setBordered(false);
            click.setTransparent(true);
            click.setRefusesFirstResponder(true);
            click.setTag(position as NSInteger);
            click.setTranslatesAutoresizingMaskIntoConstraints(false);
            unsafe {
                click.setTarget(Some(self));
                click.setAction(Some(sel!(commandPaletteClicked:)));
            }
            row.addSubview(&line);
            row.addSubview(&click);
            palette.stack.addArrangedSubview(&row);
            ui::activate(&[
                row.heightAnchor().constraintEqualToConstant(ROW_HEIGHT),
                row.widthAnchor()
                    .constraintEqualToAnchor(&palette.stack.widthAnchor()),
                line.leadingAnchor()
                    .constraintEqualToAnchor_constant(&row.leadingAnchor(), 12.),
                line.trailingAnchor()
                    .constraintEqualToAnchor_constant(&row.trailingAnchor(), -12.),
                line.centerYAnchor()
                    .constraintEqualToAnchor(&row.centerYAnchor()),
                icon.widthAnchor().constraintEqualToConstant(20.),
                click.topAnchor().constraintEqualToAnchor(&row.topAnchor()),
                click
                    .bottomAnchor()
                    .constraintEqualToAnchor(&row.bottomAnchor()),
                click
                    .leadingAnchor()
                    .constraintEqualToAnchor(&row.leadingAnchor()),
                click
                    .trailingAnchor()
                    .constraintEqualToAnchor(&row.trailingAnchor()),
            ]);
            rows.push(row);
        }
        if rows.is_empty() {
            let row = NSBox::new(mtm);
            row.setBoxType(NSBoxType::Custom);
            row.setTitlePosition(NSTitlePosition::NoTitle);
            row.setBorderWidth(0.);
            let empty = NSTextField::labelWithString(ns_string!("No matches"), mtm);
            empty.setTextColor(Some(&NSColor::secondaryLabelColor()));
            row.setContentView(Some(&empty));
            row.setContentViewMargins(NSSize::new(14., 10.));
            palette.stack.addArrangedSubview(&row);
            rows.push(row);
        }
        drop(entries);
        *palette.rows.borrow_mut() = rows;
        *palette.shown.borrow_mut() = shown;
        self.select_command_palette_row(0);
    }

    fn select_command_palette_row(&self, row: usize) {
        let Some(palette) = self.ivars().palette.get() else {
            return;
        };
        let previous = palette.selected.replace(row);
        let (highlight, clear) = (cinema_bar::accent_alpha(0.16), NSColor::clearColor());
        let has_rows = !palette.shown.borrow().is_empty();
        for (index, view) in palette.rows.borrow().iter().enumerate() {
            if previous != row && (index == row || index == previous) {
                motion::fill_transition(view, 0.12);
            }
            view.setFillColor(if index == row && has_rows {
                &highlight
            } else {
                &clear
            });
        }
    }

    /// Arrow keys move the highlight, Return runs it, Escape closes. Returns whether handled.
    pub(crate) fn command_palette_command(&self, command: Sel) -> bool {
        let Some(palette) = self.ivars().palette.get() else {
            return false;
        };
        let count = palette.shown.borrow().len();
        let row = palette.selected.get();
        if command == sel!(moveDown:) {
            self.select_command_palette_row((row + 1).min(count.saturating_sub(1)));
        } else if command == sel!(moveUp:) {
            self.select_command_palette_row(row.saturating_sub(1));
        } else if command == sel!(insertNewline:) {
            self.run_command_palette_row(row);
        } else if command == sel!(cancelOperation:) {
            self.hide_command_palette();
        } else {
            return false;
        }
        true
    }

    pub(crate) fn run_command_palette_row(&self, row: usize) {
        let Some(palette) = self.ivars().palette.get() else {
            return;
        };
        let Some(index) = palette.shown.borrow().get(row).copied() else {
            return;
        };
        let action = {
            let mut entries = palette.entries.borrow_mut();
            std::mem::replace(&mut entries[index].action, Action::List(String::new()))
        };
        // Closed first, so the command acts on the page rather than on the palette's field.
        self.hide_command_palette();
        match action {
            Action::Command(item) => {
                // The item came from the main menu, which outlives this call.
                if let Some(menu) = unsafe { item.menu() } {
                    menu.performActionForItemAtIndex(menu.indexOfItem(&item));
                }
            }
            Action::Open(url) => self.load_url(&url),
            Action::List(name) => {
                if self.change_queue(|state| state.switch_list(&name)) {
                    self.set_queue_visible(true);
                }
            }
            Action::Lyrics(query) => self.open_lyrics_with_query(&query),
        }
    }
}
