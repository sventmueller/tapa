//! The settings window as macOS's own and Dango's: the panes in a sidebar, the chosen one's page beside it, scrolling
//! when it is taller than the window; the window's title names the page for the Window menu and VoiceOver but does
//! not show.

use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAccessibility, NSFont, NSFontAttributeName, NSImageScaling, NSImageView, NSLayoutAttribute, NSScrollView,
    NSSplitViewController, NSSplitViewItem, NSStackView, NSStringDrawing, NSTabViewController,
    NSTabViewControllerTabStyle, NSTabViewItem, NSTableCellView, NSTableColumn, NSTableView, NSTableViewStyle,
    NSTextField, NSUserInterfaceLayoutOrientation, NSView, NSViewController, NSViewControllerTransitionOptions,
    NSWindow, NSWindowStyleMask, NSWindowTitleVisibility,
};
use objc2_foundation::{NSDictionary, NSEdgeInsets, NSIndexSet, NSPoint, NSSize, NSString};
use splat_i18n::t;

use super::Pane;
use super::layout::{self, MARGIN, WIDTH};
use super::target::Target;
use ide_ui_common::ground::{self, Part};
use ide_ui_common::panel::tint_symbols;
use ide_ui_common::theme;
use ide_ui_common::ui_size::{self, Aspect};
use ide_ui_common::util::{Observation, activate, fixed_size, label, ns};

/// The width of a page with its margins and the room of a scroller beside it.
const PAGE_WIDTH: f64 = WIDTH + 2.0 * MARGIN + 16.0;
const HEIGHT: f64 = 640.0;
const MIN_HEIGHT: f64 = 360.0;
const ICON: f64 = 20.0;
const ICON_GAP: f64 = 6.0;
const ROW_PADDING: f64 = 8.0;
/// The room a sidebar keeps around its rows, which macOS's own settings windows show.
const SIDEBAR_MARGIN: f64 = 28.0;
const SIDEBAR_MIN: f64 = 190.0;
/// The height of a sidebar row, as in macOS's own settings windows.
const SIDEBAR_ROW: f64 = 28.0;
/// The point size of every sidebar symbol, so none is scaled to the column.
const SYMBOL: f64 = 15.0;

/// The parts of the window the settings keep.
pub(super) struct Parts {
    pub(super) window: Retained<NSWindow>,
    pub(super) tabs: Retained<NSTabViewController>,
    pub(super) table: Retained<NSTableView>,
    pub(super) list: Retained<NSScrollView>,
    pub(super) _split: Retained<NSSplitViewController>,
    /// Keep what the pages build later at the interface size, and the sidebar's symbols in the theme's colours.
    _watches: Vec<Observation>,
}

/// The window with a page for each of `views`, in the order of [`Pane::ALL`], and `notice` above the pages.
pub(super) fn build(mtm: MainThreadMarker, target: &Target, views: &[Retained<NSView>], notice: &NSView) -> Parts {
    let tabs = NSTabViewController::new(mtm);
    tabs.setTabStyle(NSTabViewControllerTabStyle::Unspecified);
    tabs.setTransitionOptions(NSViewControllerTransitionOptions::None);
    let mut watches: Vec<Observation> = Pane::ALL
        .iter()
        .zip(views)
        .map(|(pane, view)| add_page(&tabs, *pane, view))
        .collect();
    let (table, list) = sidebar(mtm, target);
    let symbols = Weak::from_retained(&table);
    watches.push(theme::on_change(mtm, move || {
        if let Some(table) = symbols.load() {
            tint_symbols(&table);
        }
    }));
    let split = NSSplitViewController::new(mtm);
    let side_controller = NSViewController::new(mtm);
    side_controller.setView(&holding(mtm, &list));
    ground::lay(&side_controller.view(), Part::Sidebar);
    let side = NSSplitViewItem::sidebarWithViewController(&side_controller);
    side.setCanCollapse(false);
    ui_size::keep(&*side, Aspect::Length, |side| {
        let width = sidebar_width();
        side.setMinimumThickness(width);
        side.setMaximumThickness(width);
    });
    split.addSplitViewItem(&side);
    let pages = NSViewController::new(mtm);
    pages.addChildViewController(&tabs);
    pages.setView(&holding(mtm, &with_notice(mtm, notice, &tabs.view())));
    ground::lay(&pages.view(), Part::Window);
    let content = NSSplitViewItem::splitViewItemWithViewController(&pages);
    ui_size::keep(&*content, Aspect::Length, |content| {
        content.setMinimumThickness(ui_size::scaled(PAGE_WIDTH))
    });
    split.addSplitViewItem(&content);
    let window = NSWindow::windowWithContentViewController(&split);
    window.setStyleMask(
        NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::FullSizeContentView,
    );
    window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    ground::prepare(&window);
    window.setContentSize(NSSize::new(natural_width(), HEIGHT));
    follow_width(&window);
    // SAFETY: The settings keep their own reference, so closing must not release the window under them.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setDelegate(Some(ProtocolObject::from_ref(target)));
    Parts {
        window,
        tabs,
        table,
        list,
        _split: split,
        _watches: watches,
    }
}

/// The window's width with the sidebar showing every pane's title whole and a page beside it, at the interface size.
fn natural_width() -> f64 {
    sidebar_width() + ui_size::scaled(PAGE_WIDTH)
}

/// Keeps `window` no narrower than its sidebar and a page at the interface size, and as wide as they are while the user
/// did not widen it; the list then lines up with the page's first heading again.
fn follow_width(window: &NSWindow) {
    let shown = std::cell::Cell::new(natural_width());
    ui_size::keep(window, Aspect::Layout, move |window| {
        let width = natural_width();
        window.setContentMinSize(NSSize::new(width, MIN_HEIGHT));
        let size = window.contentRectForFrameRect(window.frame()).size;
        if size.width < width || (size.width - shown.get()).abs() < 1.0 {
            window.setContentSize(NSSize::new(width, size.height));
        }
        shown.set(width);
        super::align_open();
    });
}

/// `notice` over the pages, taking no room while it is hidden.
fn with_notice(mtm: MainThreadMarker, notice: &NSView, pages: &NSView) -> Retained<NSView> {
    let stack = NSStackView::new(mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    stack.setAlignment(NSLayoutAttribute::Leading);
    stack.setSpacing(ide_ui_common::style::space::S);
    stack.addArrangedSubview(notice);
    stack.addArrangedSubview(pages);
    stack.setEdgeInsets(NSEdgeInsets {
        top: 0.0,
        left: 0.0,
        bottom: 0.0,
        right: 0.0,
    });
    activate([
        pages.widthAnchor().constraintEqualToAnchor(&stack.widthAnchor()),
        notice
            .widthAnchor()
            .constraintEqualToAnchor_constant(&stack.widthAnchor(), -2.0 * MARGIN),
    ]);
    stack.into_super()
}

/// The orange line over the pages that names what the settings file gets wrong.
pub(super) fn notice(mtm: MainThreadMarker) -> Retained<NSTextField> {
    let notice = NSTextField::wrappingLabelWithString(&ns(""), mtm);
    notice.setTextColor(Some(&ide_ui_common::paint::orange()));
    notice.setFont(Some(&NSFont::systemFontOfSize(NSFont::smallSystemFontSize())));
    notice.setPreferredMaxLayoutWidth(WIDTH);
    ide_ui_common::scale::follow(&notice);
    notice
}

fn holding(mtm: MainThreadMarker, list: &NSView) -> Retained<NSView> {
    let view = NSView::new(mtm);
    view.addSubview(list);
    list.setTranslatesAutoresizingMaskIntoConstraints(false);
    activate([
        list.topAnchor().constraintEqualToAnchor(&view.topAnchor()),
        list.bottomAnchor().constraintEqualToAnchor(&view.bottomAnchor()),
        list.leadingAnchor().constraintEqualToAnchor(&view.leadingAnchor()),
        list.trailingAnchor().constraintEqualToAnchor(&view.trailingAnchor()),
    ]);
    view
}

/// The sidebar's width at which every pane's title shows whole, at the interface size.
fn sidebar_width() -> f64 {
    let font = ui_size::system(NSFont::systemFontSize());
    let attributes = NSDictionary::<NSString, AnyObject>::from_retained_objects(
        &[ide_ui_common::constant!(NSFontAttributeName)],
        &[font.into()],
    );
    let widest = Pane::ALL
        .iter()
        // SAFETY: The attributes hold a font, as the method expects.
        .map(|pane| unsafe { ns(pane.title()).sizeWithAttributes(Some(&attributes)) }.width)
        .fold(0.0, f64::max);
    (widest + ui_size::scaled(ICON + ICON_GAP + 2.0 * ROW_PADDING + SIDEBAR_MARGIN))
        .ceil()
        .max(ui_size::scaled(SIDEBAR_MIN))
}

/// Adds the page of `pane` as a tab, with the page's margins, in a scroll view that shows it from its top, at the
/// interface size and following it in what the page builds later.
fn add_page(tabs: &NSTabViewController, pane: Pane, content: &NSView) -> Observation {
    let mtm = tabs.mtm();
    let view = layout::page(mtm, content);
    let document = ide_ui_common::util::flipped(mtm);
    document.addSubview(&view);
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    let scroll = NSScrollView::new(mtm);
    scroll.setHasVerticalScroller(true);
    scroll.setAutohidesScrollers(true);
    scroll.setDrawsBackground(false);
    scroll.setDocumentView(Some(&document));
    document.setTranslatesAutoresizingMaskIntoConstraints(false);
    let clip = scroll.contentView();
    activate([
        view.topAnchor().constraintEqualToAnchor(&document.topAnchor()),
        view.bottomAnchor().constraintEqualToAnchor(&document.bottomAnchor()),
        view.centerXAnchor().constraintEqualToAnchor(&document.centerXAnchor()),
        view.leadingAnchor()
            .constraintGreaterThanOrEqualToAnchor(&document.leadingAnchor()),
        document.leadingAnchor().constraintEqualToAnchor(&clip.leadingAnchor()),
        document
            .trailingAnchor()
            .constraintEqualToAnchor(&clip.trailingAnchor()),
        document.topAnchor().constraintEqualToAnchor(&clip.topAnchor()),
    ]);
    let controller = NSViewController::new(mtm);
    controller.setView(&scroll);
    controller.setTitle(Some(&ns(pane.title())));
    let item = NSTabViewItem::tabViewItemWithViewController(&controller);
    item.setLabel(&ns(pane.title()));
    tabs.addTabViewItem(&item);
    ide_ui_common::scale::follow(&view);
    ide_ui_common::scale::watch(&view)
}

fn sidebar(mtm: MainThreadMarker, target: &Target) -> (Retained<NSTableView>, Retained<NSScrollView>) {
    let table = NSTableView::new(mtm);
    table.setStyle(NSTableViewStyle::SourceList);
    ui_size::follow_rows(&table, SIDEBAR_ROW);
    table.setHeaderView(None);
    table.addTableColumn(&NSTableColumn::initWithIdentifier(
        NSTableColumn::alloc(mtm),
        &ns("pane"),
    ));
    table.setAllowsEmptySelection(false);
    table.setAccessibilityLabel(Some(&ns(t("Einstellungen"))));
    ide_ui_common::util::set_table_source(&table, target);
    let scroll = NSScrollView::new(mtm);
    scroll.setDocumentView(Some(&table));
    scroll.setHasVerticalScroller(true);
    scroll.setAutohidesScrollers(true);
    scroll.setDrawsBackground(false);
    scroll.setAutomaticallyAdjustsContentInsets(false);
    table.reloadData();
    (table, scroll)
}

/// A sidebar row: the pane's symbol and its title.
pub(super) fn sidebar_cell(mtm: MainThreadMarker, pane: Pane) -> Retained<NSView> {
    let cell = NSTableCellView::new(mtm);
    let icon = NSImageView::new(mtm);
    icon.setImage(ide_ui_common::util::symbol_at(pane.symbol(), pane.title(), SYMBOL).as_deref());
    icon.setImageScaling(NSImageScaling::ScaleNone);
    let text = label(mtm, pane.title());
    cell.addSubview(&icon);
    cell.addSubview(&text);
    // SAFETY: Both are subviews of the cell, which keeps them.
    unsafe {
        cell.setImageView(Some(&icon));
        cell.setTextField(Some(&text));
    }
    icon.setTranslatesAutoresizingMaskIntoConstraints(false);
    text.setTranslatesAutoresizingMaskIntoConstraints(false);
    fixed_size(&icon, ICON, ICON);
    activate([
        icon.leadingAnchor().constraintEqualToAnchor(&cell.leadingAnchor()),
        icon.centerYAnchor().constraintEqualToAnchor(&cell.centerYAnchor()),
        text.leadingAnchor()
            .constraintEqualToAnchor_constant(&icon.trailingAnchor(), ICON_GAP),
        text.trailingAnchor()
            .constraintLessThanOrEqualToAnchor(&cell.trailingAnchor()),
        text.centerYAnchor().constraintEqualToAnchor(&cell.centerYAnchor()),
    ]);
    let cell = cell.into_super();
    ide_ui_common::scale::follow(&cell);
    cell
}

impl Parts {
    /// Marks `pane` in the sidebar and shows its page, with its name as the window's title.
    pub(super) fn select(&self, pane: Pane) {
        let row = isize::try_from(pane.index()).unwrap_or(0);
        if self.table.selectedRow() != row {
            let rows = NSIndexSet::indexSetWithIndex(pane.index());
            self.table.selectRowIndexes_byExtendingSelection(&rows, false);
        }
        if self.tabs.selectedTabViewItemIndex() != row {
            self.tabs.setSelectedTabViewItemIndex(row);
            if let Some(page) = self.page(pane) {
                ide_ui_common::scale::follow(&page);
            }
        }
        self.window.setTitle(&ns(pane.title()));
    }

    /// The pane the sidebar marks.
    pub(super) fn marked(&self) -> Option<Pane> {
        usize::try_from(self.table.selectedRow())
            .ok()
            .and_then(|at| Pane::ALL.get(at).copied())
    }

    /// The scroll view of the page of `pane`.
    pub(super) fn page(&self, pane: Pane) -> Option<Retained<NSScrollView>> {
        let items = self.tabs.tabViewItems();
        let item = items.iter().nth(pane.index())?;
        item.viewController(self.window.mtm())?
            .view()
            .downcast::<NSScrollView>()
            .ok()
    }

    /// Moves the list so that the top of the first row's selection meets the top of the letters of the page's first
    /// heading; a source list's own room above its rows differs between an active window and an inactive one.
    pub(super) fn align(&self) {
        if let Some(content) = self.window.contentView() {
            content.layoutSubtreeIfNeeded();
        }
        let Some(page) = self.marked().and_then(|pane| self.page(pane)) else {
            return;
        };
        let top = |view: &NSView| {
            let rect = view.convertRect_toView(view.bounds(), None);
            rect.origin.y + rect.size.height
        };
        let clip = page.contentView();
        let room_above_page = clip.contentInsets().top + ui_size::scaled(layout::TOP);
        let font = NSFont::boldSystemFontOfSize(ui_size::scaled(NSFont::systemFontSize()));
        let first_row = self.table.rectOfRow(0).origin.y;
        let inset = room_above_page + font.ascender() - font.capHeight() - first_row + top(&self.list) - top(&page);
        self.list.setContentInsets(NSEdgeInsets {
            top: inset,
            left: 0.0,
            bottom: 0.0,
            right: 0.0,
        });
        let list = self.list.contentView();
        list.scrollToPoint(NSPoint::new(0.0, -inset));
        self.list.reflectScrolledClipView(&list);
    }
}
