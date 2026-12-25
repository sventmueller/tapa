//! Whether the windows hold something that is not stored yet, and whether it may be stored.

use std::time::{Duration, Instant};

/// Also the most of the changes a crash loses.
pub(crate) const SETTLE: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    None,
    /// Stored once nothing changed for `SETTLE` since.
    Settling(Instant),
    /// A save came at a time that forbids storing, and the next one allowed has to make up for it.
    Withheld,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Due {
    Nothing,
    In(Duration),
    Now,
}

#[derive(Debug)]
pub(crate) struct Storing {
    change: Change,
    /// The stored windows are not back, so nothing is stored over them.
    held: bool,
}

impl Storing {
    pub(crate) const fn new() -> Storing {
        Storing {
            change: Change::None,
            held: false,
        }
    }

    /// The windows changed; whether a timer has to start, as none runs.
    pub(crate) fn changed(&mut self, now: Instant) -> bool {
        let before = std::mem::replace(&mut self.change, Change::Settling(now));
        !matches!(before, Change::Settling(_))
    }

    pub(crate) fn due(&self, now: Instant) -> Due {
        let Change::Settling(at) = self.change else {
            return Due::Nothing;
        };
        match SETTLE.checked_sub(now.saturating_duration_since(at)) {
            Some(left) if !left.is_zero() => Due::In(left),
            _ => Due::Now,
        }
    }

    /// A save collected the windows; whether it may store them, which `now` says of the app.
    pub(crate) fn saves(&mut self, now: bool) -> bool {
        let allowed = now && !self.held;
        self.change = if allowed { Change::None } else { Change::Withheld };
        allowed
    }

    pub(crate) fn hold(&mut self) {
        self.held = true;
    }

    /// The stored windows are back; whether a save was withheld meanwhile.
    pub(crate) fn release(&mut self) -> bool {
        self.held = false;
        self.change == Change::Withheld
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_waits_until_tabs_and_panes_settle() {
        let start = Instant::now();
        let seconds = Duration::from_secs;
        let mut storing = Storing::new();
        assert_eq!(storing.due(start), Due::Nothing);
        assert!(storing.changed(start), "the first change starts the timer");
        assert_eq!(storing.due(start + seconds(10)), Due::In(SETTLE - seconds(10)));
        assert_eq!(storing.due(start + SETTLE), Due::Now);
        assert_eq!(storing.due(start + SETTLE + seconds(5)), Due::Now);
        assert!(!storing.changed(start + seconds(25)));
        assert_eq!(
            storing.due(start + SETTLE),
            Due::In(seconds(25)),
            "a later change puts it off"
        );
        assert!(storing.saves(true));
        assert_eq!(
            storing.due(start + SETTLE),
            Due::Nothing,
            "a save stored the change already"
        );
    }

    #[test]
    fn a_change_that_may_not_be_stored_yet_is_made_up_for() {
        let start = Instant::now();
        let mut storing = Storing::new();
        assert!(!storing.release(), "nothing was withheld");
        storing.hold();
        storing.changed(start);
        assert!(!storing.saves(true));
        assert_eq!(storing.due(start + SETTLE), Due::Nothing, "no timer runs meanwhile");
        assert!(storing.release());
        assert!(storing.changed(start), "so a timer starts");
        assert!(!storing.saves(false), "the app is not ready");
        assert!(storing.changed(start), "the next change starts one too");
        assert!(storing.saves(true));
        assert!(!storing.release());
    }
}
