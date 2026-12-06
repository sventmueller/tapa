//! Generic passwords in the login keychain, by service and account.

use objc2_core_foundation::{CFArray, CFBoolean, CFData, CFDictionary, CFRetained, CFString, CFType};
use objc2_security::{
    SecItemAdd, SecItemCopyMatching, SecItemDelete, SecItemUpdate, errSecItemNotFound, errSecSuccess,
    kSecAttrAccessible, kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly, kSecAttrAccount, kSecAttrService, kSecClass,
    kSecClassGenericPassword, kSecMatchLimit, kSecMatchLimitAll, kSecReturnAttributes, kSecReturnData, kSecValueData,
};

/// A keychain call that failed, and the status it answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Refusal {
    pub(crate) call: &'static str,
    pub(crate) status: i32,
}

fn refused(call: &'static str, status: i32) -> Result<(), Refusal> {
    if status == errSecSuccess {
        return Ok(());
    }
    Err(Refusal { call, status })
}

/// The app's own service, its bundle identifier (E19).
pub(crate) fn current_service() -> String {
    ide_core::identity().bundle_id.clone()
}

fn query(
    service: &str,
    account: Option<&str>,
    more: &[(&CFType, &CFType)],
) -> CFRetained<CFDictionary<CFType, CFType>> {
    let service = CFString::from_str(service);
    let account = account.map(CFString::from_str);
    // SAFETY: The constants are the Security framework's, valid for the life of the process.
    let (mut keys, mut values): (Vec<&CFType>, Vec<&CFType>) = unsafe {
        (
            vec![kSecClass, kSecAttrService],
            vec![kSecClassGenericPassword, &service],
        )
    };
    if let Some(account) = &account {
        // SAFETY: The Security framework's constant, valid for the life of the process.
        keys.push(unsafe { kSecAttrAccount });
        values.push(account);
    }
    for (key, value) in more {
        keys.push(key);
        values.push(value);
    }
    CFDictionary::<CFType, CFType>::from_slices(&keys, &values)
}

fn copy_matching(query: &CFDictionary<CFType, CFType>) -> Result<Option<CFRetained<CFType>>, Refusal> {
    let mut result: *const CFType = std::ptr::null();
    // SAFETY: The query holds CF keys and values as SecItem expects; `result` receives a retained CF object.
    let status = unsafe { SecItemCopyMatching(query.as_opaque(), &raw mut result) };
    if status == errSecItemNotFound {
        return Ok(None);
    }
    refused("SecItemCopyMatching", status)?;
    let Some(result) = std::ptr::NonNull::new(result.cast_mut()) else {
        return Err(Refusal {
            call: "SecItemCopyMatching (no result)",
            status,
        });
    };
    // SAFETY: A successful match that returns something hands over one retained object.
    Ok(Some(unsafe { CFRetained::from_raw(result) }))
}

/// Reading may make the keychain ask the user.
pub(crate) fn read(service: &str, account: &str) -> Result<Option<Vec<u8>>, Refusal> {
    let yes: &CFType = CFBoolean::new(true);
    // SAFETY: The Security framework's constant, valid for the life of the process.
    let query = query(service, Some(account), &[(unsafe { kSecReturnData }, yes)]);
    let found = copy_matching(&query)?;
    Ok(found.map(|data| data.downcast_ref::<CFData>().map(CFData::to_vec).unwrap_or_default()))
}

/// Listing reads no secret, so the keychain does not ask.
pub(crate) fn accounts(service: &str) -> Result<Vec<String>, Refusal> {
    let yes: &CFType = CFBoolean::new(true);
    // SAFETY: The constants are the Security framework's, valid for the life of the process.
    let query = unsafe {
        query(
            service,
            None,
            &[(kSecReturnAttributes, yes), (kSecMatchLimit, kSecMatchLimitAll)],
        )
    };
    let Some(found) = copy_matching(&query)? else {
        return Ok(Vec::new());
    };
    let Some(items) = found.downcast_ref::<CFArray>() else {
        return Ok(Vec::new());
    };
    // SAFETY: The array SecItem returns holds CF objects, one attribute dictionary per item.
    let items: &CFArray<CFType> = unsafe { &*std::ptr::from_ref(items).cast() };
    // SAFETY: The Security framework's constant, valid for the life of the process.
    let account_key: &CFType = unsafe { kSecAttrAccount };
    Ok(items
        .iter()
        .filter_map(|item| {
            let item = item.downcast_ref::<CFDictionary>()?;
            // SAFETY: An attribute dictionary has CF keys and CF values.
            let item: &CFDictionary<CFType, CFType> = unsafe { &*std::ptr::from_ref(item).cast() };
            item.get(account_key)?
                .downcast_ref::<CFString>()
                .map(ToString::to_string)
        })
        .collect())
}

/// The keychain refuses an item that exists already.
pub(crate) fn add(service: &str, account: &str, data: &[u8]) -> Result<(), Refusal> {
    let data = CFData::from_bytes(data);
    // macOS honours kSecAttrAccessible only in the data-protection keychain, not in the login keychain (SecItem.h).
    // SAFETY: The constants are the Security framework's, valid for the life of the process.
    let attributes = unsafe {
        query(
            service,
            Some(account),
            &[
                (kSecValueData, &data),
                (kSecAttrAccessible, kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly),
            ],
        )
    };
    // SAFETY: The attributes hold CF keys and values as SecItem expects; no result is asked for.
    refused("SecItemAdd", unsafe {
        SecItemAdd(attributes.as_opaque(), std::ptr::null_mut())
    })
}

/// Has `account`'s item under `service` hold `data`; `false` when there is no such item.
pub(crate) fn update(service: &str, account: &str, data: &[u8]) -> Result<bool, Refusal> {
    let data = CFData::from_bytes(data);
    // SAFETY: The Security framework's constant, valid for the life of the process.
    let value: &CFType = unsafe { kSecValueData };
    let changes = CFDictionary::<CFType, CFType>::from_slices(&[value], &[&*data]);
    // SAFETY: Both dictionaries hold CF keys and values as SecItem expects.
    let status = unsafe { SecItemUpdate(query(service, Some(account), &[]).as_opaque(), changes.as_opaque()) };
    if status == errSecItemNotFound {
        return Ok(false);
    }
    refused("SecItemUpdate", status).map(|()| true)
}

/// A missing item is no error.
pub(crate) fn delete(service: &str, account: &str) -> Result<(), Refusal> {
    // SAFETY: The query holds CF keys and values as SecItem expects.
    let status = unsafe { SecItemDelete(query(service, Some(account), &[]).as_opaque()) };
    if status == errSecItemNotFound {
        return Ok(());
    }
    refused("SecItemDelete", status)
}
