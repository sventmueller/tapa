//! The key of the sealed files, asked of the keychain once per session on a lane of its own. The keychain may first
//! ask the user, as for a build signed anew, or wait for a locked keychain, which must hold up neither the first window
//! nor a quit; its answer, a refusal too, stays for the session, so the keychain is not asked again.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use term_base::lane::{Answer as Done, Lane};

use crate::once::Once;
use crate::{KEY_LEN, SealError};

type Answer = Result<[u8; KEY_LEN], SealError>;

/// The lane that asks the keychain, apart from the shared lanes, which a question the user leaves open would block.
static KEYCHAIN: Lane = Lane::with_start("term-keychain", 1, 16, term_base::priority::user_initiated);

static KEY: LazyLock<Arc<Once<Answer>>> = LazyLock::new(|| {
    Once::new(
        &KEYCHAIN,
        Box::new(crate::keychain::fetch),
        Err(SealError::System("asking the keychain", 0)),
    )
});

/// The lane that asks the keychain, for what may hold up neither the main thread nor the shared lanes.
pub fn lane() -> &'static Lane {
    &KEYCHAIN
}

/// The key, waiting as long as the keychain takes to answer; for threads other than the main one.
pub fn key() -> Answer {
    KEY.within(None).unwrap_or(Err(SealError::Waiting))
}

/// The key, waiting at most `limit` for the keychain, or [`SealError::Waiting`] after; `Duration::ZERO` never waits.
pub fn key_within(limit: Duration) -> Answer {
    KEY.within(Some(limit)).unwrap_or(Err(SealError::Waiting))
}

/// Hands the key, or why there is none, to `then` once the keychain answered: right here if it did, else on the
/// keychain's lane.
pub fn when_key(then: impl FnOnce(Answer) + Send + 'static) {
    KEY.then(move |answer| then(answer.unwrap_or(Err(SealError::Waiting))));
}

/// Runs `work` on the lane that asks the keychain and waits at most `limit` for what it gives: past that `None`, and
/// what it gives later goes to `late` on the lane; `None` too when the lane refused it.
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
            term_base::diag::report("asking the keychain", format!("its lane refused: {refused:?}"));
            None
        }
    }
}

/// Runs `job` on the lane that asks the keychain, ahead of the key when that is asked for later, as the items of a
/// former bundle identifier are copied before the key is looked up among them; `false` when the lane refused it.
pub fn on_keychain_lane(job: impl FnOnce() + Send + 'static) -> bool {
    KEYCHAIN
        .try_run(job)
        .map_err(|refused| term_base::diag::report("asking the keychain", format!("its lane refused: {refused:?}")))
        .is_ok()
}
