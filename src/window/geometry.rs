//! How big a new window is and where a window fits on the screens.

use ide_ui_terminal_render::render::{Fonts, INSET_X, INSET_Y, Metrics};
use ide_ui_terminal_render::shape::Typography;
use objc2_app_kit::NSWindow;
use objc2_foundation::{NSPoint, NSRect, NSSize};
use term_config::Config;

pub(crate) const SIDEBAR_WIDTH: f64 = 230.0;
pub(crate) const SIDEBAR_MIN: f64 = 170.0;
pub(crate) const SIDEBAR_MAX: f64 = 360.0;

pub(crate) fn content_rect(config: &Config, sidebar: bool) -> NSRect {
    let m = cell_metrics(config);
    let width = f64::from(config.window.columns) * m.cell_width + 2.0 * INSET_X;
    let height = f64::from(config.window.rows) * m.cell_height + 2.0 * INSET_Y;
    let extra = if sidebar { SIDEBAR_WIDTH + 1.0 } else { 0.0 };
    NSRect::new(
        NSPoint::new(200.0, 200.0),
        NSSize::new(width.ceil() + extra, height.ceil()),
    )
}

/// Cached per font, as a new window asks for it several times.
fn cell_metrics(config: &Config) -> Metrics {
    thread_local! {
        static KNOWN: std::cell::RefCell<Option<(String, Metrics)>> = const { std::cell::RefCell::new(None) };
    }
    let font = config.face();
    let typography = Typography::of(&font);
    let key = format!("{}|{}|{typography:?}", font.family, font.size);
    KNOWN.with(|known| {
        if let Some((known_key, metrics)) = known.borrow().as_ref()
            && *known_key == key
        {
            return *metrics;
        }
        let metrics = Fonts::styled(&font.family, font.size, 2.0, &typography).metrics;
        *known.borrow_mut() = Some((key, metrics));
        metrics
    })
}

/// Bars that show only once the window does, such as the tab bar, take their height from the terminal.
pub(crate) fn fit_rows(window: &NSWindow, config: &Config, shown: u16) {
    let missing = config.window.rows.saturating_sub(shown);
    if missing == 0 {
        return;
    }
    let grow = f64::from(missing) * cell_metrics(config).cell_height;
    let mut frame = window.frame();
    frame.origin.y -= grow;
    frame.size.height += grow;
    window.setFrame_display(frame, true);
    fit_screen(window);
}

pub(crate) fn min_content(sidebar: bool) -> NSSize {
    let extra = if sidebar { SIDEBAR_MIN + 1.0 } else { 0.0 };
    NSSize::new(320.0 + extra, 200.0)
}

/// Gives a tab window its smallest content size, also in full screen.
pub(crate) fn set_min_content(window: &NSWindow) {
    let min = min_content(true);
    window.setContentMinSize(min);
    // Unset, AppKit works both full screen sizes out from the window's constraints after every layout pass that
    // changed them, about a tenth of a key's main thread time.
    window.setMinFullScreenContentSize(min);
    window.setMaxFullScreenContentSize(NSSize::new(f64::from(u16::MAX), f64::from(u16::MAX)));
}

pub(crate) fn fit_toolbar(window: &NSWindow, size: NSSize) {
    let Some(content) = window.contentView() else { return };
    let covered = content.frame().size.height - window.contentLayoutRect().size.height;
    if covered > 0.0 {
        window.setContentSize(NSSize::new(size.width, size.height + covered));
    }
}

/// So that a window from a screen now gone does not open off screen.
pub(super) fn on_a_screen(mtm: objc2::MainThreadMarker, frame: NSRect) -> bool {
    objc2_app_kit::NSScreen::screens(mtm)
        .iter()
        .any(|screen| super::model::screen::mostly_within(frame, screen.visibleFrame()))
}

/// A size kept from a larger screen may not fit.
pub(super) fn fit_screen(window: &NSWindow) {
    let Some(screen) = window
        .screen()
        .or_else(|| objc2_app_kit::NSScreen::mainScreen(objc2::MainThreadOnly::mtm(window)))
    else {
        return;
    };
    if let Some(frame) = super::model::screen::fitted(window.frame(), screen.visibleFrame()) {
        window.setFrame_display(frame, false);
    }
}
