//! An answer of the keychain fetched once on its lane, which callers wait for with a deadline: the keychain may first
//! ask the user, as for a build signed anew, or wait for a locked keychain. The answer, a refusal too, stays.

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use term_base::lane::Lane;
use term_base::{IgnoringPoison, LockIgnoringPoison};

type Then<T> = Box<dyn FnOnce(Option<T>) + Send>;

/// What `fetch` answers on `lane`, fetched once, and what waits for it.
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

    /// One whose answer is `known` already.
    pub(crate) fn answered(lane: &'static Lane, known: T) -> Arc<Once<T>> {
        let fetched = known.clone();
        let once = Once::new(lane, Box::new(move || fetched.clone()), known.clone());
        *once.state.lock_ignoring_poison() = State::Answered(known);
        once
    }

    /// Has the lane fetch the answer unless that was asked already; `state` is this one's, locked.
    fn ask(self: &Arc<Self>, state: &mut State<T>) {
        if !matches!(state, State::Unasked) {
            return;
        }
        let once = Arc::clone(self);
        let queued = self.lane.try_run(move || {
            let answer = term_base::lane::contained(|| (once.fetch)()).unwrap_or_else(|| once.broken.clone());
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
                then(Some(answer.clone()));
            }
        });
        match queued {
            Ok(()) => *state = State::Asking(Vec::new()),
            Err(refused) => term_base::diag::report("asking the keychain", format!("its lane refused: {refused:?}")),
        }
    }

    /// The answer, waiting at most `limit` for it, without a limit for `None`; `None` when it did not come by then.
    pub(crate) fn within(self: &Arc<Self>, limit: Option<Duration>) -> Option<T> {
        let deadline = limit.map(|limit| Instant::now().checked_add(limit));
        let mut state = self.state.lock_ignoring_poison();
        self.ask(&mut state);
        loop {
            match &*state {
                State::Answered(answer) => return Some(answer.clone()),
                State::Unasked => return None,
                State::Asking(_) => {}
            }
            state = match deadline {
                Some(Some(deadline)) => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return None;
                    }
                    self.answered.wait_timeout(state, left).ignoring_poison().0
                }
                None | Some(None) => {
                    term_base::main_guard::blocking("the keychain");
                    self.answered.wait(state).ignoring_poison()
                }
            };
        }
    }

    /// Hands the answer to `then` once it came: right here if it did, else on the lane; `None` when the lane refused.
    pub(crate) fn then(self: &Arc<Self>, then: impl FnOnce(Option<T>) + Send + 'static) {
        let mut state = self.state.lock_ignoring_poison();
        self.ask(&mut state);
        match &mut *state {
            State::Asking(waiting) => waiting.push(Box::new(then)),
            State::Answered(answer) => {
                let answer = answer.clone();
                drop(state);
                then(Some(answer));
            }
            State::Unasked => {
                drop(state);
                then(None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Sender, channel};

    use super::*;

    type Answer = Result<u8, &'static str>;

    /// A keychain that answers once `open` is sent to, counting how often it was asked.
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

    /// A keychain that asks the user waits no longer than the caller allows, and the answer that comes after is the
    /// one every later caller and every one waiting gets, from one question.
    #[test]
    fn a_wait_for_the_keychain_ends_at_its_limit_and_the_late_answer_reaches_whoever_waits() {
        static LANE: Lane = Lane::new("test-keychain-late", 1, 4);
        let (once, asked, open) = keychain(&LANE, Ok(5));
        let started = Instant::now();
        assert_eq!(once.within(Some(Duration::from_millis(50))), None);
        assert_eq!(once.within(Some(Duration::ZERO)), None);
        assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
        let (late, came) = channel();
        once.then(move |answer| late.send(answer).unwrap());
        open.send(()).unwrap();
        assert_eq!(came.recv_timeout(Duration::from_secs(5)).unwrap(), Some(Ok(5)));
        assert_eq!(once.within(Some(Duration::ZERO)), Some(Ok(5)));
        assert_eq!(once.within(None), Some(Ok(5)));
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    /// A keychain that refused, as when the user denied access, is not asked again.
    #[test]
    fn a_refusal_is_kept() {
        static LANE: Lane = Lane::new("test-keychain-refused", 1, 4);
        let (once, asked, open) = keychain(&LANE, Err("denied"));
        open.send(()).unwrap();
        assert_eq!(once.within(None), Some(Err("denied")));
        for _ in 0..3 {
            assert_eq!(once.within(Some(Duration::ZERO)), Some(Err("denied")));
            let (late, came) = channel();
            once.then(move |answer| late.send(answer).unwrap());
            assert_eq!(came.recv_timeout(Duration::from_secs(5)).unwrap(), Some(Err("denied")));
        }
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        let known = Once::answered(&LANE, Ok::<u8, &str>(7));
        assert_eq!(known.within(Some(Duration::ZERO)), Some(Ok(7)));
    }
}
