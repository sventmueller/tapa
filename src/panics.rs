//! Panics are seen: besides the standard error, as before, each one goes with its place to the diagnostic reports
//! and as one line to `panics.log` in the app's log folder, which starts anew once it is large, keeping one older log.

use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// The log's name in the log folder.
const FILE: &str = "panics.log";
/// How large the log grows before it starts anew, its lines so far kept as `panics.log.1`.
const MOST_BYTES: u64 = 256 * 1024;
/// How much of a panic's text a line keeps.
const MOST_TEXT: usize = 2048;

/// Installs the hook; once, at the start of the app.
pub(crate) fn install() {
    let log = term_base::logs_dir().join(FILE);
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default(info);
        let place = info.location().map(ToString::to_string);
        let message = term_base::panic::message(info.payload());
        let current = std::thread::current();
        let line = line(SystemTime::now(), current.name(), place.as_deref(), message);
        term_base::diag::report("a panic", &line);
        let _ = append(&log, &line, MOST_BYTES);
    }));
}

/// The log's line for a panic at `at` on the thread `thread` at `place` that said `message`, on one line and bounded.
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
        term_base::identity().version,
        thread.unwrap_or("unnamed"),
        place.unwrap_or("unknown place"),
    )
}

/// Adds `line` to the log at `path`, first moving a log of `most` bytes or more to `<name>.1`.
fn append(path: &Path, line: &str, most: u64) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if std::fs::metadata(path).is_ok_and(|log| log.len() >= most) {
        let mut older = path.as_os_str().to_owned();
        older.push(".1");
        std::fs::rename(path, older)?;
    }
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    log.write_all(format!("{line}\n").as_bytes())
}

/// `at` in UTC as ISO 8601 to the second.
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
        let version = &term_base::identity().version;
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

    #[test]
    fn the_log_starts_anew_when_it_is_large_and_keeps_one_older_log() {
        let dir = term_base::testing::scratch("panics-log");
        let log = dir.join("logs").join(FILE);
        append(&log, "one", 8).unwrap();
        append(&log, "two", 8).unwrap();
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "one\ntwo\n");
        append(&log, "three", 8).unwrap();
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "three\n");
        assert_eq!(
            std::fs::read_to_string(dir.join("logs/panics.log.1")).unwrap(),
            "one\ntwo\n"
        );
        append(&log, "four", 8).unwrap();
        append(&log, "five", 8).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("logs/panics.log.1")).unwrap(),
            "three\nfour\n"
        );
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "five\n");
    }
}
