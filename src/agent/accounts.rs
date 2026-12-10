//! The agent accounts besides the agents' own logins (E221, after Dango's E238): whether the app offers them, which
//! comes from the settings file, their list per agent and the one new sessions run with in `agent-accounts.json` of
//! the data folder, an API key in the keychain, a login's configuration folder in the data folder.

use std::path::PathBuf;

use ide_core::explain::Explained;
use ide_session::accounts::{self, Account, Chosen, Harness, Kind};
use serde_json::{Map, Value, json};
use splat_i18n::t;
use term_seal::secrets::SecretStore;

use crate::state::try_app;

const FILE: &str = "agent-accounts.json";

/// Whether the settings turn the accounts on; off, every session runs with the agent's own login.
pub(crate) fn enabled() -> bool {
    try_app().is_some_and(|app| app.config().agent.accounts)
}

/// The agent's name as the menu groups its accounts.
pub(crate) fn agent_name(harness: Harness) -> &'static str {
    match harness {
        Harness::Claude => "Claude",
        Harness::Codex => "Codex",
    }
}

/// Where the accounts of `harness` keep their configuration folders.
pub(crate) fn folder(harness: Harness) -> PathBuf {
    ide_core::paths::data_dir().join(format!("{}-accounts", harness.id()))
}

fn own_name(harness: Harness) -> &'static str {
    match harness {
        Harness::Claude => t("Eigenes Claude-Konto"),
        Harness::Codex => t("Eigenes Codex-Konto"),
    }
}

fn path() -> PathBuf {
    ide_core::paths::data_dir().join(FILE)
}

fn load() -> Map<String, Value> {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|text| match serde_json::from_str(&text) {
            Ok(Value::Object(map)) => Some(map),
            _ => None,
        })
        .unwrap_or_default()
}

fn store(map: Map<String, Value>) {
    let path = path();
    let partial = path.with_extension("json.partial");
    let text = Value::Object(map).to_string();
    let written = std::fs::write(&partial, text).and_then(|()| std::fs::rename(&partial, &path));
    if let Err(why) = written {
        ide_core::diag::report("keeping the agent accounts", why);
    }
}

fn kept(map: &Map<String, Value>, harness: Harness) -> Vec<Value> {
    map.get(harness.id())
        .and_then(|own| own.get("accounts"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn chosen_id(map: &Map<String, Value>, harness: Harness) -> String {
    map.get(harness.id())
        .and_then(|own| own.get("active"))
        .and_then(Value::as_str)
        .unwrap_or(accounts::OWN)
        .to_string()
}

fn write(harness: Harness, kept: Option<Vec<Value>>, active: Option<&str>) {
    let mut map = load();
    let entry = map.entry(harness.id()).or_insert_with(|| json!({}));
    if !entry.is_object() {
        *entry = json!({});
    }
    if let Some(object) = entry.as_object_mut() {
        if let Some(kept) = kept {
            object.insert("accounts".into(), Value::Array(kept));
        }
        if let Some(active) = active {
            object.insert("active".into(), Value::String(active.into()));
        }
    }
    store(map);
}

/// Every account of `harness`, the own one first.
pub(crate) fn all(harness: Harness) -> Vec<Account> {
    accounts::list(&kept(&load(), harness), own_name(harness), harness)
}

/// The account of `harness` new sessions run with; the own one when the chosen one is gone.
pub(crate) fn active(harness: Harness) -> Account {
    let id = chosen_id(&load(), harness);
    let mut all = all(harness);
    match all.iter().position(|account| account.id == id) {
        Some(at) => all.swap_remove(at),
        None => all.swap_remove(0),
    }
}

/// Makes `id` the account of `harness` new sessions run with.
pub(crate) fn activate(harness: Harness, id: &str) {
    write(harness, None, Some(id));
}

/// The active account of `harness` as a session that starts now needs it; none while the accounts are off.
pub(crate) fn chosen(harness: Harness) -> Option<Chosen> {
    enabled().then(|| chosen_for(&active(harness))).flatten()
}

/// `account` as a session needs it, with its key read from the keychain; none for the own account.
pub(crate) fn chosen_for(account: &Account) -> Option<Chosen> {
    if account.is_own() {
        return None;
    }
    let key = match account.kind {
        Kind::ApiKey => secrets().get(&account.key_name()).ok().flatten(),
        Kind::Login => None,
    };
    Some(Chosen {
        accounts: folder(account.harness),
        account: account.clone(),
        key,
    })
}

/// Keeps `accounts` of `harness`, the own one only once the user named it.
fn keep(harness: Harness, accounts: &[Account]) {
    let named = |a: &&Account| !a.is_own() || a.name != own_name(harness);
    let kept: Vec<Value> = accounts.iter().filter(named).map(Account::to_json).collect();
    write(harness, Some(kept), None);
}

/// Adds an account of `harness` named `name` of `kind`, with `key` in the keychain for an API key account.
pub(crate) fn add(harness: Harness, name: &str, kind: Kind, key: Option<&str>) -> Result<Account, Explained> {
    let mut all = all(harness);
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let account = Account {
        id: accounts::new_id(seed, &all),
        name: name.trim().to_string(),
        kind,
        harness,
    };
    if let Some(key) = key {
        secrets()
            .set(&account.key_name(), key.trim())
            .map_err(|why| Explained(why.to_string()))?;
    }
    all.push(account.clone());
    keep(harness, &all);
    Ok(account)
}

/// Names account `id` of `harness` `name`; the own account too.
pub(crate) fn rename(harness: Harness, id: &str, name: &str) {
    let mut all = all(harness);
    if let Some(account) = all.iter_mut().find(|account| account.id == id) {
        account.name = name.trim().to_string();
    }
    keep(harness, &all);
}

/// Forgets account `id` of `harness`: its key leaves the keychain and its configuration folder goes to the Trash.
pub(crate) fn remove(harness: Harness, id: &str) {
    let mut all = all(harness);
    let Some(at) = all.iter().position(|account| account.id == id && !account.is_own()) else {
        return;
    };
    let account = all.remove(at);
    keep(harness, &all);
    if chosen_id(&load(), harness) == id {
        activate(harness, accounts::OWN);
    }
    if account.kind == Kind::ApiKey {
        let _ = secrets().delete(&account.key_name());
    }
    if let Some(folder) = account.folder(&folder(harness)) {
        trash(&folder);
    }
}

/// The user can still take back from the Trash a login removed by mistake.
fn trash(path: &std::path::Path) {
    if !path.exists() {
        return;
    }
    let url = objc2_foundation::NSURL::fileURLWithPath(&objc2_foundation::NSString::from_str(&path.to_string_lossy()));
    if let Err(why) =
        objc2_foundation::NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&url, None)
    {
        ide_core::diag::report("moving an agent account folder to the Trash", format!("{why:?}"));
    }
}

fn secrets() -> &'static dyn SecretStore {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_keeps_each_agents_accounts_and_choice_apart() {
        let mut map = Map::new();
        map.insert(
            "codex".into(),
            json!({"accounts": [{"id": "a1", "name": "Work", "kind": "login"}], "active": "a1"}),
        );
        assert_eq!(chosen_id(&map, Harness::Codex), "a1");
        assert_eq!(chosen_id(&map, Harness::Claude), accounts::OWN);
        assert_eq!(kept(&map, Harness::Codex).len(), 1);
        assert!(kept(&map, Harness::Claude).is_empty());
    }
}
