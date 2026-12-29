//! Saved lists (Up Next and any others) and their import and export.

use super::*;
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSAlertStyle, NSModalResponseOK, NSOpenPanel, NSSavePanel,
};

/// Prompts for a name. Returns `None` when cancelled.
pub(crate) fn ask_name(
    mtm: MainThreadMarker,
    message: &str,
    initial: &str,
    button: &str,
    placeholder: &str,
) -> Option<String> {
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&ns(message));
    alert.addButtonWithTitle(&ns(button));
    alert.addButtonWithTitle(ns_string!("Cancel"));
    let field = NSTextField::textFieldWithString(&ns(initial), mtm);
    typography::native(&field);
    field.setFrame(NSRect::new(NSPoint::new(0., 0.), NSSize::new(260., 24.)));
    field.setPlaceholderString(Some(&ns(placeholder)));
    alert.setAccessoryView(Some(&field));
    alert.window().setInitialFirstResponder(Some(&field));
    (alert.runModal() == NSAlertFirstButtonReturn).then(|| field.stringValue().to_string())
}

pub(crate) fn confirm(mtm: MainThreadMarker, message: &str, detail: &str, button: &str) -> bool {
    let alert = NSAlert::new(mtm);
    alert.setAlertStyle(NSAlertStyle::Warning);
    alert.setMessageText(&ns(message));
    alert.setInformativeText(&ns(detail));
    alert.addButtonWithTitle(&ns(button));
    alert.addButtonWithTitle(ns_string!("Cancel"));
    alert.runModal() == NSAlertFirstButtonReturn
}

impl AppDelegate {
    /// Rebuilds Up Next → Lists and the drawer title for the open list.
    pub(crate) fn update_lists(&self) {
        let ivars = self.ivars();
        let title = self
            .with_state(|state| state.list_title().to_owned())
            .unwrap_or_else(|| DEFAULT_LIST.to_owned());
        if let Some(shell) = ivars.queue_drawer.get() {
            shell.title.setStringValue(&ns(&title));
        }
        let Some(menu) = ivars.lists_menu.get() else {
            return;
        };
        let mtm = self.mtm();
        menu.removeAllItems();
        let names = self.with_state(AppState::list_names).unwrap_or_default();
        for (index, name) in names.iter().enumerate() {
            let item = ui::menu_item(mtm, name, Some(sel!(switchList:)), "", Some(self));
            item.setTag(index as NSInteger);
            menu.addItem(&item);
        }
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        for (title, action) in [
            ("New List…", sel!(newList:)),
            ("Rename List…", sel!(renameList:)),
            ("Delete List…", sel!(deleteList:)),
        ] {
            menu.addItem(&ui::menu_item(mtm, title, Some(action), "", Some(self)));
        }
    }

    /// The list a Lists menu item names.
    pub(crate) fn list_for_item(&self, item: &NSMenuItem) -> Option<String> {
        let index = usize::try_from(item.tag()).ok()?;
        self.with_state(|state| state.list_names().get(index).cloned())
            .flatten()
    }

    pub(crate) fn switch_list(&self, sender: Option<&AnyObject>) {
        let Some(name) = sender
            .and_then(|sender| sender.downcast_ref::<NSMenuItem>())
            .and_then(|item| self.list_for_item(item))
        else {
            return;
        };
        if self.change_queue(|state| state.switch_list(&name)) {
            self.set_queue_visible(true);
        }
    }

    pub(crate) fn new_list(&self) {
        let Some(name) = ask_name(self.mtm(), "New List", "", "Create", "List name") else {
            return;
        };
        if self
            .with_state(|state| state.free_name(&name))
            .flatten()
            .is_none()
        {
            self.show_notice("Choose a name no other list has.");
        } else if self.change_queue(|state| state.new_list(&name)) {
            self.set_queue_visible(true);
        }
    }

    pub(crate) fn rename_list(&self) {
        let Some(current) = self.with_state(|state| state.list_title().to_owned()) else {
            return;
        };
        let Some(name) = ask_name(self.mtm(), "Rename List", &current, "Rename", "List name")
        else {
            return;
        };
        if name.trim() == current {
            return;
        }
        if self
            .with_state(|state| state.free_name(&name))
            .flatten()
            .is_none()
        {
            self.show_notice("Choose a name no other list has.");
        } else {
            self.change_queue(|state| state.rename_list(&name));
        }
    }

    pub(crate) fn delete_list(&self) {
        let Some((name, count)) =
            self.with_state(|state| (state.list_title().to_owned(), state.up_next.len()))
        else {
            return;
        };
        let detail = match count {
            0 => "The list is empty.".to_owned(),
            1 => "Its 1 saved video will be removed.".to_owned(),
            count => format!("Its {count} saved videos will be removed."),
        };
        if confirm(self.mtm(), &format!("Delete “{name}”?"), &detail, "Delete") {
            self.change_queue(AppState::delete_list);
        }
    }

    /// Saves every list to a JSON file the user picks.
    pub(crate) fn export_lists(&self) {
        let Some(bytes) = self
            .with_state(|state| serde_json::to_vec_pretty(state).ok())
            .flatten()
        else {
            self.show_notice("Up Next can't be exported because its saved data couldn't be read.");
            return;
        };
        let panel = NSSavePanel::savePanel(self.mtm());
        panel.setNameFieldStringValue(ns_string!("DooTube Lists.json"));
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        let Some(path) = panel.URL().and_then(|url| url.path()) else {
            return;
        };
        match std::fs::write(path.to_string(), bytes) {
            Ok(()) => self.show_notice("Exported your lists."),
            Err(error) => self.show_notice(&format!("Couldn't export your lists: {error}")),
        }
    }

    /// Adds the videos in an exported lists file (or a copy of `state.json`) to the lists of
    /// the same names.
    pub(crate) fn import_lists(&self) {
        let panel = NSOpenPanel::openPanel(self.mtm());
        panel.setCanChooseDirectories(false);
        panel.setAllowsMultipleSelection(false);
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        let Some(path) = panel.URL().and_then(|url| url.path()) else {
            return;
        };
        let imported = std::fs::read(path.to_string())
            .map_err(|error| error.to_string())
            .and_then(|bytes| {
                serde_json::from_slice::<AppState>(&bytes).map_err(|error| error.to_string())
            });
        let imported = match imported {
            Ok(imported) => imported,
            Err(error) => {
                self.show_notice(&format!("That file isn't a DooTube lists file: {error}"));
                return;
            }
        };
        let mut added = 0;
        let changed = self.change_queue(|state| {
            added = state.merge(imported);
            added > 0
        });
        if !changed && added > 0 || self.with_state(|_| ()).is_none() {
            // `change_queue` already said why nothing was saved.
            return;
        }
        self.show_notice(&match added {
            0 => "No new videos to import.".to_owned(),
            1 => "Imported 1 video.".to_owned(),
            added => format!("Imported {added} videos."),
        });
    }
}
