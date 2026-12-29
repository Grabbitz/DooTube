//! Sidebar Now Playing card for YouTube Music.
use objc2::rc::Retained;
use objc2_app_kit::{
    NSBox, NSBoxType, NSButton, NSColor, NSFontWeightRegular, NSFontWeightSemibold, NSImage,
    NSImageScaling, NSImageSymbolConfiguration, NSLayoutAttribute, NSLayoutConstraintOrientation,
    NSStackView, NSTextField, NSUserInterfaceLayoutOrientation,
};
use objc2_foundation::{MainThreadMarker, NSEdgeInsets};
use std::cell::Cell;

use super::{activate, label, ns, rounded_image, symbol};
use crate::typography;

/// Side length of the Now Playing artwork, in points.
const ARTWORK_SIZE: f64 = 36.;

/// Sidebar card for what YouTube Music is playing: artwork (click to show the Music section),
/// title, artist, and previous / play-pause / next buttons.
pub struct NowPlayingCard {
    pub root: Retained<NSStackView>,
    pub artwork: Retained<NSButton>,
    title: Retained<NSTextField>,
    artist: Retained<NSTextField>,
    pub previous: Retained<NSButton>,
    pub play_pause: Retained<NSButton>,
    pub next: Retained<NSButton>,
    /// Pointer of the source image already clipped for the artwork button.
    /// Play/pause updates must not rasterize the cover again.
    artwork_token: Cell<usize>,
}

impl NowPlayingCard {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let artwork = NSButton::new(mtm);
        artwork.setBordered(false);
        artwork.setTitle(&ns(""));
        artwork.setImageScaling(NSImageScaling::ScaleNone);
        artwork.setToolTip(Some(&ns("Show YouTube Music")));
        artwork.setTranslatesAutoresizingMaskIntoConstraints(false);
        let title = label(mtm, "");
        typography::set(&title, 13., typography::Style::Semibold);
        let artist = label(mtm, "");
        typography::regular(&artist, 11.);
        artist.setTextColor(Some(&NSColor::secondaryLabelColor()));
        for field in [&title, &artist] {
            // Long names truncate instead of widening the sidebar.
            field.setContentCompressionResistancePriority_forOrientation(
                1.,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        let labels = NSStackView::new(mtm);
        labels.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        labels.setAlignment(NSLayoutAttribute::Leading);
        labels.setSpacing(1.);
        labels.addArrangedSubview(&title);
        labels.addArrangedSubview(&artist);
        let info = NSStackView::new(mtm);
        info.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
        info.setSpacing(8.);
        info.addArrangedSubview(&artwork);
        info.addArrangedSubview(&labels);

        // Skip stays quieter than play/pause. Both glyphs keep a fixed button frame,
        // so toggling play does not move the row.
        let skip_config =
            NSImageSymbolConfiguration::configurationWithPointSize_weight(13., unsafe {
                NSFontWeightRegular
            });
        let play_config =
            NSImageSymbolConfiguration::configurationWithPointSize_weight(15., unsafe {
                NSFontWeightSemibold
            });
        let control = |name: &str, description: &str, config: &NSImageSymbolConfiguration| {
            let button = NSButton::new(mtm);
            button.setBordered(false);
            button.setTitle(&ns(""));
            button.setImage(symbol(name, description).as_deref());
            button.setImageScaling(NSImageScaling::ScaleProportionallyDown);
            button.setSymbolConfiguration(Some(config));
            button.setToolTip(Some(&ns(description)));
            button.setTranslatesAutoresizingMaskIntoConstraints(false);
            button
        };
        let previous = control("backward.fill", "Previous", &skip_config);
        let play_pause = control("play.fill", "Play", &play_config);
        let next = control("forward.fill", "Next", &skip_config);
        previous.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
        next.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
        play_pause.setContentTintColor(Some(&NSColor::labelColor()));
        let controls = NSStackView::new(mtm);
        controls.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
        controls.setSpacing(0.);
        controls.setAlignment(NSLayoutAttribute::CenterY);
        for button in [&previous, &play_pause, &next] {
            controls.addArrangedSubview(button);
        }

        let body = NSStackView::new(mtm);
        body.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        body.setAlignment(NSLayoutAttribute::CenterX);
        body.setSpacing(6.);
        body.setEdgeInsets(NSEdgeInsets {
            top: 8.,
            left: 0.,
            bottom: 8.,
            right: 0.,
        });
        body.addArrangedSubview(&info);
        body.addArrangedSubview(&controls);

        // Hairline only — no material, shadow, or fill. Those would composite over the
        // sidebar on every frame the window is visible.
        let rule = NSBox::new(mtm);
        rule.setBoxType(NSBoxType::Custom);
        rule.setTitlePosition(objc2_app_kit::NSTitlePosition::NoTitle);
        rule.setBorderWidth(0.);
        rule.setCornerRadius(0.);
        rule.setFillColor(&NSColor::separatorColor());
        rule.setContentHuggingPriority_forOrientation(
            1000.,
            NSLayoutConstraintOrientation::Vertical,
        );

        let root = NSStackView::new(mtm);
        root.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        root.setAlignment(NSLayoutAttribute::Leading);
        root.setSpacing(0.);
        root.addArrangedSubview(&rule);
        root.addArrangedSubview(&body);
        activate(&[
            artwork
                .widthAnchor()
                .constraintEqualToConstant(ARTWORK_SIZE),
            artwork
                .heightAnchor()
                .constraintEqualToConstant(ARTWORK_SIZE),
            info.leadingAnchor()
                .constraintEqualToAnchor_constant(&body.leadingAnchor(), 12.),
            info.trailingAnchor()
                .constraintEqualToAnchor_constant(&body.trailingAnchor(), -12.),
            previous.widthAnchor().constraintEqualToConstant(36.),
            previous.heightAnchor().constraintEqualToConstant(28.),
            play_pause.widthAnchor().constraintEqualToConstant(36.),
            play_pause.heightAnchor().constraintEqualToConstant(28.),
            next.widthAnchor().constraintEqualToConstant(36.),
            next.heightAnchor().constraintEqualToConstant(28.),
            rule.leadingAnchor()
                .constraintEqualToAnchor(&root.leadingAnchor()),
            rule.trailingAnchor()
                .constraintEqualToAnchor(&root.trailingAnchor()),
            rule.heightAnchor().constraintEqualToConstant(1.),
            body.leadingAnchor()
                .constraintEqualToAnchor(&root.leadingAnchor()),
            body.trailingAnchor()
                .constraintEqualToAnchor(&root.trailingAnchor()),
        ]);
        root.setHidden(true);
        Self {
            root,
            artwork,
            title,
            artist,
            previous,
            play_pause,
            next,
            artwork_token: Cell::new(usize::MAX),
        }
    }

    /// Shows the track; `artwork` is the downloaded cover, if any.
    pub fn show(&self, title: &str, artist: &str, playing: bool, artwork: Option<&NSImage>) {
        self.title.setStringValue(&ns(title));
        self.title.setToolTip(Some(&ns(title)));
        self.artist.setStringValue(&ns(artist));
        self.artist.setHidden(artist.is_empty());
        let token = artwork
            .map(|image| image as *const NSImage as usize)
            .unwrap_or(0);
        if token != self.artwork_token.get() {
            self.artwork_token.set(token);
            let image = match artwork {
                Some(artwork) => Some(rounded_image(artwork, ARTWORK_SIZE, 8.)),
                // A template symbol, so it takes the button's tint in light and dark mode.
                None => symbol("music.note", "No artwork"),
            };
            self.artwork.setImage(image.as_deref());
        }
        let (name, description) = if playing {
            ("pause.fill", "Pause")
        } else {
            ("play.fill", "Play")
        };
        self.play_pause
            .setImage(symbol(name, description).as_deref());
        self.play_pause.setToolTip(Some(&ns(description)));
        self.root.setHidden(false);
    }

    pub fn hide(&self) {
        self.root.setHidden(true);
    }
}
