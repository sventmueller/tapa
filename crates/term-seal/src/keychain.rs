//! The sealed files' key, a generic password in the login keychain under the bundle identifier (E19), made on first use.
//! The login keychain moves with the user's account, as to a new Mac.

use crate::item::{self, Refusal};
use crate::{KEY_LEN, SealError, new_key};

/// Named after its first user, the restored state.
const ACCOUNT: &str = "restore";

impl From<Refusal> for SealError {
    fn from(refusal: Refusal) -> SealError {
        SealError::System(refusal.call, refusal.status)
    }
}

trait Items {
    fn read(&self) -> Result<Option<Vec<u8>>, Refusal>;
    fn add(&self, key: &[u8; KEY_LEN]) -> Result<(), Refusal>;
    fn delete(&self) -> Result<(), Refusal>;
}

struct Login(String);

impl Items for Login {
    fn read(&self) -> Result<Option<Vec<u8>>, Refusal> {
        item::read(&self.0, ACCOUNT)
    }

    fn add(&self, key: &[u8; KEY_LEN]) -> Result<(), Refusal> {
        item::add(&self.0, ACCOUNT, key)
    }

    fn delete(&self) -> Result<(), Refusal> {
        item::delete(&self.0, ACCOUNT)
    }
}

/// Made and stored when there is none yet; the keychain may ask the user.
pub(crate) fn fetch() -> Result<[u8; KEY_LEN], SealError> {
    fetch_from(&Login(item::current_service()))
}

fn fetch_from(items: &impl Items) -> Result<[u8; KEY_LEN], SealError> {
    let Some(stored) = items.read()? else {
        let key = new_key()?;
        items.add(&key)?;
        return Ok(key);
    };
    match <[u8; KEY_LEN]>::try_from(stored.as_slice()) {
        Ok(key) => Ok(key),
        Err(_) => replace(items, stored.len()),
    }
}

/// Removed and added anew rather than updated, so the item gets exactly the attributes a first start gives it.
fn replace(items: &impl Items, length: usize) -> Result<[u8; KEY_LEN], SealError> {
    let key = new_key()?;
    items
        .delete()
        .and_then(|()| items.add(&key))
        .map_err(|refusal| SealError::DamagedKey {
            length,
            call: refusal.call,
            status: refusal.status,
        })?;
    ide_core::diag::report(
        "the key of the sealed files",
        format!(
            "the keychain held {length} bytes in place of a key of {KEY_LEN}; it was replaced by a new key, and what \
             the damaged one sealed cannot be opened"
        ),
    );
    Ok(key)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use ide_core::LockIgnoringPoison;

    use super::*;

    /// `refuses` makes `delete` fail with that status.
    #[derive(Default)]
    struct Fake {
        item: Mutex<Option<Vec<u8>>>,
        refuses: Option<i32>,
    }

    impl Items for Fake {
        fn read(&self) -> Result<Option<Vec<u8>>, Refusal> {
            Ok(self.item.lock_ignoring_poison().clone())
        }

        fn add(&self, key: &[u8; KEY_LEN]) -> Result<(), Refusal> {
            let mut item = self.item.lock_ignoring_poison();
            if item.is_some() {
                return Err(Refusal {
                    call: "SecItemAdd",
                    status: objc2_security::errSecDuplicateItem,
                });
            }
            *item = Some(key.to_vec());
            Ok(())
        }

        fn delete(&self) -> Result<(), Refusal> {
            if let Some(status) = self.refuses {
                return Err(Refusal {
                    call: "SecItemDelete",
                    status,
                });
            }
            *self.item.lock_ignoring_poison() = None;
            Ok(())
        }
    }

    #[test]
    fn a_key_is_made_once_and_then_read() {
        let fake = Fake::default();
        let made = fetch_from(&fake).unwrap();
        assert_eq!(fetch_from(&fake).unwrap(), made);
    }

    /// A stored item of the wrong length is no missing one, which would add a second item the keychain refuses.
    #[test]
    fn a_damaged_key_is_replaced_by_a_new_one_that_stays() {
        let fake = Fake {
            item: Mutex::new(Some(vec![1; 5])),
            refuses: None,
        };
        let new = fetch_from(&fake).unwrap();
        assert_eq!(fake.item.lock_ignoring_poison().as_deref(), Some(new.as_slice()));
        assert_eq!(fetch_from(&fake).unwrap(), new);
    }

    #[test]
    fn a_damaged_key_the_keychain_keeps_is_its_own_error() {
        let fake = Fake {
            item: Mutex::new(Some(Vec::new())),
            refuses: Some(-25308),
        };
        assert_eq!(
            fetch_from(&fake),
            Err(SealError::DamagedKey {
                length: 0,
                call: "SecItemDelete",
                status: -25308
            })
        );
        assert_eq!(fake.item.lock_ignoring_poison().as_deref(), Some(&[][..]));
    }
}
