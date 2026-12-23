use objc2::{AllocAnyThread, DefinedClass, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_app_kit::{
    NSAccessibility, NSBox, NSBoxType, NSButton, NSColor, NSControl, NSEvent, NSFont,
    NSFontWeightMedium, NSFontWeightSemibold, NSImage, NSImageScaling, NSImageSymbolConfiguration,
    NSLayoutConstraint, NSLayoutConstraintOrientation, NSResponder, NSSearchField, NSStackView,
    NSTextAlignment, NSTextField, NSTrackingArea, NSTrackingAreaOptions,
    NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{MainThreadMarker, NSNotification, NSObject, NSPoint, NSRect, NSSize};
use objc2_quartz_core::CALayer;
use std::cell::{Cell, RefCell};

use crate::{
    ui::{self, activate, circular_image, ns, symbol},
    web::Mode,
};

// Deep obsidian-navy base for the native chrome.
pub fn background_color() -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(0.043, 0.055, 0.078, 1.)
}

/// Floating surfaces: the Up Next, Chapters & Bookmarks, Lyrics panels, notices, and suggestions.
pub fn raised_color() -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(0.059, 0.082, 0.133, 1.)
}

/// Surfaces that float over the page: the raised color in the accent's light.
pub fn floating_color() -> Retained<NSColor> {
    raised_color()
        .blendedColorWithFraction_ofColor(0.2, &accent_alpha(1.))
        .unwrap_or_else(raised_color)
}

/// Saved items keep their violet highlight in the default cyan theme.
pub fn highlight_color() -> Retained<NSColor> {
    if accent() == BRAND_CYAN {
        NSColor::colorWithSRGBRed_green_blue_alpha(0.639, 0.522, 1.0, 1.)
    } else {
        accent_alpha(1.)
    }
}

/// Amber for warning and error notices.
pub fn warm_color() -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(0.949, 0.722, 0.294, 1.)
}

/// One-point edge of controls and floating surfaces.
pub fn hairline_color() -> Retained<NSColor> {
    accent_alpha(0.15)
}

/// Default crystal cyan accent.
pub const BRAND_CYAN: (f64, f64, f64) = (0.220, 0.780, 1.0);

/// Teal preset accent.
pub const TEAL: (f64, f64, f64) = (0.271, 0.878, 0.796);

thread_local! {
    /// The current preset, custom color, or accent sampled from what's playing.
    static ACCENT: Cell<(f64, f64, f64)> = const { Cell::new(BRAND_CYAN) };
}

pub fn accent() -> (f64, f64, f64) {
    ACCENT.with(Cell::get)
}

/// The accent at `alpha` for selection, focus, and playback.
pub fn accent_alpha(alpha: f64) -> Retained<NSColor> {
    crate::motion::color(accent(), alpha)
}

fn search_border(view: &NSBox, focused: bool) {
    let color = if focused {
        accent_alpha(0.85)
    } else {
        hairline_color()
    };
    crate::motion::border_transition(view, &color, 0.18);
    view.setBorderColor(&color);
}

/// Resting tint of toolbar glyphs: crisp icy white.
fn icon_color() -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(0.89, 0.95, 1.0, 0.9)
}

fn ink_color() -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(0.937, 0.965, 1.0, 1.)
}

pub struct CinemaBar {
    pub root: Retained<NSBox>,
    pub back: Retained<NSButton>,
    pub forward: Retained<NSButton>,
    pub home: Retained<NSButton>,
    pub youtube: Retained<NSButton>,
    pub music: Retained<NSButton>,
    pub save: Retained<NSButton>,
    pub pip: Retained<NSButton>,
    pub audio_only: Retained<NSButton>,
    pub chapters: Retained<NSButton>,
    pub lyrics: Retained<NSButton>,
    pub queue: Retained<NSButton>,
    pub account: Retained<NSButton>,
    pub search: Retained<NSSearchField>,
    /// The surface around `search`; the suggestions list hangs under it.
    pub search_frame: Retained<NSBox>,
    left: Retained<NSStackView>,
    actions: Retained<NSStackView>,
    action_group: Retained<NSBox>,
    /// The surface behind the bar while it floats over the page.
    float: Retained<NSBox>,
    pub hide: Retained<NSButton>,
    search_margins: [Retained<NSLayoutConstraint>; 2],
    nav: Retained<NSStackView>,
    save_pill: Retained<HoverBox>,
    pip_pill: Retained<HoverBox>,
    audio_only_pill: Retained<HoverBox>,
    chapters_pill: Retained<HoverBox>,
    lyrics_pill: Retained<HoverBox>,
    count: Retained<NSTextField>,
    show_count: Cell<bool>,
    show_tools: Cell<bool>,
    audio_only_on: Cell<bool>,
    current_mode: Cell<Mode>,
    youtube_pill: Retained<NSBox>,
    music_pill: Retained<NSBox>,
    /// The highlight that slides behind the selected section.
    indicator: Retained<NSBox>,
    indicator_constraints: RefCell<Vec<Retained<objc2_app_kit::NSLayoutConstraint>>>,
    switch: Retained<NSView>,
    /// Bars beside Music that dance while it plays.
    equalizer: Retained<NSStackView>,
    bars: Vec<Retained<NSBox>>,
}

/// Height of the bar, which shares its row with the window's traffic lights.
pub const HEIGHT: f64 = 52.;
const CONTROL_HEIGHT: f64 = 34.;
const CONTROL_RADIUS: f64 = 8.;
const FLOAT_RADIUS: f64 = 13.;

impl CinemaBar {
    /// Navigation and section switch on the left, search in the middle, video actions on the right.
    pub fn new(mtm: MainThreadMarker) -> Self {
        let root = NSBox::new(mtm);
        root.setBoxType(NSBoxType::Custom);
        root.setBorderWidth(0.);
        root.setTitlePosition(objc2_app_kit::NSTitlePosition::NoTitle);
        root.setFillColor(&NSColor::clearColor());
        root.setContentViewMargins(NSSize::new(0., 0.));
        root.setTranslatesAutoresizingMaskIntoConstraints(false);

        let back = icon_button(mtm, "chevron.left", "Back");
        let forward = icon_button(mtm, "chevron.right", "Forward");
        let home = icon_button(mtm, "house", "Home");
        home.setToolTip(Some(&ns("Home (⇧⌘H)")));
        let nav = horizontal(mtm, 2.);
        nav.addArrangedSubview(&hover_pill(mtm, &back));
        nav.addArrangedSubview(&hover_pill(mtm, &forward));

        // A shared highlight sits behind the current section.
        let youtube = mode_button(mtm, "YouTube");
        let music = mode_button(mtm, "Music");
        let youtube_pill = mode_pill(mtm, &youtube);
        let music_pill = mode_pill(mtm, &music);
        let bars: Vec<Retained<NSBox>> = (0..3)
            .map(|_| {
                let bar = ui::surface(mtm, 1.25, &accent_alpha(0.95));
                bar.setBorderWidth(0.);
                activate(&[
                    bar.widthAnchor().constraintEqualToConstant(2.5),
                    bar.heightAnchor().constraintEqualToConstant(12.),
                ]);
                bar
            })
            .collect();
        let equalizer = horizontal(mtm, 2.);
        equalizer.setAlignment(objc2_app_kit::NSLayoutAttribute::Bottom);
        for bar in &bars {
            equalizer.addArrangedSubview(bar);
        }
        equalizer.setToolTip(Some(&ns("YouTube Music is playing")));
        equalizer.setHidden(true);
        let modes = horizontal(mtm, 4.);
        modes.addArrangedSubview(&youtube_pill);
        modes.addArrangedSubview(&music_pill);
        modes.addArrangedSubview(&equalizer);
        let switch = NSView::new(mtm);
        switch.setTranslatesAutoresizingMaskIntoConstraints(false);
        switch.addSubview(&modes);
        let indicator = ui::surface(mtm, CONTROL_RADIUS, &accent_alpha(0.15));
        indicator.setBorderWidth(0.);
        switch.addSubview_positioned_relativeTo(
            &indicator,
            objc2_app_kit::NSWindowOrderingMode::Below,
            None,
        );
        activate(&[
            modes
                .leadingAnchor()
                .constraintEqualToAnchor(&switch.leadingAnchor()),
            modes
                .trailingAnchor()
                .constraintEqualToAnchor(&switch.trailingAnchor()),
            modes
                .topAnchor()
                .constraintEqualToAnchor(&switch.topAnchor()),
            modes
                .bottomAnchor()
                .constraintEqualToAnchor(&switch.bottomAnchor()),
        ]);

        // The field draws nothing itself; its containing surface is the visible control.
        let search = FocusSearchField::new(mtm).into_super();
        search.setPlaceholderString(Some(&ns("Search YouTube")));
        search.setToolTip(Some(&ns("Search YouTube")));
        search.setAccessibilityLabel(Some(&ns("Search YouTube")));
        search.setFont(Some(&NSFont::systemFontOfSize(14.5)));
        search.setBezeled(false);
        search.setDrawsBackground(false);
        search.setFocusRingType(objc2_app_kit::NSFocusRingType::None);
        search.setTranslatesAutoresizingMaskIntoConstraints(false);
        // Without its bezel the field draws its own magnifier over the text.
        if let Some(cell) = search
            .cell()
            .and_then(|cell| cell.downcast::<objc2_app_kit::NSSearchFieldCell>().ok())
        {
            cell.setSearchButtonCell(None);
        }
        let glyph = objc2_app_kit::NSImageView::new(mtm);
        glyph.setImage(symbol("magnifyingglass", "Search").as_deref());
        glyph.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
        glyph.setTranslatesAutoresizingMaskIntoConstraints(false);
        let search_frame = ui::surface(mtm, CONTROL_RADIUS, &accent_alpha(0.07));
        search_frame.addSubview(&glyph);
        search_frame.addSubview(&search);

        let save = icon_button(mtm, "plus.circle", "Save video");
        let pip = icon_button(mtm, "pip", "Picture in Picture");
        let audio_only = icon_button(mtm, "headphones", "Audio-Only Mode");
        let chapters = icon_button(mtm, "book", "Chapters & Bookmarks");
        let lyrics = icon_button(mtm, "quote.bubble", "Music Lyrics");
        let queue = icon_button(mtm, "play.square.stack", "Up Next");
        let count = NSTextField::labelWithString(&ns("0"), mtm);
        count.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(
            13.,
            unsafe { NSFontWeightSemibold },
        )));
        count.setTextColor(Some(&highlight_color()));
        count.setAlignment(NSTextAlignment::Center);
        count.setAccessibilityLabel(Some(&ns("Queued items")));
        let account = icon_button(mtm, "person.crop.circle", "Account");

        let save_pill = hover_pill(mtm, &save);
        let pip_pill = hover_pill(mtm, &pip);
        let audio_only_pill = hover_pill(mtm, &audio_only);
        let chapters_pill = hover_pill(mtm, &chapters);
        let lyrics_pill = hover_pill(mtm, &lyrics);
        let hide = icon_button(mtm, "", "");
        let left = horizontal(mtm, 12.);
        left.addArrangedSubview(&hover_pill(mtm, &hide));
        left.addArrangedSubview(&nav);
        left.addArrangedSubview(&hover_pill(mtm, &home));
        left.addArrangedSubview(&switch);

        // One quiet surface for media actions; the account stays separate.
        let actions = horizontal(mtm, 6.);
        actions.addArrangedSubview(&save_pill);
        actions.addArrangedSubview(&pip_pill);
        actions.addArrangedSubview(&audio_only_pill);
        actions.addArrangedSubview(&chapters_pill);
        actions.addArrangedSubview(&lyrics_pill);
        actions.addArrangedSubview(&hover_pill(mtm, &queue));
        actions.addArrangedSubview(&count);
        let group = ui::surface(mtm, CONTROL_RADIUS + 2., &accent_alpha(0.07));
        group.setBorderWidth(0.);
        group.addSubview(&actions);
        activate(&[
            actions
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&group.leadingAnchor(), 4.),
            actions
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&group.trailingAnchor(), -4.),
            actions
                .topAnchor()
                .constraintEqualToAnchor_constant(&group.topAnchor(), 2.),
            actions
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&group.bottomAnchor(), -2.),
        ]);
        let right = horizontal(mtm, 10.);
        right.addArrangedSubview(&group);
        right.addArrangedSubview(&hover_pill(mtm, &account));
        let float = ui::floating(mtm, FLOAT_RADIUS);
        float.setHidden(true);
        for view in [&float as &NSView, &left, &right, &search_frame] {
            root.addSubview(view);
        }
        let height = root.heightAnchor().constraintEqualToConstant(HEIGHT);
        // Keep both preferences below AppKit's window-size priority (500).
        let centered = search_frame
            .centerXAnchor()
            .constraintEqualToAnchor(&root.centerXAnchor());
        centered.setPriority(480.);
        let wide = search_frame.widthAnchor().constraintEqualToConstant(480.);
        wide.setPriority(490.);
        let search_margins = [
            search_frame
                .leadingAnchor()
                .constraintGreaterThanOrEqualToAnchor_constant(&left.trailingAnchor(), 16.),
            search_frame
                .trailingAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&right.leadingAnchor(), -16.),
        ];
        activate(&search_margins);
        for view in [&search as &NSView, &search_frame] {
            view.setContentCompressionResistancePriority_forOrientation(
                250.,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        activate(&[
            height,
            centered,
            wide,
            // Clears the traffic lights, which sit in this row.
            left.leadingAnchor()
                .constraintEqualToAnchor_constant(&root.leadingAnchor(), 88.),
            left.centerYAnchor()
                .constraintEqualToAnchor(&root.centerYAnchor()),
            right
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&root.trailingAnchor(), -12.),
            right
                .centerYAnchor()
                .constraintEqualToAnchor(&root.centerYAnchor()),
            search_frame
                .centerYAnchor()
                .constraintEqualToAnchor(&root.centerYAnchor()),
            search_frame
                .heightAnchor()
                .constraintEqualToConstant(CONTROL_HEIGHT),
            search_frame
                .widthAnchor()
                .constraintGreaterThanOrEqualToConstant(140.),
            search_frame
                .widthAnchor()
                .constraintLessThanOrEqualToConstant(480.),
            glyph
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&search_frame.leadingAnchor(), 13.),
            glyph
                .centerYAnchor()
                .constraintEqualToAnchor(&search_frame.centerYAnchor()),
            glyph.widthAnchor().constraintEqualToConstant(17.),
            search
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&glyph.trailingAnchor(), 7.),
            search
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&search_frame.trailingAnchor(), -10.),
            search
                .centerYAnchor()
                .constraintEqualToAnchor(&search_frame.centerYAnchor()),
            float
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&root.leadingAnchor(), 8.),
            float
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&root.trailingAnchor(), -8.),
            float
                .topAnchor()
                .constraintEqualToAnchor_constant(&root.topAnchor(), 4.),
            float
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&root.bottomAnchor(), -4.),
        ]);
        let bar = Self {
            indicator,
            indicator_constraints: RefCell::new(Vec::new()),
            switch,
            equalizer,
            bars,
            root,
            back,
            forward,
            home,
            youtube,
            music,
            save,
            pip,
            audio_only,
            chapters,
            lyrics,
            queue,
            account,
            search,
            search_frame,
            left,
            actions,
            action_group: group,
            float,
            hide,
            search_margins,
            nav,
            save_pill,
            pip_pill,
            audio_only_pill,
            chapters_pill,
            lyrics_pill,
            count,
            show_count: Cell::new(true),
            show_tools: Cell::new(true),
            audio_only_on: Cell::new(false),
            current_mode: Cell::new(Mode::YouTube),
            youtube_pill,
            music_pill,
        };
        bar.set_floating(false);
        bar.set_mode(Mode::YouTube, false);
        bar.set_saved(None);
        bar.set_queue_count(0);
        bar.set_navigation(false, false);
        bar
    }

    /// Selects a section and optionally slides the highlight into place.
    pub fn set_mode(&self, mode: Mode, animated: bool) {
        self.current_mode.set(mode);
        self.sync_tool_pills();
        let (active, inactive) = (ink_color(), NSColor::secondaryLabelColor());
        let youtube_on = matches!(mode, Mode::YouTube);
        let music_on = !youtube_on;
        let pill = if youtube_on {
            &self.youtube_pill
        } else {
            &self.music_pill
        };
        let constraints = vec![
            self.indicator
                .leadingAnchor()
                .constraintEqualToAnchor(&pill.leadingAnchor()),
            self.indicator
                .trailingAnchor()
                .constraintEqualToAnchor(&pill.trailingAnchor()),
            self.indicator
                .topAnchor()
                .constraintEqualToAnchor(&pill.topAnchor()),
            self.indicator
                .bottomAnchor()
                .constraintEqualToAnchor(&pill.bottomAnchor()),
        ];
        let old = self.indicator_constraints.replace(constraints.clone());
        objc2_app_kit::NSLayoutConstraint::deactivateConstraints(
            &objc2_foundation::NSArray::from_retained_slice(&old),
        );
        activate(&constraints);
        if animated && self.switch.window().is_some() {
            let switch = self.switch.clone();
            crate::motion::animate(
                crate::motion::SLIDE,
                false,
                move || switch.layoutSubtreeIfNeeded(),
                || {},
            );
        }
        self.youtube.setAccessibilityLabel(Some(&ns(if youtube_on {
            "YouTube, selected"
        } else {
            "YouTube"
        })));
        self.music.setAccessibilityLabel(Some(&ns(if music_on {
            "Music, selected"
        } else {
            "Music"
        })));
        self.youtube
            .setContentTintColor(Some(if youtube_on { &active } else { &inactive }));
        self.music
            .setContentTintColor(Some(if music_on { &active } else { &inactive }));
        let placeholder = ns(mode.search_placeholder());
        self.search.setPlaceholderString(Some(&placeholder));
        self.search.setAccessibilityLabel(Some(&placeholder));
        self.search.setToolTip(Some(&placeholder));
    }

    /// Updates the selection, playback bars, and focused search outline with a smooth color melt.
    pub fn set_accent(&self, rgb: (f64, f64, f64)) {
        ACCENT.with(|accent| accent.set(rgb));
        let fill = accent_alpha(0.07);
        for surface in [
            self.search_frame.as_ref() as &NSView,
            self.action_group.as_ref(),
            self.indicator.as_ref(),
        ] {
            crate::motion::fill_transition(surface, 0.38);
        }
        self.search_frame.setFillColor(&fill);
        self.action_group.setFillColor(&fill);
        self.count.setTextColor(Some(&highlight_color()));
        search_border(&self.search_frame, self.search.currentEditor().is_some());
        self.indicator.setFillColor(&accent_alpha(0.15));
        for bar in &self.bars {
            crate::motion::fill_transition(bar, 0.38);
            bar.setFillColor(&accent_alpha(0.95));
        }
        self.set_audio_only(self.audio_only_on.get());
    }

    pub fn set_audio_only(&self, active: bool) {
        self.audio_only_on.set(active);
        let color = if active {
            accent_alpha(0.95)
        } else {
            icon_color()
        };
        self.audio_only.setContentTintColor(Some(&color));
        self.audio_only_pill.ivars().chosen.set(active);
        self.audio_only_pill.sync();
    }

    fn sync_tool_pills(&self) {
        let tools = self.show_tools.get();
        let mode = self.current_mode.get();
        self.audio_only_pill
            .setHidden(!tools || mode != Mode::YouTube);
        self.chapters_pill
            .setHidden(!tools || mode != Mode::YouTube);
        self.lyrics_pill.setHidden(!tools || mode != Mode::Music);
    }

    /// Shows the dancing bars beside Music while it plays.
    pub fn set_music_playing(&self, playing: bool) {
        if playing == !self.equalizer.isHidden() {
            return;
        }
        self.equalizer.setHidden(!playing);
        for (bar, period) in self.bars.iter().zip([0.9, 1.25, 0.75]) {
            if playing {
                crate::motion::pulse_height(bar, 0.25, period);
            } else {
                crate::motion::stop(bar);
            }
        }
    }

    /// Something was just saved: the Up Next button and count hop.
    pub fn land(&self) {
        crate::motion::bounce(&self.queue);
        crate::motion::bounce(&self.count);
    }

    pub fn set_saved(&self, saved: Option<bool>) {
        let (name, tip, color) = match saved {
            Some(true) => (
                "checkmark.circle.fill",
                "Saved in Up Next",
                highlight_color(),
            ),
            Some(false) => ("plus.circle", "Save video", icon_color()),
            None => ("plus.circle", "Save unavailable", icon_color()),
        };
        let newly_saved = self.save.isEnabled() && saved == Some(true);
        self.save.setImage(symbol(name, tip).as_deref());
        self.save.setToolTip(Some(&ns(tip)));
        self.save.setAccessibilityLabel(Some(&ns(tip)));
        self.save.setEnabled(saved == Some(false));
        self.save.setContentTintColor(Some(&color));
        if newly_saved {
            crate::motion::pop(&self.save);
        }
    }

    pub fn set_account(&self, name: &str, image: Option<&NSImage>) {
        let label = if name.is_empty() { "Account" } else { name };
        self.account.setToolTip(Some(&ns(label)));
        self.account.setAccessibilityLabel(Some(&ns(label)));
        if let Some(image) = image {
            self.account.setImage(Some(&circular_image(image, 32.)));
            self.account
                .setImageScaling(NSImageScaling::ScaleProportionallyDown);
        } else {
            self.account
                .setImage(symbol("person.crop.circle", "Account").as_deref());
        }
    }

    pub fn set_queue_count(&self, count: usize) {
        let text = count.to_string();
        self.count.setStringValue(&ns(&text));
        self.count.setHidden(count == 0 || !self.show_count.get());
        self.count
            .setAccessibilityLabel(Some(&ns(&format!("{count} queued items"))));
        self.queue
            .setToolTip(Some(&ns(&format!("Up Next, {count} items"))));
        self.queue
            .setAccessibilityLabel(Some(&ns(&format!("Up Next, {count} items"))));
    }

    /// Gives the bar its own surface while it hides, and turns its first button into a pin.
    pub fn set_floating(&self, floating: bool) {
        self.float.setHidden(!floating);
        let (name, title) = if floating {
            ("pin", "Keep Toolbar Visible")
        } else {
            ("rectangle.topthird.inset.filled", "Hide Toolbar")
        };
        self.hide.setImage(symbol(name, title).as_deref());
        self.hide.setToolTip(Some(&ns(&format!("{title} (⌥⌘T)"))));
        self.hide.setAccessibilityLabel(Some(&ns(title)));
    }

    pub fn set_compact(&self, compact: bool) {
        self.left.setSpacing(if compact { 6. } else { 12. });
        self.actions.setSpacing(if compact { 2. } else { 6. });
        let margin = if compact { 8. } else { 16. };
        self.search_margins[0].setConstant(margin);
        self.search_margins[1].setConstant(-margin);
    }

    pub fn set_visible_controls(&self, nav: bool, video: bool, tools: bool, count: bool) {
        self.nav.setHidden(!nav);
        self.save_pill.setHidden(!video);
        self.pip_pill.setHidden(!video);
        self.show_tools.set(tools);
        self.sync_tool_pills();
        self.show_count.set(count);
        self.count
            .setHidden(!count || self.count.stringValue().isEqualToString(&ns("0")));
    }

    pub fn set_navigation(&self, can_back: bool, can_forward: bool) {
        self.back.setEnabled(can_back);
        self.forward.setEnabled(can_forward);
    }
}

fn horizontal(mtm: MainThreadMarker, spacing: f64) -> Retained<NSStackView> {
    let stack = NSStackView::new(mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    stack.setAlignment(objc2_app_kit::NSLayoutAttribute::CenterY);
    stack.setSpacing(spacing);
    stack.setTranslatesAutoresizingMaskIntoConstraints(false);
    stack
}

fn mode_button(mtm: MainThreadMarker, title: &str) -> Retained<NSButton> {
    let button = PressButton::new(mtm).into_super();
    button.setBordered(false);
    button.setTitle(&ns(title));
    button.setFont(Some(&NSFont::systemFontOfSize_weight(14., unsafe {
        NSFontWeightMedium
    })));
    button.setToolTip(Some(&ns(title)));
    button.setAccessibilityLabel(Some(&ns(title)));
    button.setTranslatesAutoresizingMaskIntoConstraints(false);
    button
}

/// The target for one section of the switch.
fn mode_pill(mtm: MainThreadMarker, button: &NSButton) -> Retained<NSBox> {
    let pill = ui::surface(mtm, CONTROL_RADIUS, &NSColor::clearColor());
    pill.setBorderWidth(0.);
    fill_pill(&pill, button, 12.);
    pill
}

/// An icon button's click target, which lights up under the pointer.
fn hover_pill(mtm: MainThreadMarker, button: &NSButton) -> Retained<HoverBox> {
    let pill = HoverBox::new(mtm);
    let area = unsafe {
        NSTrackingArea::initWithRect_options_owner_userInfo(
            NSTrackingArea::alloc(),
            NSRect::ZERO,
            NSTrackingAreaOptions::MouseEnteredAndExited
                | NSTrackingAreaOptions::ActiveInKeyWindow
                | NSTrackingAreaOptions::InVisibleRect,
            Some(&pill),
            None,
        )
    };
    pill.addTrackingArea(&area);
    pill.setBoxType(NSBoxType::Custom);
    pill.setTitlePosition(objc2_app_kit::NSTitlePosition::NoTitle);
    pill.setBorderWidth(0.);
    pill.setContentViewMargins(NSSize::new(0., 0.));
    pill.setCornerRadius(CONTROL_RADIUS);
    pill.setFillColor(&NSColor::clearColor());
    pill.setTranslatesAutoresizingMaskIntoConstraints(false);
    fill_pill(&pill, button, 0.);
    activate(&[pill.widthAnchor().constraintEqualToConstant(CONTROL_HEIGHT)]);
    pill
}

fn fill_pill(pill: &NSBox, button: &NSButton, inset: f64) {
    pill.addSubview(button);
    activate(&[
        pill.heightAnchor()
            .constraintEqualToConstant(CONTROL_HEIGHT),
        button
            .leadingAnchor()
            .constraintEqualToAnchor_constant(&pill.leadingAnchor(), inset),
        button
            .trailingAnchor()
            .constraintEqualToAnchor_constant(&pill.trailingAnchor(), -inset),
        button
            .topAnchor()
            .constraintEqualToAnchor(&pill.topAnchor()),
        button
            .bottomAnchor()
            .constraintEqualToAnchor(&pill.bottomAnchor()),
    ]);
}

fn any_disabled_button(view: &NSView) -> bool {
    view.downcast_ref::<NSButton>()
        .is_some_and(|button| !button.isEnabled())
        || view
            .subviews()
            .iter()
            .any(|child| any_disabled_button(&child))
}

#[derive(Default)]
struct HoverState {
    light: Retained<CALayer>,
    hovered: Cell<bool>,
    /// Stays lit without the pointer, for a mode that is on.
    chosen: Cell<bool>,
    lit: Cell<bool>,
}

define_class!(
    /// A pill that light sweeps across from the left while the pointer is over an enabled button
    /// inside it, leaving by the right.
    #[unsafe(super(NSBox, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = HoverState]
    struct HoverBox;

    impl HoverBox {
        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            self.ivars().hovered.set(!any_disabled_button(self));
            self.sync();
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            self.ivars().hovered.set(false);
            self.sync();
        }
    }
);

impl HoverBox {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(HoverState::default());
        let pill: Retained<Self> = unsafe { msg_send![super(this), init] };
        pill.setWantsLayer(true);
        let light = &pill.ivars().light;
        let square = NSRect::new(
            NSPoint::new(0., 0.),
            NSSize::new(CONTROL_HEIGHT, CONTROL_HEIGHT),
        );
        light.setBounds(square);
        let clip = CALayer::new();
        clip.setFrame(square);
        clip.setCornerRadius(CONTROL_RADIUS);
        clip.setMasksToBounds(true);
        clip.addSublayer(light);
        if let Some(layer) = pill.layer() {
            layer.insertSublayer_atIndex(&clip, 0);
        }
        pill.sync();
        pill
    }

    fn sync(&self) {
        let HoverState {
            light,
            hovered,
            chosen,
            lit,
        } = self.ivars();
        let on = hovered.get() || chosen.get();
        let entering = !lit.replace(on) && on;
        crate::motion::layers(crate::motion::SLIDE, || {
            light.setBackgroundColor(Some(&accent_alpha(0.15).CGColor()));
            let x = CONTROL_HEIGHT * if on { 0.5 } else { 1.5 };
            light.setPosition(NSPoint::new(x, CONTROL_HEIGHT / 2.));
        });
        if entering {
            crate::motion::sweep_in(light);
        }
    }
}

define_class!(
    /// Search field that outlines its surrounding surface while it has focus.
    #[unsafe(super(NSSearchField, NSTextField, NSControl, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct FocusSearchField;

    impl FocusSearchField {
        #[unsafe(method(becomeFirstResponder))]
        fn become_first_responder(&self) -> bool {
            let became: bool = unsafe { msg_send![super(self), becomeFirstResponder] };
            if became {
                self.update_border(true);
            }
            became
        }

        #[unsafe(method(textDidEndEditing:))]
        fn text_did_end_editing(&self, notification: &NSNotification) {
            let _: () = unsafe { msg_send![super(self), textDidEndEditing: notification] };
            self.update_border(false);
        }
    }
);

impl FocusSearchField {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        unsafe { msg_send![Self::alloc(mtm), init] }
    }

    fn update_border(&self, focused: bool) {
        let mut view = unsafe { self.superview() };
        while let Some(current) = view {
            if let Some(frame) = current.downcast_ref::<NSBox>() {
                search_border(frame, focused);
                return;
            }
            view = unsafe { current.superview() };
        }
    }
}

define_class!(
    /// Toolbar button that sinks while it is held.
    #[unsafe(super(NSButton, NSControl, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct PressButton;

    impl PressButton {
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let enabled = self.isEnabled();
            if enabled {
                crate::motion::press(self, true);
            }
            let _: () = unsafe { msg_send![super(self), mouseDown: event] };
            // The click may have disabled the button; it still has to rise.
            if enabled {
                crate::motion::press(self, false);
            }
        }
    }
);

impl PressButton {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

fn icon_button(mtm: MainThreadMarker, name: &str, description: &str) -> Retained<NSButton> {
    let button = PressButton::new(mtm).into_super();
    button.setBordered(false);
    button.setTitle(&ns(""));
    button.setImage(symbol(name, description).as_deref());
    button.setImageScaling(NSImageScaling::ScaleProportionallyDown);
    let config = NSImageSymbolConfiguration::configurationWithPointSize_weight(17., unsafe {
        NSFontWeightMedium
    });
    button.setSymbolConfiguration(Some(&config));
    button.setContentTintColor(Some(&icon_color()));
    button.setToolTip(Some(&ns(description)));
    button.setAccessibilityLabel(Some(&ns(description)));
    button.setTranslatesAutoresizingMaskIntoConstraints(false);
    button
}
