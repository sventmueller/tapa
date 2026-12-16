//! git's https passwords the user chose to keep (E362), in the keychain beside the remote workspaces' passwords, read
//! and written on the keychain's lane, as it may ask the user first.

use std::sync::{Arc, Mutex};

use ide_core::LockRepairing;

/// Hands the password kept for `account` to `then` on the keychain's lane; `None` for none, a refusal or a lane that
/// takes no more work.
pub(crate) fn read(account: &str, then: Box<dyn FnOnce(Option<String>) + Send>) {
    let account = account.to_string();
    let then = Arc::new(Mutex::new(Some(then)));
    let theirs = then.clone();
    let queued = term_seal::keychain_lane().try_run(move || {
        let kept = crate::remote::secrets().get(&account).unwrap_or_else(|error| {
            ide_core::diag::report("reading a git password", error);
            None
        });
        if let Some(then) = theirs.lock_or_reset("git password answer").take() {
            then(kept);
        }
    });
    if queued.is_err()
        && let Some(then) = then.lock_or_reset("git password answer").take()
    {
        then(None);
    }
}

/// Keeps `password` for `account` on the keychain's lane, or forgets the one kept for `None`.
pub(crate) fn write(account: &str, password: Option<String>) {
    let account = account.to_string();
    let queued = term_seal::keychain_lane().try_run(move || {
        let store = crate::remote::secrets();
        let written = match &password {
            Some(password) => store.set(&account, password),
            None => store.delete(&account),
        };
        if let Err(error) = written {
            ide_core::diag::report("keeping a git password", error);
        }
    });
    if let Err(refused) = queued {
        ide_core::diag::report(
            "keeping a git password",
            format!("the keychain's lane refused: {refused:?}"),
        );
    }
}
