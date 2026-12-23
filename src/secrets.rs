//! Where the app keeps passwords and keys.

use term_seal::secrets::SecretStore;

/// The keychain; a self-test keeps its secrets in memory, so it never asks the user.
pub(crate) fn store() -> &'static dyn SecretStore {
    #[cfg(feature = "selftest")]
    {
        static MEMORY: std::sync::OnceLock<term_seal::secrets::Memory> = std::sync::OnceLock::new();
        MEMORY.get_or_init(term_seal::secrets::Memory::default)
    }
    #[cfg(not(feature = "selftest"))]
    {
        &term_seal::secrets::Keychain
    }
}
