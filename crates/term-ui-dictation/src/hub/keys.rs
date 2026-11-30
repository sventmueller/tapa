//! The API keys of dictation, in the app's own keychain items (R4): Lowspeak's items are read only when the user
//! agreed to take a key over, since every read of another app's item makes macOS ask and "Always Allow" would change
//! that item. The app's own items are read once per session and written on the keychain's lane, which the main thread
//! waits for only briefly, as the keychain may ask the user first.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use lowspeak::config::api_keys::KeyStore;
use lowspeak::models::ApiProvider;
use term_seal::secrets::{Remembered, SecretStore};

/// How long the main thread waits for the keychain; a key read later is there for the next ask, and a dictation
/// started meanwhile reads it off the main thread.
const MAIN_WAIT: Duration = Duration::from_millis(500);

/// The providers dictation may need a key of.
pub const PROVIDERS: [ApiProvider; 2] = [ApiProvider::OpenAi, ApiProvider::Groq];

/// The keychain account of `provider`'s key, under the app's own service.
pub(super) fn account(provider: ApiProvider) -> &'static str {
    match provider {
        ApiProvider::OpenAi => "dictation.openai",
        ApiProvider::Groq => "dictation.groq",
    }
}

/// The app's dictation keys, read from the store once and then kept in memory.
pub(super) struct Keys {
    secrets: Remembered,
}

impl Keys {
    pub(super) fn new(store: Arc<dyn SecretStore>) -> Keys {
        Keys {
            secrets: Remembered::new(store),
        }
    }

    /// The key, waiting at most `MAIN_WAIT` for the keychain on the main thread and as long as it takes elsewhere.
    pub(super) fn get(&self, provider: ApiProvider) -> Option<String> {
        let limit = objc2::MainThreadMarker::new().map(|_| MAIN_WAIT);
        self.read(provider, limit)
    }

    fn read(&self, provider: ApiProvider, limit: Option<Duration>) -> Option<String> {
        match self.secrets.get(account(provider), limit) {
            Some(Ok(key)) => key.filter(|k| !k.is_empty()),
            Some(Err(_)) | None => None,
        }
    }

    pub(super) fn has(&self, provider: ApiProvider) -> bool {
        self.get(provider).is_some()
    }

    /// Whether the keychain has not answered for the key yet.
    pub(super) fn pending(&self, provider: ApiProvider) -> bool {
        self.secrets.get(account(provider), Some(Duration::ZERO)).is_none()
    }

    /// Runs `then` once the keychain answered for the key, on whichever thread heard the answer.
    pub(super) fn when_known(&self, provider: ApiProvider, then: impl FnOnce() + Send + 'static) {
        self.secrets.when(account(provider), then);
    }

    /// Keeps `key` for the provider its prefix names; the provider, or why not.
    pub(super) fn save(&self, key: &str) -> Result<ApiProvider, KeyError> {
        let key = key.trim();
        let provider = ApiProvider::from_api_key(key).ok_or(KeyError::UnknownFormat)?;
        match self.secrets.write(account(provider), Some(key), MAIN_WAIT) {
            Some(Err(error)) => Err(KeyError::Keychain(error)),
            Some(Ok(())) | None => Ok(provider),
        }
    }

    pub(super) fn remove(&self, provider: ApiProvider) -> Result<(), KeyError> {
        match self.secrets.write(account(provider), None, MAIN_WAIT) {
            Some(Err(error)) => Err(KeyError::Keychain(error)),
            Some(Ok(())) | None => Ok(()),
        }
    }
}

/// Why a key was not kept, read or removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyError {
    /// Its prefix names no provider.
    UnknownFormat,
    /// The keychain refused.
    Keychain(term_seal::secrets::SecretError),
    /// Lowspeak keeps no key for the provider any more.
    NotInLowspeak,
    /// Lowspeak's item could not be read.
    Lowspeak(super::engine::EngineError),
    /// The dictation is busy with something else.
    Busy,
}

impl std::fmt::Display for KeyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeyError::UnknownFormat => f.write_str("unknown key format"),
            KeyError::Keychain(error) => write!(f, "{error}"),
            KeyError::NotInLowspeak => f.write_str("Lowspeak has no key any more"),
            KeyError::Lowspeak(error) => write!(f, "{error}"),
            KeyError::Busy => f.write_str("busy"),
        }
    }
}

impl term_base::explain::Explain for KeyError {
    fn explain(&self) -> String {
        match self {
            KeyError::UnknownFormat => {
                splat_i18n::t("Das ist kein Schlüssel von OpenAI (sk-…) oder Groq (gsk_…).").to_string()
            }
            KeyError::Keychain(error) => splat_i18n::tf("Der Schlüsselbund lehnt ab: {}", &[&error.to_string()]),
            KeyError::NotInLowspeak => splat_i18n::t("Lowspeak hat keinen Schlüssel mehr.").to_string(),
            KeyError::Lowspeak(error) => error.explain(),
            KeyError::Busy => splat_i18n::t("Das Diktat ist gerade beschäftigt.").to_string(),
        }
    }
}

/// The keys as lowspeak's pipeline asks for them.
pub(super) struct Shared(pub Arc<Keys>);

impl KeyStore for Shared {
    fn load(&self, provider: ApiProvider) -> Option<String> {
        self.0.get(provider)
    }
}

/// What the app asks before a dictation that needs a key it lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Question {
    /// Lowspeak keeps a key for the provider: take it over?
    TakeOver(ApiProvider),
    /// Enter a key for the provider.
    Enter(ApiProvider),
}

/// The question for a dictation whose missing key is `missing`, once per provider and run; `lowspeak_has` tells
/// whether Lowspeak keeps a key, asked without reading it.
pub(super) fn question(
    missing: Option<ApiProvider>,
    asked: &mut HashSet<ApiProvider>,
    lowspeak_has: impl Fn(ApiProvider) -> bool,
) -> Option<Question> {
    let provider = missing?;
    if !asked.insert(provider) {
        return None;
    }
    Some(if lowspeak_has(provider) {
        Question::TakeOver(provider)
    } else {
        Question::Enter(provider)
    })
}

/// What became of taking Lowspeak's key over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TakeOver {
    Done(ApiProvider),
    /// Lowspeak's item was gone, or macOS did not hand it out; the user may enter a key instead.
    Unread(KeyError),
}

/// Reads Lowspeak's key for `provider` once, through `read`, and keeps it as the app's own.
pub(super) fn take_over(
    keys: &Keys,
    provider: ApiProvider,
    read: impl FnOnce(ApiProvider) -> Result<Option<String>, super::engine::EngineError>,
) -> TakeOver {
    match read(provider) {
        Ok(Some(key)) => match keys.save(&key) {
            Ok(saved) => TakeOver::Done(saved),
            Err(error) => TakeOver::Unread(error),
        },
        Ok(None) => TakeOver::Unread(KeyError::NotInLowspeak),
        Err(error) => TakeOver::Unread(KeyError::Lowspeak(error)),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::Mutex;

    use term_base::LockIgnoringPoison;
    use term_seal::secrets::Memory;

    use super::*;

    fn keys() -> Keys {
        Keys::new(Arc::new(Memory::default()))
    }

    #[test]
    fn each_provider_is_asked_once_and_lowspeak_is_offered_only_where_it_has_a_key() {
        let mut asked = HashSet::new();
        let has = |provider| provider == ApiProvider::Groq;
        assert_eq!(question(None, &mut asked, has), None, "nothing is missing");
        assert_eq!(
            question(Some(ApiProvider::OpenAi), &mut asked, has),
            Some(Question::Enter(ApiProvider::OpenAi))
        );
        assert_eq!(question(Some(ApiProvider::OpenAi), &mut asked, has), None, "once a run");
        assert_eq!(
            question(Some(ApiProvider::Groq), &mut asked, has),
            Some(Question::TakeOver(ApiProvider::Groq))
        );
    }

    #[test]
    fn a_key_taken_over_is_read_once_and_kept_as_the_apps_own() {
        let keys = keys();
        let reads = Cell::new(0);
        let read = |_| {
            reads.set(reads.get() + 1);
            Ok(Some("gsk_from_lowspeak".to_string()))
        };
        assert_eq!(
            take_over(&keys, ApiProvider::Groq, read),
            TakeOver::Done(ApiProvider::Groq)
        );
        assert_eq!(reads.get(), 1);
        assert_eq!(keys.get(ApiProvider::Groq).as_deref(), Some("gsk_from_lowspeak"));
        assert_eq!(
            keys.secrets.store().get(account(ApiProvider::Groq)),
            Ok(Some("gsk_from_lowspeak".to_string()))
        );
    }

    #[test]
    fn a_refused_or_missing_key_leaves_the_store_alone() {
        let keys = keys();
        let refused = take_over(&keys, ApiProvider::OpenAi, |_| {
            Err(super::super::engine::EngineError::Lowspeak("user denied".to_string()))
        });
        assert!(matches!(refused, TakeOver::Unread(reason) if reason.to_string().contains("denied")));
        assert!(matches!(
            take_over(&keys, ApiProvider::OpenAi, |_| Ok(None)),
            TakeOver::Unread(_)
        ));
        assert!(!keys.has(ApiProvider::OpenAi));
    }

    /// A keychain that asks the user first, as for a build signed anew, holds the main thread no longer than
    /// `MAIN_WAIT` and is asked once; a refusal is kept for the session too.
    #[test]
    fn a_key_the_keychain_holds_back_is_waited_for_only_so_long_and_asked_for_once() {
        struct Asking(std::sync::atomic::AtomicUsize, Mutex<std::sync::mpsc::Receiver<()>>);
        impl SecretStore for Asking {
            fn get(&self, _: &str) -> Result<Option<String>, term_seal::secrets::SecretError> {
                self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let _ = self.1.lock_ignoring_poison().recv();
                Err(term_seal::secrets::SecretError("SecItemCopyMatching", -128))
            }
            fn set(&self, _: &str, _: &str) -> Result<(), term_seal::secrets::SecretError> {
                Ok(())
            }
            fn delete(&self, _: &str) -> Result<(), term_seal::secrets::SecretError> {
                Ok(())
            }
        }
        let (open, opened) = std::sync::mpsc::channel();
        let store = Arc::new(Asking(std::sync::atomic::AtomicUsize::new(0), Mutex::new(opened)));
        static LANE: term_base::lane::Lane = term_base::lane::Lane::new("test-dictation-keychain", 1, 4);
        let keys = Keys {
            secrets: Remembered::on(&LANE, store.clone()),
        };
        let user = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let _ = open.send(());
        });
        let started = std::time::Instant::now();
        assert_eq!(keys.read(ApiProvider::OpenAi, Some(MAIN_WAIT)), None);
        assert!(started.elapsed() < MAIN_WAIT * 4, "{:?}", started.elapsed());
        assert!(keys.pending(ApiProvider::OpenAi));
        user.join().unwrap();
        assert_eq!(keys.read(ApiProvider::OpenAi, None), None);
        assert!(!keys.pending(ApiProvider::OpenAi) && !keys.has(ApiProvider::OpenAi));
        assert_eq!(
            store.0.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "the refusal stays"
        );
    }

    /// The settings learn when the keychain answers for a key they show as loading, to show it then.
    #[test]
    fn whoever_waits_for_a_key_hears_once_the_keychain_answered() {
        struct Asking(Mutex<std::sync::mpsc::Receiver<()>>);
        impl SecretStore for Asking {
            fn get(&self, _: &str) -> Result<Option<String>, term_seal::secrets::SecretError> {
                let _ = self.0.lock_ignoring_poison().recv();
                Ok(Some("gsk_late".to_string()))
            }
            fn set(&self, _: &str, _: &str) -> Result<(), term_seal::secrets::SecretError> {
                Ok(())
            }
            fn delete(&self, _: &str) -> Result<(), term_seal::secrets::SecretError> {
                Ok(())
            }
        }
        static LANE: term_base::lane::Lane = term_base::lane::Lane::new("test-dictation-known", 1, 4);
        let (open, opened) = std::sync::mpsc::channel();
        let keys = Keys {
            secrets: Remembered::on(&LANE, Arc::new(Asking(Mutex::new(opened)))),
        };
        assert!(keys.pending(ApiProvider::Groq));
        let (told, heard) = std::sync::mpsc::channel();
        keys.when_known(ApiProvider::Groq, move || told.send(()).unwrap());
        assert!(
            heard.recv_timeout(std::time::Duration::from_millis(100)).is_err(),
            "not before the answer"
        );
        open.send(()).unwrap();
        heard.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert!(!keys.pending(ApiProvider::Groq));
        assert_eq!(
            keys.read(ApiProvider::Groq, Some(std::time::Duration::ZERO)).as_deref(),
            Some("gsk_late")
        );
    }

    #[test]
    fn keys_are_filed_by_their_prefix_and_removed_per_provider() {
        let keys = keys();
        assert_eq!(keys.save("  sk-test \n"), Ok(ApiProvider::OpenAi));
        assert_eq!(keys.get(ApiProvider::OpenAi).as_deref(), Some("sk-test"));
        assert!(keys.save("not a key").is_err());
        keys.remove(ApiProvider::OpenAi).unwrap();
        assert!(!keys.has(ApiProvider::OpenAi));
        assert_eq!(Shared(Arc::new(keys)).load(ApiProvider::Groq), None);
    }
}
