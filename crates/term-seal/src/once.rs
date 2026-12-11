//! A keychain answer fetched once on its lane and waited for with a deadline, since the keychain may ask the user or wait while locked.
//! The answer, a refusal too, stays; a lane that took no question is no answer, and the next caller asks again.

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use ide_core::lane::{Lane, Refused};
use ide_core::{IgnoringPoison, LockIgnoringPoison};

type Then<T> = Box<dyn FnOnce(Result<T, Refused>) + Send>;

/// Why there is no answer yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unanswered {
    /// The lane asks, and the keychain has not answered by the deadline.
    Waiting,
    /// The lane took no question.
    Refused(Refused),
}

pub(crate) struct Once<T> {
    lane: &'static Lane,
    fetch: Box<dyn Fn() -> T + Send + Sync>,
    /// The answer when `fetch` panicked.
    broken: T,
    state: Mutex<State<T>>,
    answered: Condvar,
}

enum State<T> {
    Unasked,
    Asking(Vec<Then<T>>),
    Answered(T),
}

impl<T: Clone + Send + Sync + 'static> Once<T> {
    pub(crate) fn new(lane: &'static Lane, fetch: Box<dyn Fn() -> T + Send + Sync>, broken: T) -> Arc<Once<T>> {
        Arc::new(Once {
            lane,
            fetch,
            broken: broken.clone(),
            state: Mutex::new(State::Unasked),
            answered: Condvar::new(),
        })
    }

    pub(crate) fn answered(lane: &'static Lane, known: T) -> Arc<Once<T>> {
        let fetched = known.clone();
        let once = Once::new(lane, Box::new(move || fetched.clone()), known.clone());
        *once.state.lock_ignoring_poison() = State::Answered(known);
        once
    }

    /// `state` is this one's, locked.
    fn ask(self: &Arc<Self>, state: &mut State<T>) -> Result<(), Refused> {
        if !matches!(state, State::Unasked) {
            return Ok(());
        }
        let once = Arc::clone(self);
        let queued = self.lane.try_run(move || {
            let answer = ide_core::lane::contained(|| (once.fetch)()).unwrap_or_else(|| once.broken.clone());
            let waiting = {
                let mut state = once.state.lock_ignoring_poison();
                let before = std::mem::replace(&mut *state, State::Answered(answer.clone()));
                once.answered.notify_all();
                match before {
                    State::Asking(waiting) => waiting,
                    State::Unasked | State::Answered(_) => Vec::new(),
                }
            };
            for then in waiting {
                then(Ok(answer.clone()));
            }
        });
        match queued {
            Ok(()) => {
                *state = State::Asking(Vec::new());
                Ok(())
            }
            Err(refused) => {
                ide_core::diag::report("asking the keychain", format!("its lane refused: {refused:?}"));
                Err(refused)
            }
        }
    }

    /// The answer, waiting at most `limit` for it, without a limit for `None`.
    pub(crate) fn within(self: &Arc<Self>, limit: Option<Duration>) -> Result<T, Unanswered> {
        let deadline = limit.map(|limit| Instant::now().checked_add(limit));
        let mut state = self.state.lock_ignoring_poison();
        self.ask(&mut state).map_err(Unanswered::Refused)?;
        loop {
            match &*state {
                State::Answered(answer) => return Ok(answer.clone()),
                State::Unasked => return Err(Unanswered::Waiting),
                State::Asking(_) => {}
            }
            state = match deadline {
                Some(Some(deadline)) => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return Err(Unanswered::Waiting);
                    }
                    self.answered.wait_timeout(state, left).ignoring_poison().0
                }
                None | Some(None) => {
                    ide_core::main_guard::blocking("the keychain");
                    self.answered.wait(state).ignoring_poison()
                }
            };
        }
    }

    /// Calls `then` right here if the answer came or the lane refused, else on the lane.
    #[expect(
        clippy::unreachable,
        reason = "`ask` leaves the state asking or answered unless it refused"
    )]
    pub(crate) fn then(self: &Arc<Self>, then: impl FnOnce(Result<T, Refused>) + Send + 'static) {
        let mut state = self.state.lock_ignoring_poison();
        if let Err(refused) = self.ask(&mut state) {
            drop(state);
            return then(Err(refused));
        }
        match &mut *state {
            State::Asking(waiting) => waiting.push(Box::new(then)),
            State::Answered(answer) => {
                let answer = answer.clone();
                drop(state);
                then(Ok(answer));
            }
            State::Unasked => unreachable!("a question the lane took leaves the state asking or answered"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Sender, channel};

    use super::*;

    type Answer = Result<u8, &'static str>;

    fn keychain(lane: &'static Lane, answer: Answer) -> (Arc<Once<Answer>>, Arc<AtomicUsize>, Sender<()>) {
        let asked = Arc::new(AtomicUsize::new(0));
        let (open, opened) = channel::<()>();
        let opened = Mutex::new(opened);
        let counted = Arc::clone(&asked);
        let fetch = move || {
            counted.fetch_add(1, Ordering::SeqCst);
            let _ = opened.lock_ignoring_poison().recv();
            answer
        };
        (Once::new(lane, Box::new(fetch), Err("broken")), asked, open)
    }

    #[test]
    fn a_wait_for_the_keychain_ends_at_its_limit_and_the_late_answer_reaches_whoever_waits() {
        static LANE: Lane = Lane::new("test-keychain-late", 1, 4);
        let (once, asked, open) = keychain(&LANE, Ok(5));
        let started = Instant::now();
        assert_eq!(once.within(Some(Duration::from_millis(50))), Err(Unanswered::Waiting));
        assert!(
            started.elapsed() >= Duration::from_millis(50),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(once.within(Some(Duration::ZERO)), Err(Unanswered::Waiting));
        let (late, came) = channel();
        once.then(move |answer| late.send(answer).unwrap());
        open.send(()).unwrap();
        assert_eq!(came.recv().unwrap(), Ok(Ok(5)));
        assert_eq!(once.within(Some(Duration::ZERO)), Ok(Ok(5)));
        assert_eq!(once.within(None), Ok(Ok(5)));
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_lane_that_refuses_is_no_wait_and_is_asked_again() {
        static LANE: Lane = Lane::new("test-keychain-full", 1, 1);
        let (hold, held) = channel::<()>();
        let (started, running) = channel::<()>();
        LANE.try_run(move || {
            started.send(()).unwrap();
            let _ = held.recv();
        })
        .unwrap();
        running.recv().unwrap();
        LANE.try_run(|| {}).unwrap();
        let (once, asked, open) = keychain(&LANE, Ok(9));
        assert_eq!(once.within(None), Err(Unanswered::Refused(Refused::Full)));
        let (told, heard) = channel();
        once.then(move |answer| told.send(answer).unwrap());
        assert_eq!(heard.recv().unwrap(), Err(Refused::Full));
        assert_eq!(asked.load(Ordering::SeqCst), 0);
        hold.send(()).unwrap();
        open.send(()).unwrap();
        let answer = loop {
            match once.within(None) {
                Err(Unanswered::Refused(Refused::Full)) => std::thread::yield_now(),
                answer => break answer,
            }
        };
        assert_eq!(answer, Ok(Ok(9)));
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_refusal_is_kept() {
        static LANE: Lane = Lane::new("test-keychain-refused", 1, 4);
        let (once, asked, open) = keychain(&LANE, Err("denied"));
        open.send(()).unwrap();
        assert_eq!(once.within(None), Ok(Err("denied")));
        for _ in 0..3 {
            assert_eq!(once.within(Some(Duration::ZERO)), Ok(Err("denied")));
            let (late, came) = channel();
            once.then(move |answer| late.send(answer).unwrap());
            assert_eq!(came.recv().unwrap(), Ok(Err("denied")));
        }
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        let known = Once::answered(&LANE, Ok::<u8, &str>(7));
        assert_eq!(known.within(Some(Duration::ZERO)), Ok(Ok(7)));
    }
}
