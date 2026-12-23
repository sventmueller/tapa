//! Files sealed on disk with AES-256-CTR and HMAC-SHA-256 under a keychain key (E17, E19), such as the restored state and the editor's recovery copies.

use std::ffi::c_void;
use std::ptr;

pub mod former;
mod item;
mod keychain;
mod once;
pub mod secrets;
mod session;

pub use session::lane as keychain_lane;
pub use session::{key, key_within, on_keychain_lane, on_keychain_lane_within, when_key};

/// Magic and layout version of files sealed with one key for every purpose.
const MAGIC_SHARED: &[u8; 4] = b"TRS1";
/// Magic and layout version of files sealed with keys of their purpose.
const MAGIC: &[u8; 4] = b"TRS2";
const IV_LEN: usize = 16;
const TAG_LEN: usize = 32;
/// The length of a key in bytes.
pub const KEY_LEN: usize = 32;

const K_CC_ENCRYPT: u32 = 0;
const K_CC_MODE_CTR: u32 = 4;
const K_CC_ALGORITHM_AES: u32 = 0;
const CC_NO_PADDING: u32 = 0;
const K_CC_MODE_OPTION_CTR_BE: u32 = 2;
const K_CC_HMAC_ALG_SHA256: u32 = 2;
const K_CC_SUCCESS: i32 = 0;

// The library is part of libSystem, which every program links.
unsafe extern "C" {
    fn CCCryptorCreateWithMode(
        op: u32,
        mode: u32,
        alg: u32,
        padding: u32,
        iv: *const c_void,
        key: *const c_void,
        key_length: usize,
        tweak: *const c_void,
        tweak_length: usize,
        num_rounds: i32,
        options: u32,
        cryptor: *mut *mut c_void,
    ) -> i32;
    fn CCCryptorUpdate(
        cryptor: *mut c_void,
        data_in: *const c_void,
        data_in_length: usize,
        data_out: *mut c_void,
        data_out_available: usize,
        data_out_moved: *mut usize,
    ) -> i32;
    fn CCCryptorRelease(cryptor: *mut c_void) -> i32;
    fn CCHmac(
        algorithm: u32,
        key: *const c_void,
        key_length: usize,
        data: *const c_void,
        data_length: usize,
        mac_out: *mut c_void,
    );
    fn CCRandomGenerateBytes(bytes: *mut c_void, count: usize) -> i32;
}

/// What a sealed file is for; a file opens only as what it was sealed as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// The stored windows and what they show.
    Restore,
    /// The editors' copies of unsaved text.
    Recovery,
    /// The versions of the editors' files kept on saving.
    History,
}

impl Purpose {
    fn label(self) -> &'static [u8] {
        match self {
            Purpose::Restore => b"restore",
            Purpose::Recovery => b"recovery",
            Purpose::History => b"history",
        }
    }
}

/// Why a sealed file could not be opened or made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SealError {
    /// The file is not one this build sealed, was sealed for another purpose, or was changed after.
    Damaged,
    /// CommonCrypto or the keychain refused, with its status.
    System(&'static str, i32),
    /// The keychain has not answered yet, as while it asks the user.
    Waiting,
    /// The keychain's lane took no question, as when it holds as many as it takes; a later call asks again.
    LaneRefused,
    /// Asking the keychain panicked.
    Broken,
    /// The keychain holds a value of the wrong length in place of the key and refused to replace it.
    DamagedKey {
        /// How many bytes the keychain item holds.
        length: usize,
        /// The keychain call that failed.
        call: &'static str,
        /// The status it answered.
        status: i32,
    },
}

impl std::error::Error for SealError {}

impl std::fmt::Display for SealError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SealError::Damaged => write!(f, "the sealed file is damaged or sealed with another key"),
            SealError::System(what, status) => write!(f, "{what} failed with status {status}"),
            SealError::Waiting => write!(f, "the keychain has not answered yet"),
            SealError::LaneRefused => write!(f, "the keychain's lane took no question"),
            SealError::Broken => write!(f, "asking the keychain failed"),
            SealError::DamagedKey { length, call, status } => write!(
                f,
                "the keychain holds a damaged key of {length} bytes, which {call} could not replace (status {status}); \
                 what it sealed cannot be opened"
            ),
        }
    }
}

fn random(count: usize) -> Result<Vec<u8>, SealError> {
    let mut bytes = vec![0u8; count];
    // SAFETY: The buffer holds `count` writable bytes.
    let status = unsafe { CCRandomGenerateBytes(bytes.as_mut_ptr().cast(), count) };
    if status != K_CC_SUCCESS {
        return Err(SealError::System("CCRandomGenerateBytes", status));
    }
    Ok(bytes)
}

/// A new random key.
pub fn new_key() -> Result<[u8; KEY_LEN], SealError> {
    random(KEY_LEN)?.try_into().map_err(|_| SealError::Damaged)
}

fn hmac(key: &[u8], data: &[u8]) -> [u8; TAG_LEN] {
    let mut out = [0u8; TAG_LEN];
    // SAFETY: Key and data are read for their lengths; the output holds the 32 bytes of a SHA-256 tag.
    unsafe {
        CCHmac(
            K_CC_HMAC_ALG_SHA256,
            key.as_ptr().cast(),
            key.len(),
            data.as_ptr().cast(),
            data.len(),
            out.as_mut_ptr().cast(),
        );
    }
    out
}

fn derived(key: &[u8; KEY_LEN], purpose: Purpose) -> ([u8; TAG_LEN], [u8; TAG_LEN]) {
    let label = |use_: &[u8]| [b"term-seal 2 ".as_slice(), use_, b"\0", purpose.label()].concat();
    (hmac(key, &label(b"encryption")), hmac(key, &label(b"tag")))
}

/// The keys of files of the first layout.
fn derived_shared(key: &[u8; KEY_LEN]) -> ([u8; TAG_LEN], [u8; TAG_LEN]) {
    (hmac(key, b"restore encryption"), hmac(key, b"restore tag"))
}

/// `data` run through AES-256-CTR from `iv`, which encrypts and decrypts alike.
fn ctr(key: &[u8; TAG_LEN], iv: &[u8], data: &[u8]) -> Result<Vec<u8>, SealError> {
    let mut cryptor: *mut c_void = ptr::null_mut();
    // SAFETY: Key and IV are read for their lengths, no tweak is passed, and `cryptor` receives the new object.
    let status = unsafe {
        CCCryptorCreateWithMode(
            K_CC_ENCRYPT,
            K_CC_MODE_CTR,
            K_CC_ALGORITHM_AES,
            CC_NO_PADDING,
            iv.as_ptr().cast(),
            key.as_ptr().cast(),
            key.len(),
            ptr::null(),
            0,
            0,
            K_CC_MODE_OPTION_CTR_BE,
            &raw mut cryptor,
        )
    };
    if status != K_CC_SUCCESS {
        return Err(SealError::System("CCCryptorCreateWithMode", status));
    }
    let mut out = vec![0u8; data.len()];
    let mut moved = 0usize;
    // SAFETY: `cryptor` was made above; a stream mode writes as many bytes as it reads, for which `out` has room.
    let status = unsafe {
        CCCryptorUpdate(
            cryptor,
            data.as_ptr().cast(),
            data.len(),
            out.as_mut_ptr().cast(),
            out.len(),
            &raw mut moved,
        )
    };
    // SAFETY: Released once, after its last use.
    unsafe { CCCryptorRelease(cryptor) };
    if status != K_CC_SUCCESS || moved != data.len() {
        return Err(SealError::System("CCCryptorUpdate", status));
    }
    Ok(out)
}

/// `plain` encrypted with `key` for `purpose` and tagged: magic, IV, cipher text, tag.
pub fn seal(key: &[u8; KEY_LEN], purpose: Purpose, plain: &[u8]) -> Result<Vec<u8>, SealError> {
    seal_with(derived(key, purpose), MAGIC, plain)
}

fn seal_with(
    (encryption, tag_key): ([u8; TAG_LEN], [u8; TAG_LEN]),
    magic: &[u8; 4],
    plain: &[u8],
) -> Result<Vec<u8>, SealError> {
    let iv = random(IV_LEN)?;
    let mut out = Vec::with_capacity(magic.len() + IV_LEN + plain.len() + TAG_LEN);
    out.extend_from_slice(magic);
    out.extend_from_slice(&iv);
    out.extend_from_slice(&ctr(&encryption, &iv, plain)?);
    let tag = hmac(&tag_key, &out);
    out.extend_from_slice(&tag);
    Ok(out)
}

/// Opens what `seal` made after its tag checks out; a file of the first layout opens for any purpose and is sealed anew on the next write.
pub fn open(key: &[u8; KEY_LEN], purpose: Purpose, sealed: &[u8]) -> Result<Vec<u8>, SealError> {
    if sealed.starts_with(MAGIC) {
        open_with(derived(key, purpose), sealed)
    } else if sealed.starts_with(MAGIC_SHARED) {
        open_with(derived_shared(key), sealed)
    } else {
        Err(SealError::Damaged)
    }
}

fn open_with((encryption, tag_key): ([u8; TAG_LEN], [u8; TAG_LEN]), sealed: &[u8]) -> Result<Vec<u8>, SealError> {
    if sealed.len() < MAGIC.len() + IV_LEN + TAG_LEN {
        return Err(SealError::Damaged);
    }
    let (body, tag) = sealed.split_at(sealed.len() - TAG_LEN);
    let expected = hmac(&tag_key, body);
    // Compared without stopping at the first difference, so the time taken tells nothing about the tag.
    let differs = expected.iter().zip(tag).fold(0u8, |acc, (a, b)| acc | (a ^ b));
    if differs != 0 {
        return Err(SealError::Damaged);
    }
    let iv = &body[MAGIC.len()..MAGIC.len() + IV_LEN];
    ctr(&encryption, iv, &body[MAGIC.len() + IV_LEN..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_sealed_opens_with_its_key_only() {
        let key = [7u8; KEY_LEN];
        let plain = b"{\"windows\":[]} and some more text to cross a block".to_vec();
        let sealed = seal(&key, Purpose::Restore, &plain).unwrap();
        assert!(sealed.starts_with(MAGIC));
        assert!(!sealed.windows(plain.len()).any(|part| part == plain.as_slice()));
        assert_eq!(open(&key, Purpose::Restore, &sealed).unwrap(), plain);
        assert_eq!(
            open(&[8u8; KEY_LEN], Purpose::Restore, &sealed),
            Err(SealError::Damaged)
        );
    }

    #[test]
    fn a_file_sealed_for_one_purpose_does_not_open_for_another() {
        let key = [4u8; KEY_LEN];
        let restore = seal(&key, Purpose::Restore, b"windows").unwrap();
        let recovery = seal(&key, Purpose::Recovery, b"unsaved text").unwrap();
        assert_eq!(open(&key, Purpose::Recovery, &restore), Err(SealError::Damaged));
        assert_eq!(open(&key, Purpose::Restore, &recovery), Err(SealError::Damaged));
        assert_eq!(open(&key, Purpose::Recovery, &recovery).unwrap(), b"unsaved text");
    }

    /// Made by the sealing of release 1.0.22 with the key of 32 bytes 0x42.
    const SEALED_BY_1_0_22: &str = "54525331160d689cc819bf00e739741453ea7a207aefbc6d3dca61a44bed730d7fc2206740ba6d78dd6ba9a3\
                                    9ae9d5dcc4ccca863789fb8a19468f54e7b91df047ad7d42e7b30e85ff1141bc3093a1414d3bfe25";

    #[test]
    fn a_file_of_the_first_layout_still_opens_and_is_sealed_anew() {
        let key = [0x42u8; KEY_LEN];
        let old = hex(SEALED_BY_1_0_22);
        let plain = b"windows sealed by release 1.0.22";
        assert_eq!(open(&key, Purpose::Restore, &old).unwrap(), plain);
        assert_eq!(open(&key, Purpose::Recovery, &old).unwrap(), plain);
        assert_eq!(
            open(&[0x43u8; KEY_LEN], Purpose::Restore, &old),
            Err(SealError::Damaged)
        );
        let mut changed = old.clone();
        changed[MAGIC.len() + IV_LEN] ^= 1;
        assert_eq!(open(&key, Purpose::Restore, &changed), Err(SealError::Damaged));
        let mut relabelled = old;
        relabelled[..MAGIC.len()].copy_from_slice(MAGIC);
        assert_eq!(open(&key, Purpose::Restore, &relabelled), Err(SealError::Damaged));
        assert!(seal(&key, Purpose::Restore, plain).unwrap().starts_with(MAGIC));
    }

    #[test]
    fn a_changed_or_short_file_does_not_open() {
        let key = [1u8; KEY_LEN];
        let mut sealed = seal(&key, Purpose::Recovery, b"hello").unwrap();
        let middle = sealed.len() / 2;
        sealed[middle] ^= 1;
        assert_eq!(open(&key, Purpose::Recovery, &sealed), Err(SealError::Damaged));
        assert_eq!(open(&key, Purpose::Recovery, MAGIC), Err(SealError::Damaged));
        assert_eq!(open(&key, Purpose::Recovery, MAGIC_SHARED), Err(SealError::Damaged));
        assert_eq!(open(&key, Purpose::Recovery, &[0u8; 80]), Err(SealError::Damaged));
    }

    #[test]
    fn two_seals_of_the_same_text_differ() {
        let key = [3u8; KEY_LEN];
        assert_ne!(
            seal(&key, Purpose::Restore, b"same").unwrap(),
            seal(&key, Purpose::Restore, b"same").unwrap()
        );
    }

    #[test]
    fn counter_mode_matches_the_published_vector() {
        // NIST SP 800-38A, F.5.5, CTR-AES256.Encrypt, first block.
        let key: [u8; 32] = hex("603deb1015ca71be2b73aef0857d77811f352c073b6108d72d9810a30914dff4")
            .try_into()
            .unwrap();
        let iv = hex("f0f1f2f3f4f5f6f7f8f9fafbfcfdfeff");
        let plain = hex("6bc1bee22e409f96e93d7e117393172a");
        assert_eq!(ctr(&key, &iv, &plain).unwrap(), hex("601ec313775789a5b7a7f504bbf3d228"));
    }

    #[test]
    fn every_error_says_what_failed() {
        for (error, said) in [
            (SealError::Damaged, "damaged or sealed with another key"),
            (
                SealError::System("CCCryptorUpdate", -4300),
                "CCCryptorUpdate failed with status -4300",
            ),
            (SealError::Waiting, "has not answered yet"),
            (SealError::LaneRefused, "took no question"),
            (SealError::Broken, "asking the keychain failed"),
            (
                SealError::DamagedKey {
                    length: 5,
                    call: "SecItemAdd",
                    status: -61,
                },
                "a damaged key of 5 bytes, which SecItemAdd could not replace (status -61)",
            ),
        ] {
            assert!(error.to_string().contains(said), "{error}");
        }
    }

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
            .collect()
    }
}
