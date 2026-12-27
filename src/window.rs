//! Window construction.

use super::*;
use objc2_app_kit::{NSAnimatablePropertyContainer, NSTrackingArea, NSTrackingAreaOptions};
use objc2_quartz_core::CAAutoresizingMask;

/// Corners of the page card, and of the dimming a drawer lays over it.
pub(crate) const PAGE_RADIUS: f64 = 12.;

impl AppDelegate {
    pub(crate) fn build_window(&self) {
        let mtm = self.mtm();
        let window: Retained<QuietWindow> = unsafe {
            msg_send![
                QuietWindow::alloc(mtm),
                initWithContentRect: NSRect::new(NSPoint::new(0., 0.), NSSize::new(1180., 760.)),
                styleMask: NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable
                    | NSWindowStyleMask::FullSizeContentView,
                backing: NSBackingStoreType::Buffered,
                defer: false
            ]
        };
        let window = window.into_super();
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(ns_string!("DooTube"));
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setTitlebarAppearsTransparent(true);
        window.setBackgroundColor(Some(&cinema_bar::background_color()));
        window.setAppearance(
            NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }).as_deref(),
        );
        // An empty toolbar only sizes the titlebar row the Cinema bar sits in.
        let toolbar = NSToolbar::new(mtm);
        window.setToolbar(Some(&toolbar));
        window.setToolbarStyle(NSWindowToolbarStyle::Unified);
        self.build_menus();

        let content = NSView::new(mtm);
        let panes = self.build_panes();
        let placeholder = ui::Placeholder::new(mtm);
        unsafe {
            placeholder.retry.setTarget(Some(self));
            placeholder.retry.setAction(Some(sel!(reloadPage:)));
        }
        let notice = ui::Notice::new(mtm);
        unsafe {
            notice.close.setTarget(Some(self));
            notice.close.setAction(Some(sel!(hideNotice:)));
            notice.undo.setTarget(Some(self));
            notice.undo.setAction(Some(sel!(undoRemoval:)));
        }
        let auto_next = ui::AutoNextNotice::new(mtm);
        unsafe {
            auto_next.play.setTarget(Some(self));
            auto_next.play.setAction(Some(sel!(playAutoNext:)));
            auto_next.cancel.setTarget(Some(self));
            auto_next.cancel.setAction(Some(sel!(cancelAutoNext:)));
        }
        content.setWantsLayer(true);
        let backdrop = CAGradientLayer::new();
        backdrop.setFrame(content.bounds());
        backdrop.setAutoresizingMask(
            CAAutoresizingMask::LayerWidthSizable | CAAutoresizingMask::LayerHeightSizable,
        );
        backdrop.setStartPoint(NSPoint::new(0., 1.));
        backdrop.setEndPoint(NSPoint::new(0.6, 0.));
        if let Some(layer) = content.layer() {
            layer.addSublayer(&backdrop);
        }
        // Calls a hidden toolbar; the page starts below it, so it never covers a control.
        let edge = NSView::new(mtm);
        edge.setTranslatesAutoresizingMaskIntoConstraints(false);
        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                NSRect::ZERO,
                NSTrackingAreaOptions::MouseEnteredAndExited
                    | NSTrackingAreaOptions::ActiveInKeyWindow
                    | NSTrackingAreaOptions::InVisibleRect,
                Some(self),
                None,
            )
        };
        edge.addTrackingArea(&area);
        let grip = ui::surface(mtm, 1.5, &NSColor::colorWithWhite_alpha(0.9, 0.42));
        grip.setBorderWidth(0.);
        edge.addSubview(&grip);
        ui::activate(&[
            grip.widthAnchor().constraintEqualToConstant(42.),
            grip.heightAnchor().constraintEqualToConstant(3.),
            grip.centerXAnchor()
                .constraintEqualToAnchor(&edge.centerXAnchor()),
            grip.centerYAnchor()
                .constraintEqualToAnchor(&edge.centerYAnchor()),
        ]);
        self.ivars().toolbar_grip.set(grip).ok();
        content.addSubview(&edge);
        // The page is a rounded card inside the tinted frame.
        let container = NSView::new(mtm);
        container.setTranslatesAutoresizingMaskIntoConstraints(false);
        container.setWantsLayer(true);
        if let Some(layer) = container.layer() {
            layer.setCornerRadius(PAGE_RADIUS);
            layer.setMasksToBounds(true);
        }
        let bar = cinema_bar::CinemaBar::new(mtm);
        for (button, action) in [
            (&bar.hide, sel!(toggleToolbar:)),
            (&bar.back, sel!(goBack:)),
            (&bar.forward, sel!(goForward:)),
            (&bar.home, sel!(goHome:)),
            (&bar.youtube, sel!(showYouTube:)),
            (&bar.music, sel!(showMusic:)),
            (&bar.save, sel!(saveCurrentVideo:)),
            (&bar.pip, sel!(togglePictureInPicture:)),
            (&bar.audio_only, sel!(toggleAudioOnly:)),
            (&bar.chapters, sel!(toggleBookmarksDrawer:)),
            (&bar.lyrics, sel!(toggleLyrics:)),
            (&bar.queue, sel!(toggleQueue:)),
            (&bar.account, sel!(showAccountMenu:)),
        ] {
            unsafe {
                button.setTarget(Some(self));
                button.setAction(Some(action));
            }
        }
        bar.search.setSendsWholeSearchString(true);
        unsafe {
            bar.search.setDelegate(Some(ProtocolObject::from_ref(self)));
            bar.search.setTarget(Some(self));
            bar.search.setAction(Some(sel!(searchSubmitted:)));
        }
        let safe = content.safeAreaLayoutGuide();
        content.addSubview(&container);
        content.addSubview(&bar.root);
        // The bar shares the (empty, unified) toolbar row with the traffic lights.
        let tops = [&bar.root, &container as &NSView].map(|view| {
            view.topAnchor()
                .constraintEqualToAnchor(&content.topAnchor())
        });
        tops[1].setConstant(cinema_bar::HEIGHT);
        ui::activate(&tops);
        let _ = self.ivars().toolbar_tops.set(tops);
        ui::activate(&[
            edge.topAnchor()
                .constraintEqualToAnchor(&content.topAnchor()),
            edge.leadingAnchor()
                .constraintEqualToAnchor(&content.leadingAnchor()),
            edge.trailingAnchor()
                .constraintEqualToAnchor(&content.trailingAnchor()),
            edge.heightAnchor()
                .constraintEqualToConstant(toolbar::FRAME),
            bar.root
                .leadingAnchor()
                .constraintEqualToAnchor(&content.leadingAnchor()),
            bar.root
                .trailingAnchor()
                .constraintEqualToAnchor(&content.trailingAnchor()),
            container
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&content.leadingAnchor(), toolbar::FRAME),
            container
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&content.trailingAnchor(), -toolbar::FRAME),
            container
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&content.bottomAnchor(), -toolbar::FRAME),
        ]);
        for pane in &panes {
            pane.web.setFrame(container.bounds());
            pane.web.setAutoresizingMask(
                NSAutoresizingMaskOptions::ViewWidthSizable
                    | NSAutoresizingMaskOptions::ViewHeightSizable,
            );
            pane.web.setTranslatesAutoresizingMaskIntoConstraints(true);
            container.addSubview(&pane.web);
        }
        let suggestions = suggestions::Suggestions::new(mtm, &content, &bar.search_frame);
        let _ = self.ivars().bar.set(bar);
        self.apply_toolbar_appearance();
        let _ = self.ivars().container.set(container.clone());
        let _ = self.ivars().backdrop.set(backdrop);
        content.addSubview(&placeholder.root);
        // Above the page and the overlays added before it.
        content.addSubview_positioned_relativeTo(
            &suggestions.root,
            NSWindowOrderingMode::Above,
            None,
        );
        let _ = self.ivars().suggestions.set(suggestions);
        ui::activate(&[
            placeholder
                .root
                .centerXAnchor()
                .constraintEqualToAnchor(&container.centerXAnchor()),
            placeholder
                .root
                .centerYAnchor()
                .constraintEqualToAnchor(&container.centerYAnchor()),
        ]);
        let scrim = NSBox::new(mtm);
        scrim.setBoxType(NSBoxType::Custom);
        scrim.setTitlePosition(NSTitlePosition::NoTitle);
        scrim.setBorderWidth(0.);
        scrim.setFillColor(&NSColor::colorWithWhite_alpha(0., 0.5));
        scrim.setCornerRadius(PAGE_RADIUS);
        scrim.setTranslatesAutoresizingMaskIntoConstraints(false);
        let dismiss = NSButton::new(mtm);
        dismiss.setTitle(ns_string!(""));
        dismiss.setBordered(false);
        dismiss.setTranslatesAutoresizingMaskIntoConstraints(false);
        unsafe {
            dismiss.setTarget(Some(self));
            dismiss.setAction(Some(sel!(toggleQueue:)));
        }
        scrim.addSubview(&dismiss);
        content.addSubview(&scrim);

        // A floating panel, inset from the window edge, rather than a full-height drawer.
        let drawer = ui::floating(mtm, 18.);
        let title = NSTextField::labelWithString(ns_string!("Up Next"), mtm);
        title.setLineBreakMode(objc2_app_kit::NSLineBreakMode::ByTruncatingTail);
        typography::set(&title, 20., typography::Style::Semibold);
        title.setTranslatesAutoresizingMaskIntoConstraints(false);
        let close = NSButton::new(mtm);
        close.setTitle(ns_string!(""));
        close.setImage(ui::symbol("xmark", "Close Up Next").as_deref());
        close.setBordered(false);
        close.setToolTip(Some(ns_string!("Close Up Next")));
        close.setKeyEquivalent(&ns("\u{1b}"));
        close.setKeyEquivalentModifierMask(NSEventModifierFlags::empty());
        close.setTranslatesAutoresizingMaskIntoConstraints(false);
        unsafe {
            close.setTarget(Some(self));
            close.setAction(Some(sel!(toggleQueue:)));
        }
        let sidebar = self.build_sidebar();
        sidebar.setTranslatesAutoresizingMaskIntoConstraints(false);
        drawer.addSubview(&title);
        self.ivars().queue_title.set(title.clone()).ok();
        drawer.addSubview(&close);
        drawer.addSubview(&sidebar);
        content.addSubview(&drawer);
        content.addSubview(&notice.root);
        let notice_top = notice
            .root
            .topAnchor()
            .constraintEqualToAnchor_constant(&safe.topAnchor(), 10.);
        // Below content hugging: the lower anchor must not stretch the capsule.
        notice_top.setPriority(100.);
        let bottom = notice
            .root
            .bottomAnchor()
            .constraintEqualToAnchor_constant(&safe.bottomAnchor(), -20.);
        self.ivars().notice_bottom.set(bottom).ok();
        // Keep the countdown actionable even when the drawer and its scrim are already open.
        content.addSubview(&auto_next.root);
        ui::activate(&[
            notice
                .root
                .centerXAnchor()
                .constraintEqualToAnchor(&safe.centerXAnchor()),
            notice_top,
            notice
                .root
                .widthAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&safe.widthAnchor(), -40.),
            auto_next
                .root
                .centerXAnchor()
                .constraintEqualToAnchor(&container.centerXAnchor()),
            auto_next
                .root
                .topAnchor()
                .constraintEqualToAnchor_constant(&container.topAnchor(), 12.),
            auto_next
                .root
                .widthAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&container.widthAnchor(), -40.),
        ]);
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
            drawer.widthAnchor().constraintEqualToConstant(340.),
            title
                .topAnchor()
                .constraintEqualToAnchor_constant(&drawer.topAnchor(), 20.),
            title
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&drawer.leadingAnchor(), 20.),
            title
                .trailingAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&close.leadingAnchor(), -4.),
            close
                .centerYAnchor()
                .constraintEqualToAnchor(&title.centerYAnchor()),
            close
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&drawer.trailingAnchor(), -8.),
            close.widthAnchor().constraintEqualToConstant(44.),
            close.heightAnchor().constraintEqualToConstant(44.),
            sidebar
                .topAnchor()
                .constraintEqualToAnchor_constant(&title.bottomAnchor(), 14.),
            sidebar
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&drawer.leadingAnchor(), 16.),
            sidebar
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&drawer.trailingAnchor(), -16.),
            sidebar
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&drawer.bottomAnchor(), -16.),
        ]);
        drawer.setHidden(true);
        scrim.setHidden(true);
        self.ivars().queue_panel.set(drawer).ok();
        self.ivars().queue_scrim.set(scrim).ok();
        let bookmarks_panel = self.build_bookmarks_panel(&content, &container);
        self.ivars().bookmarks_panel.set(bookmarks_panel).ok();
        let lyrics_panel = self.build_lyrics_panel(&content, &container);
        self.ivars().lyrics_panel.set(lyrics_panel).ok();
        window.setContentView(Some(&content));

        window.setContentMinSize(NSSize::new(820., 480.));
        window.setContentSize(NSSize::new(1180., 760.));
        window.center();
        window.setFrameUsingName(ns_string!("DooTubeMainWindow"));
        window.setFrameAutosaveName(ns_string!("DooTubeMainWindow"));
        window.setDelegate(Some(ProtocolObject::from_ref(self)));

        let ivars = self.ivars();
        ivars.window.set(window.clone()).ok();
        self.tint_frame();
        self.apply_toolbar_hidden();
        ivars.panes.set(panes).ok();
        ivars.placeholder.set(placeholder).ok();
        ivars.notice.set(notice).ok();
        ivars.auto_next_notice.set(auto_next).ok();
        self.update_account_ui();
        window.makeKeyAndOrderFront(None);
        // AppKit would start with the search field focused, and so outlined; ⌘L focuses it.
        window.makeFirstResponder(None);

        let cookies = unsafe { WKWebsiteDataStore::defaultDataStore(mtm).httpCookieStore() };
        unsafe { cookies.addObserver(ProtocolObject::from_ref(self)) };
        self.refresh_sign_in_state();

        if let Err(error) = ivars.queue.borrow().as_ref() {
            self.show_sticky_notice(&format!(
                "Up Next couldn't be read and was left untouched. {error}"
            ));
        }
        let args: Vec<String> = std::env::args().skip(1).collect();
        // A link that launched DooTube from another app wins over the command line.
        let initial = ivars
            .pending_links
            .take()
            .pop()
            .unwrap_or_else(|| args.join(" "));
        if initial.trim().is_empty() || !self.navigate(&initial) {
            self.switch_mode(self.start_mode());
        }
    }

    pub(crate) fn set_queue_visible(&self, visible: bool) {
        if visible {
            self.cancel_auto_next();
            self.set_bookmarks_visible(false);
            self.set_lyrics_visible(false);
        }
        let ivars = self.ivars();
        let was_visible = ivars.queue_open.replace(visible);
        let (Some(panel), Some(scrim)) = (ivars.queue_panel.get(), ivars.queue_scrim.get()) else {
            return;
        };
        if visible && !was_visible {
            // Springs in from the right edge while the scrim fades up.
            for view in [panel as &NSView, scrim] {
                motion::reset(view);
                view.setAlphaValue(1.);
                view.setHidden(false);
            }
            motion::spring_in(panel, 44., 0.);
            motion::fade_in(scrim, 0.18);
        } else if !visible && was_visible {
            let (panel, scrim, this) = (panel.clone(), scrim.clone(), self.retain());
            let (done_panel, done_scrim) = (panel.clone(), scrim.clone());
            motion::slide_out(panel.as_ref(), 28., 0., 0.14, move || {
                if !this.ivars().queue_open.get() {
                    done_panel.setHidden(true);
                    done_scrim.setHidden(true);
                }
                motion::reset(done_panel.as_ref());
                done_panel.setAlphaValue(1.);
                done_scrim.setAlphaValue(1.);
            });
            motion::animate(
                0.14,
                false,
                move || {
                    scrim.animator().setAlphaValue(0.);
                },
                || {},
            );
        }
        if visible {
            if let (Some(window), Some(table)) = (ivars.window.get(), ivars.sidebar.get()) {
                window.makeFirstResponder(Some(table));
            }
        } else if was_visible {
            if let (Some(window), Some(bar)) = (ivars.window.get(), ivars.bar.get())
                && !self.toolbar_tucked()
            {
                window.makeFirstResponder(Some(&bar.queue));
            } else if let (Some(window), Some(pane)) = (ivars.window.get(), self.active()) {
                window.makeFirstResponder(Some(&pane.web));
            }
        }
    }

    pub(crate) fn build_panes(&self) -> [Pane; 2] {
        let mtm = self.mtm();
        let config = unsafe { WKWebViewConfiguration::new(mtm) };
        unsafe {
            config.setMediaTypesRequiringUserActionForPlayback(WKAudiovisualMediaTypes::All);
            // Safari's application name: YouTube then follows the system appearance.
            config.setApplicationNameForUserAgent(Some(ns_string!("Version/27.0 Safari/605.1.15")));
            // Page fullscreen uses DooTube's native-window shim instead of WebKit's handoff.
            config.preferences().setElementFullscreenEnabled(false);
            let controller = config.userContentController();
            playback::install_page_scripts(&controller, mtm);
            controller.addScriptMessageHandler_contentWorld_name(
                ProtocolObject::from_ref(self),
                &power::world(mtm),
                ns_string!("dootubeTools"),
            );
            controller.addScriptMessageHandler_name(
                ProtocolObject::from_ref(self),
                &ns(web::MESSAGE_HANDLER),
            );
        }
        // Both panes share the configuration, so they share the default website data store and sign-in.
        Mode::ALL.map(|_| {
            let web: Retained<PageWebView> = unsafe {
                msg_send![
                    PageWebView::alloc(mtm),
                    initWithFrame: NSRect::new(NSPoint::new(0., 0.), NSSize::new(960., 700.)),
                    configuration: &*config
                ]
            };
            let web = web.into_super();
            unsafe {
                web.setNavigationDelegate(Some(ProtocolObject::from_ref(self)));
                web.setUIDelegate(Some(ProtocolObject::from_ref(self)));
                web.setAllowsBackForwardNavigationGestures(true);
            }
            web.setHidden(true);
            for key in OBSERVED_WEB_KEYS {
                let _: () = unsafe {
                    msg_send![
                        &*web,
                        addObserver: self,
                        forKeyPath: &*ns(key),
                        options: 0usize,
                        context: std::ptr::null_mut::<c_void>()
                    ]
                };
            }
            Pane::new(web)
        })
    }

    /// The source list, with the Now Playing card pinned below it.
    pub(crate) fn build_sidebar(&self) -> Retained<NSView> {
        let mtm = self.mtm();
        let frame = NSRect::new(NSPoint::new(0., 0.), NSSize::new(220., 700.));
        let table = NSTableView::initWithFrame(NSTableView::alloc(mtm), frame);
        table.setStyle(NSTableViewStyle::FullWidth);
        table.setBackgroundColor(&NSColor::clearColor());
        table.setRowHeight(56.);
        table.setHeaderView(None);
        table.setFloatsGroupRows(false);
        table.setAllowsEmptySelection(true);
        table.setColumnAutoresizingStyle(
            NSTableViewColumnAutoresizingStyle::LastColumnOnlyAutoresizingStyle,
        );
        let column =
            NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), ns_string!("main"));
        column.setResizingMask(NSTableColumnResizingOptions::AutoresizingMask);
        table.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        table.addTableColumn(&column);
        table.sizeLastColumnToFit();
        unsafe {
            table.setDataSource(Some(ProtocolObject::from_ref(self)));
            table.setDelegate(Some(ProtocolObject::from_ref(self)));
            table.setTarget(Some(self));
            table.setAction(Some(sel!(sidebarClicked:)));
        }
        let menu = ui::menu(mtm, "Up Next");
        for item in [
            Some(ui::menu_item(
                mtm,
                "Open",
                Some(sel!(openSaved:)),
                "",
                Some(self),
            )),
            None,
            Some(ui::menu_item(
                mtm,
                "Move Up",
                Some(sel!(moveSavedUp:)),
                "",
                Some(self),
            )),
            Some(ui::menu_item(
                mtm,
                "Move Down",
                Some(sel!(moveSavedDown:)),
                "",
                Some(self),
            )),
            None,
            Some(ui::menu_item(
                mtm,
                "Remove from Up Next",
                Some(sel!(removeSaved:)),
                "",
                Some(self),
            )),
        ] {
            match item {
                Some(item) => {
                    item.setTag(CONTEXT_TAG);
                    menu.addItem(&item);
                }
                None => menu.addItem(&NSMenuItem::separatorItem(mtm)),
            }
        }
        unsafe { table.setMenu(Some(&menu)) };
        // Up Next rows reorder by dragging within the sidebar and drag out as video links.
        table.registerForDraggedTypes(&NSArray::from_retained_slice(&[ns(UP_NEXT_DRAG_TYPE)]));
        table.setDraggingSourceOperationMask_forLocal(NSDragOperation::Move, true);
        table.setDraggingSourceOperationMask_forLocal(NSDragOperation::Copy, false);
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), frame);
        scroll.setDocumentView(Some(&table));
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setDrawsBackground(false);
        // Keep the single column as wide as the sidebar so long titles truncate at its edge.
        let clip = scroll.contentView();
        clip.setPostsFrameChangedNotifications(true);
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                self,
                sel!(sidebarResized:),
                Some(NSViewFrameDidChangeNotification),
                Some(&clip),
            );
        }
        self.ivars().sidebar.set(table).ok();
        let card = ui::NowPlayingCard::new(mtm);
        for (button, action) in [
            (&card.artwork, sel!(resumeMusic:)),
            (&card.previous, sel!(musicPrevious:)),
            (&card.play_pause, sel!(musicPlayPause:)),
            (&card.next, sel!(musicNext:)),
        ] {
            unsafe {
                button.setTarget(Some(self));
                button.setAction(Some(action));
            }
        }
        let column = NSStackView::new(mtm);
        column.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        column.setSpacing(0.);
        column.addArrangedSubview(&scroll);
        column.addArrangedSubview(&card.root);
        ui::activate(&[
            scroll
                .widthAnchor()
                .constraintEqualToAnchor(&column.widthAnchor()),
            card.root
                .widthAnchor()
                .constraintEqualToAnchor(&column.widthAnchor()),
        ]);
        self.ivars().now_playing.set(card).ok();
        column.into_super()
    }

    pub(crate) fn build_menus(&self) {
        let mtm = self.mtm();
        let app = NSApplication::sharedApplication(mtm);
        let target: &AnyObject = self.as_ref();
        let item =
            |title: &str, action, key: &str| ui::menu_item(mtm, title, Some(action), key, None);
        let mine = |title: &str, action, key: &str| {
            ui::menu_item(mtm, title, Some(action), key, Some(target))
        };
        // A submenu whose items share `action` and are told apart by their tags.
        let tagged_submenu = |title: &str, action, choices: Vec<(&str, NSInteger)>| {
            let items = choices
                .into_iter()
                .map(|(title, tag)| {
                    let item = mine(title, action, "");
                    item.setTag(tag);
                    Some(item)
                })
                .collect();
            ui::submenu(mtm, title, items).0
        };
        let with_mods = |item: Retained<NSMenuItem>, mods: NSEventModifierFlags| {
            item.setKeyEquivalentModifierMask(mods);
            item
        };
        let main = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Main"));
        ui::add_menu(
            mtm,
            &main,
            "DooTube",
            vec![
                Some(item(
                    "About DooTube",
                    sel!(orderFrontStandardAboutPanel:),
                    "",
                )),
                Some(mine("Check for Updates…", sel!(checkForUpdates:), "")),
                None,
                Some(mine("Settings…", sel!(showSettings:), ",")),
                None,
                Some(mine("Sign In to YouTube…", sel!(signIn:), "")),
                Some(mine("Sign Out of YouTube", sel!(signOut:), "")),
                None,
                Some(item("Hide DooTube", sel!(hide:), "h")),
                Some(with_mods(
                    item("Hide Others", sel!(hideOtherApplications:), "h"),
                    NSEventModifierFlags::Option | NSEventModifierFlags::Command,
                )),
                Some(item("Show All", sel!(unhideAllApplications:), "")),
                None,
                Some(item("Quit DooTube", sel!(terminate:), "q")),
            ],
        );
        ui::add_menu(
            mtm,
            &main,
            "File",
            vec![
                Some(mine("Search…", sel!(focusSearch:), "l")),
                Some(mine("Command Palette…", sel!(showCommandPalette:), "k")),
                Some(mine("Open in Browser", sel!(openBrowser:), "")),
                Some(mine("Pin Music Page", sel!(toggleMusicPin:), "d")),
                Some(mine("Bookmark Timestamp…", sel!(bookmarkTimestamp:), "b")),
                Some(mine(
                    "Copy Chapters & Bookmarks as Markdown",
                    sel!(copyBookmarksMarkdown:),
                    "",
                )),
                Some(mine(
                    "Export Chapters & Bookmarks as Markdown…",
                    sel!(exportBookmarksMarkdown:),
                    "",
                )),
                None,
                Some(mine("Import Lists…", sel!(importLists:), "")),
                Some(mine("Export Lists…", sel!(exportLists:), "")),
                None,
                Some(mine(
                    "Import Tool Settings…",
                    sel!(importPowerSettings:),
                    "",
                )),
                Some(mine(
                    "Export Tool Settings…",
                    sel!(exportPowerSettings:),
                    "",
                )),
                None,
                Some(item("Close Window", sel!(performClose:), "w")),
            ],
        );
        ui::add_menu(
            mtm,
            &main,
            "Edit",
            vec![
                Some(item("Undo", sel!(undo:), "z")),
                Some(item("Redo", sel!(redo:), "Z")),
                None,
                Some(item("Cut", sel!(cut:), "x")),
                Some(item("Copy", sel!(copy:), "c")),
                Some(item("Paste", sel!(paste:), "v")),
                Some(item("Select All", sel!(selectAll:), "a")),
            ],
        );
        let control_command = NSEventModifierFlags::Control | NSEventModifierFlags::Command;
        let option_command_early = NSEventModifierFlags::Option | NSEventModifierFlags::Command;
        ui::add_menu(
            mtm,
            &main,
            "View",
            vec![
                Some(mine("YouTube", sel!(showYouTube:), "1")),
                Some(mine("YouTube Music", sel!(showMusic:), "2")),
                Some(mine("Continue Listening", sel!(continueListening:), "")),
                None,
                Some(with_mods(
                    mine("Show Up Next", sel!(toggleQueue:), "s"),
                    control_command,
                )),
                Some(mine(
                    "Chapters & Bookmarks",
                    sel!(toggleBookmarksDrawer:),
                    "B",
                )),
                Some(with_mods(
                    mine("Music Lyrics", sel!(toggleLyrics:), "l"),
                    control_command,
                )),
                Some(mine(
                    "Show Music in Menu Bar",
                    sel!(toggleMusicMenuBar:),
                    "",
                )),
                Some(with_mods(
                    mine("Mini Player", sel!(toggleMiniPlayer:), "m"),
                    control_command,
                )),
                None,
                Some(mine("Back", sel!(goBack:), "[")),
                Some(mine("Forward", sel!(goForward:), "]")),
                Some(mine("Home", sel!(goHome:), "H")),
                Some(mine("Reload Page", sel!(reloadPage:), "r")),
                None,
                Some(with_mods(
                    mine("Picture in Picture", sel!(togglePictureInPicture:), "p"),
                    control_command,
                )),
                Some(mine("Focus Mode", sel!(toggleFocus:), "F")),
                Some(with_mods(
                    mine("Hide Toolbar", sel!(toggleToolbar:), "t"),
                    option_command_early,
                )),
                None,
                Some(with_mods(
                    item("Enter Full Screen", sel!(toggleFullScreen:), "f"),
                    control_command,
                )),
            ],
        );
        ui::add_menu(
            mtm,
            &main,
            "Controls",
            vec![
                Some(mine("Play", sel!(musicPlayPause:), "p")),
                None,
                Some(mine("Next", sel!(musicNext:), "\u{F703}")),
                Some(mine("Previous", sel!(musicPrevious:), "\u{F702}")),
                None,
                Some(mine(
                    "Play Up Next Automatically",
                    sel!(toggleAutoNext:),
                    "",
                )),
                Some(mine(
                    "Resume Videos Where You Left Off",
                    sel!(toggleResume:),
                    "",
                )),
                Some(with_mods(
                    mine("Audio-Only Mode", sel!(toggleAudioOnly:), "a"),
                    option_command_early,
                )),
                None,
                Some(with_mods(
                    mine("Speed Up", sel!(speedUp:), "."),
                    NSEventModifierFlags::Option | NSEventModifierFlags::Command,
                )),
                Some(with_mods(
                    mine("Slow Down", sel!(slowDown:), ","),
                    NSEventModifierFlags::Option | NSEventModifierFlags::Command,
                )),
                Some(with_mods(
                    mine("Normal Speed", sel!(normalSpeed:), "0"),
                    NSEventModifierFlags::Option | NSEventModifierFlags::Command,
                )),
                Some(tagged_submenu(
                    "Video Quality",
                    sel!(setQuality:),
                    web::QUALITIES
                        .iter()
                        .enumerate()
                        .map(|(index, (title, _))| (*title, index as NSInteger))
                        .collect(),
                )),
                None,
                Some(with_mods(
                    mine("Set Loop Start", sel!(loopStart:), "["),
                    option_command_early,
                )),
                Some(with_mods(
                    mine("Set Loop End", sel!(loopEnd:), "]"),
                    option_command_early,
                )),
                Some(with_mods(
                    mine("Clear Loop", sel!(loopClear:), "\\"),
                    option_command_early,
                )),
                None,
                Some(with_mods(
                    mine("Capture Frame", sel!(captureFrame:), "c"),
                    option_command_early,
                )),
                Some(tagged_submenu(
                    "Sleep Timer",
                    sel!(setSleepTimer:),
                    playback::SLEEP_CHOICES.to_vec(),
                )),
            ],
        );
        let option_command = NSEventModifierFlags::Option | NSEventModifierFlags::Command;
        ui::add_menu(
            mtm,
            &main,
            "Up Next",
            vec![
                Some(mine("Save Current Video", sel!(saveCurrentVideo:), "s")),
                None,
                Some(with_mods(
                    mine("Move Up", sel!(moveSavedUp:), "\u{F700}"),
                    option_command,
                )),
                Some(with_mods(
                    mine("Move Down", sel!(moveSavedDown:), "\u{F701}"),
                    option_command,
                )),
                None,
                Some(mine("Remove from Up Next", sel!(removeSaved:), "\u{8}")),
                Some(mine("Undo Last Removal", sel!(undoRemoval:), "")),
                None,
                Some({
                    let (holder, menu) = ui::submenu(mtm, "Lists", vec![]);
                    self.ivars().lists_menu.set(menu).ok();
                    holder
                }),
            ],
        );
        let window_menu = ui::add_menu(
            mtm,
            &main,
            "Window",
            vec![
                Some(item("Minimize", sel!(performMiniaturize:), "m")),
                Some(item("Zoom", sel!(performZoom:), "")),
                None,
                Some(item("Bring All to Front", sel!(arrangeInFront:), "")),
            ],
        );
        app.setMainMenu(Some(&main));
        self.update_lists();
        app.setWindowsMenu(Some(&window_menu));
    }
}
