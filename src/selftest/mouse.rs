//! The self-test's mouse steps; points are fractions of the terminal's width and height from its top left.

use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_foundation::NSPoint;

use super::basic::view;
use crate::selftest::fail;
use crate::state::app;

pub(super) fn drag(spec: &str) {
    let Some((from, to)) = spec
        .split_once('-')
        .and_then(|(a, b)| Some((fraction(a)?, fraction(b)?)))
    else {
        return fail(format!("drag needs <x>/<y>-<x>/<y>, not {spec}"));
    };
    let Some(view) = view("drag") else { return };
    let Some(window) = view.window() else {
        return fail("the terminal of drag has no window");
    };
    let mtm = objc2::MainThreadMarker::new().expect("the self-test runs on the main thread");
    #[expect(
        deprecated,
        reason = "the self-test must take the mouse even while another app is in front"
    )]
    objc2_app_kit::NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
    window.makeKeyAndOrderFront(None);
    say!("drag key {}", window.isKeyWindow());
    let bounds = view.bounds();
    let at = |(x, y): (f64, f64)| {
        let down = if view.isFlipped() { y } else { 1.0 - y };
        let local = NSPoint::new(bounds.size.width * x, bounds.size.height * down);
        view.convertPoint_toView(local, None)
    };
    let (start, end) = (at(from), at(to));
    let middle = NSPoint::new((start.x + end.x) / 2.0, (start.y + end.y) / 2.0);
    for (kind, point) in [
        (NSEventType::LeftMouseDown, start),
        (NSEventType::LeftMouseDragged, middle),
        (NSEventType::LeftMouseDragged, end),
        (NSEventType::LeftMouseUp, end),
    ] {
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind,
            point,
            NSEventModifierFlags::empty(),
            0.0,
            window.windowNumber(),
            None,
            0,
            1,
            1.0,
        );
        if let Some(event) = event {
            window.sendEvent(&event);
        }
    }
    // SAFETY: The content view's superview is the window's frame view, which lives as long as the window.
    let frame_view = window.contentView().and_then(|content| unsafe { content.superview() });
    let hit = frame_view.and_then(|frame| frame.hitTest(frame.convertPoint_fromView(start, None)));
    let class = hit.map_or_else(
        || "none".to_string(),
        |hit| hit.class().name().to_string_lossy().into_owned(),
    );
    let selected = view
        .with_session(ide_terminal::Session::selected_text)
        .flatten()
        .map_or(0, |text| text.len());
    say!("drag {spec}: hit {class}, selected {selected} bytes");
}

fn fraction(text: &str) -> Option<(f64, f64)> {
    let (x, y) = text.split_once('/')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

pub(super) fn single(spec: &str) {
    let Some((kind, point)) = spec.split_once(':').and_then(|(kind, at)| Some((kind, fraction(at)?))) else {
        return fail(format!("mouse needs <down|drag|up>:<x>/<y>, not {spec}"));
    };
    let kind = match kind {
        "down" => NSEventType::LeftMouseDown,
        "drag" => NSEventType::LeftMouseDragged,
        "up" => NSEventType::LeftMouseUp,
        other => return fail(format!("no mouse event {other}")),
    };
    let Some(view) = view("mouse") else { return };
    let Some(window) = view.window() else {
        return fail("the terminal of mouse has no window");
    };
    let bounds = view.bounds();
    let down = if view.isFlipped() { point.1 } else { 1.0 - point.1 };
    let at = view.convertPoint_toView(
        NSPoint::new(bounds.size.width * point.0, bounds.size.height * down),
        None,
    );
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        kind,
        at,
        NSEventModifierFlags::empty(),
        0.0,
        window.windowNumber(),
        None,
        0,
        1,
        1.0,
    );
    if let Some(event) = event {
        window.sendEvent(&event);
    }
}

/// Global display coordinates with a top left origin.
pub(super) fn screen(spec: &str) {
    let Some((from, to)) = spec
        .split_once('-')
        .and_then(|(a, b)| Some((fraction(a)?, fraction(b)?)))
    else {
        return fail(format!("screen needs <x>/<y>-<x>/<y>, not {spec}"));
    };
    let Some(view) = view("screen") else { return };
    let (Some(window), Some(height)) = (view.window(), primary_height()) else {
        return fail("the terminal of screen is on no display");
    };
    let bounds = view.bounds();
    let global = |(x, y): (f64, f64)| {
        let down = if view.isFlipped() { y } else { 1.0 - y };
        let local = NSPoint::new(bounds.size.width * x, bounds.size.height * down);
        let at = window.convertPointToScreen(view.convertPoint_toView(local, None));
        (at.x, height - at.y)
    };
    let ((x1, y1), (x2, y2)) = (global(from), global(to));
    let dir = std::env::var_os("TAPA_SELFTEST_DIR").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let _ = std::fs::write(dir.join("screen.txt"), format!("{x1} {y1} {x2} {y2}"));
    say!("screen {spec}: {x1} {y1} {x2} {y2}");
}

/// Global display coordinates with a top left origin.
pub(super) fn window_frame(_: &str) {
    let window = app()
        .front()
        .and_then(|window| window.focused_view())
        .and_then(|view| view.window());
    let (Some(window), Some(height)) = (window, primary_height()) else {
        return fail("no terminal window on a display for windowframe");
    };
    let frame = window.frame();
    let top = height - frame.origin.y - frame.size.height;
    let dir = std::env::var_os("TAPA_SELFTEST_DIR").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let _ = std::fs::write(
        dir.join("window.txt"),
        format!("{} {top} {} {}", frame.origin.x, frame.size.width, frame.size.height),
    );
    say!(
        "windowframe: {} {top} {} {}",
        frame.origin.x,
        frame.size.width,
        frame.size.height
    );
}

/// CoreGraphics' global coordinates, top left origin, are flipped against the display with the menu bar.
fn primary_height() -> Option<f64> {
    let mtm = objc2::MainThreadMarker::new()?;
    objc2_app_kit::NSScreen::screens(mtm)
        .iter()
        .next()
        .map(|screen| screen.frame().size.height)
}

pub(super) fn row_screen(spec: &str) {
    let (from, to) = spec.split_once('.').unwrap_or((spec, "0"));
    let (Ok(from), Ok(to)) = (from.parse::<usize>(), to.parse::<usize>()) else {
        return fail(format!("rowscreen needs <from>.<to>, not {spec}"));
    };
    let Some((sidebar, window)) = app().front().and_then(|front| front.probe().front_sidebar()) else {
        return fail("no sidebar for rowscreen");
    };
    let (Some(start), Some(end), Some(height)) = (
        sidebar.row_point(from, 0.5),
        sidebar.row_point(to, 0.05),
        primary_height(),
    ) else {
        return fail(format!("no sidebar rows {spec}"));
    };
    let global = |point: NSPoint| {
        let at = window.convertPointToScreen(point);
        (at.x, height - at.y)
    };
    let ((x1, y1), (x2, y2)) = (global(start), global(end));
    let dir = std::env::var_os("TAPA_SELFTEST_DIR").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let _ = std::fs::write(dir.join("screen.txt"), format!("{x1} {y1} {x2} {y2}"));
    say!("rowscreen {spec}: {x1} {y1} {x2} {y2}");
}

pub(super) fn context_menu(title: &str) {
    let Some(view) = app().front().and_then(|window| window.focused_view()) else {
        return fail("no terminal in front for contextmenu");
    };
    let Some(window) = view.window() else {
        return fail("the terminal of contextmenu has no window");
    };
    let at = view.convertPoint_toView(NSPoint::new(10.0, 10.0), None);
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        NSEventType::RightMouseDown,
        at,
        NSEventModifierFlags::empty(),
        0.0,
        window.windowNumber(),
        None,
        0,
        1,
        1.0,
    );
    let Some(menu) = event.and_then(|event| view.menuForEvent(&event)) else {
        return fail("the terminal has no context menu");
    };
    let titles: Vec<String> = menu.itemArray().iter().map(|item| item.title().to_string()).collect();
    say!("contextmenu: {titles:?}");
    match titles.iter().position(|own| own == title) {
        Some(at) => menu.performActionForItemAtIndex(isize::try_from(at).unwrap_or(0)),
        None if title.is_empty() => {}
        None => fail(format!("the context menu has no item {title}")),
    }
}

pub(super) fn row_drag(spec: &str) {
    let (from, to) = spec.split_once('.').unwrap_or((spec, "0"));
    let (Ok(from), Ok(to)) = (from.parse::<usize>(), to.parse::<usize>()) else {
        return fail(format!("rowdrag needs <from>.<to>, not {spec}"));
    };
    let Some((sidebar, window)) = app().front().and_then(|front| front.probe().front_sidebar()) else {
        return fail("no sidebar for rowdrag");
    };
    let (Some(start), Some(end)) = (sidebar.row_point(from, 0.5), sidebar.row_point(to, 0.05)) else {
        return fail(format!("no sidebar rows {spec}"));
    };
    let mtm = objc2::MainThreadMarker::new().expect("the self-test runs on the main thread");
    let shared = objc2_app_kit::NSApplication::sharedApplication(mtm);
    let event = |kind, point: NSPoint| {
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind,
            point,
            NSEventModifierFlags::empty(),
            0.0,
            window.windowNumber(),
            None,
            0,
            1,
            1.0,
        )
    };
    for step in 1..=10 {
        let f = f64::from(step) / 10.0;
        let point = NSPoint::new(start.x + (end.x - start.x) * f, start.y + (end.y - start.y) * f);
        if let Some(moved) = event(NSEventType::LeftMouseDragged, point) {
            shared.postEvent_atStart(&moved, false);
        }
    }
    if let Some(up) = event(NSEventType::LeftMouseUp, end) {
        shared.postEvent_atStart(&up, false);
    }
    // The window of an app behind others is not key and would take the press as the click that activates it.
    // SAFETY: The content view's superview is the window's frame view, which lives as long as the window.
    let frame_view = window.contentView().and_then(|content| unsafe { content.superview() });
    if let (Some(down), Some(frame_view)) = (event(NSEventType::LeftMouseDown, start), frame_view)
        && let Some(target) = frame_view.hitTest(start)
    {
        target.mouseDown(&down);
    }
}

pub(super) fn row_click(spec: &str) {
    let Ok(index) = spec.parse::<usize>() else {
        return fail(format!("rowclick needs a row index, not {spec}"));
    };
    let Some((sidebar, window)) = app().front().and_then(|front| front.probe().front_sidebar()) else {
        return fail("no sidebar for rowclick");
    };
    let Some(point) = sidebar.row_point(index, 0.5) else {
        return fail(format!("no sidebar row {index}"));
    };
    let mtm = objc2::MainThreadMarker::new().expect("the self-test runs on the main thread");
    let event = |kind| {
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind,
            point,
            NSEventModifierFlags::empty(),
            0.0,
            window.windowNumber(),
            None,
            0,
            1,
            1.0,
        )
    };
    if let Some(up) = event(NSEventType::LeftMouseUp) {
        objc2_app_kit::NSApplication::sharedApplication(mtm).postEvent_atStart(&up, false);
    }
    // SAFETY: The content view's superview is the window's frame view, which lives as long as the window.
    let frame_view = window.contentView().and_then(|content| unsafe { content.superview() });
    if let (Some(down), Some(frame_view)) = (event(NSEventType::LeftMouseDown), frame_view)
        && let Some(target) = frame_view.hitTest(point)
    {
        target.mouseDown(&down);
    }
}
