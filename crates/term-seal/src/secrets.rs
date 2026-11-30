//! Secrets the user hands the app, such as the API keys of dictation: generic passwords in the login keychain under
//! the bundle identifier as their service (E19), one account per secret, or memory for tests and the self-test.
//! [`Remembered`] reads and writes them on the keychain's lane, so that no caller waits on the keychain unbounded.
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

use objc2_core_foundation::{CFData, CFDictionary, CFRetained, CFString, CFType};
use objc2_security::{
    SecItemAdd, SecItemCopyMatching, SecItemDelete, SecItemUpdate, kSecAttrAccessible,
    kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly, kSecAttrAccount, kSecAttrService, kSecClass,
    kSecClassGenericPassword, kSecReturnData, kSecValueData,
};
use term_base::LockIgnoringPoison;
use term_base::lane::{Answer, Lane};

use crate::once::Once;

#[expect(non_upper_case_globals, reason = "the Security framework's names")]
const errSecSuccess: i32 = 0;
#[expect(non_upper_case_globals, reason = "the Security framework's names")]
const errSecItemNotFound: i32 = -25300;

/// Why the keychain refused: the call and its status code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretError(pub &'static str, pub i32);

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} failed with status {}", self.0, self.1)
    }
}

impl std::error::Error for SecretError {}

/// Where secrets are kept.
pub trait SecretStore: Send + Sync {
    /// The secret saved for `account`.
    fn get(&self, account: &str) -> Result<Option<String>, SecretError>;
    /// Saves `secret` for `account`, in place of what was there.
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

/// What reading an account's secret gave: the secret, none kept, or the keychain's refusal.
pub type Read = Result<Option<String>, SecretError>;

/// The secrets of a store, each read once per session on the keychain's lane, which may ask the user first: what was
/// read, none kept and a refusal alike stay, and no caller waits for the keychain longer than it allows.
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

    /// The secrets of `store`, asked for on `lane`, as a test keeps a keychain that holds its answers back apart from
    /// the others.
    pub fn on(lane: &'static Lane, store: Arc<dyn SecretStore>) -> Remembered {
        Remembered(Arc::new(Kept {
            lane,
            store,
            reads: Mutex::new(HashMap::new()),
        }))
    }

    /// The store they are kept in.
    pub fn store(&self) -> &Arc<dyn SecretStore> {
        &self.0.store
    }

    /// The secret of `account`, waiting at most `limit` for the keychain, without a limit for `None`; `None` while
    /// it has not answered.
    pub fn get(&self, account: &str, limit: Option<Duration>) -> Option<Read> {
        self.0.read(account).within(limit)
    }

    /// Runs `then` once the keychain answered for `account`: right here if it did, else on the keychain's lane.
    pub fn when(&self, account: &str, then: impl FnOnce() + Send + 'static) {
        self.0.read(account).then(move |_| then());
    }

    /// Keeps `secret` for `account`, or forgets the one kept for `None`, waiting at most `limit` for the keychain:
    /// its answer, else `None`, when the secret counts as kept already and a later refusal is reported.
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
            Ok(Answer::Now(written)) => Some(written.unwrap_or(Err(SecretError("writing to the keychain", 0)))),
            Ok(Answer::Later(pending)) => {
                self.0.remember(&account, Ok(secret));
                let kept = Arc::clone(&self.0);
                pending.then(move |written| {
                    if let Some(Ok(())) = written {
                        return;
                    }
                    term_base::diag::report("writing to the keychain", format!("{account}: {written:?}"));
                    kept.reads.lock_ignoring_poison().remove(&account);
                });
                None
            }
            Err(refused) => {
                term_base::diag::report("writing to the keychain", format!("its lane refused: {refused:?}"));
                Some(Err(SecretError("writing to the keychain", 0)))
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
                    term_base::diag::report(
                        "reading from the keychain",
                        format!("{account}: {error}; not asked again until the app starts anew"),
                    );
                }
                read
            };
            Once::new(
                self.lane,
                Box::new(fetch),
                Err(SecretError("reading from the keychain", 0)),
            )
        });
        Arc::clone(read)
    }

    fn remember(&self, account: &str, read: Read) {
        self.reads
            .lock_ignoring_poison()
            .insert(account.to_string(), Once::answered(self.lane, read));
    }
}

/// The query of `account`'s item, with `more` keys and values after the class, service and account.
fn query(account: &str, more: &[(&CFType, &CFType)]) -> CFRetained<CFDictionary<CFType, CFType>> {
    let service = CFString::from_str(&term_base::identity().bundle_id);
    let account = CFString::from_str(account);
    // SAFETY: The constants are the Security framework's, valid for the life of the process.
    let (mut keys, mut values): (Vec<&CFType>, Vec<&CFType>) = unsafe {
        (
            vec![kSecClass, kSecAttrService, kSecAttrAccount],
            vec![kSecClassGenericPassword, &service, &account],
        )
    };
    for (key, value) in more {
        keys.push(key);
        values.push(value);
    }
    CFDictionary::<CFType, CFType>::from_slices(&keys, &values)
}

impl SecretStore for Keychain {
    fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
        let Some(yes) = crate::keychain::true_value() else {
            return Err(SecretError("kCFBooleanTrue", 0));
        };
        // SAFETY: The Security framework's constant, valid for the life of the process.
        let query = query(account, &[(unsafe { kSecReturnData }, yes)]);
        let mut result: *const CFType = std::ptr::null();
        // SAFETY: The query holds CF keys and values as SecItem expects; `result` receives a retained CFData.
        let status = unsafe { SecItemCopyMatching(query.as_opaque(), &raw mut result) };
        if status == errSecItemNotFound {
            return Ok(None);
        }
        if status != errSecSuccess || result.is_null() {
            return Err(SecretError("SecItemCopyMatching", status));
        }
        // SAFETY: A successful match with kSecReturnData hands over one retained CFData.
        let data: CFRetained<CFType> = unsafe { CFRetained::from_raw(std::ptr::NonNull::from(&*result)) };
        let bytes = data.downcast_ref::<CFData>().map(CFData::to_vec).unwrap_or_default();
        Ok(String::from_utf8(bytes).ok())
    }

    fn set(&self, account: &str, secret: &str) -> Result<(), SecretError> {
        let data = CFData::from_bytes(secret.as_bytes());
        // SAFETY: The Security framework's constant, valid for the life of the process.
        let value = unsafe { kSecValueData };
        let changes = CFDictionary::<CFType, CFType>::from_slices(&[value], &[&*data]);
        // SAFETY: Both dictionaries hold CF keys and values as SecItem expects.
        let status = unsafe { SecItemUpdate(query(account, &[]).as_opaque(), changes.as_opaque()) };
        if status == errSecSuccess {
            return Ok(());
        }
        if status != errSecItemNotFound {
            return Err(SecretError("SecItemUpdate", status));
        }
        // SAFETY: The constants are the Security framework's, valid for the life of the process.
        let attributes = unsafe {
            query(
                account,
                &[
                    (value, &*data),
                    (kSecAttrAccessible, kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly),
                ],
            )
        };
        // SAFETY: The attributes hold CF keys and values as SecItem expects; no result is asked for.
        let status = unsafe { SecItemAdd(attributes.as_opaque(), std::ptr::null_mut()) };
        if status != errSecSuccess {
            return Err(SecretError("SecItemAdd", status));
        }
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), SecretError> {
        // SAFETY: The query holds CF keys and values as SecItem expects.
        let status = unsafe { SecItemDelete(query(account, &[]).as_opaque()) };
        if status == errSecSuccess || status == errSecItemNotFound {
            return Ok(());
        }
        Err(SecretError("SecItemDelete", status))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Instant;

    use super::*;

    /// A keychain that answers each question once `open` is sent to, counting the questions, or refuses at once.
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
                return Err(SecretError("SecItemCopyMatching", -128));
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

    /// A keychain that asks the user holds up no reader or writer longer than it allows, and a secret is read once.
    #[test]
    fn reads_and_writes_wait_only_so_long_and_a_secret_is_read_once() {
        static LANE: Lane = Lane::new("test-secrets-slow", 1, 8);
        let (slow, open) = Slow::new(false);
        slow.kept.set("dictation.groq", "gsk_1").unwrap();
        let store: Arc<dyn SecretStore> = slow.clone();
        let secrets = Remembered::on(&LANE, store);
        let started = Instant::now();
        assert_eq!(secrets.get("dictation.groq", Some(Duration::from_millis(50))), None);
        assert_eq!(
            secrets.write("dictation.openai", Some("sk-2"), Duration::from_millis(50)),
            None
        );
        assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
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

    /// A keychain that refused, as when the user denied access, is not asked again this session.
    #[test]
    fn a_refused_read_is_kept() {
        static LANE: Lane = Lane::new("test-secrets-refused", 1, 8);
        let (slow, _open) = Slow::new(true);
        let store: Arc<dyn SecretStore> = slow.clone();
        let secrets = Remembered::on(&LANE, store);
        for _ in 0..3 {
            assert_eq!(
                secrets.get("ssh:me@host", Some(Duration::from_secs(5))),
                Some(Err(SecretError("SecItemCopyMatching", -128)))
            );
        }
        assert_eq!(slow.asked.load(Ordering::SeqCst), 1);
    }
}
