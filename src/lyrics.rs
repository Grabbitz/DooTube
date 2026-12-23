//! Native YouTube Music Lyrics Drawer with live tracking and search.

use super::*;
use objc2_app_kit::{
    NSAnimatablePropertyContainer, NSFontWeightMedium, NSFontWeightSemibold, NSPasteboard,
    NSPasteboardTypeString, NSScrollView, NSSearchField,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LyricsState {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub text: String,
    pub source: String,
    pub status: String,
    pub synced: bool,
    pub active_line: Option<usize>,
    times: Vec<u64>,
}

pub(crate) fn clamped_active_line(line_count: usize, active_line: Option<usize>) -> Option<usize> {
    active_line.filter(|&idx| idx < line_count)
}

pub(crate) fn filter_lyrics(text: &str, query: &str) -> Vec<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return text.lines().map(str::to_owned).collect();
    }
    let needle = trimmed.to_lowercase();
    text.lines()
        .filter(|line| line.to_lowercase().contains(&needle))
        .map(str::to_owned)
        .collect()
}

pub(crate) struct LyricsPanel {
    pub scrim: Retained<NSBox>,
    pub drawer: Retained<NSBox>,
    pub song_title: Retained<NSTextField>,
    pub song_artist: Retained<NSTextField>,
    pub search: Retained<NSSearchField>,
    pub scroll: Retained<NSScrollView>,
    pub lines_stack: Retained<NSStackView>,
    pub body: Retained<NSTextField>,
    pub source: Retained<NSTextField>,
    pub open: Cell<bool>,
    line_views: RefCell<Vec<Retained<NSTextField>>>,
    rendered_key: RefCell<String>,
    last_active: Cell<Option<usize>>,
}

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct FlippedLyricsView;
    impl FlippedLyricsView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl AppDelegate {
    pub(crate) fn build_lyrics_panel(&self, content: &NSView, container: &NSView) -> LyricsPanel {
        let mtm = self.mtm();
        let scrim = NSBox::new(mtm);
        scrim.setBoxType(NSBoxType::Custom);
        scrim.setTitlePosition(NSTitlePosition::NoTitle);
        scrim.setBorderWidth(0.);
        scrim.setFillColor(&NSColor::colorWithWhite_alpha(0., 0.5));
        scrim.setCornerRadius(window::PAGE_RADIUS);
        scrim.setTranslatesAutoresizingMaskIntoConstraints(false);
        let dismiss = NSButton::new(mtm);
        dismiss.setTitle(ns_string!(""));
        dismiss.setBordered(false);
        dismiss.setTranslatesAutoresizingMaskIntoConstraints(false);
        unsafe {
            dismiss.setTarget(Some(self));
            dismiss.setAction(Some(sel!(toggleLyrics:)));
        }
        scrim.addSubview(&dismiss);
        content.addSubview(&scrim);

        let drawer = ui::floating(mtm, 18.);
        let heading = NSTextField::labelWithString(ns_string!("Lyrics"), mtm);
        heading.setFont(Some(&NSFont::systemFontOfSize_weight(18., unsafe {
            NSFontWeightSemibold
        })));
        heading.setTranslatesAutoresizingMaskIntoConstraints(false);

        let copy = NSButton::new(mtm);
        copy.setTitle(ns_string!(""));
        copy.setImage(ui::symbol("doc.on.doc", "Copy Lyrics").as_deref());
        copy.setBordered(false);
        copy.setToolTip(Some(ns_string!("Copy Lyrics")));
        copy.setTranslatesAutoresizingMaskIntoConstraints(false);
        unsafe {
            copy.setTarget(Some(self));
            copy.setAction(Some(sel!(copyLyrics:)));
        }

        let refresh = NSButton::new(mtm);
        refresh.setTitle(ns_string!(""));
        refresh.setImage(ui::symbol("arrow.clockwise", "Refresh Lyrics").as_deref());
        refresh.setBordered(false);
        refresh.setToolTip(Some(ns_string!("Refresh Lyrics")));
        refresh.setTranslatesAutoresizingMaskIntoConstraints(false);
        unsafe {
            refresh.setTarget(Some(self));
            refresh.setAction(Some(sel!(refreshLyrics:)));
        }

        let close = NSButton::new(mtm);
        close.setTitle(ns_string!(""));
        close.setImage(ui::symbol("xmark", "Close Lyrics").as_deref());
        close.setBordered(false);
        close.setToolTip(Some(ns_string!("Close Lyrics")));
        close.setKeyEquivalent(&ns("\u{1b}"));
        close.setKeyEquivalentModifierMask(NSEventModifierFlags::empty());
        close.setTranslatesAutoresizingMaskIntoConstraints(false);
        unsafe {
            close.setTarget(Some(self));
            close.setAction(Some(sel!(toggleLyrics:)));
        }

        let song_title = NSTextField::labelWithString(ns_string!("No song playing"), mtm);
        song_title.setFont(Some(&NSFont::systemFontOfSize_weight(14., unsafe {
            NSFontWeightMedium
        })));
        song_title.setLineBreakMode(objc2_app_kit::NSLineBreakMode::ByTruncatingTail);
        song_title.setTranslatesAutoresizingMaskIntoConstraints(false);

        let song_artist = NSTextField::labelWithString(ns_string!(""), mtm);
        song_artist.setFont(Some(&NSFont::systemFontOfSize(12.)));
        song_artist.setTextColor(Some(&NSColor::secondaryLabelColor()));
        song_artist.setLineBreakMode(objc2_app_kit::NSLineBreakMode::ByTruncatingTail);
        song_artist.setTranslatesAutoresizingMaskIntoConstraints(false);

        let search = NSSearchField::new(mtm);
        search.setPlaceholderString(Some(ns_string!("Search lyrics…")));
        search.setTranslatesAutoresizingMaskIntoConstraints(false);
        unsafe { search.setDelegate(Some(ProtocolObject::from_ref(self))) };

        let scroll = NSScrollView::new(mtm);
        scroll.setHasVerticalScroller(true);
        scroll.setDrawsBackground(false);
        scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
        let doc: Retained<FlippedLyricsView> =
            unsafe { msg_send![FlippedLyricsView::alloc(mtm), init] };
        let doc = doc.into_super();
        doc.setTranslatesAutoresizingMaskIntoConstraints(false);

        let lines_stack = NSStackView::new(mtm);
        lines_stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        lines_stack.setAlignment(objc2_app_kit::NSLayoutAttribute::Leading);
        lines_stack.setSpacing(6.);
        lines_stack.setTranslatesAutoresizingMaskIntoConstraints(false);

        let body = NSTextField::wrappingLabelWithString(ns_string!(""), mtm);
        body.setFont(Some(&NSFont::systemFontOfSize(14.)));
        body.setSelectable(true);
        body.setTranslatesAutoresizingMaskIntoConstraints(false);

        let source = NSTextField::wrappingLabelWithString(ns_string!(""), mtm);
        source.setFont(Some(&NSFont::systemFontOfSize(11.)));
        source.setTextColor(Some(&NSColor::secondaryLabelColor()));
        source.setTranslatesAutoresizingMaskIntoConstraints(false);

        let stack = NSStackView::new(mtm);
        stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        stack.setAlignment(objc2_app_kit::NSLayoutAttribute::Leading);
        stack.setSpacing(12.);
        stack.setTranslatesAutoresizingMaskIntoConstraints(false);
        stack.addArrangedSubview(&lines_stack);
        stack.addArrangedSubview(&body);
        stack.addArrangedSubview(&source);
        doc.addSubview(&stack);
        scroll.setDocumentView(Some(&doc));

        drawer.addSubview(&heading);
        drawer.addSubview(&copy);
        drawer.addSubview(&refresh);
        drawer.addSubview(&close);
        drawer.addSubview(&song_title);
        drawer.addSubview(&song_artist);
        drawer.addSubview(&search);
        drawer.addSubview(&scroll);
        content.addSubview(&drawer);

        ui::activate(&[
            scrim
                .topAnchor()
                .constraintEqualToAnchor(&container.topAnchor()),
            scrim
                .leadingAnchor()
                .constraintEqualToAnchor(&container.leadingAnchor()),
            scrim
                .trailingAnchor()
                .constraintEqualToAnchor(&container.trailingAnchor()),
            scrim
                .bottomAnchor()
                .constraintEqualToAnchor(&container.bottomAnchor()),
            dismiss
                .topAnchor()
                .constraintEqualToAnchor(&scrim.topAnchor()),
            dismiss
                .leadingAnchor()
                .constraintEqualToAnchor(&scrim.leadingAnchor()),
            dismiss
                .trailingAnchor()
                .constraintEqualToAnchor(&scrim.trailingAnchor()),
            dismiss
                .bottomAnchor()
                .constraintEqualToAnchor(&scrim.bottomAnchor()),
            drawer
                .topAnchor()
                .constraintEqualToAnchor_constant(&container.topAnchor(), 4.),
            drawer
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&container.trailingAnchor(), -10.),
            drawer
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&container.bottomAnchor(), -10.),
            drawer.widthAnchor().constraintEqualToConstant(360.),
            heading
                .topAnchor()
                .constraintEqualToAnchor_constant(&drawer.topAnchor(), 18.),
            heading
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&drawer.leadingAnchor(), 18.),
            copy.centerYAnchor()
                .constraintEqualToAnchor(&heading.centerYAnchor()),
            copy.trailingAnchor()
                .constraintEqualToAnchor_constant(&refresh.leadingAnchor(), -2.),
            copy.widthAnchor().constraintEqualToConstant(32.),
            copy.heightAnchor().constraintEqualToConstant(32.),
            refresh
                .centerYAnchor()
                .constraintEqualToAnchor(&heading.centerYAnchor()),
            refresh
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&close.leadingAnchor(), -4.),
            refresh.widthAnchor().constraintEqualToConstant(34.),
            refresh.heightAnchor().constraintEqualToConstant(34.),
            close
                .centerYAnchor()
                .constraintEqualToAnchor(&heading.centerYAnchor()),
            close
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&drawer.trailingAnchor(), -8.),
            close.widthAnchor().constraintEqualToConstant(40.),
            close.heightAnchor().constraintEqualToConstant(40.),
            song_title
                .topAnchor()
                .constraintEqualToAnchor_constant(&heading.bottomAnchor(), 8.),
            song_title
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&drawer.leadingAnchor(), 18.),
            song_title
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&drawer.trailingAnchor(), -18.),
            song_artist
                .topAnchor()
                .constraintEqualToAnchor_constant(&song_title.bottomAnchor(), 2.),
            song_artist
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&drawer.leadingAnchor(), 18.),
            song_artist
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&drawer.trailingAnchor(), -18.),
            search
                .topAnchor()
                .constraintEqualToAnchor_constant(&song_artist.bottomAnchor(), 10.),
            search
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&drawer.leadingAnchor(), 16.),
            search
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&drawer.trailingAnchor(), -16.),
            scroll
                .topAnchor()
                .constraintEqualToAnchor_constant(&search.bottomAnchor(), 12.),
            scroll
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&drawer.leadingAnchor(), 16.),
            scroll
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&drawer.trailingAnchor(), -16.),
            scroll
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&drawer.bottomAnchor(), -16.),
            doc.widthAnchor()
                .constraintEqualToAnchor(&scroll.contentView().widthAnchor()),
            stack.topAnchor().constraintEqualToAnchor(&doc.topAnchor()),
            stack
                .leadingAnchor()
                .constraintEqualToAnchor(&doc.leadingAnchor()),
            stack
                .trailingAnchor()
                .constraintEqualToAnchor(&doc.trailingAnchor()),
            stack
                .bottomAnchor()
                .constraintEqualToAnchor(&doc.bottomAnchor()),
            lines_stack
                .widthAnchor()
                .constraintEqualToAnchor(&stack.widthAnchor()),
            body.widthAnchor()
                .constraintEqualToAnchor(&stack.widthAnchor()),
            source
                .widthAnchor()
                .constraintEqualToAnchor(&stack.widthAnchor()),
        ]);

        drawer.setHidden(true);
        scrim.setHidden(true);

        LyricsPanel {
            scrim,
            drawer,
            song_title,
            song_artist,
            search,
            scroll,
            lines_stack,
            body,
            source,
            open: Cell::new(false),
            line_views: RefCell::new(Vec::new()),
            rendered_key: RefCell::new(String::new()),
            last_active: Cell::new(None),
        }
    }

    pub(crate) fn lyrics_visible(&self) -> bool {
        self.ivars()
            .lyrics_panel
            .get()
            .is_some_and(|panel| panel.open.get())
    }

    pub(crate) fn is_lyrics_field(&self, object: &AnyObject) -> bool {
        self.ivars()
            .lyrics_panel
            .get()
            .is_some_and(|panel| std::ptr::eq(AsRef::<AnyObject>::as_ref(&*panel.search), object))
    }

    pub(crate) fn set_lyrics_visible(&self, visible: bool) {
        let Some(panel) = self.ivars().lyrics_panel.get() else {
            return;
        };
        if visible == panel.open.get() {
            return;
        }
        if visible {
            self.set_queue_visible(false);
            self.set_bookmarks_visible(false);
            self.hide_suggestions();
        }
        panel.open.set(visible);
        if !visible {
            self.next_lyrics_generation();
        }
        if visible {
            for view in [panel.scrim.as_ref() as &NSView, panel.drawer.as_ref()] {
                motion::reset(view);
                view.setAlphaValue(1.);
                view.setHidden(false);
            }
            motion::fade_in(&panel.scrim, 0.18);
            motion::spring_in(&panel.drawer, 36., 0.);
            self.refresh_lyrics_panel();
            self.request_music_lyrics(true);
        } else {
            let scrim = panel.scrim.clone();
            let drawer = panel.drawer.clone();
            let fading_scrim = scrim.clone();
            let done_drawer = drawer.clone();
            let this = self.retain();
            motion::slide_out(drawer.as_ref(), 24., 0., 0.14, move || {
                if !this.lyrics_visible() {
                    scrim.setHidden(true);
                    done_drawer.setHidden(true);
                }
                motion::reset(done_drawer.as_ref());
                scrim.setAlphaValue(1.);
                done_drawer.setAlphaValue(1.);
            });
            motion::animate(
                0.14,
                false,
                move || {
                    fading_scrim.animator().setAlphaValue(0.);
                },
                || {},
            );
        }
    }

    pub(crate) fn open_lyrics_with_query(&self, query: &str) {
        self.set_lyrics_visible(true);
        if let Some(panel) = self.ivars().lyrics_panel.get() {
            panel.search.setStringValue(&ns(query));
            self.refresh_lyrics_panel();
            if let Some(window) = self.ivars().window.get() {
                window.makeFirstResponder(Some(&panel.search));
            }
        }
    }

    pub(crate) fn request_music_lyrics(&self, open_tab: bool) {
        if let Some(pane) = self.pane(Mode::Music) {
            run_js(&pane.web, &web::music_lyrics_script(open_tab));
        }
    }

    fn next_lyrics_generation(&self) -> u64 {
        let generation = &self.ivars().lyrics_generation;
        let next = generation.get().wrapping_add(1);
        generation.set(next);
        next
    }

    pub(crate) fn reset_lyrics(&self) {
        self.next_lyrics_generation();
        self.ivars().lyrics.replace(LyricsState::default());
        if self.lyrics_visible() {
            self.refresh_lyrics_panel();
        }
    }

    pub(crate) fn advance_lyrics(&self, seconds: f64) {
        let position = (seconds * 1000.) as u64;
        self.ivars().lyrics_position.set(position);
        if !self.lyrics_visible() {
            return;
        }
        let mut state = self.ivars().lyrics.borrow_mut();
        if state.times.is_empty() {
            return;
        }
        let line = state
            .times
            .partition_point(|&t| t <= position)
            .checked_sub(1);
        if line != state.active_line {
            state.active_line = line;
            drop(state);
            self.refresh_lyrics_panel();
        }
    }

    pub(crate) fn on_lyrics_message(&self, report: web::LyricsReport) {
        let ivars = self.ivars();
        let track = ivars.track.borrow();
        if track.title != report.title
            || track.artist != report.artist
            || track.video_id != report.video_id
        {
            return;
        }
        drop(track);
        let generation = self.next_lyrics_generation();
        let lookup = report.status == "unavailable"
            && report.text.trim().is_empty()
            && self.lyrics_visible()
            && settings::flag(settings::EXTRA_LYRICS);
        if lookup {
            self.lookup_lyrics(
                generation,
                lyrics_sources::Provider::Lrclib,
                report.title.clone(),
                report.artist.clone(),
                report.duration,
            );
        }
        let state = LyricsState {
            video_id: report.video_id,
            title: report.title,
            artist: report.artist,
            text: report.text,
            source: report.source,
            status: if lookup {
                "searching".into()
            } else {
                report.status
            },
            times: vec![],
            synced: report.synced,
            active_line: report.active_line,
        };
        *self.ivars().lyrics.borrow_mut() = state;
        self.refresh_lyrics_panel();
    }

    fn lookup_lyrics(
        &self,
        generation: u64,
        provider: lyrics_sources::Provider,
        title: String,
        artist: String,
        duration: u32,
    ) {
        use lyrics_sources::Provider;
        std::thread::spawn(move || {
            let result = lyrics_sources::lookup(provider, &title, &artist, duration);
            on_main(move |this| {
                let ivars = this.ivars();
                // Recheck consent and track identity before contacting another service.
                if generation != ivars.lyrics_generation.get()
                    || !this.lyrics_visible()
                    || !settings::flag(settings::EXTRA_LYRICS)
                {
                    return;
                }
                if result.is_none() && matches!(provider, Provider::Lrclib) {
                    this.lookup_lyrics(generation, Provider::Ovh, title, artist, duration);
                    return;
                }
                let mut state = ivars.lyrics.borrow_mut();
                if let Some(hit) = result {
                    state.text = hit.text;
                    state.source = hit.source.to_owned();
                    state.synced = !hit.times.is_empty();
                    state.active_line = hit
                        .times
                        .partition_point(|&t| t <= ivars.lyrics_position.get())
                        .checked_sub(1);
                    state.times = hit.times;
                    state.status = "ready".into();
                } else {
                    state.status = "missing".into();
                }
                drop(state);
                this.refresh_lyrics_panel();
            });
        });
    }

    pub(crate) fn copy_lyrics(&self) {
        let text = self.ivars().lyrics.borrow().text.clone();
        if text.trim().is_empty() {
            self.show_notice("No lyrics loaded to copy.");
            return;
        }
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        if board.setString_forType(&ns(&text), unsafe { NSPasteboardTypeString }) {
            self.show_notice("Copied lyrics to clipboard.");
        } else {
            self.show_notice("Couldn't write to the clipboard.");
        }
    }

    pub(crate) fn refresh_lyrics_panel(&self) {
        let Some(panel) = self.ivars().lyrics_panel.get() else {
            return;
        };
        let state = self.ivars().lyrics.borrow().clone();
        let track = self.ivars().track.borrow().clone();
        let title = if !track.title.is_empty() {
            track.title
        } else if !state.title.is_empty() {
            state.title
        } else {
            "No song playing".to_owned()
        };
        let artist = if !track.artist.is_empty() {
            track.artist
        } else {
            state.artist
        };
        panel.song_title.setStringValue(&ns(&title));
        panel.song_artist.setStringValue(&ns(&artist));
        panel.song_artist.setHidden(artist.is_empty());

        let query = panel.search.stringValue().to_string();
        if !state.text.trim().is_empty() {
            let lines = filter_lyrics(&state.text, &query);
            if lines.is_empty() {
                for view in panel.lines_stack.arrangedSubviews().iter() {
                    panel.lines_stack.removeArrangedSubview(&view);
                    view.removeFromSuperview();
                }
                panel.line_views.borrow_mut().clear();
                panel.rendered_key.borrow_mut().clear();
                panel.last_active.set(None);
                panel.lines_stack.setHidden(true);
                panel.body.setHidden(false);
                panel
                    .body
                    .setStringValue(ns_string!("No lyric lines match your search."));
                panel
                    .body
                    .setTextColor(Some(&NSColor::secondaryLabelColor()));
            } else if state.synced && query.trim().is_empty() {
                panel.lines_stack.setHidden(false);
                panel.body.setHidden(true);
                let mtm = self.mtm();
                let key = format!("{}\0{}", state.video_id, state.text);
                let rebuilt = *panel.rendered_key.borrow() != key;
                if rebuilt {
                    for view in panel.lines_stack.arrangedSubviews().iter() {
                        panel.lines_stack.removeArrangedSubview(&view);
                        view.removeFromSuperview();
                    }
                    let mut views = Vec::with_capacity(lines.len().min(1000));
                    for line in lines.iter().take(1000) {
                        let row = NSTextField::wrappingLabelWithString(&ns(line), mtm);
                        row.setSelectable(true);
                        row.setTranslatesAutoresizingMaskIntoConstraints(false);
                        row.setWantsLayer(true);
                        panel.lines_stack.addArrangedSubview(&row);
                        ui::activate(&[row
                            .widthAnchor()
                            .constraintEqualToAnchor(&panel.lines_stack.widthAnchor())]);
                        views.push(row);
                    }
                    *panel.line_views.borrow_mut() = views;
                    *panel.rendered_key.borrow_mut() = key;
                    panel.last_active.set(None);
                    panel.lines_stack.layoutSubtreeIfNeeded();
                }
                let views = panel.line_views.borrow();
                let active_idx = clamped_active_line(views.len(), state.active_line);
                let previous_active = panel.last_active.replace(active_idx);
                let changed_line = rebuilt || previous_active != active_idx;
                let highlight = cinema_bar::accent_alpha(1.);
                let active_font =
                    NSFont::systemFontOfSize_weight(16., unsafe { NSFontWeightSemibold });
                let near_font = NSFont::systemFontOfSize_weight(14., unsafe { NSFontWeightMedium });
                let base_font = NSFont::systemFontOfSize(14.);
                let base_color = NSColor::labelColor();
                for (idx, row) in views.iter().enumerate() {
                    let is_active = active_idx == Some(idx);
                    let distance = active_idx.map(|a| a.abs_diff(idx));
                    let target_alpha = match distance {
                        Some(0) => 1.0,
                        Some(1) => 0.70,
                        Some(2) => 0.48,
                        Some(_) => 0.30,
                        None => 0.78,
                    };
                    row.setFont(Some(if is_active {
                        &active_font
                    } else if distance == Some(1) {
                        &near_font
                    } else {
                        &base_font
                    }));
                    row.setTextColor(Some(if is_active { &highlight } else { &base_color }));
                    if changed_line && !rebuilt {
                        let fading = row.clone();
                        motion::animate(
                            0.24,
                            false,
                            move || fading.animator().setAlphaValue(target_alpha),
                            || {},
                        );
                    } else {
                        row.setAlphaValue(target_alpha);
                    }
                    if is_active && changed_line {
                        motion::scale_in(row, 0.97, 0., -3.);
                    }
                }
                if let Some(idx) = active_idx
                    && changed_line
                    && let Some(row) = views.get(idx)
                {
                    // Smoothly scroll the active lyric toward the upper-middle of the drawer.
                    let clip = panel.scroll.contentView();
                    let row_frame = row
                        .convertRect_toView(row.bounds(), panel.scroll.documentView().as_deref());
                    let clip_h = clip.bounds().size.height;
                    let doc_h = panel
                        .scroll
                        .documentView()
                        .map_or(0., |doc| doc.bounds().size.height);
                    let max_y = (doc_h - clip_h).max(0.);
                    let target_y = (row_frame.origin.y - (clip_h - row_frame.size.height) * 0.38)
                        .clamp(0., max_y);
                    let target_origin = NSPoint::new(0., target_y);
                    if rebuilt {
                        clip.setBoundsOrigin(target_origin);
                    } else {
                        motion::animate(
                            0.32,
                            false,
                            move || clip.animator().setBoundsOrigin(target_origin),
                            || {},
                        );
                    }
                }
            } else {
                for view in panel.lines_stack.arrangedSubviews().iter() {
                    panel.lines_stack.removeArrangedSubview(&view);
                    view.removeFromSuperview();
                }
                panel.line_views.borrow_mut().clear();
                panel.rendered_key.borrow_mut().clear();
                panel.last_active.set(None);
                panel.lines_stack.setHidden(true);
                panel.body.setHidden(false);
                panel.body.setStringValue(&ns(&lines.join("\n")));
                panel.body.setTextColor(Some(&NSColor::labelColor()));
            }
            panel.source.setStringValue(&ns(&state.source));
            panel.source.setHidden(state.source.trim().is_empty());
        } else {
            for view in panel.lines_stack.arrangedSubviews().iter() {
                panel.lines_stack.removeArrangedSubview(&view);
                view.removeFromSuperview();
            }
            panel.line_views.borrow_mut().clear();
            panel.rendered_key.borrow_mut().clear();
            panel.last_active.set(None);
            panel.lines_stack.setHidden(true);
            panel.body.setHidden(false);
            let placeholder = match state.status.as_str() {
                "loading" => "Loading lyrics from YouTube Music…",
                "searching" => "Looking for lyrics on LRCLIB and lyrics.ovh…",
                "missing" => "No lyrics found. Refresh to try again.",
                "unavailable" => {
                    "No lyrics from YouTube Music. Enable extra sources in Settings → Tools."
                }
                _ if title == "No song playing" => {
                    "Play a song in YouTube Music to view its lyrics."
                }
                _ => "Press Refresh to fetch lyrics from YouTube Music.",
            };
            panel.body.setStringValue(&ns(placeholder));
            panel
                .body
                .setTextColor(Some(&NSColor::secondaryLabelColor()));
            panel.source.setStringValue(ns_string!(""));
            panel.source.setHidden(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_lyric_lines_case_insensitively_and_preserves_full_text() {
        let lyrics = "First line\nSecond Chorus Line\nThird line";
        assert_eq!(filter_lyrics(lyrics, "").len(), 3);
        assert_eq!(
            filter_lyrics(lyrics, "chorus"),
            vec!["Second Chorus Line".to_owned()]
        );
        assert!(filter_lyrics(lyrics, "missing").is_empty());
        assert_eq!(clamped_active_line(3, Some(1)), Some(1));
        assert_eq!(clamped_active_line(3, Some(3)), None);
        assert_eq!(clamped_active_line(0, Some(0)), None);
    }
}
