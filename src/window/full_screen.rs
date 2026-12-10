//! The sidebar in full screen, where AppKit moves the toolbar into a window of its own that reaches below the
//! sidebar's safe area and slides down with the menu bar.

use std::rc::Rc;

use block2::RcBlock;
use ide_ui_common::util::Observation;
use objc2::MainThreadMarker;
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSApplication, NSLayoutAttribute, NSView, NSWindow, NSWindowStyleMask};
use objc2_foundation::{NSEdgeInsets, NSNotification, NSRect, NSRunLoop};

/// How far two edges may lie apart and still count as one, for rounding in AppKit's layout.
const SLACK: f64 = 1.0;

/// The watches end when the returned values drop.
pub(super) fn follow(window: &NSWindow, sidebar: &NSView, content: &NSView) -> Vec<Observation> {
    let mtm = MainThreadMarker::from(window);
    let views = Rc::new((Weak::from(window), Weak::from(sidebar), Weak::from(content)));
    let update = {
        let views = views.clone();
        move || {
            if let (Some(window), Some(sidebar), Some(content)) = (views.0.load(), views.1.load(), views.2.load()) {
                fit(&window, &sidebar, &content);
            }
        }
    };
    let later = {
        let update = update.clone();
        move |_: &NSNotification| {
            let update = update.clone();
            let block = RcBlock::new(move || ide_ui_common::util::guarded((), &update));
            // After AppKit laid the toolbar's window out anew, which it does once the notification is through.
            // SAFETY: Windows and views post on the main thread, whose run loop then calls the block on the same thread.
            unsafe { NSRunLoop::currentRunLoop().performBlock(&block) };
        }
    };
    let window_object: &AnyObject = window;
    // SAFETY: AppKit sets its exported notification names when it loads and never changes them.
    let (entered, exited, key, leaving, moved, resized) = unsafe {
        (
            objc2_app_kit::NSWindowDidEnterFullScreenNotification,
            objc2_app_kit::NSWindowDidExitFullScreenNotification,
            objc2_app_kit::NSWindowDidBecomeKeyNotification,
            objc2_app_kit::NSWindowWillExitFullScreenNotification,
            objc2_app_kit::NSWindowDidMoveNotification,
            objc2_app_kit::NSViewFrameDidChangeNotification,
        )
    };
    let mut watches: Vec<Observation> = [entered, exited, key]
        .into_iter()
        .map(|name| ide_ui_common::util::observe(mtm, name, Some(window_object), later.clone()))
        .collect();
    for view in [sidebar, content] {
        view.setPostsFrameChangedNotifications(true);
        let object: &AnyObject = view;
        watches.push(ide_ui_common::util::observe(mtm, resized, Some(object), later.clone()));
    }
    let back = views.clone();
    watches.push(ide_ui_common::util::observe(
        mtm,
        leaving,
        Some(window_object),
        move |_| {
            if let (Some(window), Some(sidebar), Some(content)) = (back.0.load(), back.1.load(), back.2.load()) {
                clear_above(&window, &sidebar, false);
                shift(&content, 0.0);
            }
        },
    ));
    watches.push(ide_ui_common::util::observe(mtm, moved, None, move |notification| {
        let toolbar = notification.object();
        let toolbar = toolbar.as_deref().and_then(|object| object.downcast_ref::<NSWindow>());
        if let (Some(toolbar), Some(window)) = (toolbar, views.0.load())
            && is_toolbar_of(toolbar, &window)
        {
            update();
        }
    }));
    watches
}

pub(super) fn fit(window: &NSWindow, sidebar: &NSView, content: &NSView) {
    keep_background_out_of_sight(sidebar);
    // A sidebar that just moved into the window has its safe area of the window before until the next layout.
    sidebar.layoutSubtreeIfNeeded();
    let added = sidebar.additionalSafeAreaInsets();
    let own = sidebar.safeAreaInsets().top - added.top;
    // Right after a switch the toolbar's window may not be there yet, and the inset the sidebar came with holds.
    let top = toolbar_reach(window, sidebar, content).map(|reach| (reach - own).max(0.0));
    if let Some(top) = top
        && (top - added.top).abs() >= 0.5
    {
        sidebar.setAdditionalSafeAreaInsets(NSEdgeInsets {
            top,
            left: 0.0,
            bottom: 0.0,
            right: 0.0,
        });
    }
    clear_above(
        window,
        sidebar,
        window.styleMask().contains(NSWindowStyleMask::FullScreen),
    );
    shift(content, toolbar_slide(window));
}

/// Moves the content down with the toolbar instead of shrinking it, so the terminal keeps its rows while the menu bar
/// shows.
fn shift(body: &NSView, by: f64) {
    let Some(content) = content_of(body) else { return };
    for constraint in body.constraints().iter() {
        if is_item(&constraint, &content)
            && matches!(
                constraint.firstAttribute(),
                NSLayoutAttribute::Top | NSLayoutAttribute::Bottom
            )
            && (constraint.constant() - by).abs() >= 0.5
        {
            constraint.setConstant(by);
        }
    }
}

/// The view `fill` hangs below the safe area, unlike the scroll view behind it that only picks the bars' edge.
fn content_of(body: &NSView) -> Option<Retained<NSView>> {
    body.constraints().iter().find_map(|constraint| {
        // SAFETY: Asking for the constraint's items only reads.
        let (first, second) = unsafe { (constraint.firstItem(), constraint.secondItem()) };
        let to_guide = second.is_some_and(|item| item.downcast_ref::<objc2_app_kit::NSLayoutGuide>().is_some());
        if !to_guide || constraint.firstAttribute() != NSLayoutAttribute::Top {
            return None;
        }
        first?.downcast::<NSView>().ok()
    })
}

fn is_item(constraint: &objc2_app_kit::NSLayoutConstraint, view: &NSView) -> bool {
    // SAFETY: Asking for the constraint's item only reads.
    unsafe { constraint.firstItem() }.is_some_and(|item| std::ptr::eq(Retained::as_ptr(&item).cast::<NSView>(), view))
}

pub(super) fn toolbar_reach(window: &NSWindow, sidebar: &NSView, _content: &NSView) -> Option<f64> {
    if !window.styleMask().contains(NSWindowStyleMask::FullScreen) {
        return Some(0.0);
    }
    let column = window.convertRectToScreen(sidebar.convertRect_toView(sidebar.bounds(), None));
    // The toolbar's window holds the tab bar too and slides with the menu bar; the rows start level with the tab bar
    // as in a window, else below the toolbar.
    let toolbar = toolbar_windows(window).first()?.0.frame().origin.y;
    let start = tab_bar_top(window).unwrap_or(toolbar);
    Some((column.origin.y + column.size.height - start).max(0.0))
}

/// AppKit slides it down in full screen while the window buttons or the menu bar show, leaving the documents' column's
/// safe area as it is.
pub(super) fn toolbar_slide(window: &NSWindow) -> f64 {
    if !window.styleMask().contains(NSWindowStyleMask::FullScreen) {
        return 0.0;
    }
    let frame = window.frame();
    toolbar_windows(window).first().map_or(0.0, |(toolbar, _)| {
        let toolbar = toolbar.frame();
        (frame.origin.y + frame.size.height - toolbar.origin.y - toolbar.size.height).max(0.0)
    })
}

/// A split view moved into another window gets its sidebar's titlebar background in front of the sidebar, where its
/// lower edge draws a line across the sidebar's column; the split view keeps it there when asked to reorder it.
fn keep_background_out_of_sight(sidebar: &NSView) {
    if let Some((split, column, background)) = sidebar_background(sidebar)
        && position(&split, &background) > position(&split, &column)
    {
        background.setAlphaValue(0.0);
    }
}

/// The split view holding `sidebar`, its subview holding `sidebar` and the titlebar background over that column.
fn sidebar_background(sidebar: &NSView) -> Option<(Retained<NSView>, Retained<NSView>, Retained<NSView>)> {
    let mut column = objc2::Message::retain(sidebar);
    loop {
        // SAFETY: Asking for the superview only reads.
        let parent = unsafe { column.superview() }?;
        if parent.downcast_ref::<objc2_app_kit::NSSplitView>().is_some() {
            let background = parent.subviews().iter().find(|child| {
                child.class().name().to_bytes().ends_with(b"NSTitlebarBackgroundView")
                    && same_columns(child.frame(), column.frame())
            })?;
            return Some((parent, column, background));
        }
        column = parent;
    }
}

fn position(parent: &NSView, child: &NSView) -> usize {
    parent
        .subviews()
        .iter()
        .position(|view| std::ptr::eq(&*view, child))
        .unwrap_or(0)
}

/// Must bring the background back before the toolbar returns into `window` on leaving full screen.
fn clear_above(window: &NSWindow, sidebar: &NSView, clear: bool) {
    let column = window.convertRectToScreen(sidebar.convertRect_toView(sidebar.bounds(), None));
    if column.size.width < SLACK {
        return;
    }
    for (toolbar, frame) in toolbar_windows(window) {
        if let Some(background) = background_over(&frame, &toolbar, column) {
            background.setAlphaValue(if clear { 0.0 } else { 1.0 });
        }
    }
}

fn toolbar_windows(window: &NSWindow) -> Vec<(Retained<NSWindow>, Retained<NSView>)> {
    let mtm = MainThreadMarker::from(window);
    NSApplication::sharedApplication(mtm)
        .windows()
        .iter()
        .filter(|toolbar| is_toolbar_of(toolbar, window))
        .filter_map(|toolbar| {
            let frame = frame_view(&toolbar)?;
            Some((toolbar, frame))
        })
        .collect()
}

fn frame_view(window: &NSWindow) -> Option<Retained<NSView>> {
    // SAFETY: Asking for the superview only reads; the frame view holds the content view while it shows.
    window.contentView().and_then(|content| unsafe { content.superview() })
}

fn is_toolbar_of(toolbar: &NSWindow, window: &NSWindow) -> bool {
    // Key-value observing puts a prefix before the class's name.
    toolbar
        .class()
        .name()
        .to_bytes()
        .ends_with(b"NSToolbarFullScreenWindow")
        && same_columns(toolbar.frame(), window.frame())
}

fn background_over(view: &NSView, toolbar: &NSWindow, column: NSRect) -> Option<Retained<NSView>> {
    if view.class().name().to_bytes().ends_with(b"NSTitlebarBackgroundView") {
        let on_screen = toolbar.convertRectToScreen(view.convertRect_toView(view.bounds(), None));
        return same_columns(on_screen, column).then(|| objc2::Message::retain(view));
    }
    view.subviews()
        .iter()
        .find_map(|child| background_over(&child, toolbar, column))
}

/// The upper edge on screen of the tab bar shown, which in full screen lies in the toolbar's window.
fn tab_bar_top(window: &NSWindow) -> Option<f64> {
    let mut frames: Vec<(Retained<NSWindow>, Retained<NSView>)> = toolbar_windows(window);
    frames.extend(frame_view(window).map(|frame| (objc2::Message::retain(window), frame)));
    frames.iter().find_map(|(owner, frame)| {
        let bar = tab_bar(frame)?;
        let rect = owner.convertRectToScreen(bar.convertRect_toView(bar.bounds(), None));
        Some(rect.origin.y + rect.size.height)
    })
}

fn tab_bar(view: &NSView) -> Option<Retained<NSView>> {
    if view.class().name().to_bytes().ends_with(b"NSTabBar") && !view.isHiddenOrHasHiddenAncestor() {
        return Some(objc2::Message::retain(view));
    }
    view.subviews().iter().find_map(|child| tab_bar(&child))
}

fn same_columns(a: NSRect, b: NSRect) -> bool {
    (a.origin.x - b.origin.x).abs() < SLACK && (a.size.width - b.size.width).abs() < SLACK
}

#[cfg(feature = "selftest")]
pub(super) fn state(window: &NSWindow, sidebar: &NSView, body: &NSView) -> String {
    let row = first_row(sidebar).map(|(table, rect)| {
        let rect = window.convertRectToScreen(table.convertRect_toView(rect, None));
        rect.origin.y + rect.size.height
    });
    let toolbar = toolbar_windows(window)
        .first()
        .map(|(toolbar, _)| toolbar.frame().origin.y);
    let clearance = row.zip(toolbar).map(|(row, toolbar)| format!("{:.1}", toolbar - row));
    let content = content_of(body).map(|view| {
        let rect = window.convertRectToScreen(view.convertRect_toView(view.bounds(), None));
        rect.origin.y + rect.size.height
    });
    let content = content
        .zip(toolbar)
        .map(|(top, toolbar)| format!("{:.1}", toolbar - top));
    let tab_bar = row
        .zip(tab_bar_top(window))
        .map_or_else(|| "-".into(), |(row, bar)| format!("{:.1}", bar - row));
    format!(
        "first row below tab bar top by {tab_bar}, full screen {}, slide {:.1}, safe top {:.1} (added {:.1}), first row below toolbar by {}, content below toolbar by {}, sidebar background out of sight {}",
        window.styleMask().contains(NSWindowStyleMask::FullScreen),
        toolbar_slide(window),
        sidebar.safeAreaInsets().top,
        sidebar.additionalSafeAreaInsets().top,
        clearance.unwrap_or_else(|| "-".into()),
        content.unwrap_or_else(|| "-".into()),
        background_out_of_sight(sidebar),
    )
}

#[cfg(feature = "selftest")]
pub(super) fn slide_toolbar(window: &NSWindow, by: f64) {
    for (toolbar, _) in toolbar_windows(window) {
        let mut frame = toolbar.frame();
        frame.origin.y -= by;
        toolbar.setFrame_display(frame, true);
    }
}

#[cfg(feature = "selftest")]
fn first_row(view: &NSView) -> Option<(Retained<objc2_app_kit::NSTableView>, NSRect)> {
    if let Some(table) = view.downcast_ref::<objc2_app_kit::NSTableView>()
        && table.numberOfRows() > 0
        && !table.isHiddenOrHasHiddenAncestor()
    {
        return Some((objc2::Message::retain(table), table.rectOfRow(0)));
    }
    view.subviews().iter().find_map(|child| first_row(&child))
}

#[cfg(feature = "selftest")]
fn background_out_of_sight(sidebar: &NSView) -> bool {
    sidebar_background(sidebar).is_none_or(|(split, column, background)| {
        position(&split, &background) < position(&split, &column) || background.alphaValue() == 0.0
    })
}
