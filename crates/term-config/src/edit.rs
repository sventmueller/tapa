//! Changing the settings file one field at a time in the user's own text, so comments, order, formatting and unknown keys stay (F159).

mod keys;
mod profiles;

pub use keys::{chords_text, parse_chords};
pub use profiles::{EditError, Origin, Part, unique_profile_name};

use std::io;
use std::path::Path;

use toml_edit::{ArrayOfTables, DocumentMut, InlineTable, Item, Table, TableLike, Value};

use crate::Warning;
use crate::key::{Key, Map};
use crate::migrate::{self, Step};

/// Why there is no document.
#[derive(Debug)]
pub enum DocumentError {
    /// The text is no valid TOML.
    Syntax(toml_edit::TomlError),
    /// The text is no table of settings.
    Table(toml::de::Error),
    /// The settings cannot be written as TOML.
    Values(toml::ser::Error),
}

impl std::fmt::Display for DocumentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DocumentError::Syntax(error) => error.fmt(f),
            DocumentError::Table(error) => error.fmt(f),
            DocumentError::Values(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for DocumentError {}

/// The settings file as text that can be changed field by field, always in the current layout.
#[derive(Debug, Clone)]
pub struct Document {
    doc: DocumentMut,
}

impl Document {
    /// The file's text brought to the current layout; an empty text is a new file of the current version.
    pub fn parse(text: &str) -> Result<Document, DocumentError> {
        Document::migrated(text, migrate::STEPS, &mut Vec::new()).map(|(doc, _)| doc)
    }

    pub(crate) fn migrated(
        text: &str,
        steps: &[Step],
        warnings: &mut Vec<Warning>,
    ) -> Result<(Document, bool), DocumentError> {
        let current = migrate::version_after(steps);
        let source = if text.trim().is_empty() {
            format!("version = {current}\n")
        } else {
            text.to_string()
        };
        let mut doc = source.parse::<DocumentMut>().map_err(DocumentError::Syntax)?;
        let ran = migrate::run(doc.as_table_mut(), steps, warnings);
        Ok((Document { doc }, ran))
    }

    /// A file holding every setting of `config`, without comments.
    pub fn of(config: &crate::Config) -> Result<Document, DocumentError> {
        let text = config.to_toml().map_err(DocumentError::Values)?;
        Document::parse(&text)
    }

    /// The text to write back.
    pub fn text(&self) -> String {
        self.doc.to_string()
    }

    /// Writes the text to `path` atomically, so a reader never sees half a file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        ide_core::atomic_write::write(path, self.text().as_bytes())
    }

    /// Sets the setting `key`, keeping the comment beside the value it replaces.
    pub fn set(&mut self, key: Key, value: impl Into<Value>) {
        self.set_path(key.path(), value.into());
    }

    /// Takes the setting `key` out of the file, so its default applies again.
    pub fn remove(&mut self, key: Key) {
        self.remove_path(key.path());
    }

    /// The value of `key`, as the file has it.
    pub fn get(&self, key: Key) -> Option<&Value> {
        get_in(self.doc.as_item(), key.path())?.as_value()
    }

    /// Sets the entry `entry` of `map`.
    pub fn set_entry(&mut self, map: Map, entry: &str, value: impl Into<Value>) {
        self.set_path(&[map.path(), &[entry]].concat(), value.into());
    }

    /// Takes the entry `entry` out of `map`.
    pub fn remove_entry(&mut self, map: Map, entry: &str) {
        self.remove_path(&[map.path(), &[entry]].concat());
    }

    /// Sets the value at a dotted path the user typed, such as `font.size`, which no key vouches for.
    pub fn set_unchecked(&mut self, path: &[&str], value: impl Into<Value>) {
        self.set_path(path, value.into());
    }

    /// Takes the value at a dotted path out of the file, which no key vouches for.
    pub fn remove_unchecked(&mut self, path: &[&str]) {
        self.remove_path(path);
    }

    /// Replaces the array of tables at a dotted path, such as `[[profile]]`, as a whole.
    pub fn set_tables_unchecked(&mut self, path: &[&str], tables: ArrayOfTables) {
        let Some((last, parents)) = path.split_last() else {
            return;
        };
        let mut table: &mut dyn TableLike = self.doc.as_table_mut();
        for part in parents {
            if table.get(part).and_then(Item::as_table_like).is_none() {
                table.insert(part, Item::Table(Table::new()));
            }
            let Some(child) = table.get_mut(part).and_then(Item::as_table_like_mut) else {
                return;
            };
            table = child;
        }
        table.insert(last, Item::ArrayOfTables(tables));
    }

    fn set_path(&mut self, path: &[&str], value: Value) {
        set_in(self.doc.as_table_mut(), false, path, value);
    }

    fn remove_path(&mut self, path: &[&str]) {
        remove_in(self.doc.as_table_mut(), path);
    }
}

/// `value` as the file writes a number: without a fraction where it has none, as people write sizes.
pub fn number(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        #[expect(clippy::cast_possible_truncation, reason = "a whole number well inside i64")]
        let whole = value as i64;
        Value::from(whole)
    } else {
        Value::from(value)
    }
}

/// A list of strings as the file writes one.
pub fn strings<'a>(items: impl IntoIterator<Item = &'a str>) -> Value {
    Value::Array(items.into_iter().collect())
}

fn get_in<'a>(item: &'a Item, path: &[&str]) -> Option<&'a Item> {
    match path.split_first() {
        None => Some(item),
        Some((first, rest)) => get_in(item.as_table_like()?.get(first)?, rest),
    }
}

/// Tables made inside an inline table are inline too.
fn set_in(table: &mut dyn TableLike, inline: bool, path: &[&str], mut value: Value) {
    let Some((first, rest)) = path.split_first() else {
        return;
    };
    if rest.is_empty() {
        if let Some(Item::Value(old)) = table.get(first) {
            *value.decor_mut() = old.decor().clone();
        }
        table.insert(first, Item::Value(value));
        return;
    }
    if table.get(first).and_then(Item::as_table_like).is_none() {
        let fresh = if inline {
            Item::Value(Value::InlineTable(InlineTable::new()))
        } else {
            Item::Table(Table::new())
        };
        table.insert(first, fresh);
    }
    if let Some(child) = table.get_mut(first) {
        let inline = child.is_inline_table();
        if let Some(child) = child.as_table_like_mut() {
            set_in(child, inline, rest, value);
        }
    }
}

/// Also removes a table it leaves empty.
fn remove_in(table: &mut dyn TableLike, path: &[&str]) {
    match path {
        [] => {}
        [last] => {
            table.remove(last);
        }
        [first, rest @ ..] => {
            let Some(child) = table.get_mut(first).and_then(Item::as_table_like_mut) else {
                return;
            };
            remove_in(child, rest);
            if child.is_empty() {
                table.remove(first);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Config, key};

    const FILE: &str = "# my settings\nversion = 1\nfancy = \"kept\"\n\n[font]\n# the face I like\nfamily = \"Iosevka\"\nsize = 13 # small\n\n[later]\nunknown = true\n";

    #[test]
    fn a_change_keeps_comments_unknown_keys_and_order() {
        let mut doc = Document::parse(FILE).unwrap();
        doc.set(key::FONT_SIZE, number(15.0));
        let text = doc.text();
        assert_eq!(text, FILE.replace("size = 13 # small", "size = 15 # small"));
        let (config, _) = Config::parse(&text);
        assert_eq!(config.font.size, 15.0);
        assert_eq!(config.font.family, "Iosevka");
    }

    #[test]
    fn a_missing_section_is_added_and_an_emptied_one_goes() {
        let mut doc = Document::parse(FILE).unwrap();
        doc.set(key::CURSOR_STYLE, "bar");
        doc.set(key::WINDOW_INHERIT_DIRECTORY_TAB, false);
        let (config, warnings) = Config::parse(&doc.text());
        assert_eq!(config.cursor.style, crate::CursorStyle::Bar);
        assert!(!config.window.inherit_directory.tab);
        assert_eq!(warnings.len(), 2, "the two unknown keys: {warnings:?}");
        doc.remove(key::CURSOR_STYLE);
        assert!(!doc.text().contains("[cursor]"), "{}", doc.text());
        assert!(doc.text().contains("# the face I like"));
    }

    #[test]
    fn inside_an_inline_table_new_tables_are_inline() {
        let mut doc = Document::parse("window = { sidebar = false }\n").unwrap();
        doc.set(key::WINDOW_INHERIT_DIRECTORY_SPLIT, false);
        assert_eq!(
            doc.get(key::WINDOW_INHERIT_DIRECTORY_SPLIT).and_then(Value::as_bool),
            Some(false)
        );
        let (config, warnings) = Config::parse(&doc.text());
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(!config.window.sidebar);
        assert!(!config.window.inherit_directory.split);
    }

    #[test]
    fn an_empty_file_becomes_one_of_the_current_version() {
        let mut doc = Document::parse("").unwrap();
        doc.set(key::FONT_FEATURES, strings(["ss01", "-calt"]));
        let (config, warnings) = Config::parse(&doc.text());
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.font.features, ["ss01", "-calt"]);
        assert!(doc.text().starts_with("version = 1"));
    }

    #[test]
    fn whole_numbers_are_written_without_a_fraction() {
        assert_eq!(number(14.0).to_string(), "14");
        assert_eq!(number(1.25).to_string(), "1.25");
    }

    #[test]
    fn a_broken_file_is_not_taken() {
        assert!(Document::parse("font = [").is_err());
    }

    #[test]
    fn tables_replace_what_stood_at_a_path_whose_parents_are_made() {
        let mut doc = Document::parse("version = 1\nouter = 3\n").unwrap();
        let mut entry = Table::new();
        entry.insert("name", toml_edit::value("one"));
        let mut tables = ArrayOfTables::new();
        tables.push(entry);
        doc.set_tables_unchecked(&[], tables.clone());
        assert_eq!(doc.text(), "version = 1\nouter = 3\n");
        doc.set_tables_unchecked(&["outer", "inner"], tables);
        let read: toml::Table = doc.text().parse().unwrap();
        assert_eq!(read["outer"]["inner"][0]["name"].as_str(), Some("one"));
    }

    #[test]
    fn the_reason_a_file_is_not_taken_names_the_line() {
        let error = Document::parse("version = 1\nfont = [\n").unwrap_err();
        assert!(matches!(error, DocumentError::Syntax(_)));
        assert!(error.to_string().contains("line "), "{error}");
    }
}
