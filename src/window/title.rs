//! The window's heading as a toolbar item at the content's leading edge, lined up with the tab bar; macOS keeps the
//! window's own title for the Window menu and Mission Control.

use ide_ui_common::{
    ui_size,
    util::{label, ns},
};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSColor, NSFont, NSFontWeightSemibold, NSLayoutAttribute, NSLineBreakMode, NSStackView, NSTextField, NSToolbarItem,
    NSUserInterfaceLayoutOrientation, NSView, NSWindow,
};
use objc2_foundation::NSString;

const LEAD: f64 = 4.0;

const MAX_GROWTH: f64 = 2.0;

/// Capped, as the toolbar's fixed height leaves room for two lines only up to that size.
fn capped(points: f64) -> f64 {
    ui_size::scaled(points).min(points + MAX_GROWTH)
}

pub(super) const ID: &str = "term.title";

pub(super) fn item(mtm: MainThreadMarker, identifier: &NSString) -> Retained<NSToolbarItem> {
    let item = NSToolbarItem::initWithItemIdentifier(NSToolbarItem::alloc(mtm), identifier);
    // SAFETY: AppKit sets its exported font weight constants when it loads and never changes them.
    let weight = unsafe { NSFontWeightSemibold };
    let title = label(mtm, "");
    ui_size::keep(&*title, ui_size::Aspect::Font, move |title| {
        let size = capped(NSFont::systemFontSize());
        title.setFont(Some(&NSFont::systemFontOfSize_weight(size, weight)));
    });
    let subtitle = label(mtm, "");
    ui_size::keep(&*subtitle, ui_size::Aspect::Font, |subtitle| {
        subtitle.setFont(Some(&NSFont::systemFontOfSize(capped(NSFont::smallSystemFontSize()))));
    });
    subtitle.setTextColor(Some(&NSColor::secondaryLabelColor()));
    for field in [&title, &subtitle] {
        field.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
    }
    let stack = NSStackView::stackViewWithViews(
        &objc2_foundation::NSArray::from_slice(&[&*title as &NSView, &*subtitle]),
        mtm,
    );
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    stack.setAlignment(NSLayoutAttribute::Leading);
    stack.setSpacing(0.0);
    // The toolbar starts its first item this far short of the column the tabs and the content's heading share.
    stack.setEdgeInsets(objc2_foundation::NSEdgeInsets {
        top: 0.0,
        left: LEAD,
        bottom: 0.0,
        right: 0.0,
    });
    item.setView(Some(&stack));
    item.setBordered(false);
    item.setLabel(&ns(""));
    item
}

pub(super) fn show([title, subtitle]: &[Retained<NSTextField>; 2], heading: &str, detail: &str) {
    let heading = ns(heading);
    if title.stringValue() != heading {
        title.setStringValue(&heading);
        title.setToolTip(Some(&heading));
    }
    set_detail(subtitle, detail);
}

#[cfg(feature = "selftest")]
pub(crate) fn heading(ns_window: &NSWindow) -> String {
    fields(ns_window).map_or_else(String::new, |[title, _]| title.stringValue().to_string())
}

pub(crate) fn notice(ns_window: &NSWindow, text: &str) {
    if let Some([_, subtitle]) = fields(ns_window) {
        set_detail(&subtitle, text);
    }
}

fn set_detail(subtitle: &NSTextField, text: &str) {
    let text = ns(text);
    if subtitle.stringValue() != text {
        subtitle.setStringValue(&text);
    }
    subtitle.setHidden(text.length() == 0);
}

pub(super) fn fields(ns_window: &NSWindow) -> Option<[Retained<NSTextField>; 2]> {
    let item = super::toolbar::item(ns_window, ID)?;
    let stack = item.view()?.downcast::<NSStackView>().ok()?;
    let fields: Vec<Retained<NSTextField>> = stack
        .arrangedSubviews()
        .iter()
        .filter_map(|view| view.downcast::<NSTextField>().ok())
        .collect();
    fields.try_into().ok()
}
