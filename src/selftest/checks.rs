//! The self-test's checks, which wait until what they look for holds, or fail once the time of `timeout:` is over.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::basic::number;
use super::registry::{self, Done};
use crate::selftest::fail;

const AGAIN: Duration = Duration::from_millis(100);

/// Milliseconds; 0 until the first check reads it.
static LIMIT: AtomicU64 = AtomicU64::new(0);

fn limit() -> Duration {
    let mut ms = LIMIT.load(Ordering::Relaxed);
    if ms == 0 {
        ms = std::env::var("TAPA_SELFTEST_TIMEOUT_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
            .unwrap_or(10_000);
        LIMIT.store(ms, Ordering::Relaxed);
    }
    Duration::from_millis(ms)
}

pub(super) fn timeout(ms: &str, done: Done) {
    if let Some(ms) = number::<u64>("timeout", ms) {
        LIMIT.store(ms.max(1), Ordering::Relaxed);
    }
    done();
}

fn poll(holds: impl Fn() -> bool + Send + 'static, failure: impl FnOnce() -> String + Send + 'static, done: Done) {
    let until = Instant::now() + limit();
    look(Box::new(holds), until, Box::new(failure), done);
}

type Holds = Box<dyn Fn() -> bool + Send>;
type Failure = Box<dyn FnOnce() -> String + Send>;

fn look(holds: Holds, until: Instant, failure: Failure, done: Done) {
    if holds() {
        return done();
    }
    if Instant::now() >= until {
        fail(failure());
        return done();
    }
    ide_core::main_after(AGAIN, move || look(holds, until, failure, done));
}

pub(super) fn expect(text: &str, done: Done) {
    screen_holds(text, true, done);
}

pub(super) fn expect_not(text: &str, done: Done) {
    screen_holds(text, false, done);
}

fn screen_holds(text: &str, present: bool, done: Done) {
    if super::basic::view(if present { "expect" } else { "expectnot" }).is_none() {
        return done();
    }
    let wanted = text.to_string();
    let shown = wanted.clone();
    poll(
        move || super::basic::screen().is_some_and(|lines| lines.iter().any(|line| line.contains(&wanted)) == present),
        move || {
            let lines = super::basic::screen().unwrap_or_default();
            let lines: Vec<&String> = lines.iter().filter(|line| !line.is_empty()).collect();
            let how = if present { "holds no line with" } else { "still holds" };
            format!("the screen {how} {shown:?}: {lines:?}")
        },
        done,
    );
}

pub(super) fn expect_out(text: &str, done: Done) {
    output_holds(text, true, done);
}

pub(super) fn expect_not_out(text: &str, done: Done) {
    output_holds(text, false, done);
}

/// A step that only prints runs again each time it does not.
fn output_holds(text: &str, present: bool, done: Done) {
    let wanted = text.to_string();
    let shown = wanted.clone();
    let looks = std::sync::atomic::AtomicU32::new(0);
    poll(
        move || {
            if super::output().contains(&wanted) == present {
                return true;
            }
            if looks.fetch_add(1, Ordering::Relaxed).is_multiple_of(3) {
                super::clear_output();
                registry::rerun_probe();
            }
            false
        },
        move || {
            let how = if present { "holds no" } else { "still holds" };
            format!("the output {how} {shown:?}: {:?}", super::output())
        },
        done,
    );
}

pub(super) fn until(path: &str, done: Done) {
    let path = PathBuf::from(path);
    let shown = path.clone();
    poll(
        move || path.exists(),
        move || format!("{} did not show up", shown.display()),
        done,
    );
}
