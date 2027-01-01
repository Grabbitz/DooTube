use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_app_kit::{
    NSAccessibility, NSBox, NSBoxType, NSButton, NSCellImagePosition, NSColor, NSControl, NSEvent,
    NSFontWeightMedium, NSFontWeightSemibold, NSImage, NSImageScaling, NSImageSymbolConfiguration,
    NSLayoutConstraint, NSLayoutConstraintOrientation, NSResponder, NSSearchField, NSStackView,
    NSTextAlignment, NSTextField, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{
    MainThreadMarker, NSNotification, NSObject, NSPoint, NSRect, NSSize, ns_string,
};
use objc2_quartz_core::CALayer;
use std::cell::Cell;

use crate::{
    motion, typography,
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
        accent_alpha(1.)
            .blendedColorWithFraction_ofColor(0.55, &NSColor::whiteColor())
            .unwrap_or_else(NSColor::whiteColor)
    } else {
        hairline_color()
    };
    motion::layers(0., || view.setBorderColor(&color));
}

/// Resting tint of toolbar glyphs: crisp icy white.
fn icon_color() -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(0.89, 0.95, 1.0, 0.9)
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
    segment_widths: [Retained<NSLayoutConstraint>; 2],
    layout_progress: Cell<f64>,
    compact_spacing: Cell<bool>,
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
    /// The highlight moves independently of the two stationary click targets.
    indicator: Retained<CALayer>,
    /// Bars beside Music that dance while it plays.
    equalizer: Retained<NSStackView>,
    bars: Vec<Retained<NSBox>>,
}

/// Height of the bar, which shares its row with the window's traffic lights.
pub const HEIGHT: f64 = 52.;
const CONTROL_HEIGHT: f64 = 34.;
const CONTROL_RADIUS: f64 = 8.;
// Stagger changes on opposite sides of search so their pixel rounding cannot
// add up to more than the space gained in a single resize step.
const EXPANSION_START: f64 = 820.;
const SEGMENTS_END: f64 = 1050.;
const EXPANSION_END: f64 = 1180.;
const NARROW_SEGMENT_WIDTH: f64 = 38.;
const SEGMENT_WIDTH: f64 = 84.;
const SEGMENT_INSET: f64 = 2.;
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

        let youtube = mode_button(mtm, "YouTube", "play.rectangle.fill");
        let music = mode_button(mtm, "Music", "music.note");
        let segment_widths = [&youtube, &music].map(|button| {
            button
                .widthAnchor()
                .constraintEqualToConstant(SEGMENT_WIDTH)
        });
        activate(&segment_widths);
        let modes = horizontal(mtm, 0.);
        modes.addArrangedSubview(&youtube);
        modes.addArrangedSubview(&music);
        modes.setWantsLayer(true);
        let indicator = CALayer::new();
        indicator.setBounds(NSRect::new(
            NSPoint::ZERO,
            NSSize::new(
                SEGMENT_WIDTH - 2. * SEGMENT_INSET,
                CONTROL_HEIGHT - 2. * SEGMENT_INSET,
            ),
        ));
        indicator.setCornerRadius(CONTROL_RADIUS);
        indicator.setBorderWidth(1.);
        indicator.setBorderColor(Some(&accent_alpha(0.35).CGColor()));
        indicator.setBackgroundColor(Some(&accent_alpha(0.18).CGColor()));
        if let Some(rail) = modes.layer() {
            rail.setCornerRadius(CONTROL_RADIUS + SEGMENT_INSET);
            rail.setBackgroundColor(Some(
                &background_color().colorWithAlphaComponent(0.55).CGColor(),
            ));
            rail.insertSublayer_atIndex(&indicator, 0);
        }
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
        let switch = horizontal(mtm, 4.);
        switch.addArrangedSubview(&modes);
        switch.addArrangedSubview(&equalizer);

        // The field draws nothing itself; its containing surface is the visible control.
        let search = FocusSearchField::new(mtm).into_super();
        typography::regular(&search, 14.5);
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
        typography::set(&count, 13., typography::Style::NumericSemibold);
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
        // Prefer a usable typing area without imposing a larger window minimum.
        let search_min = search_frame
            .widthAnchor()
            .constraintGreaterThanOrEqualToConstant(160.);
        search_min.setPriority(740.);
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
            search_min,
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
            segment_widths,
            layout_progress: Cell::new(1.),
            compact_spacing: Cell::new(false),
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
        if self.current_mode.replace(mode) == mode && animated {
            return;
        }
        self.sync_tool_pills();
        let youtube_on = mode == Mode::YouTube;
        let music_on = !youtube_on;
        let duration = if animated && self.youtube.window().is_some() {
            motion::SELECT
        } else {
            0.
        };
        motion::layers(duration, || {
            self.position_indicator(segment_width(self.layout_progress.get()));
        });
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
        self.tint_modes();
        self.sync_search_labels();
    }

    fn position_indicator(&self, segment_width: f64) {
        let segment_center = if self.current_mode.get() == Mode::YouTube {
            0.5
        } else {
            1.5
        };
        self.indicator.setPosition(NSPoint::new(
            segment_width * segment_center,
            CONTROL_HEIGHT / 2.,
        ));
    }

    fn sync_search_labels(&self) {
        let detail = ns(self.current_mode.get().search_placeholder());
        let placeholder = if self.layout_progress.get() < SEGMENTS_PROGRESS {
            ns_string!("Search")
        } else {
            &detail
        };
        self.search.setPlaceholderString(Some(placeholder));
        self.search.setAccessibilityLabel(Some(&detail));
        self.search.setToolTip(Some(&detail));
    }

    fn tint_modes(&self) {
        // Keep the selected label brighter than its neighbor even with a black custom accent.
        let accent = accent_alpha(1.)
            .blendedColorWithFraction_ofColor(0.78, &NSColor::whiteColor())
            .unwrap_or_else(NSColor::whiteColor);
        let idle = icon_color();
        for (button, mode) in [(&self.youtube, Mode::YouTube), (&self.music, Mode::Music)] {
            let selected = mode == self.current_mode.get();
            button.setAccessibilitySelected(selected);
            button.setContentTintColor(Some(if selected { &accent } else { &idle }));
            button.setAlphaValue(if selected { 1. } else { 0.68 });
        }
    }

    /// Updates the selection, playback bars, and focused search outline with a smooth color melt.
    pub fn set_accent(&self, rgb: (f64, f64, f64)) {
        ACCENT.with(|accent| accent.set(rgb));
        let fill = accent_alpha(0.07);
        for surface in [
            self.search_frame.as_ref() as &NSView,
            self.action_group.as_ref(),
        ] {
            crate::motion::fill_transition(surface, 0.38);
        }
        self.search_frame.setFillColor(&fill);
        self.action_group.setFillColor(&fill);
        self.count.setTextColor(Some(&highlight_color()));
        search_border(&self.search_frame, self.search.currentEditor().is_some());
        self.tint_modes();
        motion::layers(motion::SELECT, || {
            self.indicator
                .setBorderColor(Some(&accent_alpha(0.35).CGColor()));
            self.indicator
                .setBackgroundColor(Some(&accent_alpha(0.18).CGColor()));
        });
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
        self.sync_motion();
    }

    pub(crate) fn sync_motion(&self) {
        if motion::reduced() {
            self.indicator.removeAllAnimations();
        }
        for (bar, period) in self.bars.iter().zip([0.9, 1.25, 0.75]) {
            if self.equalizer.isHidden() || motion::reduced() {
                if let Some(layer) = bar.layer() {
                    layer.removeAnimationForKey(&ns("pulse"));
                }
            } else {
                motion::pulse_height(bar, 0.25, period);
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
        let (name, title) = if floating {
            ("pin", "Keep Toolbar Visible")
        } else {
            ("rectangle.topthird.inset.filled", "Hide Toolbar")
        };
        if self.float.isHidden() == floating {
            motion::crossfade(&self.hide, 0.14);
        }
        self.float.setHidden(!floating);
        self.hide.setImage(symbol(name, title).as_deref());
        self.hide.setToolTip(Some(&ns(&format!("{title} (⌥⌘T)"))));
        self.hide.setAccessibilityLabel(Some(&ns(title)));
    }

    /// Share extra space with the toolbar controls without replacing the search editor.
    pub(crate) fn set_window_width(&self, width: f64) {
        let progress =
            ((width - EXPANSION_START) / (EXPANSION_END - EXPANSION_START)).clamp(0., 1.);
        let previous = self.layout_progress.replace(progress);
        if previous == progress {
            return;
        }

        let width = segment_width(progress);
        for constraint in &self.segment_widths {
            constraint.setConstant(width);
        }
        // A selection slide started at the previous segment width must not outlive the resize.
        self.indicator.removeAnimationForKey(ns_string!("position"));
        motion::layers(0., || {
            let mut bounds = self.indicator.bounds();
            bounds.size.width = width - 2. * SEGMENT_INSET;
            self.indicator.setBounds(bounds);
            self.position_indicator(width);
        });
        if !self.compact_spacing.get() {
            self.apply_spacing(spacing_progress(progress));
        }

        // Reveal the labels only once the buttons have their full width.
        let narrow = progress < SEGMENTS_PROGRESS;
        if narrow != (previous < SEGMENTS_PROGRESS) {
            let position = if narrow {
                NSCellImagePosition::ImageOnly
            } else {
                NSCellImagePosition::ImageLeading
            };
            let configuration = mode_symbol_configuration(narrow);
            for button in [&self.youtube, &self.music] {
                button.setImagePosition(position);
                button.setSymbolConfiguration(Some(&configuration));
            }
            self.sync_search_labels();
        }
    }

    pub fn set_compact(&self, compact: bool) {
        let progress = self.layout_progress.get();
        if self.compact_spacing.replace(compact) != compact && progress > 0. {
            self.apply_spacing(if compact {
                0.
            } else {
                spacing_progress(progress)
            });
        }
    }

    fn apply_spacing(&self, progress: f64) {
        self.left.setSpacing(6. + 6. * progress);
        self.actions.setSpacing(2. + 4. * progress);
        let margin = 8. + 8. * progress;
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

const SEGMENTS_PROGRESS: f64 = (SEGMENTS_END - EXPANSION_START) / (EXPANSION_END - EXPANSION_START);

fn segment_width(progress: f64) -> f64 {
    NARROW_SEGMENT_WIDTH
        + (SEGMENT_WIDTH - NARROW_SEGMENT_WIDTH) * (progress / SEGMENTS_PROGRESS).min(1.)
}

fn spacing_progress(progress: f64) -> f64 {
    ((progress - SEGMENTS_PROGRESS) / (1. - SEGMENTS_PROGRESS)).max(0.)
}

fn mode_symbol_configuration(narrow: bool) -> Retained<NSImageSymbolConfiguration> {
    NSImageSymbolConfiguration::configurationWithPointSize_weight(
        if narrow { 17. } else { 11. },
        unsafe { NSFontWeightSemibold },
    )
}

fn mode_button(mtm: MainThreadMarker, title: &str, icon: &str) -> Retained<NSButton> {
    let button = PressButton::new(mtm).into_super();
    button.setBordered(false);
    button.setTitle(&ns(title));
    button.setImage(symbol(icon, title).as_deref());
    button.setImagePosition(NSCellImagePosition::ImageLeading);
    button.setImageHugsTitle(true);
    button.setSymbolConfiguration(Some(&mode_symbol_configuration(false)));
    typography::set(&button, 13., typography::Style::Semibold);
    button.setToolTip(Some(&ns(title)));
    button.setAccessibilityLabel(Some(&ns(title)));
    button.setTranslatesAutoresizingMaskIntoConstraints(false);
    activate(&[button
        .heightAnchor()
        .constraintEqualToConstant(CONTROL_HEIGHT)]);
    button
}

/// An icon button's click target, which lights up under the pointer.
fn hover_pill(mtm: MainThreadMarker, button: &NSButton) -> Retained<HoverBox> {
    let pill = HoverBox::new(mtm);
    ui::add_hover_tracking(&pill, &pill);
    pill.setBoxType(NSBoxType::Custom);
    pill.setTitlePosition(objc2_app_kit::NSTitlePosition::NoTitle);
    pill.setBorderWidth(0.);
    pill.setContentViewMargins(NSSize::new(0., 0.));
    pill.setCornerRadius(CONTROL_RADIUS);
    pill.setFillColor(&NSColor::clearColor());
    pill.setTranslatesAutoresizingMaskIntoConstraints(false);
    pill.addSubview(button);
    activate(&[
        pill.widthAnchor().constraintEqualToConstant(CONTROL_HEIGHT),
        pill.heightAnchor()
            .constraintEqualToConstant(CONTROL_HEIGHT),
        button
            .leadingAnchor()
            .constraintEqualToAnchor(&pill.leadingAnchor()),
        button
            .trailingAnchor()
            .constraintEqualToAnchor(&pill.trailingAnchor()),
        button
            .topAnchor()
            .constraintEqualToAnchor(&pill.topAnchor()),
        button
            .bottomAnchor()
            .constraintEqualToAnchor(&pill.bottomAnchor()),
    ]);
    pill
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
}

define_class!(
    /// A centered highlight that expands under the pointer without moving the hit target.
    #[unsafe(super(NSBox, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = HoverState]
    struct HoverBox;

    impl HoverBox {
        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, event: &NSEvent) {
            self.ivars().hovered.set(!any_disabled_button(self));
            if self.ivars().hovered.get() && !motion::reduced() {
                let point = self.convertPoint_fromView(event.locationInWindow(), None);
                motion::magnetic_entry(self, point);
            }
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
        light.setFrame(square);
        light.setCornerRadius(CONTROL_RADIUS);
        light.setOpacity(0.);
        motion::scale(light, 0.68, 0.68);
        if let Some(layer) = pill.layer() {
            layer.insertSublayer_atIndex(light, 0);
        }
        pill
    }

    fn sync(&self) {
        let HoverState {
            light,
            hovered,
            chosen,
        } = self.ivars();
        let on = hovered.get() || chosen.get();
        motion::layers(motion::PRESS, || {
            if on {
                light.setBackgroundColor(Some(&accent_alpha(1.).CGColor()));
            }
            let opacity = match (chosen.get(), hovered.get()) {
                (true, true) => 0.28,
                (true, false) => 0.2,
                (false, true) => 0.14,
                (false, false) => 0.,
            };
            light.setOpacity(opacity);
            let size = if on { 1. } else { 0.68 };
            motion::scale(light, size, size);
        });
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
                let target = self.target();
                if let Some(delegate) = target.and_then(|target| target.downcast::<crate::AppDelegate>().ok()) {
                    delegate.search_field_focused();
                }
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
