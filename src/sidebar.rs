//! Sidebar.

#[derive(Debug, PartialEq)]
enum Edit {
    Insert(usize),
    Remove(usize),
    Move(usize, usize),
}

// Only animate a verified single edit. Empty lists have a special hint row.
fn row_edit(old: &[core::QueueItem], new: &[core::QueueItem]) -> Option<Edit> {
    if old.is_empty() || new.is_empty() {
        return None;
    }
    let first = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    match old.len().cmp(&new.len()) {
        std::cmp::Ordering::Less if old[first..] == new[first + 1..] => Some(Edit::Insert(first)),
        std::cmp::Ordering::Greater if old[first + 1..] == new[first..] => {
            Some(Edit::Remove(first))
        }
        std::cmp::Ordering::Equal if first < old.len() => {
            let last = old.iter().zip(new).rposition(|(a, b)| a != b)?;
            if old[first] == new[last] && old[first + 1..=last] == new[first..last] {
                Some(Edit::Move(first, last))
            } else if old[last] == new[first] && old[first..last] == new[first + 1..=last] {
                Some(Edit::Move(last, first))
            } else {
                None
            }
        }
        _ => None,
    }
}

use super::*;

#[test]
fn queue_animation_requires_exact_single_edit() {
    let rows = |ids: &str| {
        ids.chars()
            .map(|id| core::QueueItem {
                url: id.to_string(),
                title: None,
                position: None,
                duration: None,
            })
            .collect::<Vec<_>>()
    };
    let old = rows("abc");
    assert_eq!(row_edit(&old, &rows("bca")), Some(Edit::Move(0, 2)));
    assert_eq!(row_edit(&old, &rows("cab")), Some(Edit::Move(2, 0)));
    assert_eq!(row_edit(&old, &rows("ac")), Some(Edit::Remove(1)));
    assert_eq!(row_edit(&old, &rows("axbc")), Some(Edit::Insert(1)));
    assert_eq!(row_edit(&old, &rows("abcx")), Some(Edit::Insert(3)));
    assert_eq!(row_edit(&old, &rows("cba")), None);
    assert_eq!(row_edit(&old, &rows("axc")), None);
    assert_eq!(row_edit(&rows("a"), &[]), None);
}

impl AppDelegate {
    pub(crate) fn with_state<T>(&self, read: impl FnOnce(&AppState) -> T) -> Option<T> {
        self.ivars().queue.borrow().as_ref().ok().map(read)
    }

    pub(crate) fn row_at(&self, row: NSInteger) -> Option<Row> {
        let index = usize::try_from(row).ok()?;
        let count = self.with_state(|state| state.up_next.len()).unwrap_or(0);
        if count == 0 && index == 0 {
            Some(Row::EmptyHint)
        } else if index < count {
            Some(Row::Saved(index))
        } else {
            None
        }
    }

    pub(crate) fn sidebar_view(&self, row: NSInteger) -> Option<Retained<NSView>> {
        let mtm = self.mtm();
        Some(match self.row_at(row)? {
            Row::Saved(index) => {
                let (label, music, thumbnail, progress) = self.with_state(|state| {
                    state.up_next.get(index).map(|item| {
                        let music = Url::parse(&item.url).is_ok_and(|url| is_music_url(&url));
                        (item.label(), music, item.thumbnail_url(), item.progress())
                    })
                })??;
                let symbol = if music {
                    "music.note"
                } else {
                    "play.rectangle"
                };
                let image = thumbnail.and_then(|url| self.thumbnail(url));
                ui::saved_cell(
                    mtm,
                    &label,
                    image.as_deref(),
                    symbol,
                    progress,
                    self.as_ref(),
                    (sel!(rowPlay:), sel!(rowRemove:)),
                )
            }
            Row::EmptyHint => ui::hint_cell(
                mtm,
                if self.with_state(|_| ()).is_some() {
                    "Keep videos here for later. Use Save in the toolbar or press ⌘S."
                } else {
                    "Saved list can't be read"
                },
            ),
        })
    }

    /// What dragging Up Next `row` carries: its index for reordering here, and its video link
    /// for drops outside the sidebar.
    pub(crate) fn saved_row_pasteboard_item(
        &self,
        row: NSInteger,
    ) -> Option<Retained<NSPasteboardItem>> {
        let Some(Row::Saved(index)) = self.row_at(row) else {
            return None;
        };
        let url =
            self.with_state(|state| state.up_next.get(index).map(|item| item.url.clone()))??;
        let item = NSPasteboardItem::new();
        item.setString_forType(&ns(&index.to_string()), &ns(UP_NEXT_DRAG_TYPE));
        item.setString_forType(&ns(&url), unsafe { NSPasteboardTypeURL });
        Some(item)
    }

    /// The downloaded thumbnail at `url`, starting its download the first time it is asked for.
    pub(crate) fn thumbnail(&self, url: String) -> Option<Retained<NSImage>> {
        let mut thumbnails = self.ivars().thumbnails.borrow_mut();
        if let Some(image) = thumbnails.get(&url) {
            return image.clone();
        }
        thumbnails.insert(url.clone(), None);
        load_image(url, AppDelegate::on_thumbnail);
        None
    }

    /// Keeps a downloaded thumbnail and redraws the Up Next rows that show it.
    pub(crate) fn on_thumbnail(&self, url: &str, bytes: Vec<u8>) {
        let Some(image) = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(&bytes))
        else {
            return;
        };
        self.ivars()
            .thumbnails
            .borrow_mut()
            .insert(url.to_owned(), Some(ui::thumbnail_image(&image)));
        let Some(table) = self.ivars().sidebar.get() else {
            return;
        };
        let rows = NSMutableIndexSet::new();
        let saved = self
            .with_state(|state| {
                state
                    .up_next
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| item.thumbnail_url().as_deref() == Some(url))
                    .map(|(index, _)| index)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        for index in saved {
            let row = self.row_index(Row::Saved(index));
            if row >= 0 {
                rows.addIndex(row as usize);
            }
        }
        if rows.count() > 0 {
            self.ivars().syncing_selection.set(true);
            table.reloadDataForRowIndexes_columnIndexes(&rows, &NSIndexSet::indexSetWithIndex(0));
            self.ivars().syncing_selection.set(false);
        }
    }

    /// For a drag of one of this sidebar's Up Next rows to the gap above `row`: the saved item's
    /// index and where it moves to. `None` for other drags, gaps outside Up Next, and drops that
    /// would leave the item where it is.
    pub(crate) fn drop_target(
        &self,
        table: &NSTableView,
        info: &ProtocolObject<dyn NSDraggingInfo>,
        row: NSInteger,
    ) -> Option<(usize, usize)> {
        let source = info.draggingSource()?;
        if !std::ptr::eq(&*source, AsRef::<AnyObject>::as_ref(table)) {
            return None;
        }
        let from: usize = info
            .draggingPasteboard()
            .stringForType(&ns(UP_NEXT_DRAG_TYPE))?
            .to_string()
            .parse()
            .ok()?;
        let first = usize::try_from(self.row_index(Row::Saved(0))).ok()?;
        let gap = usize::try_from(row).ok()?.checked_sub(first)?;
        let to = self.with_state(|state| state.drop_destination(from, gap))??;
        Some((from, to))
    }

    pub(crate) fn row_index(&self, target: Row) -> NSInteger {
        match target {
            Row::Saved(index)
                if self
                    .with_state(|state| index < state.up_next.len())
                    .unwrap_or(false) =>
            {
                index as NSInteger
            }
            Row::EmptyHint
                if self
                    .with_state(|state| state.up_next.is_empty())
                    .unwrap_or(true) =>
            {
                0
            }
            _ => -1,
        }
    }

    pub(crate) fn open_row(&self, row: NSInteger) {
        let url = match self.row_at(row) {
            Some(Row::Saved(index)) => {
                match self
                    .with_state(|state| state.up_next.get(index).map(|item| item.resume_url()))
                {
                    Some(Some(url)) => url,
                    _ => return,
                }
            }
            _ => return,
        };
        self.load_url(&url);
        self.set_queue_visible(false);
    }

    pub(crate) fn reload_sidebar(&self) {
        self.refresh_queue_rows(None);
    }

    pub(crate) fn refresh_queue_rows(&self, previous: Option<&[core::QueueItem]>) {
        if let Some(table) = self.ivars().sidebar.get() {
            self.ivars().syncing_selection.set(true);
            let edit = previous
                .filter(|_| self.queue_visible() && !motion::reduced())
                .and_then(|old| {
                    self.with_state(|state| row_edit(old, &state.up_next))
                        .flatten()
                });
            use objc2_app_kit::NSTableViewAnimationOptions as Animation;
            match edit {
                Some(Edit::Insert(i)) => table.insertRowsAtIndexes_withAnimation(
                    &NSIndexSet::indexSetWithIndex(i),
                    Animation::SlideDown | Animation::EffectFade,
                ),
                Some(Edit::Remove(i)) => table.removeRowsAtIndexes_withAnimation(
                    &NSIndexSet::indexSetWithIndex(i),
                    Animation::EffectFade,
                ),
                Some(Edit::Move(from, to)) => {
                    table.moveRowAtIndex_toIndex(from as NSInteger, to as NSInteger)
                }
                None => {
                    if previous.is_some() && self.queue_visible() {
                        motion::crossfade(table, 0.16);
                    }
                    table.reloadData();
                }
            }
            self.ivars().syncing_selection.set(false);
        }
        self.sync_sidebar_selection();
        self.update_toolbar();
        let count = self.with_state(|state| state.up_next.len()).unwrap_or(0);
        if let Some(bar) = self.ivars().bar.get() {
            bar.set_queue_count(count);
        }
        self.update_lists();
        let badge =
            (count > 0 && settings::flag(settings::DOCK_BADGE)).then(|| ns(&count.to_string()));
        NSApplication::sharedApplication(self.mtm())
            .dockTile()
            .setBadgeLabel(badge.as_deref());
    }

    /// The current section's destination for a page, if any.
    pub(crate) fn destination_for(&self, url: &Url) -> Option<usize> {
        let mode = self.ivars().mode.get();
        if Mode::for_url(url) != mode {
            return None;
        }
        mode.destinations()
            .iter()
            .position(|destination| match destination.path {
                "/" => url.path() == "/",
                path => url.path().starts_with(path),
            })
    }

    /// Highlights the sidebar row that matches the page the active section is showing.
    pub(crate) fn sync_sidebar_selection(&self) {
        let Some(table) = self.ivars().sidebar.get() else {
            return;
        };
        let target = self.current_url().and_then(|url| {
            if video_id(&url).is_some()
                && let Some(index) = self.with_state(|state| state.position(&url)).flatten()
            {
                return Some(Row::Saved(index));
            }
            None
        });
        self.ivars().syncing_selection.set(true);
        match target
            .map(|row| self.row_index(row))
            .filter(|row| *row >= 0)
        {
            Some(row) => {
                table.selectRowIndexes_byExtendingSelection(
                    &NSIndexSet::indexSetWithIndex(row as usize),
                    false,
                );
                table.scrollRowToVisible(row);
            }
            None => unsafe { table.deselectAll(None) },
        }
        self.ivars().syncing_selection.set(false);
    }

    /// Saved row targeted by an action: the clicked row for the context menu,
    /// otherwise the selected row while the sidebar has keyboard focus.
    pub(crate) fn target_saved_index(&self, sender: Option<&AnyObject>) -> Option<usize> {
        let table = self.ivars().sidebar.get()?;
        let from_context = sender
            .and_then(|sender| sender.downcast_ref::<NSMenuItem>())
            .is_some_and(|item| item.tag() == CONTEXT_TAG);
        let row = if from_context {
            table.clickedRow()
        } else {
            let window = self.ivars().window.get()?;
            let focused = window
                .firstResponder()
                .is_some_and(|responder| responder.isEqual(Some(table.as_ref())));
            if !focused {
                return None;
            }
            table.selectedRow()
        };
        match self.row_at(row)? {
            Row::Saved(index) => Some(index),
            _ => None,
        }
    }

    pub(crate) fn validate(&self, item: &NSMenuItem) -> bool {
        let Some(action) = item.action() else {
            return true;
        };
        let web = self.active().map(|pane| &pane.web);
        let sender: Option<&AnyObject> = Some(item.as_ref());
        let count = self.with_state(|state| state.up_next.len()).unwrap_or(0);
        let mode = self.ivars().mode.get();
        let check = |on: bool| {
            item.setState(if on {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            });
            true
        };
        if action == sel!(showYouTube:) {
            check(mode == Mode::YouTube)
        } else if action == sel!(toggleAutoNext:) {
            check(queue::auto_next_enabled())
        } else if action == sel!(loopStart:)
            || action == sel!(loopEnd:)
            || action == sel!(loopClear:)
        {
            settings::flag(settings::LOOP)
        } else if action == sel!(captureFrame:) {
            settings::flag(settings::CAPTURE)
        } else if action == sel!(toggleResume:) {
            check(playback::page_prefs().resume)
        } else if action == sel!(toggleAudioOnly:) {
            check(playback::page_prefs().audio_only)
        } else if action == sel!(toggleFocus:) {
            check(playback::page_prefs().focus)
        } else if action == sel!(setQuality:) {
            check(item.tag() == self.quality_index())
        } else if action == sel!(setSleepTimer:) {
            check(item.tag() == self.ivars().media.sleep_choice.get())
        } else if action == sel!(toggleMiniPlayer:) {
            check(self.mini_player_visible());
            self.mini_player_visible()
                || !self.ivars().media.track.borrow().title.is_empty()
                || self.last_music_track().borrow().is_some()
                || (settings::flag(settings::AUDIO_ONLY)
                    && !self
                        .ivars()
                        .media
                        .youtube_playback
                        .borrow()
                        .video_id
                        .is_empty())
        } else if action == sel!(continueListening:) {
            let saved = self.last_music_track().borrow();
            if let Some(track) = saved.as_ref() {
                item.setTitle(&ns(&format!("Continue Listening · {}", track.title)));
            } else {
                item.setTitle(ns_string!("Continue Listening"));
            }
            saved.is_some()
        } else if action == sel!(checkForUpdates:) {
            self.ivars().updater.get().is_none_or(|controller| unsafe {
                let updater: Retained<AnyObject> = msg_send![controller, updater];
                msg_send![&updater, canCheckForUpdates]
            })
        } else if action == sel!(switchList:) {
            let open = self.with_state(|state| state.list_title().to_owned());
            check(open.is_some() && open == self.list_for_item(item))
        } else if action == sel!(deleteList:) {
            self.with_state(|state| !state.other_lists.is_empty())
                .unwrap_or(false)
        } else if action == sel!(newList:)
            || action == sel!(renameList:)
            || action == sel!(importLists:)
        {
            self.with_state(|_| ()).is_some()
        } else if action == sel!(toggleMusicMenuBar:) {
            check(status_item::music_menu_bar_enabled())
        } else if action == sel!(toggleToolbar:) {
            check(settings::flag(settings::TOOLBAR_HIDDEN))
        } else if action == sel!(toggleQueue:) {
            check(self.queue_visible())
        } else if action == sel!(toggleBookmarksDrawer:) {
            check(self.bookmarks_visible())
        } else if action == sel!(toggleLyrics:) {
            check(self.lyrics_visible());
            mode == Mode::Music || !self.ivars().media.track.borrow().title.is_empty()
        } else if action == sel!(showMusic:) {
            check(mode == Mode::Music)
        } else if action == sel!(togglePictureInPicture:) {
            let active = Mode::ALL
                .into_iter()
                .any(|mode| self.pane(mode).is_some_and(|pane| pane.pip_active.get()));
            check(active)
        } else if action == sel!(signOut:) {
            self.ivars().account.signed_in.get() == Some(true)
        } else if action == sel!(goBack:) {
            web.is_some_and(|web| unsafe { web.canGoBack() })
        } else if action == sel!(goForward:) {
            web.is_some_and(|web| unsafe { web.canGoForward() })
        } else if action == sel!(musicPlayPause:) {
            let track = self.ivars().media.track.borrow();
            item.setTitle(&ns(if track.playing { "Pause" } else { "Play" }));
            !track.title.is_empty()
        } else if action == sel!(musicNext:) || action == sel!(musicPrevious:) {
            // While text is being edited, Command-Left/Right keep moving the insertion point:
            // a disabled menu item lets the key equivalent through to the field editor.
            let editing = self
                .ivars()
                .window
                .get()
                .and_then(|window| window.firstResponder())
                .is_some_and(|responder| responder.isKindOfClass(NSText::class()));
            !editing && !self.ivars().media.track.borrow().title.is_empty()
        } else if action == sel!(saveCurrentVideo:) {
            self.save_state_for_current() == Some(false)
        } else if action == sel!(bookmarkTimestamp:)
            || action == sel!(copyBookmarksMarkdown:)
            || action == sel!(exportBookmarksMarkdown:)
        {
            mode == Mode::YouTube
                && web
                    .and_then(|w| unsafe { w.URL() })
                    .and_then(|u| u.path())
                    .is_some_and(|p| p.to_string() == "/watch")
        } else if action == sel!(toggleMusicPin:) {
            self.validate_music_pin(item)
        } else if action == sel!(openSaved:) || action == sel!(removeSaved:) {
            self.target_saved_index(sender).is_some()
        } else if action == sel!(undoRemoval:) {
            self.ivars().removed_video.borrow().is_some()
        } else if action == sel!(moveSavedUp:) {
            self.target_saved_index(sender)
                .is_some_and(|index| index > 0)
        } else if action == sel!(moveSavedDown:) {
            self.target_saved_index(sender)
                .is_some_and(|index| index + 1 < count)
        } else {
            true
        }
    }

    /// The Up Next index of the row holding `view` (a row's hover button).
    pub(crate) fn saved_index_of(&self, view: &NSView) -> Option<usize> {
        let table = self.ivars().sidebar.get()?;
        match self.row_at(table.rowForView(view))? {
            Row::Saved(index) => Some(index),
            Row::EmptyHint => None,
        }
    }

    pub(crate) fn move_saved(&self, sender: Option<&AnyObject>, delta: isize) {
        let Some(index) = self.target_saved_index(sender) else {
            return;
        };
        let Some(target) = index.checked_add_signed(delta) else {
            return;
        };
        self.change_queue(|state| state.move_item(index, target));
    }
}
