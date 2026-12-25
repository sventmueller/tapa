//! The settings file as the sync sees it: one entry per value, named by its dotted path such as `font.size`, with the
//! parts that stay on each Mac left out, and the way back into the file.

use serde_json::{Map, Number, Value as Json};
use term_config::{Document, DocumentError};
use toml_edit::{ArrayOfTables, DocumentMut, InlineTable, Item, Key, Table, Value};

/// Settings that stay on each Mac, with everything below them: the iPhone link, the size of new windows, which fits
/// this Mac's screen, the transparency, which its wallpaper decides, and the microphone, which is this Mac's device.
const PER_MAC: &[&[&str]] = &[
    &["version"],
    &["iphone"],
    &["window", "columns"],
    &["window", "rows"],
    &["look", "transparency"],
    &["look", "content_transparency"],
    &["dictation", "microphone"],
    &["dictation", "microphone_name"],
];

const PROFILES: &str = "profile";
/// The fields of a profile that stay on each Mac: programs and folders are paths of this Mac, and the environment
/// often holds secrets.
const PROFILE_LOCAL: &[&str] = &["command", "directory", "env"];

/// The parts of a dotted name, `None` for one that is no TOML key.
fn parts(name: &str) -> Option<Vec<String>> {
    let keys = Key::parse(name).ok()?;
    Some(keys.iter().map(|key| key.get().to_string()).collect())
}

fn name_of(path: &[String]) -> String {
    path.iter()
        .map(|part| Key::new(part.as_str()).display_repr().into_owned())
        .collect::<Vec<_>>()
        .join(".")
}

/// Whether the setting `name` follows the user to their other Macs.
pub(super) fn shared(name: &str) -> bool {
    let Some(parts) = parts(name) else { return false };
    !PER_MAC
        .iter()
        .any(|kept| parts.len() >= kept.len() && kept.iter().zip(&parts).all(|(kept, part)| kept == part))
}

/// The values of the settings file `text`, without the profiles' fields that stay on this Mac.
pub(super) fn flatten(text: &str) -> Result<Map<String, Json>, DocumentError> {
    let doc = Document::parse(text)?.text();
    let doc = doc.parse::<DocumentMut>().map_err(DocumentError::Syntax)?;
    let mut values = Map::new();
    walk(doc.as_table(), &mut Vec::new(), &mut values);
    if let Some(Json::Array(profiles)) = values.get_mut(PROFILES) {
        for profile in profiles.iter_mut().filter_map(Json::as_object_mut) {
            for field in PROFILE_LOCAL {
                profile.remove(*field);
            }
        }
    }
    Ok(values)
}

fn walk(table: &dyn toml_edit::TableLike, path: &mut Vec<String>, values: &mut Map<String, Json>) {
    for (key, item) in table.iter() {
        path.push(key.to_string());
        match item.as_table_like() {
            Some(inner) => walk(inner, path, values),
            None => {
                if let Some(value) = json_of(item) {
                    values.insert(name_of(path), value);
                }
            }
        }
        path.pop();
    }
}

fn json_of(item: &Item) -> Option<Json> {
    match item {
        Item::None => None,
        Item::Value(value) => json_of_value(value),
        Item::Table(table) => Some(Json::Object(object_of(table.iter()))),
        Item::ArrayOfTables(tables) => Some(Json::Array(
            tables
                .iter()
                .map(|table| Json::Object(object_of(table.iter())))
                .collect(),
        )),
    }
}

fn object_of<'a>(entries: impl Iterator<Item = (&'a str, &'a Item)>) -> Map<String, Json> {
    entries
        .filter_map(|(key, item)| Some((key.to_string(), json_of(item)?)))
        .collect()
}

fn json_of_value(value: &Value) -> Option<Json> {
    Some(match value {
        Value::String(text) => Json::String(text.value().clone()),
        Value::Integer(number) => Json::Number((*number.value()).into()),
        Value::Float(number) => Json::Number(Number::from_f64(*number.value())?),
        Value::Boolean(flag) => Json::Bool(*flag.value()),
        Value::Datetime(when) => Json::String(when.value().to_string()),
        Value::Array(items) => Json::Array(items.iter().filter_map(json_of_value).collect()),
        Value::InlineTable(table) => Json::Object(
            table
                .iter()
                .filter_map(|(key, value)| Some((key.to_string(), json_of_value(value)?)))
                .collect(),
        ),
    })
}

fn value_of(json: &Json) -> Option<Value> {
    Some(match json {
        Json::Null => return None,
        Json::Bool(flag) => Value::from(*flag),
        Json::Number(number) => match number.as_i64() {
            Some(whole) => Value::from(whole),
            None => Value::from(number.as_f64()?),
        },
        Json::String(text) => Value::from(text.as_str()),
        Json::Array(items) => Value::Array(items.iter().filter_map(value_of).collect()),
        Json::Object(fields) => {
            let mut table = InlineTable::new();
            for (key, value) in fields {
                if let Some(value) = value_of(value) {
                    table.insert(key, value);
                }
            }
            Value::InlineTable(table)
        }
    })
}

fn table_of(fields: &Map<String, Json>) -> Table {
    let mut table = Table::new();
    for (key, json) in fields {
        let item = match json {
            Json::Object(inner) => Item::Table(table_of(inner)),
            _ => match value_of(json) {
                Some(value) => Item::Value(value),
                None => continue,
            },
        };
        table.insert(key, item);
    }
    table
}

/// Whether `json` is written as `[[…]]` tables: a list of tables only.
fn tables(json: &Json) -> Option<ArrayOfTables> {
    let items = json.as_array().filter(|items| !items.is_empty())?;
    let mut tables = ArrayOfTables::new();
    for item in items {
        tables.push(table_of(item.as_object()?));
    }
    Some(tables)
}

/// `imported` profiles with the fields that stay on this Mac taken from its profile of the same name in `local`.
fn with_local_profiles(imported: &Json, local: Option<&Json>) -> Json {
    let mut imported = imported.clone();
    let mine: Vec<&Map<String, Json>> = local
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(Json::as_object)
        .collect();
    for profile in imported
        .as_array_mut()
        .into_iter()
        .flatten()
        .filter_map(Json::as_object_mut)
    {
        let name = profile.get("name").cloned();
        let kept = mine.iter().find(|mine| mine.get("name") == name.as_ref());
        for field in PROFILE_LOCAL {
            match kept.and_then(|kept| kept.get(*field)) {
                Some(value) => profile.insert((*field).to_string(), value.clone()),
                None => profile.remove(*field),
            };
        }
    }
    imported
}

/// The profiles as the file holds them, local fields included, for `with_local_profiles`.
fn file_profiles(doc: &Document) -> Option<Json> {
    let doc = doc.text().parse::<DocumentMut>().ok()?;
    json_of(doc.get(PROFILES)?)
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Applied {
    pub(super) changed: bool,
    /// The settings this build cannot write.
    pub(super) missed: Vec<String>,
}

/// Writes what a round decided into `doc`, leaving out a setting whose value in the file is no longer `before`, as it
/// changed here while the round ran and goes out with the next.
pub(super) fn apply(
    doc: &mut Document,
    changes: &[(String, Option<Json>)],
    before: &Map<String, Json>,
) -> Result<Applied, DocumentError> {
    let now = flatten(&doc.text())?;
    let profiles = file_profiles(doc);
    let mut applied = Applied::default();
    for (name, value) in changes {
        if now.get(name) != before.get(name) {
            continue;
        }
        let Some(path) = parts(name) else {
            applied.missed.push(name.clone());
            continue;
        };
        let path: Vec<&str> = path.iter().map(String::as_str).collect();
        match value {
            None => doc.remove_unchecked(&path),
            Some(value) if name == PROFILES => {
                let value = with_local_profiles(value, profiles.as_ref());
                match tables(&value) {
                    Some(tables) => doc.set_tables_unchecked(&path, tables),
                    None => doc.remove_unchecked(&path),
                }
            }
            Some(value) => match tables(value) {
                Some(tables) => doc.set_tables_unchecked(&path, tables),
                None => match value_of(value) {
                    Some(value) => doc.set_unchecked(&path, value),
                    None => {
                        applied.missed.push(name.clone());
                        continue;
                    }
                },
            },
        }
        applied.changed = true;
    }
    Ok(applied)
}

/// Brings `values`, written by a build whose settings file had the version `from`, up to this build's, through the
/// file's own migrations.
pub(super) fn migrate(values: &mut Map<String, Json>, from: u64) {
    let Ok(mut doc) = Document::parse("") else { return };
    let changes: Vec<(String, Option<Json>)> = values
        .iter()
        .map(|(name, value)| (name.clone(), Some(value.clone())))
        .collect();
    if apply(&mut doc, &changes, &Map::new()).is_err() {
        return;
    }
    doc.set_unchecked(&["version"], i64::try_from(from).unwrap_or(i64::MAX));
    if let Ok(mut migrated) = flatten(&doc.text()) {
        migrated.remove("version");
        *values = migrated;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use term_config::Config;

    use super::*;

    const FILE: &str = "# mine\nversion = 1\n\n[font]\nsize = 13 # small\nvariations = { wght = 450 }\n\n[window]\ncolumns = 120\n\n[iphone]\nenabled = true\n\n[keys]\n\"cmd+.\" = \"find\"\n\n[[profile]]\nname = \"Work\"\ncommand = [\"/opt/homebrew/bin/fish\"]\nfont = { size = 15.5 }\n";

    #[test]
    fn the_file_flattens_into_dotted_names() {
        let values = flatten(FILE).unwrap();
        assert_eq!(values.get("font.size"), Some(&json!(13)));
        assert_eq!(values.get("font.variations.wght"), Some(&json!(450)));
        assert_eq!(values.get("keys.\"cmd+.\""), Some(&json!("find")));
        assert_eq!(values.get("window.columns"), Some(&json!(120)));
        assert_eq!(values.get("version"), Some(&json!(1)));
        assert_eq!(
            values.get("profile"),
            Some(&json!([{ "name": "Work", "font": { "size": 15.5 } }])),
            "a profile's program stays on this Mac"
        );
    }

    #[test]
    fn what_belongs_to_this_mac_does_not_sync() {
        for name in [
            "version",
            "iphone.enabled",
            "window.columns",
            "window.rows",
            "look.transparency",
            "look.content_transparency",
            "dictation.microphone",
            "dictation.microphone_name",
            "not a key",
        ] {
            assert!(!shared(name), "{name}");
        }
        for name in [
            "font.size",
            "font.variations.wght",
            "window.sidebar",
            "dictation.mode",
            "dictation.microphones",
            "keys.\"cmd+.\"",
            "profile",
            "default_profile",
            "agent.offer.codex",
        ] {
            assert!(shared(name), "{name}");
        }
    }

    #[test]
    fn a_round_writes_into_the_file_keeping_its_comments() {
        let mut doc = Document::parse(FILE).unwrap();
        let before = flatten(FILE).unwrap();
        let changes = vec![
            ("font.size".to_string(), Some(json!(16))),
            ("font.variations.wght".to_string(), None),
            ("keys.\"cmd+.\"".to_string(), None),
            ("keys.\"cmd+]\"".to_string(), Some(json!("next_tab"))),
            ("theme.minimum_contrast".to_string(), Some(json!(4.5))),
        ];
        assert!(apply(&mut doc, &changes, &before).unwrap().changed);
        let text = doc.text();
        assert!(text.contains("# mine") && text.contains("size = 16 # small"), "{text}");
        assert!(!text.contains("variations"), "{text}");
        let after = flatten(&text).unwrap();
        assert_eq!(after.get("keys.\"cmd+]\""), Some(&json!("next_tab")));
        assert_eq!(after.get("keys.\"cmd+.\""), None);
        let (config, warnings) = Config::parse(&text);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.font.size, 16.0);
        assert_eq!(config.theme.minimum_contrast, 4.5);
        assert_eq!(config.keys.get("cmd+]").map(String::as_str), Some("next_tab"));
    }

    #[test]
    fn imported_profiles_keep_this_macs_programs_and_folders() {
        let mut doc = Document::parse(FILE).unwrap();
        let before = flatten(FILE).unwrap();
        let profiles = json!([
            { "name": "Work", "font": { "size": 17 }, "command": ["/usr/bin/other"] },
            { "name": "New", "inherits": "Work" },
        ]);
        assert!(
            apply(&mut doc, &[("profile".to_string(), Some(profiles))], &before)
                .unwrap()
                .changed
        );
        let (config, warnings) = Config::parse(&doc.text());
        assert!(warnings.is_empty(), "{warnings:?}\n{}", doc.text());
        assert_eq!(config.profiles.len(), 2);
        assert_eq!(
            config.profiles[0].command,
            Some(vec!["/opt/homebrew/bin/fish".to_string()])
        );
        assert_eq!(config.profiles[0].font.as_ref().map(|font| font.size), Some(17.0));
        assert_eq!(config.profiles[1].inherits.as_deref(), Some("Work"));
        assert_eq!(config.profiles[1].command, None);
        assert!(doc.text().contains("[[profile]]"), "{}", doc.text());
    }

    #[test]
    fn a_setting_changed_here_meanwhile_is_left_for_the_next_round() {
        let mut doc = Document::parse(FILE).unwrap();
        let mut before = flatten(FILE).unwrap();
        before.insert("font.size".into(), json!(12));
        let changes = vec![("font.size".to_string(), Some(json!(16)))];
        assert!(!apply(&mut doc, &changes, &before).unwrap().changed);
        assert_eq!(doc.text(), FILE);
    }

    #[test]
    fn flattened_values_read_back_the_same() {
        let values = flatten(FILE).unwrap();
        let mut migrated = values.clone();
        migrate(&mut migrated, 1);
        let synced = |map: &Map<String, Json>| {
            map.iter()
                .filter(|(name, _)| shared(name))
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect::<Map<String, Json>>()
        };
        assert_eq!(synced(&migrated), synced(&values));
    }

    #[test]
    fn a_change_on_one_mac_reaches_another_without_its_own_settings() {
        let round = |device: &str, own, others: &[ide_settings_sync::DeviceFile], local: &Map<String, Json>| {
            let inputs = ide_settings_sync::Inputs {
                device,
                others,
                local,
                shared: &shared,
                schema: u64::from(term_config::VERSION),
                migrate: &migrate,
                now: 1,
            };
            ide_settings_sync::round(own, &inputs)
        };
        let first = round("a", None, &[], &flatten(FILE).unwrap());
        let changed = FILE
            .replace("size = 13", "size = 16")
            .replace("columns = 120", "columns = 80");
        let a = round("a", Some(first.own), &[], &flatten(&changed).unwrap()).own;
        let other = "version = 1\n[window]\ncolumns = 200\n[iphone]\nenabled = false\n";
        let before = flatten(other).unwrap();
        let b = round("b", None, &[a], &before);
        let mut doc = Document::parse(other).unwrap();
        assert!(apply(&mut doc, &b.apply, &before).unwrap().changed);
        let (config, warnings) = Config::parse(&doc.text());
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.font.size, 16.0);
        assert_eq!(config.keys.get("cmd+.").map(String::as_str), Some("find"));
        assert_eq!(config.window.columns, 200, "the size of new windows stays");
        assert!(!config.iphone.enabled, "the iPhone link stays");
        assert_eq!(config.profiles[0].command, None, "a program of another Mac stays there");
    }
}
