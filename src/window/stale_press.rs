//! A press that reaches a window tab after another tab of its group came to the front, as the second click of a double
//! click in the file list whose first opened a tab: the window server addressed it to the window under the pointer
//! then, which has gone behind, so it goes to the tab in front. Its release is addressed to the same window behind,
//! where the view tracking the press in front never sees it and would take the release of the next click instead, such
//! as on a tab's close button; so the press gets its release in front at once and the late one is dropped.

use std::cell::{Cell, RefCell};
use std::ptr::NonNull;

use block2::RcBlock;
use ide_core::guarded;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSApplication, NSEvent, NSEventMask, NSEventType};

thread_local! {
    static MONITOR: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    /// The window behind whose press went to the tab in front, until the release addressed to it comes.
    static LATE_RELEASE: Cell<Option<isize>> = const { Cell::new(None) };
}

/// Starts watching the app's mouse presses; once.
pub(crate) fn install() {
    if MONITOR.with(|monitor| monitor.borrow().is_some()) {
        return;
    }
    let block = RcBlock::new(|event: NonNull<NSEvent>| -> *mut NSEvent {
        guarded(event.as_ptr(), || {
            // SAFETY: AppKit passes a live event for the call.
            let given = unsafe { event.as_ref() };
            if given.r#type() == NSEventType::LeftMouseUp {
                return if is_late(given.windowNumber()) {
                    std::ptr::null_mut()
                } else {
                    event.as_ptr()
                };
            }
            let moved = retargeted(given);
            LATE_RELEASE.set(moved.is_some().then(|| given.windowNumber()));
            let release = moved.as_deref().and_then(release_of);
            if let (Some(release), Some(mtm)) = (release, MainThreadMarker::new()) {
                NSApplication::sharedApplication(mtm).postEvent_atStart(&release, false);
            }
            moved.map_or(event.as_ptr(), Retained::autorelease_return)
        })
    });
    // SAFETY: The block returns the event it was given, the same event for another window, or none for a late release
    // it dropped.
    let monitor = unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(
            NSEventMask::LeftMouseDown | NSEventMask::LeftMouseUp,
            &block,
        )
    };
    MONITOR.with(|slot| *slot.borrow_mut() = monitor);
}

/// Whether a release addressed to `window` is the late one of a press that went to the tab in front; once.
fn is_late(window: isize) -> bool {
    let late = LATE_RELEASE.get() == Some(window);
    if late {
        LATE_RELEASE.set(None);
    }
    late
}

/// `event` addressed to the tab in front of its window's group; none for a press on the window that shows.
pub(crate) fn retargeted(event: &NSEvent) -> Option<Retained<NSEvent>> {
    let window = event.window(MainThreadMarker::new()?)?;
    let front = window.tabGroup()?.selectedWindow()?;
    if std::ptr::eq(&*front, &*window) {
        return None;
    }
    let screen = window.convertPointToScreen(event.locationInWindow());
    NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        event.r#type(),
        front.convertPointFromScreen(screen),
        event.modifierFlags(),
        event.timestamp(),
        front.windowNumber(),
        None,
        event.eventNumber(),
        event.clickCount(),
        event.pressure(),
    )
}

/// The release that ends `press`, a press `retargeted` moved to the tab in front, where it was pressed.
pub(crate) fn release_of(press: &NSEvent) -> Option<Retained<NSEvent>> {
    NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        NSEventType::LeftMouseUp,
        press.locationInWindow(),
        press.modifierFlags(),
        press.timestamp(),
        press.windowNumber(),
        None,
        press.eventNumber(),
        press.clickCount(),
        0.0,
    )
}

/// Where a press goes that the window server addressed to a window tab of `front`'s group behind it, as window
/// numbers: the tab it was addressed to, the tab in front and where it went, if its release goes there too; and whether
/// a press on the tab in front stays there.
#[cfg(feature = "selftest")]
pub(crate) fn press_behind_front(front: &objc2_app_kit::NSWindow) -> Option<(isize, isize, Option<isize>, bool)> {
    let behind = front
        .tabGroup()?
        .windows()
        .iter()
        .find(|window| !std::ptr::eq(&**window, front))?;
    let press = |number: isize| {
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::LeftMouseDown,
            objc2_foundation::NSPoint::new(20.0, 20.0),
            objc2_app_kit::NSEventModifierFlags::empty(),
            0.0,
            number,
            None,
            0,
            1,
            1.0,
        )
    };
    let (addressed, on_front) = (press(behind.windowNumber())?, press(front.windowNumber())?);
    let moved = retargeted(&addressed).filter(|moved| {
        release_of(moved).is_some_and(|release| {
            release.r#type() == NSEventType::LeftMouseUp && release.windowNumber() == moved.windowNumber()
        })
    });
    Some((
        behind.windowNumber(),
        front.windowNumber(),
        moved.map(|event| event.windowNumber()),
        retargeted(&on_front).is_none(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_release_of_a_press_sent_elsewhere_is_dropped_once() {
        assert!(!is_late(7), "its press went where it was addressed");
        LATE_RELEASE.set(Some(7));
        assert!(!is_late(8), "the release made for the tab in front goes through");
        assert!(is_late(7));
        assert!(!is_late(7));
    }
}
