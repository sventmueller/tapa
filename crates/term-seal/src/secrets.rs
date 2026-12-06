//! Secrets the user hands the app, such as dictation's API keys, kept as generic passwords in the login keychain with the bundle identifier as service (E19).
//!
//! ```
//! use term_seal::secrets::{Memory, SecretStore};
//!
//! let store = Memory::default();
//! store.set("dictation.openai", "sk-test").unwrap();
//! assert_eq!(store.get("dictation.openai").unwrap().as_deref(), Some("sk-test"));
//! store.delete("dictation.openai").unwrap();
//! assert_eq!(store.get("dictation.openai").unwrap(), None);
//! ```

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ide_core::LockIgnoringPoison;
use ide_core::lane::{Answer, Lane};

use crate::item::{self, Refusal};
use crate::once::{Once, Unanswered};

/// Why a secret could not be read or kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretError {
    /// A keychain call failed: the call and its status code.
    Keychain(&'static str, i32),
    /// The secret kept for the account is not UTF-8 text.
    NotText,
    /// The keychain's lane took no question; a later call asks again.
    LaneRefused,
    /// Asking the keychain panicked.
    Broken,
}

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SecretError::Keychain(call, status) => write!(f, "{call} failed with status {status}"),
            SecretError::NotText => write!(f, "the secret in the keychain is not text"),
            SecretError::LaneRefused => write!(f, "the keychain's lane took no question"),
            SecretError::Broken => write!(f, "asking the keychain failed"),
        }
    }
}

impl From<Refusal> for SecretError {
    fn from(refusal: Refusal) -> SecretError {
        SecretError::Keychain(refusal.call, refusal.status)
    }
}

impl std::error::Error for SecretError {}

/// Where secrets are kept.
pub trait SecretStore: Send + Sync {
    /// The secret saved for `account`.
    fn get(&self, account: &str) -> Result<Option<String>, SecretError>;
    /// Saves `secret` for `account`.
    fn set(&self, account: &str, secret: &str) -> Result<(), SecretError>;
    /// Forgets the secret of `account`; nothing to forget is no error.
    fn delete(&self, account: &str) -> Result<(), SecretError>;
}

/// The login keychain under the app's bundle identifier.
#[derive(Debug, Default)]
pub struct Keychain;

/// Secrets in memory, for tests and the self-test.
#[derive(Debug, Default)]
pub struct Memory(Mutex<HashMap<String, String>>);

impl SecretStore for Memory {
    fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
        Ok(self.0.lock_ignoring_poison().get(account).cloned())
    }

    fn set(&self, account: &str, secret: &str) -> Result<(), SecretError> {
        self.0.lock_ignoring_poison().insert(account.into(), secret.into());
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), SecretError> {
        self.0.lock_ignoring_poison().remove(account);
        Ok(())
    }
}

/// What reading an account's secret gave.
pub type Read = Result<Option<String>, SecretError>;

/// A store's secrets, each read once per session on the keychain's lane, which may ask the user; what was read, none kept and a refusal alike stay for the session.
pub struct Remembered(Arc<Kept>);

struct Kept {
    lane: &'static Lane,
    store: Arc<dyn SecretStore>,
    reads: Mutex<HashMap<String, Arc<Once<Read>>>>,
}

impl Remembered {
    /// The secrets of `store`.
    pub fn new(store: Arc<dyn SecretStore>) -> Remembered {
        Remembered::on(crate::session::lane(), store)
    }

    /// The secrets of `store`, asked for on `lane`.
    pub fn on(lane: &'static Lane, store: Arc<dyn SecretStore>) -> Remembered {
        Remembered(Arc::new(Kept {
            lane,
            store,
            reads: Mutex::new(HashMap::new()),
        }))
    }

    /// The secret of `account`, waiting at most `limit`, unbounded for `None`; `None` while the keychain has not answered.
    pub fn get(&self, account: &str, limit: Option<Duration>) -> Option<Read> {
        match self.0.read(account).within(limit) {
            Ok(read) => Some(read),
            Err(Unanswered::Waiting) => None,
            Err(Unanswered::Refused(_)) => Some(Err(SecretError::LaneRefused)),
        }
    }

    /// Runs `then` once the keychain answered for `account`: right here if it did, else on the keychain's lane.
    pub fn when(&self, account: &str, then: impl FnOnce() + Send + 'static) {
        self.0.read(account).then(move |_| then());
    }

    /// Keeps `secret` for `account`, or forgets it for `None`, waiting at most `limit`; `None` when the keychain did not answer in time, the secret then counting as kept and a later refusal being reported.
    pub fn write(&self, account: &str, secret: Option<&str>, limit: Duration) -> Option<Result<(), SecretError>> {
        let (account, secret) = (account.to_string(), secret.map(str::to_string));
        let kept = Arc::clone(&self.0);
        let job = {
            let (account, secret) = (account.clone(), secret.clone());
            move || {
                let written = match &secret {
                    Some(secret) => kept.store.set(&account, secret),
                    None => kept.store.delete(&account),
                };
                if written.is_ok() {
                    kept.remember(&account, Ok(secret));
                }
                written
            }
        };
        match self.0.lane.ask_within(limit, job) {
            Ok(Answer::Now(written)) => Some(written.unwrap_or(Err(SecretError::Broken))),
            Ok(Answer::Later(pending)) => {
                self.0.remember(&account, Ok(secret));
                let kept = Arc::clone(&self.0);
                pending.then(move |written| {
                    if let Some(Ok(())) = written {
                        return;
                    }
                    ide_core::diag::report("writing to the keychain", format!("{account}: {written:?}"));
                    kept.reads.lock_ignoring_poison().remove(&account);
                });
                None
            }
            Err(refused) => {
                ide_core::diag::report("writing to the keychain", format!("its lane refused: {refused:?}"));
                Some(Err(SecretError::LaneRefused))
            }
        }
    }
}

impl Kept {
    fn read(self: &Arc<Self>, account: &str) -> Arc<Once<Read>> {
        let mut reads = self.reads.lock_ignoring_poison();
        let read = reads.entry(account.to_string()).or_insert_with(|| {
            let (store, account) = (Arc::clone(&self.store), account.to_string());
            let fetch = move || {
                let read = store.get(&account);
                if let Err(error) = &read {
                    ide_core::diag::report(
                        "reading from the keychain",
                        format!("{account}: {error}; not asked again until the app starts anew"),
                    );
                }
                read
            };
            Once::new(self.lane, Box::new(fetch), Err(SecretError::Broken))
        });
        Arc::clone(read)
    }

    fn remember(&self, account: &str, read: Read) {
        self.reads
            .lock_ignoring_poison()
            .insert(account.to_string(), Once::answered(self.lane, read));
    }
}

impl SecretStore for Keychain {
    fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
        match item::read(&item::current_service(), account)? {
            Some(bytes) => String::from_utf8(bytes).map(Some).map_err(|_| SecretError::NotText),
            None => Ok(None),
        }
    }

    fn set(&self, account: &str, secret: &str) -> Result<(), SecretError> {
        let service = item::current_service();
        if !item::update(&service, account, secret.as_bytes())? {
            item::add(&service, account, secret.as_bytes())?;
        }
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), SecretError> {
        Ok(item::delete(&item::current_service(), account)?)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Receiver, Sender, channel};

    use super::*;

    /// A keychain that holds each answer until `open` is sent, or refuses at once.
    struct Slow {
        asked: AtomicUsize,
        opened: Mutex<Receiver<()>>,
        refuses: bool,
        kept: Memory,
    }

    impl Slow {
        fn new(refuses: bool) -> (Arc<Slow>, Sender<()>) {
            let (open, opened) = channel();
            let slow = Slow {
                asked: AtomicUsize::new(0),
                opened: Mutex::new(opened),
                refuses,
                kept: Memory::default(),
            };
            (Arc::new(slow), open)
        }
    }

    impl SecretStore for Slow {
        fn get(&self, account: &str) -> Read {
            self.asked.fetch_add(1, Ordering::SeqCst);
            if self.refuses {
                return Err(SecretError::Keychain("SecItemCopyMatching", -128));
            }
            let _ = self.opened.lock_ignoring_poison().recv();
            self.kept.get(account)
        }

        fn set(&self, account: &str, secret: &str) -> Result<(), SecretError> {
            let _ = self.opened.lock_ignoring_poison().recv();
            self.kept.set(account, secret)
        }

        fn delete(&self, account: &str) -> Result<(), SecretError> {
            self.kept.delete(account)
        }
    }

    #[test]
    fn reads_and_writes_wait_only_so_long_and_a_secret_is_read_once() {
        static LANE: Lane = Lane::new("test-secrets-slow", 1, 8);
        let (slow, open) = Slow::new(false);
        slow.kept.set("dictation.groq", "gsk_1").unwrap();
        let store: Arc<dyn SecretStore> = slow.clone();
        let secrets = Remembered::on(&LANE, store);
        assert_eq!(secrets.get("dictation.groq", Some(Duration::from_millis(50))), None);
        assert_eq!(
            secrets.write("dictation.openai", Some("sk-2"), Duration::from_millis(50)),
            None
        );
        assert_eq!(
            secrets.get("dictation.openai", Some(Duration::ZERO)),
            Some(Ok(Some("sk-2".into())))
        );
        open.send(()).unwrap();
        open.send(()).unwrap();
        assert_eq!(secrets.get("dictation.groq", None), Some(Ok(Some("gsk_1".into()))));
        assert_eq!(
            secrets.get("dictation.groq", Some(Duration::ZERO)),
            Some(Ok(Some("gsk_1".into())))
        );
        assert_eq!(slow.asked.load(Ordering::SeqCst), 1);
        assert_eq!(
            secrets.write("dictation.openai", None, Duration::from_secs(5)),
            Some(Ok(()))
        );
        assert_eq!(secrets.get("dictation.openai", Some(Duration::ZERO)), Some(Ok(None)));
    }

    #[test]
    fn a_refused_read_is_kept() {
        static LANE: Lane = Lane::new("test-secrets-refused", 1, 8);
        let (slow, _open) = Slow::new(true);
        let store: Arc<dyn SecretStore> = slow.clone();
        let secrets = Remembered::on(&LANE, store);
        for _ in 0..3 {
            assert_eq!(
                secrets.get("ssh:me@host", Some(Duration::from_secs(5))),
                Some(Err(SecretError::Keychain("SecItemCopyMatching", -128)))
            );
        }
        assert_eq!(slow.asked.load(Ordering::SeqCst), 1);
    }
}
