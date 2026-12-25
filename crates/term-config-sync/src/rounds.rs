//! When a round of syncing runs: one at a time, once the requests for it rest.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Phase {
    #[default]
    Resting,
    /// Waits for further requests until the timer of this number fires.
    Due(u64),
    Running {
        /// Something changed since it began, so another follows it.
        again: bool,
    },
}

#[derive(Debug, Default)]
pub(crate) struct Rounds {
    phase: Phase,
    timers: u64,
}

impl Rounds {
    /// A round is wanted; the number of the timer to start for it, none while a round runs, whose end asks again.
    pub(crate) fn request(&mut self) -> Option<u64> {
        if let Phase::Running { again } = &mut self.phase {
            *again = true;
            return None;
        }
        self.timers += 1;
        self.phase = Phase::Due(self.timers);
        Some(self.timers)
    }

    /// Timer `number` fired; whether its round begins, which a later request or a stop prevents.
    pub(crate) fn begin(&mut self, number: u64) -> bool {
        let begins = self.phase == Phase::Due(number);
        if begins {
            self.phase = Phase::Running { again: false };
        }
        begins
    }

    /// The round ended; whether another was asked for meanwhile.
    pub(crate) fn end(&mut self) -> bool {
        std::mem::take(&mut self.phase) == Phase::Running { again: true }
    }

    /// Drops what is due. A round that runs still has to end, as it may be writing this Mac's file.
    pub(crate) fn stop(&mut self) {
        self.phase = match self.phase {
            Phase::Running { .. } => Phase::Running { again: false },
            Phase::Resting | Phase::Due(_) => Phase::Resting,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_of_requests_makes_one_round() {
        let mut rounds = Rounds::default();
        let first = rounds.request().expect("a timer");
        let second = rounds.request().expect("a timer");
        assert!(!rounds.begin(first));
        assert!(rounds.begin(second));
        assert!(!rounds.end());
    }

    #[test]
    fn a_request_during_a_round_waits_for_its_end_without_a_timer() {
        let mut rounds = Rounds::default();
        let timer = rounds.request().expect("a timer");
        assert!(rounds.begin(timer));
        assert_eq!(rounds.request(), None);
        assert_eq!(rounds.request(), None);
        assert!(rounds.end(), "one more round is due");
        assert!(rounds.request().is_some());
    }

    #[test]
    fn a_stop_drops_what_is_due_but_not_the_round_that_writes() {
        let mut rounds = Rounds::default();
        let timer = rounds.request().expect("a timer");
        rounds.stop();
        assert!(!rounds.begin(timer));
        let timer = rounds.request().expect("a timer");
        assert!(rounds.begin(timer));
        rounds.request();
        rounds.stop();
        assert_eq!(rounds.request(), None, "turned on again, it waits for the running one");
        assert!(rounds.end());
    }
}
