//! The turns of the updates that may wait while the user gives input (after Dango's E331), which the agent tabs and the
//! terminals out of focus hand in through their hosts: a turn runs them, oldest first, for at most
//! `ide_ui_common::defer::BUDGET` and leaves the rest to the next; while input came within the last frame it yields until
//! after the next frame, at most `ide_ui_common::defer::YIELDS` times in a row.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use ide_ui_common::defer::{BUDGET, Key, Turn};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSEventType};
use objc2_foundation::NSProcessInfo;

/// An update that may wait.
type Job = Box<dyn FnOnce()>;

/// How recent input has to be for a turn to yield to it: a frame at 60 Hz.
const FRAME: Duration = Duration::from_millis(16);

thread_local! {
    static QUEUE: RefCell<ide_ui_common::defer::Queue<Key, Job>> = RefCell::new(ide_ui_common::defer::Queue::default());
}

/// Runs `job` in a turn after the input waiting, in place of an update of `key` that has not run yet.
pub(crate) fn hand_in(key: Key, job: Job) {
    if QUEUE.with_borrow_mut(|queue| queue.put(key, job, Instant::now())) {
        soon();
    }
}

fn soon() {
    ide_core::main_soon(|| ide_core::guarded((), turn));
}

/// A turn after the next frame; a turn of its own, so its updates commit with the frame after.
fn after_frame() {
    ide_core::main_thread::after_frame(soon);
}

fn turn() {
    if QUEUE.with_borrow_mut(|queue| queue.turn(input_within(FRAME))) == Turn::Wait {
        return after_frame();
    }
    let started = Instant::now();
    while let Some(job) = QUEUE.with_borrow_mut(|queue| queue.pop(Instant::now())) {
        ide_core::guarded((), job);
        if started.elapsed() >= BUDGET {
            break;
        }
    }
    if QUEUE.with_borrow_mut(ide_ui_common::defer::Queue::end) {
        after_frame();
    }
}

/// Whether a key, a click, a drag or a scroll came within `frame`.
fn input_within(frame: Duration) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let Some(event) = NSApplication::sharedApplication(mtm).currentEvent() else {
        return false;
    };
    let input = matches!(
        event.r#type(),
        NSEventType::KeyDown
            | NSEventType::LeftMouseDown
            | NSEventType::LeftMouseDragged
            | NSEventType::RightMouseDown
            | NSEventType::OtherMouseDown
            | NSEventType::ScrollWheel
    );
    let age = NSProcessInfo::processInfo().systemUptime() - event.timestamp();
    input && (0.0..frame.as_secs_f64()).contains(&age)
}
