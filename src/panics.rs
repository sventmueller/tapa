//! Panics go, besides the standard error, to the diagnostic reports and as one line to `panics.log` in the app's log
//! folder; after one on the main thread, which `guarded` caught, the windows draw again from the model, so that what a
//! callback left half done does not stay on screen.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const FILE: &str = "panics.log";
/// Its lines so far are then kept as `panics.log.1`.
const MOST_BYTES: u64 = 256 * 1024;
const MOST_TEXT: usize = 2048;

/// Once, at the start of the app.
pub(crate) fn install() {
    let log = ide_core::logs_dir().join(FILE);
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default(info);
        let place = info.location().map(ToString::to_string);
        let message = ide_core::panic::message(info.payload());
        let current = std::thread::current();
        let line = line(SystemTime::now(), current.name(), place.as_deref(), message);
        ide_core::diag::report("a panic", &line);
        let _ = ide_health::log_file::append(&log, &line, MOST_BYTES);
        if objc2::MainThreadMarker::new().is_some() {
            redraw_soon();
        }
    }));
}

static REDRAW: AtomicBool = AtomicBool::new(false);

fn redraw_soon() {
    if REDRAW.swap(true, Ordering::AcqRel) {
        return;
    }
    ide_core::main_soon(|| {
        REDRAW.store(false, Ordering::Release);
        redraw();
    });
}

fn redraw() {
    let Some(app) = crate::state::try_app() else { return };
    for window in app.windows() {
        window.refresh();
    }
    let Some(mtm) = objc2::MainThreadMarker::new() else {
        return;
    };
    for window in objc2_app_kit::NSApplication::sharedApplication(mtm).windows().iter() {
        if let Some(toolbar) = window.toolbar() {
            toolbar.validateVisibleItems();
        }
    }
}

fn line(at: SystemTime, thread: Option<&str>, place: Option<&str>, message: &str) -> String {
    let mut text: String = message.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    if text.len() > MOST_TEXT {
        let mut end = MOST_TEXT;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push('…');
    }
    format!(
        "{} {} [{}] {}: {text}",
        utc(at),
        ide_core::identity().version,
        thread.unwrap_or("unnamed"),
        place.unwrap_or("unknown place"),
    )
}

fn utc(at: SystemTime) -> String {
    let seconds = at.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    let (days, rest) = (i64::try_from(seconds / 86_400).unwrap_or(0), seconds % 86_400);
    // Howard Hinnant's `civil_from_days`, with eras of 400 years from 0000-03-01.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_panic_is_one_bounded_line_with_its_time_thread_and_place() {
        let at = UNIX_EPOCH + Duration::from_secs(951_825_845);
        let text = line(at, Some("claude-reader"), Some("src/a.rs:3:9"), "first\nsecond");
        let version = &ide_core::identity().version;
        assert_eq!(
            text,
            format!("2000-02-29T12:04:05Z {version} [claude-reader] src/a.rs:3:9: first second")
        );
        let long = line(at, None, None, &"ä".repeat(MOST_TEXT));
        assert!(long.contains("[unnamed] unknown place: "));
        assert!(long.ends_with('…') && long.len() < MOST_TEXT + 100, "{}", long.len());
        assert_eq!(utc(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        assert_eq!(
            utc(UNIX_EPOCH + Duration::from_secs(1_798_761_599)),
            "2026-12-31T23:59:59Z"
        );
    }
}
