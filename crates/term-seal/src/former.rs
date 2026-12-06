//! Copies the keychain items of a former bundle identifier to the current one (E19); the former items stay.

use crate::item;
use crate::secrets::SecretError;

/// Copies the items of `former` the current bundle identifier lacks and returns their accounts; the keychain may ask the user once.
pub fn copy_from(former: &str) -> Result<Vec<String>, SecretError> {
    let current = item::current_service();
    if former == current {
        return Ok(Vec::new());
    }
    let wanted = missing(&item::accounts(former)?, &item::accounts(&current)?);
    let mut copied = Vec::new();
    for account in wanted {
        if let Some(data) = item::read(former, &account)? {
            item::add(&current, &account, &data)?;
            copied.push(account);
        }
    }
    Ok(copied)
}

fn missing(former: &[String], current: &[String]) -> Vec<String> {
    former
        .iter()
        .filter(|account| !current.contains(account))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::missing;

    #[test]
    fn only_accounts_the_current_service_lacks_are_copied() {
        let former = [
            "restore".to_string(),
            "dictation.openai".into(),
            "dictation.groq".into(),
        ];
        let current = ["dictation.openai".to_string()];
        assert_eq!(missing(&former, &current), ["restore", "dictation.groq"]);
        assert!(missing(&former, &former).is_empty());
        assert!(missing(&[], &current).is_empty());
    }
}
