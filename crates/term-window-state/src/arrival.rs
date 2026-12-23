//! The stored windows on their way from the thread that reads them to the launch, which waits for them only so long,
//! as the keychain may first ask the user.

use std::sync::{Condvar, Mutex};
use std::time::Duration;

use ide_core::{IgnoringPoison, LockIgnoringPoison};

pub(super) use ide_restore::store::{NotNow, Stored};

#[derive(Debug, PartialEq)]
pub(super) enum Waited {
    Read(Stored),
    /// No thread reads them, so the launch reads them itself.
    Unstarted,
    /// What it reads goes to `Arrival::deliver`'s caller.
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

    /// Returned when the launch no longer waits for it.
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

    use super::*;

    fn stored() -> Stored {
        Ok(Some(super::super::Saved {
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

    #[test]
    fn the_launch_waits_only_so_long_and_what_comes_later_is_handed_back() {
        let arrival = Arc::new(Arrival::new());
        arrival.start();
        let reader = Arc::clone(&arrival);
        let (release, released) = std::sync::mpsc::channel::<()>();
        let late = std::thread::spawn(move || {
            released.recv().unwrap();
            reader.deliver(stored())
        });
        assert_eq!(arrival.wait(Duration::from_millis(50)), Waited::Late);
        release.send(()).unwrap();
        assert_eq!(late.join().unwrap(), Some(stored()));
    }
}
