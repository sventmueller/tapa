//! The terminal's settings (E14): one versioned TOML file, migrated on read, written by the settings window and reloaded while the app runs (F159, F160).
//!
//! ```
//! let (config, warnings) = term_config::Config::parse("version = 1\n[font]\nsize = 15\n");
//! assert!(warnings.is_empty());
//! assert_eq!(config.font.size, 15.0);
//! assert_eq!(config.font.family, term_config::Font::default().family);
//! ```

mod agent;
mod browser;
mod check;
mod dictation;
mod edit;
mod editor;
pub mod key;
pub use key::Key;
mod iphone;
mod keys;
mod migrate;
#[cfg(test)]
mod profile_tests;
mod quick;
mod restore;
mod schema;
mod watch;

pub use agent::{Agent, Claude, ClaudeMode, Codex, CodexApproval, OpenCode};
pub use browser::{Browser, SearchEngine};
pub use dictation::Dictation;
pub use edit::{
    Document, DocumentError, EditError, Origin, Part, chords_text, number, parse_chords, strings, unique_profile_name,
};
pub use editor::{Editor, Files};
pub use ide_terminal_config::{
    Chord, Cursor, CursorStyle, Font, Input, KeyError, OptionAsMeta, Profile, ProfileError, Terminal, ThemeChoice,
    theme,
};
pub use iphone::Iphone;
pub use keys::{Action, Binding, conflicts, default_bindings};
pub use quick::{QuickPosition, QuickTerminal};
pub use restore::{MAX_RESTORED_LINES, Restore};
pub use schema::{Appearance, Config, Inherit, VERSION, Window};
pub use watch::{Watcher, watch};

use std::io;
use std::path::{Path, PathBuf};

/// Where the settings live unless the user chose another file: `config.toml` in the data folder.
pub fn default_path() -> PathBuf {
    ide_core::data_dir().join("config.toml")
}

/// Something in the file that was not understood; the rest still applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    path: Option<String>,
    text: String,
}

impl Warning {
    /// A warning about the file as a whole.
    pub fn new(text: impl Into<String>) -> Warning {
        Warning {
            path: None,
            text: text.into(),
        }
    }

    /// A warning about the setting at the dotted `path`, such as `window.sidebar` or `profile[0].font`.
    pub fn at(path: impl Into<String>, text: impl Into<String>) -> Warning {
        Warning {
            path: Some(path.into()),
            text: text.into(),
        }
    }

    /// The dotted path of the setting it concerns, unless it concerns the whole file.
    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// The text the settings window shows, the path included.
    pub fn text(&self) -> &str {
        &self.text
    }
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

impl Config {
    /// The settings in `text`, migrated; what could not be read keeps its default and comes back as a warning.
    pub fn parse(text: &str) -> (Config, Vec<Warning>) {
        match read_text(text, migrate::STEPS) {
            Ok((config, warnings, _)) => (config, warnings),
            Err(error) => (Config::default(), vec![Warning::new(error.to_string())]),
        }
    }

    /// The settings in `path`, the defaults when it does not exist; a file of an older layout is written back in the current one.
    pub fn load(path: &Path) -> Result<(Config, Vec<Warning>), LoadError> {
        load_with(path, migrate::STEPS)
    }

    /// The settings as TOML, every field written out.
    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string_pretty(self)
    }
}

/// Why a settings file gave no settings, so that those in force stay.
#[derive(Debug)]
pub enum LoadError {
    /// The file is there and could not be read.
    Unreadable(io::Error),
    /// The file is no valid TOML, as while the user is in the middle of writing it.
    Broken(DocumentError),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Unreadable(error) => error.fmt(f),
            LoadError::Broken(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for LoadError {}

type Read = (Config, Vec<Warning>, Option<Document>);

fn read_text(text: &str, steps: &[migrate::Step]) -> Result<Read, DocumentError> {
    let mut warnings = Vec::new();
    let (doc, ran) = Document::migrated(text, steps, &mut warnings)?;
    let table = doc.text().parse::<toml::Table>().map_err(DocumentError::Table)?;
    let config = schema::read(table, &mut warnings);
    Ok((config, warnings, ran.then_some(doc)))
}

fn load_with(path: &Path, steps: &[migrate::Step]) -> Result<(Config, Vec<Warning>), LoadError> {
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok((Config::default(), Vec::new())),
        Err(error) => return Err(LoadError::Unreadable(error)),
    };
    let (config, mut warnings, migrated) = read_text(&text, steps).map_err(LoadError::Broken)?;
    if let Some(doc) = migrated
        && let Err(error) = doc.save(&path)
    {
        warnings.push(Warning::new(format!(
            "the settings of an older version could not be written back: {error}"
        )));
    }
    Ok((config, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_settings_read_back_the_same() {
        let dir = ide_core::testing::scratch("config-roundtrip");
        let path = dir.join("config.toml");
        let mut config = Config::default();
        config.font.size = 17.0;
        config.cursor.style = CursorStyle::Bar;
        config.window.sidebar = false;
        Document::of(&config).unwrap().save(&path).unwrap();
        let (read, warnings) = Config::load(&path).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(read, config);
    }

    #[test]
    fn the_interface_size_stands_beside_the_other_sizes() {
        let (config, warnings) = Config::parse("version = 1\n[editor]\nfont_size = 15\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.editor.font_size, 15.0, "an older file keeps its editors' size");
        assert_eq!(config.window.interface_font_size, 13.0);
        let (config, warnings) = Config::parse(
            "version = 1\n[window]\ninterface_font_size = 11\n[editor]\nfont_size = 16\n[font]\nsize = 14\n[agent]\nfont_size = 17\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            (
                config.window.interface_font_size,
                config.editor.font_size,
                config.font.size,
                config.agent.font_size
            ),
            (11.0, 16.0, 14.0, 17.0)
        );
    }

    #[test]
    fn an_older_file_renames_on_click_until_the_user_turns_it_off() {
        let (config, warnings) = Config::parse("version = 1\n[window]\nsidebar = true\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(config.window.rename_on_click);
        let (config, warnings) = Config::parse("version = 1\n[window]\nrename_on_click = false\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(!config.window.rename_on_click);
    }

    #[test]
    fn a_migrated_file_is_written_back_with_its_comments_and_read_again() {
        let dir = ide_core::testing::scratch("config-migrate");
        let path = dir.join("config.toml");
        std::fs::write(&path, "# mine\nversion = 1\n[window]\ncols = 90 # wide\n").unwrap();
        let steps: &[migrate::Step] = &[migrate::tests::rename_cols];
        let (config, warnings) = load_with(&path, steps).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.window.columns, 90);
        let written = std::fs::read_to_string(&path).unwrap();
        assert_eq!(written, "# mine\nversion = 2\n[window]\ncolumns = 90 # wide\n");
        let (again, warnings) = load_with(&path, steps).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(again, config);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            written,
            "a current file is not written again"
        );
        let (mut doc, ran) = Document::migrated(&written, steps, &mut Vec::new()).unwrap();
        assert!(!ran);
        doc.set(key::WINDOW_ROWS, 40);
        assert!(doc.text().starts_with("# mine\nversion = 2\n"), "{}", doc.text());
    }

    #[test]
    fn a_file_of_an_older_version_is_stamped_when_the_window_writes_it() {
        let (mut doc, ran) =
            Document::migrated("[window]\ncols = 90\n", &[migrate::tests::rename_cols], &mut Vec::new()).unwrap();
        assert!(ran);
        doc.set(key::WINDOW_ROWS, 40);
        let text = doc.text();
        assert!(
            text.contains("version = 2") && text.contains("columns = 90") && !text.contains("cols ="),
            "{text}"
        );
    }

    #[test]
    fn a_missing_file_gives_the_defaults() {
        let dir = ide_core::testing::scratch("config-missing");
        let (config, warnings) = Config::load(&dir.join("none.toml")).unwrap();
        assert_eq!(config, Config::default());
        assert!(warnings.is_empty());
    }

    #[test]
    fn a_broken_file_keeps_the_defaults_and_says_why() {
        let (config, warnings) = Config::parse("font = [");
        assert_eq!(config, Config::default());
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn a_broken_or_unreadable_file_is_told_from_a_missing_one_and_stays_as_it_is() {
        let dir = ide_core::testing::scratch("config-broken");
        let path = dir.join("config.toml");
        std::fs::write(&path, "[restore]\nenabled = false\n[font\n").unwrap();
        assert!(matches!(Config::load(&path), Err(LoadError::Broken(_))));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[restore]\nenabled = false\n[font\n"
        );
        assert!(matches!(Config::load(&dir), Err(LoadError::Unreadable(_))));
    }

    #[test]
    fn a_wrong_value_costs_only_its_own_section() {
        let (config, warnings) = Config::parse("version = 1\n[font]\nsize = \"big\"\n[cursor]\nstyle = \"bar\"\n");
        assert_eq!(config.font, Font::default());
        assert_eq!(config.cursor.style, CursorStyle::Bar);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].text().contains("font"), "{warnings:?}");
    }

    #[test]
    fn a_wrong_value_costs_only_its_own_field() {
        let (config, warnings) = Config::parse(
            "[font]\nsize = \"big\"\nfamily = \"Iosevka\"\n[keys]\n\"cmd+j\" = 5\n\"cmd+k\" = \"find\"\n",
        );
        assert_eq!(config.font.size, Font::default().size);
        assert_eq!(config.font.family, "Iosevka");
        assert_eq!(config.keys.get("cmd+k").map(String::as_str), Some("find"));
        assert!(!config.keys.contains_key("cmd+j"));
        let texts: Vec<&str> = warnings.iter().map(|warning| warning.text()).collect();
        assert_eq!(texts.len(), 2, "{texts:?}");
        assert!(texts[0].starts_with("font.size: "), "{texts:?}");
        assert!(texts[1].starts_with("keys.\"cmd+j\": "), "{texts:?}");
    }

    #[test]
    fn an_unknown_key_in_a_section_is_named_with_its_path() {
        let (config, warnings) = Config::parse(
            "[window]\nsidbar = false\n[window.inherit_directory]\nsplitt = true\n[agent.offer]\nzed = true\n[[profile]]\nname = \"A\"\ncolour = 1\n[font]\nfeatures = []\n",
        );
        assert!(config.window.sidebar);
        assert_eq!(config.agent.offer.get("zed"), Some(&true));
        let texts: Vec<&str> = warnings.iter().map(|warning| warning.text()).collect();
        assert_eq!(
            texts,
            [
                "unknown setting `window.inherit_directory.splitt`",
                "unknown setting `window.sidbar`",
                "unknown setting `profile[0].colour`",
            ]
        );
        let paths: Vec<Option<&str>> = warnings.iter().map(Warning::path).collect();
        assert_eq!(
            paths,
            [
                Some("window.inherit_directory.splitt"),
                Some("window.sidbar"),
                Some("profile[0].colour")
            ]
        );
    }

    #[test]
    fn a_number_out_of_its_range_is_brought_into_it() {
        let (config, warnings) = Config::parse(
            "[window]\ncolumns = 0\nrows = 30\n[font]\nsize = -3\nline_height = nan\n[[profile]]\nname = \"A\"\nfont = { size = 400 }\n",
        );
        assert_eq!(config.window.columns, 20);
        assert_eq!(config.window.rows, 30);
        assert_eq!(config.font.size, 6.0);
        assert_eq!(config.font.line_height, Font::default().line_height);
        assert_eq!(config.profiles[0].font.as_ref().map(|font| font.size), Some(72.0));
        let texts: Vec<&str> = warnings.iter().map(|warning| warning.text()).collect();
        assert_eq!(texts.len(), 4, "{texts:?}");
        assert!(
            texts.iter().any(|text| text.starts_with("window.columns: 0 ")),
            "{texts:?}"
        );
        assert!(
            texts.iter().any(|text| text.starts_with("profile[0].font.size: ")),
            "{texts:?}"
        );
    }

    #[test]
    fn every_key_written_reads_without_a_warning() {
        let full = key::tests::full();
        let mut doc = Document::parse("").unwrap();
        for key in key::ALL {
            let value = key
                .path()
                .iter()
                .try_fold(&full, |value, part| value.get(*part))
                .unwrap();
            doc.set_unchecked(key.path(), value.to_string().parse::<toml_edit::Value>().unwrap());
        }
        let (config, warnings) = Config::parse(&doc.text());
        assert!(warnings.is_empty(), "{warnings:?}");
        let mut expected = full.clone();
        expected.as_table_mut().unwrap().remove("keys");
        assert_eq!(toml::Value::try_from(config).unwrap(), expected);
    }

    #[test]
    fn the_defaults_as_a_document_read_back_the_same() {
        let doc = Document::of(&Config::default()).unwrap();
        let (config, warnings) = Config::parse(&doc.text());
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config, Config::default());
    }
}
