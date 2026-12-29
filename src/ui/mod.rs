//! Small AppKit builders for DooTube's native chrome.
use objc2::{
    AllocAnyThread, MainThreadOnly, Message,
    rc::Retained,
    runtime::{AnyObject, Bool, Sel},
};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSBezierPath, NSBox, NSBoxType, NSButton, NSColor,
    NSCompositingOperation, NSFontWeightRegular, NSGlassEffectView, NSImage, NSImageScaling,
    NSImageSymbolConfiguration, NSImageView, NSLayoutConstraint, NSLineBreakMode, NSMenu,
    NSMenuItem, NSResponder, NSStackView, NSTableCellView, NSTextField, NSTrackingArea,
    NSTrackingAreaOptions, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{
    MainThreadMarker, NSArray, NSObject, NSPoint, NSRect, NSSize, NSString,
};
use std::cell::RefCell;

use crate::typography;

mod drawer;
mod notices;
mod now_playing;
mod toggle;

pub use drawer::{DrawerConfig, DrawerShell};
pub use notices::{AutoNextNotice, Notice, Placeholder, notice_symbol};
pub use now_playing::NowPlayingCard;
pub(crate) use toggle::ToggleSwitch;
pub use toggle::{TOGGLE_WIDTH, sync_toggle_accent};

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

/// Pins all four edges of `view` to `parent` using Auto Layout constraints.
pub fn pin_edges(view: &NSView, parent: &NSView) {
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    activate(&[
        view.topAnchor()
            .constraintEqualToAnchor(&parent.topAnchor()),
        view.bottomAnchor()
            .constraintEqualToAnchor(&parent.bottomAnchor()),
        view.leadingAnchor()
            .constraintEqualToAnchor(&parent.leadingAnchor()),
        view.trailingAnchor()
            .constraintEqualToAnchor(&parent.trailingAnchor()),
    ]);
}

/// Installs a tracking area covering `view`'s visible rect for mouse enter/exit in the key window.
pub fn add_hover_tracking(view: &NSView, owner: &AnyObject) {
    let area = unsafe {
        NSTrackingArea::initWithRect_options_owner_userInfo(
            NSTrackingArea::alloc(),
            NSRect::ZERO,
            NSTrackingAreaOptions::MouseEnteredAndExited
                | NSTrackingAreaOptions::ActiveInKeyWindow
                | NSTrackingAreaOptions::InVisibleRect,
            Some(owner),
            None,
        )
    };
    view.addTrackingArea(&area);
}

objc2::define_class!(
    /// An `NSView` with a top-left origin for scroll-view document containers.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    pub struct FlippedView;

    impl FlippedView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl FlippedView {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        unsafe { objc2::msg_send![Self::alloc(mtm), init] }
    }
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
pub(super) fn add_glass(mtm: MainThreadMarker, surface: &Retained<NSBox>) {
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

pub(super) fn label(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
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
    #[unsafe(super(NSTableCellView, NSView, NSResponder, NSObject))]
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
    add_hover_tracking(&cell, &cell);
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
