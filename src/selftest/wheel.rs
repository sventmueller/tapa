//! The self-test steps `editorwheel:` and `terminalwheel:`, a trackpad swipe as AppKit gets it from the trackpad. The
//! events go into the app's own queue, not the system's, so the step works behind other apps.

use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSEvent, NSView};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGEvent, CGEventField, CGScrollEventUnit};
use objc2_foundation::NSPoint;

/// The phases of a scroll event's gesture, as `kCGScrollWheelEventScrollPhase` has them.
const BEGAN: i64 = 1;
const CHANGED: i64 = 2;
const ENDED: i64 = 4;
/// The phases of its momentum, as `kCGScrollWheelEventMomentumPhase` has them.
const MOMENTUM_BEGIN: i64 = 1;
const MOMENTUM_CONTINUE: i64 = 2;
const MOMENTUM_END: i64 = 3;

const STEP: f64 = 40.0;
const DECAY: f64 = 0.85;

pub(super) fn run(name: &str, points: &str) {
    let view = match name {
        "editorwheel" => super::files::front_editor_scroll().map(Retained::into_super),
        "terminalwheel" => crate::state::app()
            .front()
            .and_then(|window| window.focused_view())
            .map(Retained::into_super),
        other => return crate::selftest::fail(format!("no wheel {other}")),
    };
    let Ok(points) = points.parse::<f64>() else {
        return crate::selftest::fail(format!("{name} needs a number, not {points}"));
    };
    let Some(view) = view else {
        return crate::selftest::fail(format!("{name} {points}: no matching view in front"));
    };
    let Some(at) = place(&view) else {
        return crate::selftest::fail(format!("{name} {points}: the view has no window"));
    };
    let sign = -points.signum();
    let mut events = vec![(0.0, BEGAN, 0)];
    let mut left = points.abs();
    while left > 0.0 {
        let delta = left.min(STEP);
        events.push((sign * delta, CHANGED, 0));
        left -= delta;
    }
    events.push((0.0, ENDED, 0));
    let mut speed = STEP;
    events.push((sign * speed, 0, MOMENTUM_BEGIN));
    while speed > 1.0 {
        speed *= DECAY;
        events.push((sign * speed, 0, MOMENTUM_CONTINUE));
    }
    events.push((0.0, 0, MOMENTUM_END));
    let shared = NSApplication::sharedApplication(view.mtm());
    for (delta, phase, momentum) in events {
        if let Some(event) = event(&at, delta, phase, momentum) {
            shared.postEvent_atStart(&event, false);
        }
    }
    say!("{name} {points}: queued");
}

/// The field of a Quartz event that names the window it goes to, which `NSEvent` reads as its window number.
const WINDOW_FIELD: CGEventField = CGEventField(51);

unsafe extern "C" {
    /// Where in its window an event happens, from the window's top left; CoreGraphics exports it without a header.
    fn CGEventSetWindowLocation(event: &CGEvent, point: CGPoint);
}

/// From the window's top left.
struct Place {
    point: CGPoint,
    window: i64,
}

fn place(view: &NSView) -> Option<Place> {
    let window = view.window()?;
    let bounds = view.bounds();
    let middle = NSPoint::new(
        bounds.origin.x + bounds.size.width / 2.0,
        bounds.origin.y + bounds.size.height / 2.0,
    );
    let in_window = view.convertPoint_toView(middle, None);
    Some(Place {
        point: CGPoint::new(in_window.x, window.frame().size.height - in_window.y),
        window: i64::try_from(window.windowNumber()).ok()?,
    })
}

/// A negative `delta` goes down the text.
#[expect(clippy::cast_possible_truncation, reason = "a few hundred points")]
fn event(at: &Place, delta: f64, phase: i64, momentum: i64) -> Option<Retained<NSEvent>> {
    let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 1, delta.round() as i32, 0, 0)?;
    let event = Some(&*event);
    CGEvent::set_integer_value_field(event, WINDOW_FIELD, at.window);
    if let Some(event) = event {
        // SAFETY: CoreGraphics' function takes an event and a point and keeps neither.
        unsafe { CGEventSetWindowLocation(event, at.point) };
    }
    CGEvent::set_integer_value_field(event, CGEventField::ScrollWheelEventIsContinuous, 1);
    CGEvent::set_double_value_field(event, CGEventField::ScrollWheelEventPointDeltaAxis1, delta);
    CGEvent::set_double_value_field(event, CGEventField::ScrollWheelEventFixedPtDeltaAxis1, delta);
    CGEvent::set_integer_value_field(event, CGEventField::ScrollWheelEventScrollPhase, phase);
    CGEvent::set_integer_value_field(event, CGEventField::ScrollWheelEventMomentumPhase, momentum);
    event.and_then(NSEvent::eventWithCGEvent)
}
