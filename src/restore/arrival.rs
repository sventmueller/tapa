//! The stored windows on their way from the thread that reads them to the launch, which waits for them only so long:
//! the key they are sealed with comes from the keychain, which may first ask the user. What comes later opens then.

use std::sync::{Condvar, Mutex};
use std::time::Duration;

use term_base::{IgnoringPoison, LockIgnoringPoison};

use super::Saved;

/// The stored windows as read: none stored, or none readable for good, is `Ok(None)`; `Err` keeps the file for the
/// next start, as the keychain had no answer for the key it needs.
pub(super) type Stored = Result<Option<Saved>, NotNow>;

/// The keychain did not answer, so the stored windows stay as they are.
#[derive(Debug, PartialEq)]
pub(super) struct NotNow;

/// What the launch got of the reading.
#[derive(Debug, PartialEq)]
pub(super) enum Waited {
    Read(Stored),
    /// No thread reads them, so the launch reads them itself.
    Unstarted,
    /// The reading goes on past the wait; what it reads goes to `Arrival::deliver`'s caller.
    Late,
}

enum State {
    Unstarted,
    Reading,
    Read(Stored),
    Late,
}

pub(super) struct Arrival {
    state: Mutex<State>,
    came: Condvar,
}

impl Arrival {
    pub(super) const fn new() -> Arrival {
        Arrival {
            state: Mutex::new(State::Unstarted),
            came: Condvar::new(),
        }
    }

    pub(super) fn start(&self) {
        *self.state.lock_ignoring_poison() = State::Reading;
    }

    pub(super) fn unstarted(&self) {
        *self.state.lock_ignoring_poison() = State::Unstarted;
    }

    /// Hands over what was read; back again when the launch no longer waits for it.
    pub(super) fn deliver(&self, stored: Stored) -> Option<Stored> {
        let mut state = self.state.lock_ignoring_poison();
        if matches!(*state, State::Late) {
            *state = State::Unstarted;
            return Some(stored);
        }
        *state = State::Read(stored);
        self.came.notify_all();
        None
    }

    /// What was read, waiting at most `limit` for it.
    pub(super) fn wait(&self, limit: Duration) -> Waited {
        let state = self.state.lock_ignoring_poison();
        let (mut state, _) = self
            .came
            .wait_timeout_while(state, limit, |state| matches!(state, State::Reading))
            .ignoring_poison();
        match std::mem::replace(&mut *state, State::Unstarted) {
            State::Read(stored) => Waited::Read(stored),
            State::Reading => {
                *state = State::Late;
                Waited::Late
            }
            State::Unstarted | State::Late => Waited::Unstarted,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Instant;

    use super::*;

    fn stored() -> Stored {
        Ok(Some(Saved {
            version: super::super::VERSION,
            windows: Vec::new(),
        }))
    }

    #[test]
    fn what_was_read_before_the_launch_asks_is_there_at_once() {
        let arrival = Arrival::new();
        assert_eq!(arrival.wait(Duration::ZERO), Waited::Unstarted);
        arrival.start();
        assert_eq!(arrival.deliver(stored()), None);
        assert_eq!(arrival.wait(Duration::ZERO), Waited::Read(stored()));
    }

    /// A keychain that asks the user holds up the first window no longer than the launch waits; the windows read after
    /// go to whoever opens them late.
    #[test]
    fn the_launch_waits_only_so_long_and_what_comes_later_is_handed_back() {
        let arrival = Arc::new(Arrival::new());
        arrival.start();
        let reader = Arc::clone(&arrival);
        let late = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(3));
            reader.deliver(stored())
        });
        let started = Instant::now();
        assert_eq!(arrival.wait(Duration::from_millis(50)), Waited::Late);
        assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
        assert_eq!(late.join().unwrap(), Some(stored()));
    }
}
