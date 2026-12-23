//! The sealed files' key, asked of the keychain once per session on a lane of its own, since the keychain may ask the user or wait while locked, which must hold up neither the first window nor a quit.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use ide_core::lane::{Answer as Done, Lane};

use crate::once::{Once, Unanswered};
use crate::{KEY_LEN, SealError};

type Answer = Result<[u8; KEY_LEN], SealError>;

/// The lane that asks the keychain, apart from the shared lanes, which a question the user leaves open would block.
static KEYCHAIN: Lane = Lane::with_start("term-keychain", 1, 16, ide_core::priority::user_initiated);

static KEY: LazyLock<Arc<Once<Answer>>> =
    LazyLock::new(|| Once::new(&KEYCHAIN, Box::new(crate::keychain::fetch), Err(SealError::Broken)));

/// The lane that asks the keychain, for what may hold up neither the main thread nor the shared lanes.
pub fn lane() -> &'static Lane {
    &KEYCHAIN
}

fn answer(within: Result<Answer, Unanswered>) -> Answer {
    match within {
        Ok(answer) => answer,
        Err(Unanswered::Waiting) => Err(SealError::Waiting),
        Err(Unanswered::Refused(_)) => Err(SealError::LaneRefused),
    }
}

/// The key, waiting as long as the keychain takes to answer; for threads other than the main one.
pub fn key() -> Answer {
    answer(KEY.within(None))
}

/// The key, waiting at most `limit` for the keychain, or [`SealError::Waiting`] after; `Duration::ZERO` never waits.
pub fn key_within(limit: Duration) -> Answer {
    answer(KEY.within(Some(limit)))
}

/// Hands the key, or why there is none, to `then`: right here if the keychain answered, else on its lane.
pub fn when_key(then: impl FnOnce(Answer) + Send + 'static) {
    KEY.then(move |answer| then(answer.unwrap_or(Err(SealError::LaneRefused))));
}

/// Runs `work` on the keychain's lane, waiting at most `limit`: past that `None`, and a later result goes to `late` on the lane; `None` too when the lane refused.
pub fn on_keychain_lane_within<T: Send + 'static>(
    limit: Duration,
    work: impl FnOnce() -> T + Send + 'static,
    late: impl FnOnce(T) + Send + 'static,
) -> Option<T> {
    match KEYCHAIN.ask_within(limit, work) {
        Ok(Done::Now(answer)) => answer,
        Ok(Done::Later(pending)) => {
            pending.then(move |answer| {
                if let Some(answer) = answer {
                    late(answer);
                }
            });
            None
        }
        Err(refused) => {
            ide_core::diag::report("asking the keychain", format!("its lane refused: {refused:?}"));
            None
        }
    }
}

/// Runs `job` on the keychain's lane, ahead of a key asked for later; `false` when the lane refused it.
pub fn on_keychain_lane(job: impl FnOnce() + Send + 'static) -> bool {
    KEYCHAIN
        .try_run(job)
        .map_err(|refused| ide_core::diag::report("asking the keychain", format!("its lane refused: {refused:?}")))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use ide_core::lane::Refused;

    use super::*;

    #[test]
    fn a_missing_answer_says_whether_to_wait_or_to_ask_again() {
        assert_eq!(answer(Ok(Ok([1; KEY_LEN]))), Ok([1; KEY_LEN]));
        assert_eq!(answer(Ok(Err(SealError::Damaged))), Err(SealError::Damaged));
        assert_eq!(answer(Err(Unanswered::Waiting)), Err(SealError::Waiting));
        assert_eq!(
            answer(Err(Unanswered::Refused(Refused::Full))),
            Err(SealError::LaneRefused)
        );
    }

    #[test]
    fn work_on_the_lane_that_outlasts_the_wait_reaches_its_late_taker_and_a_panic_reaches_none() {
        let long = Duration::from_secs(5);
        assert_eq!(on_keychain_lane_within(long, || 3, |_| {}), Some(3));
        assert_eq!(on_keychain_lane_within(long, || -> u8 { panic!("lost") }, |_| {}), None);
        let (open, opened) = channel::<()>();
        let (told, heard) = channel();
        let work = move || {
            let _ = opened.recv();
            7
        };
        let late = move |answer| told.send(answer).unwrap();
        assert_eq!(on_keychain_lane_within(Duration::from_millis(20), work, late), None);
        open.send(()).unwrap();
        assert_eq!(heard.recv_timeout(long), Ok(7));
        let (ran, done) = channel();
        assert!(on_keychain_lane(move || ran.send(()).unwrap()));
        assert_eq!(done.recv_timeout(long), Ok(()));
    }
}
