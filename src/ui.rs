//! Small AppKit builders for DooTube's native chrome.
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadOnly, Message,
    rc::Retained,
    runtime::{AnyObject, Bool, Sel},
};
use objc2_app_kit::{
    NSAccessibility, NSAutoresizingMaskOptions, NSBezierPath, NSBox, NSBoxType, NSButton, NSColor,
    NSCompositingOperation, NSFontWeightRegular, NSFontWeightSemibold, NSGlassEffectView, NSImage,
    NSImageScaling, NSImageSymbolConfiguration, NSImageView, NSLayoutAttribute, NSLayoutConstraint,
    NSLayoutConstraintOrientation, NSLineBreakMode, NSMenu, NSMenuItem, NSStackView,
    NSTableCellView, NSTextAlignment, NSTextField, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{
    MainThreadMarker, NSArray, NSEdgeInsets, NSPoint, NSRect, NSSize, NSString,
};
use objc2_quartz_core::{CALayer, CAMediaTiming, CAShapeLayer, kCALineCapRound, kCALineJoinRound};
use std::cell::{Cell, RefCell};

use crate::{motion, typography};

pub fn ns(text: &str) -> Retained<NSString> {
    NSString::from_str(text)
}

pub fn contains(rect: NSRect, point: NSPoint) -> bool {
    let (x, y) = (point.x - rect.origin.x, point.y - rect.origin.y);
    (0. ..=rect.size.width).contains(&x) && (0. ..=rect.size.height).contains(&y)
}

pub fn symbol(name: &str, description: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&ns(name), Some(&ns(description)))
}

/// Loads `DooTube.icns` directly from the app bundle so stale IconServices caches cannot override it.
pub fn bundled_app_icon() -> Option<Retained<NSImage>> {
    let exe = std::env::current_exe().ok()?;
    let icns = exe
        .parent()?
        .parent()?
        .join("Resources")
        .join("DooTube.icns");
    let bytes = std::fs::read(icns).ok()?;
    NSImage::initWithData(
        NSImage::alloc(),
        &objc2_foundation::NSData::with_bytes(&bytes),
    )
}

/// Returns the app icon, preferring the bundled `.icns` file over LaunchServices' cached icon.
pub fn app_icon(mtm: MainThreadMarker) -> Option<Retained<NSImage>> {
    bundled_app_icon()
        .or_else(|| objc2_app_kit::NSApplication::sharedApplication(mtm).applicationIconImage())
}

/// Clips `image` to a circle of `size` points, drawn lazily at the screen's resolution.
pub fn circular_image(image: &NSImage, size: f64) -> Retained<NSImage> {
    let image = image.retain();
    let draw = block2::RcBlock::new(move |rect: NSRect| -> Bool {
        NSBezierPath::bezierPathWithOvalInRect(rect).addClip();
        image.drawInRect(rect);
        Bool::YES
    });
    NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(size, size), false, &draw)
}

/// Fills a `size`-point square with `image`, cropped to its center, with rounded corners.
pub fn rounded_image(image: &NSImage, size: f64, radius: f64) -> Retained<NSImage> {
    rounded_image_sized(image, NSSize::new(size, size), radius)
}

/// Fills `size` with `image`, cropped to its center at that aspect ratio, with rounded corners.
pub fn rounded_image_sized(image: &NSImage, size: NSSize, radius: f64) -> Retained<NSImage> {
    let image = image.retain();
    let draw = block2::RcBlock::new(move |rect: NSRect| -> Bool {
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, radius, radius).addClip();
        let source = image.size();
        let aspect = rect.size.width / rect.size.height;
        let (width, height) = if source.width / source.height > aspect {
            (source.height * aspect, source.height)
        } else {
            (source.width, source.width / aspect)
        };
        let crop = NSRect::new(
            NSPoint::new((source.width - width) / 2., (source.height - height) / 2.),
            NSSize::new(width, height),
        );
        image.drawInRect_fromRect_operation_fraction(
            rect,
            crop,
            NSCompositingOperation::SourceOver,
            1.,
        );
        Bool::YES
    });
    NSImage::imageWithSize_flipped_drawingHandler(size, false, &draw)
}

pub fn activate(constraints: &[Retained<NSLayoutConstraint>]) {
    NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(constraints));
}

pub fn menu_item(
    mtm: MainThreadMarker,
    title: &str,
    action: Option<Sel>,
    key: &str,
    target: Option<&AnyObject>,
) -> Retained<NSMenuItem> {
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &ns(title),
            action,
            &ns(key),
        )
    };
    if target.is_some() {
        unsafe { item.setTarget(target) };
    }
    item
}

pub fn menu(mtm: MainThreadMarker, title: &str) -> Retained<NSMenu> {
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &ns(title));
    typography::menu(&menu);
    menu
}

/// Adds a titled submenu to `main`; `None` entries become separators.
pub fn add_menu(
    mtm: MainThreadMarker,
    main: &NSMenu,
    title: &str,
    items: Vec<Option<Retained<NSMenuItem>>>,
) -> Retained<NSMenu> {
    let (holder, menu) = submenu(mtm, title, items);
    main.addItem(&holder);
    menu
}

/// A menu item that opens a submenu of `items`; `None` entries become separators.
pub fn submenu(
    mtm: MainThreadMarker,
    title: &str,
    items: Vec<Option<Retained<NSMenuItem>>>,
) -> (Retained<NSMenuItem>, Retained<NSMenu>) {
    let menu = menu(mtm, title);
    for item in items {
        match item {
            Some(item) => menu.addItem(&item),
            None => menu.addItem(&NSMenuItem::separatorItem(mtm)),
        }
    }
    let holder = menu_item(mtm, title, None, "", None);
    holder.setSubmenu(Some(&menu));
    (holder, menu)
}

/// A rounded box with a hairline edge: the shape of every capsule and floating surface.
pub fn surface(mtm: MainThreadMarker, radius: f64, fill: &NSColor) -> Retained<NSBox> {
    let surface = NSBox::new(mtm);
    surface.setBoxType(NSBoxType::Custom);
    surface.setTitlePosition(objc2_app_kit::NSTitlePosition::NoTitle);
    surface.setCornerRadius(radius);
    surface.setBorderWidth(1.);
    surface.setBorderColor(&crate::cinema_bar::hairline_color());
    surface.setFillColor(fill);
    surface.setContentViewMargins(NSSize::new(0., 0.));
    surface.setTranslatesAutoresizingMaskIntoConstraints(false);
    surface
}

type Floating = (Retained<NSBox>, Option<Retained<NSGlassEffectView>>);

thread_local! {
    /// Every floating surface and its glass, to retint with the accent. Each is built once and kept.
    static FLOATING: RefCell<Vec<Floating>> = const { RefCell::new(Vec::new()) };
}

/// A surface that floats over the page: Liquid Glass on macOS 26 and later, else opaque.
pub fn floating(mtm: MainThreadMarker, radius: f64) -> Retained<NSBox> {
    let surface = surface(mtm, radius, &crate::cinema_bar::floating_color());
    add_glass(mtm, &surface);
    surface
}

/// Puts the glass behind what `surface` holds. A later `setContentView` would drop it.
fn add_glass(mtm: MainThreadMarker, surface: &Retained<NSBox>) {
    let content = surface
        .contentView()
        .filter(|_| objc2::runtime::AnyClass::get(c"NSGlassEffectView").is_some());
    let glass = content.map(|content| {
        surface.setBorderWidth(0.);
        let glass = NSGlassEffectView::new(mtm);
        glass.setCornerRadius(surface.cornerRadius());
        glass.setFrame(content.bounds());
        glass.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        content.addSubview_positioned_relativeTo(
            &glass,
            objc2_app_kit::NSWindowOrderingMode::Below,
            None,
        );
        glass
    });
    FLOATING.with_borrow_mut(|all| all.push((surface.clone(), glass)));
    tint_floating();
}

/// Gives every floating surface the accent's light. Under glass the fill is thinner, but still
/// there: glass alone turns mid-grey over a white page and the text on it fades.
pub fn tint_floating() {
    let color = crate::cinema_bar::floating_color();
    let thin = color.colorWithAlphaComponent(0.6);
    FLOATING.with_borrow(|all| {
        for (surface, glass) in all {
            surface.setFillColor(if glass.is_some() { &thin } else { &color });
            if let Some(glass) = glass {
                glass.setTintColor(Some(&thin));
            }
        }
    });
}

fn label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let field = NSTextField::labelWithString(&ns(text), mtm);
    field.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    field.setTranslatesAutoresizingMaskIntoConstraints(false);
    field
}

/// Height of an Up Next row, which shows the video's thumbnail.
pub const SAVED_ROW_HEIGHT: f64 = 72.;
pub const EMPTY_ROW_HEIGHT: f64 = 88.;
const THUMBNAIL_SIZE: NSSize = NSSize::new(72., 44.);

/// A downloaded video thumbnail, prepared once for [`saved_cell`].
pub fn thumbnail_image(image: &NSImage) -> Retained<NSImage> {
    rounded_image_sized(image, THUMBNAIL_SIZE, 8.)
}

objc2::define_class!(
    /// An Up Next row that shows its Play and Remove buttons while the pointer is over it.
    #[unsafe(super(NSTableCellView, NSView, objc2_app_kit::NSResponder, objc2_foundation::NSObject))]
    #[thread_kind = MainThreadOnly]
    struct HoverCell;

    impl HoverCell {
        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &objc2_app_kit::NSEvent) {
            self.show_actions(true);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &objc2_app_kit::NSEvent) {
            self.show_actions(false);
        }
    }
);

/// Identifies a row's hover-only buttons among its subviews.
const ACTIONS_ID: &str = "dootube.row-actions";

impl HoverCell {
    fn show_actions(&self, shown: bool) {
        use objc2_app_kit::NSUserInterfaceItemIdentification;
        for view in self.subviews().iter() {
            if view
                .identifier()
                .is_some_and(|id| id.to_string() == ACTIONS_ID)
            {
                crate::motion::reveal_action(&view, shown);
            }
        }
    }
}

/// Up Next row: the video's [`thumbnail_image`] (or `symbol_name` until it loads) with how far
/// it was watched, and its title. Play and Remove buttons (sending `play` and `remove` to
/// `target`) appear while the pointer is over the row. The thumbnail box keeps its size either
/// way, so titles don't shift when it arrives.
pub fn saved_cell(
    mtm: MainThreadMarker,
    title: &str,
    thumbnail: Option<&NSImage>,
    symbol_name: &str,
    progress: Option<f64>,
    target: &AnyObject,
    (play, remove): (Sel, Sel),
) -> Retained<NSView> {
    let frame = NSRect::new(NSPoint::new(0., 0.), NSSize::new(220., SAVED_ROW_HEIGHT));
    let cell: Retained<HoverCell> =
        unsafe { objc2::msg_send![HoverCell::alloc(mtm), initWithFrame: frame] };
    let area = unsafe {
        objc2_app_kit::NSTrackingArea::initWithRect_options_owner_userInfo(
            objc2_app_kit::NSTrackingArea::alloc(),
            NSRect::ZERO,
            objc2_app_kit::NSTrackingAreaOptions::MouseEnteredAndExited
                | objc2_app_kit::NSTrackingAreaOptions::ActiveInKeyWindow
                | objc2_app_kit::NSTrackingAreaOptions::InVisibleRect,
            Some(&cell),
            None,
        )
    };
    cell.addTrackingArea(&area);
    let cell = cell.into_super();
    let icon = NSImageView::new(mtm);
    icon.setTranslatesAutoresizingMaskIntoConstraints(false);
    match thumbnail {
        Some(image) => {
            icon.setImage(Some(image));
            icon.setImageScaling(NSImageScaling::ScaleNone);
        }
        None => {
            icon.setImage(symbol(symbol_name, title).as_deref());
            icon.setImageScaling(NSImageScaling::ScaleProportionallyDown);
            let config =
                NSImageSymbolConfiguration::configurationWithPointSize_weight(16., unsafe {
                    NSFontWeightRegular
                });
            icon.setSymbolConfiguration(Some(&config));
        }
    }
    let text = label(mtm, title);
    text.setMaximumNumberOfLines(2);
    typography::set(&text, 14., typography::Style::Semibold);
    let kind = if symbol_name == "music.note" {
        "Music"
    } else {
        "YouTube"
    };
    let detail = label(mtm, kind);
    typography::regular(&detail, 11.);
    detail.setTextColor(Some(&NSColor::secondaryLabelColor()));
    let detail_text = match progress {
        Some(progress) if progress > 0. => {
            format!("{kind} · {}% watched", (progress * 100.).round())
        }
        _ => kind.to_owned(),
    };
    detail.setStringValue(&ns(&detail_text));
    cell.setToolTip(Some(&ns(&format!("{title} · {kind}"))));
    cell.addSubview(&icon);
    cell.addSubview(&text);
    cell.addSubview(&detail);
    // How far it was watched: a thin accent bar along the thumbnail's bottom edge.
    if let Some(progress) = progress.filter(|progress| *progress > 0.) {
        let track = surface(mtm, 1.5, &NSColor::colorWithWhite_alpha(1., 0.28));
        track.setBorderWidth(0.);
        let fill = surface(mtm, 1.5, &crate::cinema_bar::accent_alpha(1.));
        fill.setBorderWidth(0.);
        icon.addSubview(&track);
        track.addSubview(&fill);
        let inner = THUMBNAIL_SIZE.width - 12.;
        activate(&[
            track
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&icon.leadingAnchor(), 6.),
            track
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&icon.trailingAnchor(), -6.),
            track
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&icon.bottomAnchor(), -4.),
            track.heightAnchor().constraintEqualToConstant(3.),
            fill.leadingAnchor()
                .constraintEqualToAnchor(&track.leadingAnchor()),
            fill.topAnchor().constraintEqualToAnchor(&track.topAnchor()),
            fill.bottomAnchor()
                .constraintEqualToAnchor(&track.bottomAnchor()),
            fill.widthAnchor()
                .constraintEqualToConstant((inner * progress).max(3.)),
        ]);
    }
    // Hover-only actions, on a capsule over the end of the title.
    let actions = surface(mtm, 15., &crate::cinema_bar::raised_color());
    let buttons = NSStackView::new(mtm);
    buttons.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    buttons.setSpacing(2.);
    buttons.setTranslatesAutoresizingMaskIntoConstraints(false);
    for (name, description, action, tint) in [
        (
            "play.fill",
            "Play",
            play,
            crate::cinema_bar::accent_alpha(1.),
        ),
        (
            "xmark",
            "Remove from Up Next",
            remove,
            NSColor::secondaryLabelColor(),
        ),
    ] {
        let button = NSButton::new(mtm);
        button.setBordered(false);
        button.setTitle(&ns(""));
        button.setImage(symbol(name, description).as_deref());
        button.setContentTintColor(Some(&tint));
        button.setToolTip(Some(&ns(description)));
        button.setTranslatesAutoresizingMaskIntoConstraints(false);
        unsafe {
            button.setTarget(Some(target));
            button.setAction(Some(action));
        }
        activate(&[
            button.widthAnchor().constraintEqualToConstant(26.),
            button.heightAnchor().constraintEqualToConstant(26.),
        ]);
        buttons.addArrangedSubview(&button);
    }
    actions.addSubview(&buttons);
    {
        use objc2_app_kit::NSUserInterfaceItemIdentification;
        actions.setIdentifier(Some(&ns(ACTIONS_ID)));
    }
    actions.setAlphaValue(0.);
    cell.addSubview(&actions);
    activate(&[
        buttons
            .leadingAnchor()
            .constraintEqualToAnchor_constant(&actions.leadingAnchor(), 3.),
        buttons
            .trailingAnchor()
            .constraintEqualToAnchor_constant(&actions.trailingAnchor(), -3.),
        buttons
            .centerYAnchor()
            .constraintEqualToAnchor(&actions.centerYAnchor()),
        actions.heightAnchor().constraintEqualToConstant(30.),
        actions
            .trailingAnchor()
            .constraintEqualToAnchor_constant(&cell.trailingAnchor(), -4.),
        actions
            .centerYAnchor()
            .constraintEqualToAnchor(&cell.centerYAnchor()),
    ]);
    unsafe {
        // Not the cell's imageView: the source list would tint the thumbnail on selection.
        cell.setTextField(Some(&text));
    }
    activate(&[
        icon.leadingAnchor()
            .constraintEqualToAnchor_constant(&cell.leadingAnchor(), 4.),
        icon.centerYAnchor()
            .constraintEqualToAnchor(&cell.centerYAnchor()),
        icon.widthAnchor()
            .constraintEqualToConstant(THUMBNAIL_SIZE.width),
        icon.heightAnchor()
            .constraintEqualToConstant(THUMBNAIL_SIZE.height),
        text.leadingAnchor()
            .constraintEqualToAnchor_constant(&icon.trailingAnchor(), 8.),
        text.trailingAnchor()
            .constraintEqualToAnchor_constant(&cell.trailingAnchor(), -4.),
        text.topAnchor()
            .constraintEqualToAnchor_constant(&cell.topAnchor(), 10.),
        detail
            .leadingAnchor()
            .constraintEqualToAnchor(&text.leadingAnchor()),
        detail
            .trailingAnchor()
            .constraintEqualToAnchor(&text.trailingAnchor()),
        detail
            .topAnchor()
            .constraintEqualToAnchor_constant(&text.bottomAnchor(), 3.),
        detail
            .bottomAnchor()
            .constraintLessThanOrEqualToAnchor_constant(&cell.bottomAnchor(), -6.),
    ]);
    cell.into_super()
}

/// Non-selectable explanatory row, used when a section is empty.
pub fn hint_cell(mtm: MainThreadMarker, text: &str) -> Retained<NSView> {
    let cell = NSTableCellView::initWithFrame(
        NSTableCellView::alloc(mtm),
        NSRect::new(NSPoint::new(0., 0.), NSSize::new(220., EMPTY_ROW_HEIGHT)),
    );
    let field = label(mtm, text);
    field.setMaximumNumberOfLines(3);
    field.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
    typography::regular(&field, 13.);
    field.setTextColor(Some(&NSColor::secondaryLabelColor()));
    let icon = NSImageView::new(mtm);
    icon.setTranslatesAutoresizingMaskIntoConstraints(false);
    icon.setImage(symbol("bookmark", "Up Next").as_deref());
    icon.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
    cell.addSubview(&icon);
    cell.addSubview(&field);
    activate(&[
        icon.leadingAnchor()
            .constraintEqualToAnchor_constant(&cell.leadingAnchor(), 8.),
        icon.topAnchor()
            .constraintEqualToAnchor_constant(&cell.topAnchor(), 16.),
        icon.widthAnchor().constraintEqualToConstant(18.),
        icon.heightAnchor().constraintEqualToConstant(18.),
        field
            .leadingAnchor()
            .constraintEqualToAnchor_constant(&icon.trailingAnchor(), 10.),
        field
            .trailingAnchor()
            .constraintEqualToAnchor_constant(&cell.trailingAnchor(), -4.),
        field
            .topAnchor()
            .constraintEqualToAnchor_constant(&cell.topAnchor(), 12.),
        field
            .bottomAnchor()
            .constraintLessThanOrEqualToAnchor_constant(&cell.bottomAnchor(), -8.),
    ]);
    cell.into_super()
}

/// Centered first-load and failure state shown before the YouTube page renders.
pub struct Placeholder {
    pub root: Retained<NSStackView>,
    /// The app icon, breathing in a soft glow while a section loads.
    logo: Retained<NSImageView>,
    icon: Retained<NSImageView>,
    title: Retained<NSTextField>,
    detail: Retained<NSTextField>,
    pub retry: Retained<NSButton>,
}

impl Placeholder {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let logo = NSImageView::new(mtm);
        if let Some(icon) = app_icon(mtm) {
            logo.setImage(Some(&rounded_image(&icon, 96., 0.)));
        }
        logo.setImageScaling(NSImageScaling::ScaleNone);
        logo.setWantsLayer(true);
        if let Some(layer) = logo.layer() {
            layer.setShadowColor(Some(&crate::cinema_bar::accent_alpha(1.).CGColor()));
            layer.setShadowOpacity(0.55);
            layer.setShadowRadius(28.);
            layer.setShadowOffset(NSSize::new(0., 0.));
        }
        let icon = NSImageView::new(mtm);
        let config = NSImageSymbolConfiguration::configurationWithPointSize_weight(34., unsafe {
            NSFontWeightRegular
        });
        icon.setSymbolConfiguration(Some(&config));
        icon.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
        let title = NSTextField::labelWithString(&ns(""), mtm);
        typography::set(&title, 17., typography::Style::Semibold);
        title.setAlignment(NSTextAlignment::Center);
        let detail = NSTextField::wrappingLabelWithString(&ns(""), mtm);
        typography::native(&detail);
        detail.setTextColor(Some(&NSColor::secondaryLabelColor()));
        detail.setAlignment(NSTextAlignment::Center);
        detail.setPreferredMaxLayoutWidth(320.);
        let retry =
            unsafe { NSButton::buttonWithTitle_target_action(&ns("Try Again"), None, None, mtm) };
        typography::native(&retry);
        let root = NSStackView::new(mtm);
        root.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        root.setSpacing(8.);
        root.setTranslatesAutoresizingMaskIntoConstraints(false);
        for view in [
            logo.as_ref() as &NSView,
            icon.as_ref(),
            title.as_ref(),
            detail.as_ref(),
            retry.as_ref(),
        ] {
            root.addArrangedSubview(view);
        }
        root.setCustomSpacing_afterView(12., &icon);
        root.setCustomSpacing_afterView(20., &detail);
        root.setCustomSpacing_afterView(18., &logo);
        let placeholder = Self {
            root,
            logo,
            icon,
            title,
            detail,
            retry,
        };
        placeholder.show_loading("Loading YouTube");
        placeholder
    }

    /// The breathing logo plus a single status line. No progress number — the page doesn't
    /// report one.
    pub fn show_loading(&self, title: &str) {
        for view in [
            self.icon.as_ref() as &NSView,
            self.detail.as_ref(),
            self.retry.as_ref(),
        ] {
            view.setHidden(true);
        }
        self.title.setStringValue(&ns(title));
        self.title.setHidden(false);
        self.title
            .setTextColor(Some(&NSColor::secondaryLabelColor()));
        if self.logo.isHidden() || self.root.isHidden() {
            self.logo.setHidden(false);
            crate::motion::breathe(&self.logo, 0.45);
        }
        self.root.setHidden(false);
    }

    pub fn show_failure(&self, symbol_name: &str, title: &str, detail: &str) {
        crate::motion::stop(&self.logo);
        self.logo.setHidden(true);
        self.title.setTextColor(Some(&NSColor::labelColor()));
        self.icon.setImage(symbol(symbol_name, title).as_deref());
        self.title.setStringValue(&ns(title));
        self.detail.setStringValue(&ns(detail));
        for view in [
            self.icon.as_ref() as &NSView,
            self.title.as_ref(),
            self.detail.as_ref(),
            self.retry.as_ref(),
        ] {
            view.setHidden(false);
        }
        self.root.setHidden(false);
    }

    pub fn hide(&self) {
        crate::motion::stop(&self.logo);
        self.root.setHidden(true);
    }
}

/// Floating message near the bottom of the content area.
pub struct Notice {
    pub root: Retained<NSBox>,
    icon: Retained<NSImageView>,
    label: Retained<NSTextField>,
    pub undo: Retained<NSButton>,
    pub close: Retained<NSButton>,
}

/// The glyph and whether it is a warning (amber) for a notice's text.
pub fn notice_symbol(text: &str) -> (&'static str, bool) {
    let lower = text.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    if has(&[
        "couldn't",
        "can't",
        "didn't",
        "blocked",
        "isn't",
        "unreadable",
        "not supported",
        "only youtube",
        "not a valid",
    ]) {
        ("exclamationmark.triangle.fill", true)
    } else if has(&["skipped"]) {
        ("forward.end.fill", false)
    } else if has(&["loop"]) {
        ("repeat", false)
    } else if has(&["pictures"]) {
        ("camera.fill", false)
    } else if has(&["sleep"]) {
        ("moon.zzz.fill", false)
    } else if has(&["focus mode"]) {
        ("eye.slash.fill", false)
    } else if has(&["speed"]) {
        ("gauge.with.dots.needle.67percent", false)
    } else if has(&["available", "update", "latest version"]) {
        ("arrow.down.circle.fill", false)
    } else if has(&["added", "imported", "exported", "playing next", "saved"]) {
        ("checkmark.circle.fill", false)
    } else if has(&["browser"]) {
        ("safari.fill", false)
    } else {
        ("info.circle.fill", false)
    }
}

impl Notice {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let root = surface(mtm, 19., &crate::cinema_bar::floating_color());
        let label = NSTextField::wrappingLabelWithString(&ns(""), mtm);
        label.setPreferredMaxLayoutWidth(380.);
        // The empty glass behind pulls inward harder than wrapping text pushes out by default.
        label.setContentCompressionResistancePriority_forOrientation(
            750.,
            objc2_app_kit::NSLayoutConstraintOrientation::Horizontal,
        );
        typography::set(&label, 13., typography::Style::Medium);
        label.setTranslatesAutoresizingMaskIntoConstraints(false);
        let icon = NSImageView::new(mtm);
        icon.setSymbolConfiguration(Some(
            &NSImageSymbolConfiguration::configurationWithPointSize_weight(15., unsafe {
                NSFontWeightSemibold
            }),
        ));
        icon.setTranslatesAutoresizingMaskIntoConstraints(false);
        let close = unsafe { NSButton::buttonWithTitle_target_action(&ns(""), None, None, mtm) };
        close.setImage(symbol("xmark.circle.fill", "Dismiss").as_deref());
        close.setBordered(false);
        close.setContentTintColor(Some(&NSColor::tertiaryLabelColor()));
        close.setTranslatesAutoresizingMaskIntoConstraints(false);
        let undo = unsafe { NSButton::buttonWithTitle_target_action(&ns("Undo"), None, None, mtm) };
        typography::native(&undo);
        undo.setToolTip(Some(&ns("Restore the removed video")));
        undo.setHidden(true);
        let buttons = NSStackView::new(mtm);
        buttons.setSpacing(6.);
        buttons.setTranslatesAutoresizingMaskIntoConstraints(false);
        buttons.addArrangedSubview(&undo);
        buttons.addArrangedSubview(&close);
        let content = NSView::new(mtm);
        content.addSubview(&icon);
        content.addSubview(&label);
        content.addSubview(&buttons);
        root.setContentView(Some(&content));
        add_glass(mtm, &root);
        activate(&[
            icon.leadingAnchor()
                .constraintEqualToAnchor_constant(&content.leadingAnchor(), 14.),
            icon.centerYAnchor()
                .constraintEqualToAnchor(&content.centerYAnchor()),
            icon.widthAnchor().constraintEqualToConstant(20.),
            label
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&icon.trailingAnchor(), 10.),
            label
                .topAnchor()
                .constraintEqualToAnchor_constant(&content.topAnchor(), 10.),
            label
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&content.bottomAnchor(), -10.),
            buttons
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&label.trailingAnchor(), 10.),
            buttons
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&content.trailingAnchor(), -10.),
            buttons
                .centerYAnchor()
                .constraintEqualToAnchor(&content.centerYAnchor()),
        ]);
        root.setHidden(true);
        Self {
            root,
            icon,
            label,
            undo,
            close,
        }
    }

    /// Expand from the top edge; replace an existing message in place.
    pub fn show(&self, text: &str) {
        let (name, warning) = notice_symbol(text);
        self.icon.setImage(symbol(name, "").as_deref());
        let tint = if warning {
            crate::cinema_bar::warm_color()
        } else {
            crate::cinema_bar::accent_alpha(1.)
        };
        self.icon.setContentTintColor(Some(&tint));
        self.label.setStringValue(&ns(text));
        let appearing = self.root.isHidden() || self.root.alphaValue() < 1.;
        self.root.setAlphaValue(1.);
        self.root.setHidden(false);
        if appearing {
            self.root.layoutSubtreeIfNeeded();
            motion::scale_in(&self.root, 0.88, 0., 7.);
        } else {
            motion::crossfade(&self.root, 0.13);
        }
    }

    /// Fades the notice out.
    pub fn hide(&self) {
        if self.root.isHidden() {
            return;
        }
        motion::shrink_notice(&self.root);
        let (root, fading) = (self.root.clone(), self.root.clone());
        crate::motion::animate(
            0.15,
            false,
            move || {
                use objc2_app_kit::NSAnimatablePropertyContainer;
                fading.animator().setAlphaValue(0.);
            },
            move || {
                // Shown again while fading out: `show` set it back to opaque.
                if root.alphaValue() == 0. {
                    root.setHidden(true);
                }
            },
        );
    }
}
/// A compact, actionable countdown above the page, away from the player's controls.
pub struct AutoNextNotice {
    pub root: Retained<NSBox>,
    label: Retained<NSTextField>,
    bar: Retained<NSBox>,
    pub play: Retained<NSButton>,
    pub cancel: Retained<NSButton>,
}

impl AutoNextNotice {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let root = surface(mtm, 14., &crate::cinema_bar::floating_color());
        let label = NSTextField::wrappingLabelWithString(&ns(""), mtm);
        typography::native(&label);
        label.setPreferredMaxLayoutWidth(350.);
        // The empty glass behind pulls inward harder than wrapping text pushes out by default.
        label.setContentCompressionResistancePriority_forOrientation(
            750.,
            objc2_app_kit::NSLayoutConstraintOrientation::Horizontal,
        );
        label.setTranslatesAutoresizingMaskIntoConstraints(false);
        let play =
            unsafe { NSButton::buttonWithTitle_target_action(&ns("Play Now"), None, None, mtm) };
        let cancel =
            unsafe { NSButton::buttonWithTitle_target_action(&ns("Cancel"), None, None, mtm) };
        cancel.setKeyEquivalent(&ns("\u{1b}"));
        cancel.setKeyEquivalentModifierMask(objc2_app_kit::NSEventModifierFlags::empty());
        for button in [&play, &cancel] {
            typography::native(button);
            button.setTranslatesAutoresizingMaskIntoConstraints(false);
        }
        let bar = surface(mtm, 1.5, &crate::cinema_bar::accent_alpha(0.95));
        bar.setBorderWidth(0.);
        let content = NSView::new(mtm);
        content.addSubview(&label);
        content.addSubview(&play);
        content.addSubview(&cancel);
        content.addSubview(&bar);
        root.setContentView(Some(&content));
        add_glass(mtm, &root);
        activate(&[
            label
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&content.leadingAnchor(), 14.),
            label
                .topAnchor()
                .constraintEqualToAnchor_constant(&content.topAnchor(), 10.),
            label
                .bottomAnchor()
                .constraintEqualToAnchor_constant(&content.bottomAnchor(), -12.),
            play.leadingAnchor()
                .constraintEqualToAnchor_constant(&label.trailingAnchor(), 10.),
            play.centerYAnchor()
                .constraintEqualToAnchor(&content.centerYAnchor()),
            cancel
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&play.trailingAnchor(), 4.),
            cancel
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&content.trailingAnchor(), -10.),
            cancel
                .centerYAnchor()
                .constraintEqualToAnchor(&content.centerYAnchor()),
            bar.leadingAnchor()
                .constraintEqualToAnchor_constant(&content.leadingAnchor(), 8.),
            bar.trailingAnchor()
                .constraintEqualToAnchor_constant(&content.trailingAnchor(), -8.),
            bar.bottomAnchor()
                .constraintEqualToAnchor_constant(&content.bottomAnchor(), -3.),
            bar.heightAnchor().constraintEqualToConstant(3.),
        ]);
        root.setHidden(true);
        Self {
            root,
            label,
            bar,
            play,
            cancel,
        }
    }

    pub fn show(&self, title: &str, seconds: u8) {
        let appearing = self.root.isHidden();
        self.label
            .setStringValue(&ns(&format!("Playing {title} in {seconds} s")));
        self.bar
            .setFillColor(&crate::cinema_bar::accent_alpha(0.95));
        self.root.setHidden(false);
        if appearing {
            crate::motion::scale_in(&self.root, 0.96, 0., -12.);
            self.start_countdown_bar(seconds);
        }
    }

    fn start_countdown_bar(&self, seconds: u8) {
        self.bar.setWantsLayer(true);
        let Some(layer) = self.bar.layer() else {
            return;
        };
        layer.removeAnimationForKey(&ns("countdown"));
        if crate::motion::reduced() || seconds == 0 {
            return;
        }
        // Shrink horizontally from the leading edge cleanly in GPU coordinates.
        let scale = objc2_quartz_core::CABasicAnimation::animationWithKeyPath(Some(&ns(
            "transform.scale.x",
        )));
        unsafe {
            scale.setFromValue(Some(&objc2_foundation::NSNumber::new_f64(1.)));
            scale.setToValue(Some(&objc2_foundation::NSNumber::new_f64(0.)));
        }
        scale.setDuration(f64::from(seconds));
        scale.setTimingFunction(Some(
            &objc2_quartz_core::CAMediaTimingFunction::functionWithName(unsafe {
                objc2_quartz_core::kCAMediaTimingFunctionLinear
            }),
        ));
        scale.setRemovedOnCompletion(false);
        scale.setFillMode(unsafe { objc2_quartz_core::kCAFillModeForwards });
        layer.addAnimation_forKey(&scale, Some(&ns("countdown")));
    }

    pub fn hide(&self) {
        if let Some(layer) = self.bar.layer() {
            layer.removeAnimationForKey(&ns("countdown"));
        }
        self.root.setHidden(true);
    }
}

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

pub const TOGGLE_WIDTH: f64 = 44.;
const TOGGLE_HEIGHT: f64 = 24.;
const TOGGLE_PAD: f64 = 3.;
const TOGGLE_KNOB: f64 = TOGGLE_HEIGHT - TOGGLE_PAD * 2.;
/// The knob reaches toward its destination while held, keeping the outside edge fixed.
const TOGGLE_STRETCH: f64 = 4.;

pub(crate) struct ToggleLayers {
    track: Retained<CALayer>,
    fill: Retained<CALayer>,
    knob: Retained<CALayer>,
    /// The dash gives way to a drawn check, independent of accent color.
    dash: Retained<CALayer>,
    tick: Retained<CAShapeLayer>,
    hovered: Cell<bool>,
    pressed: Cell<bool>,
}

objc2::define_class!(
    /// An AppKit switch with a sliding, two-state thumb.
    #[unsafe(super(NSButton, objc2_app_kit::NSControl, NSView, objc2_app_kit::NSResponder, objc2_foundation::NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ToggleLayers]
    pub(crate) struct ToggleSwitch;

    impl ToggleSwitch {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            // Drawn exclusively with Core Animation sublayers.
        }

        #[unsafe(method(setState:))]
        fn set_state(&self, state: objc2_foundation::NSInteger) {
            let _: () = unsafe { objc2::msg_send![super(self), setState: state] };
            self.sync_visuals(motion::SELECT);
        }

        // A click, Space, or performClick: flips the cell without calling `setState:`; this is the
        // first call that sees the new state.
        #[unsafe(method(sendAction:to:))]
        fn send_action(&self, action: Option<Sel>, target: Option<&AnyObject>) -> bool {
            self.ivars().pressed.set(false);
            self.sync_visuals(motion::SELECT);
            unsafe { objc2::msg_send![super(self), sendAction: action, to: target] }
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &objc2_app_kit::NSEvent) {
            self.ivars().hovered.set(true);
            self.sync_visuals(motion::PRESS);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &objc2_app_kit::NSEvent) {
            self.ivars().hovered.set(false);
            self.sync_visuals(motion::PRESS);
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &objc2_app_kit::NSEvent) {
            self.ivars().pressed.set(self.isEnabled());
            self.sync_visuals(motion::PRESS);
            let _: () = unsafe { objc2::msg_send![super(self), mouseDown: event] };
            // Still set when the pointer was let go outside, which sends no action.
            if self.ivars().pressed.replace(false) {
                self.sync_visuals(motion::PRESS);
            }
        }

        #[unsafe(method(intrinsicContentSize))]
        fn intrinsic_content_size(&self) -> NSSize {
            NSSize::new(TOGGLE_WIDTH, TOGGLE_HEIGHT)
        }
    }
);

impl ToggleSwitch {
    pub fn new(
        mtm: MainThreadMarker,
        title: &str,
        on: bool,
        target: Option<&AnyObject>,
        action: Option<Sel>,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ToggleLayers {
            track: CALayer::new(),
            fill: CALayer::new(),
            knob: CALayer::new(),
            dash: CALayer::new(),
            tick: CAShapeLayer::new(),
            hovered: Cell::new(false),
            pressed: Cell::new(false),
        });
        let frame = NSRect::new(
            NSPoint::new(0., 0.),
            NSSize::new(TOGGLE_WIDTH, TOGGLE_HEIGHT),
        );
        let switch: Retained<Self> = unsafe { objc2::msg_send![super(this), initWithFrame: frame] };
        switch.setButtonType(objc2_app_kit::NSButtonType::Switch);
        switch.setBordered(false);
        switch.setTitle(&ns(""));
        switch.setAccessibilityLabel(Some(&ns(title)));
        switch.setToolTip(Some(&ns(title)));
        unsafe {
            switch.setTarget(target);
            switch.setAction(action);
        }
        switch.setTranslatesAutoresizingMaskIntoConstraints(false);
        switch.setWantsLayer(true);

        let ToggleLayers {
            track,
            fill,
            knob,
            dash,
            tick,
            ..
        } = switch.ivars();
        track.setFrame(frame);
        track.setCornerRadius(TOGGLE_HEIGHT / 2.);
        track.setBorderWidth(1.);
        // Slide a fixed-size fill behind the thumb; the track clips both ends.
        track.setMasksToBounds(true);
        fill.setBounds(frame);
        fill.setCornerRadius(TOGGLE_HEIGHT / 2.);
        track.addSublayer(fill);
        let circle = NSRect::new(NSPoint::ZERO, NSSize::new(TOGGLE_KNOB, TOGGLE_KNOB));
        let center = NSPoint::new(TOGGLE_KNOB / 2., TOGGLE_KNOB / 2.);
        knob.setBounds(circle);
        knob.setCornerRadius(TOGGLE_KNOB / 2.);
        knob.setShadowPath(Some(
            &NSBezierPath::bezierPathWithOvalInRect(circle).CGPath(),
        ));
        knob.setShadowOpacity(0.22);
        knob.setShadowRadius(1.5);
        knob.setShadowOffset(NSSize::new(0., 1.));
        dash.setBounds(NSRect::new(NSPoint::ZERO, NSSize::new(7., 2.)));
        dash.setPosition(center);
        dash.setCornerRadius(1.);
        dash.setBackgroundColor(Some(&crate::cinema_bar::raised_color().CGColor()));
        knob.addSublayer(dash);
        let path = NSBezierPath::new();
        path.moveToPoint(NSPoint::new(5.2, 9.4));
        path.lineToPoint(NSPoint::new(7.9, 12.1));
        path.lineToPoint(NSPoint::new(12.9, 6.4));
        tick.setPath(Some(&path.CGPath()));
        tick.setBounds(circle);
        tick.setPosition(center);
        tick.setFillColor(None);
        tick.setLineWidth(2.);
        tick.setLineCap(unsafe { kCALineCapRound });
        tick.setLineJoin(unsafe { kCALineJoinRound });
        knob.addSublayer(tick);
        if let Some(root) = switch.layer() {
            root.setMasksToBounds(false);
            root.addSublayer(track);
            root.addSublayer(knob);
        }

        let area = unsafe {
            objc2_app_kit::NSTrackingArea::initWithRect_options_owner_userInfo(
                objc2_app_kit::NSTrackingArea::alloc(),
                NSRect::ZERO,
                objc2_app_kit::NSTrackingAreaOptions::MouseEnteredAndExited
                    | objc2_app_kit::NSTrackingAreaOptions::ActiveInKeyWindow
                    | objc2_app_kit::NSTrackingAreaOptions::InVisibleRect,
                Some(&switch),
                None,
            )
        };
        switch.addTrackingArea(&area);
        activate(&[
            switch.widthAnchor().constraintEqualToConstant(TOGGLE_WIDTH),
            switch
                .heightAnchor()
                .constraintEqualToConstant(TOGGLE_HEIGHT),
        ]);
        switch.setState(if on {
            objc2_app_kit::NSControlStateValueOn
        } else {
            objc2_app_kit::NSControlStateValueOff
        });
        switch
    }

    fn sync_visuals(&self, duration: f64) {
        let ToggleLayers {
            track,
            fill,
            knob,
            dash,
            tick,
            hovered,
            pressed,
        } = self.ivars();
        let on = self.state() == objc2_app_kit::NSControlStateValueOn;
        let accent = crate::cinema_bar::accent_alpha(1.);
        let hot = hovered.get() || pressed.get();
        let edge = if hot {
            accent.colorWithAlphaComponent(0.85)
        } else {
            NSColor::labelColor().colorWithAlphaComponent(0.12)
        };
        let rail = NSColor::labelColor().colorWithAlphaComponent(if hot { 0.34 } else { 0.22 });
        let thumb = if on {
            crate::cinema_bar::background_color()
        } else {
            NSColor::whiteColor()
        };
        let stretch = if pressed.get() && !motion::reduced() {
            TOGGLE_STRETCH
        } else {
            0.
        };
        let inset = (TOGGLE_HEIGHT + stretch) / 2.;
        let x = if on { TOGGLE_WIDTH - inset } else { inset };
        let duration = if self.window().is_some() {
            duration
        } else {
            0.
        };
        motion::layers(duration, || {
            track.setBackgroundColor(Some(&rail.CGColor()));
            track.setBorderColor(Some(&edge.CGColor()));
            fill.setBackgroundColor(Some(&accent.CGColor()));
            let fill_x = if on {
                TOGGLE_WIDTH / 2.
            } else {
                -TOGGLE_WIDTH / 2.
            };
            fill.setPosition(NSPoint::new(fill_x, TOGGLE_HEIGHT / 2.));
            knob.setBackgroundColor(Some(&thumb.CGColor()));
            knob.setPosition(NSPoint::new(x, TOGGLE_HEIGHT / 2.));
            motion::scale(knob, 1. + stretch / TOGGLE_KNOB, 1.);
            dash.setOpacity(if on { 0. } else { 0.65 });
            tick.setStrokeColor(Some(&accent.CGColor()));
            tick.setStrokeEnd(if on { 1. } else { 0. });
        });
    }

    pub(crate) fn finish_motion(&self) {
        let layers = self.ivars();
        for layer in [&layers.track, &layers.fill, &layers.knob, &layers.dash] {
            layer.removeAllAnimations();
        }
        layers.tick.removeAllAnimations();
    }
}

/// Refreshes the accent tint of `control` when it is a [`ToggleSwitch`].
pub fn sync_toggle_accent(control: &objc2_app_kit::NSControl) {
    if let Some(switch) = control.downcast_ref::<ToggleSwitch>() {
        switch.sync_visuals(motion::SELECT);
    }
}
