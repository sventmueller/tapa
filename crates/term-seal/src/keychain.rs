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

    /// The status a call answers with in place of doing its work.
    #[derive(Default)]
    struct Fake {
        item: Mutex<Option<Vec<u8>>>,
        read: Option<i32>,
        add: Option<i32>,
        refuses: Option<i32>,
    }

    fn refusal(call: &'static str, status: Option<i32>) -> Result<(), Refusal> {
        status.map_or(Ok(()), |status| Err(Refusal { call, status }))
    }

    impl Items for Fake {
        fn read(&self) -> Result<Option<Vec<u8>>, Refusal> {
            refusal("SecItemCopyMatching", self.read)?;
            Ok(self.item.lock_ignoring_poison().clone())
        }

        fn add(&self, key: &[u8; KEY_LEN]) -> Result<(), Refusal> {
            refusal("SecItemAdd", self.add)?;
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
            refusal("SecItemDelete", self.refuses)?;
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
            ..Fake::default()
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
            ..Fake::default()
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
    #[test]
    fn a_keychain_that_will_not_be_read_keeps_the_key_it_holds() {
        let fake = Fake {
            item: Mutex::new(Some(vec![7; KEY_LEN])),
            read: Some(-128),
            ..Fake::default()
        };
        assert_eq!(
            fetch_from(&fake),
            Err(SealError::System("SecItemCopyMatching", -128)),
            "a refusal is not a missing key, which a new one would replace"
        );
        assert_eq!(fake.item.lock_ignoring_poison().as_deref(), Some(&[7; KEY_LEN][..]));
    }

    #[test]
    fn a_key_that_could_not_be_stored_is_not_handed_out() {
        let fake = Fake {
            add: Some(-61),
            ..Fake::default()
        };
        assert_eq!(fetch_from(&fake), Err(SealError::System("SecItemAdd", -61)));
        assert_eq!(*fake.item.lock_ignoring_poison(), None);
    }

    #[test]
    fn a_damaged_key_whose_replacement_the_keychain_refuses_says_so() {
        let fake = Fake {
            item: Mutex::new(Some(vec![1; 5])),
            add: Some(-61),
            ..Fake::default()
        };
        assert_eq!(
            fetch_from(&fake),
            Err(SealError::DamagedKey {
                length: 5,
                call: "SecItemAdd",
                status: -61
            })
        );
    }
}
