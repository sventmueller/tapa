//! The settings file, changed field by field in the user's own text.

use std::io;
use std::path::Path;

use ide_core::explain::{Explain, Explained};
use splat_i18n::tf;
use term_config::{Document, DocumentError};

use crate::host::host;

/// Why the settings file was not changed.
#[derive(Debug)]
pub enum SettingsError {
    /// It is no valid TOML, so it stays as the user is in the middle of writing it.
    Broken(DocumentError),
    /// It could not be read.
    Unreadable(io::Error),
    /// It could not be written.
    Unwritable(io::Error),
    /// The change itself was refused, such as a number out of its range.
    Refused(Explained),
}

impl Explain for SettingsError {
    fn explain(&self) -> String {
        match self {
            SettingsError::Broken(error) => tf(
                "Die Einstellungsdatei ist kein gültiges TOML und bleibt, wie sie ist: {}",
                &[&error.to_string()],
            ),
            SettingsError::Unreadable(error) => tf(
                "Die Einstellungsdatei lässt sich nicht lesen: {}",
                &[&error.to_string()],
            ),
            SettingsError::Unwritable(error) => tf(
                "Die Einstellungsdatei lässt sich nicht schreiben: {}",
                &[&error.to_string()],
            ),
            SettingsError::Refused(why) => why.explain(),
        }
    }
}

impl std::fmt::Display for SettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.explain())
    }
}

impl std::error::Error for SettingsError {}

fn edited(
    text: &str,
    change: impl FnOnce(&mut Document) -> Result<bool, Explained>,
) -> Result<Option<Document>, SettingsError> {
    let mut doc = Document::parse(text).map_err(SettingsError::Broken)?;
    if !change(&mut doc).map_err(SettingsError::Refused)? {
        return Ok(None);
    }
    Ok((doc.text() != text).then_some(doc))
}

/// Changes the settings file through a link to where it really is.
fn apply_at(path: &Path, change: impl FnOnce(&mut Document) -> Result<bool, Explained>) -> Result<bool, SettingsError> {
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(SettingsError::Unreadable(error)),
    };
    let Some(new) = edited(&text, change)? else {
        return Ok(false);
    };
    new.save(&path).map_err(SettingsError::Unwritable)?;
    Ok(true)
}

/// Has `change` change the settings file, unless it says that it changed nothing, and puts it in force.
pub fn apply(change: impl FnOnce(&mut Document) -> Result<bool, Explained>) -> Result<(), SettingsError> {
    if apply_at(&host().config_path(), change)? {
        host().reload();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use term_config::key;

    use super::*;

    #[test]
    fn a_change_is_written_into_the_users_text() {
        let dir = ide_core::testing::scratch("settings-apply");
        let path = dir.join("config.toml");
        std::fs::write(&path, "# mine\n[font]\nsize = 13 # small\n[odd]\nx = 1\n").unwrap();
        let written = apply_at(&path, |doc| {
            doc.set(key::FONT_SIZE, term_config::number(14.0));
            Ok(true)
        });
        assert!(written.unwrap());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "# mine\n[font]\nsize = 14 # small\n[odd]\nx = 1\n"
        );
        assert!(!apply_at(&path, |_| Ok(false)).unwrap());
    }

    #[test]
    fn a_broken_file_is_left_alone() {
        let dir = ide_core::testing::scratch("settings-broken");
        let path = dir.join("config.toml");
        std::fs::write(&path, "font = [").unwrap();
        let written = apply_at(&path, |doc| {
            doc.set(key::FONT_SIZE, 14);
            Ok(true)
        });
        assert!(matches!(written, Err(SettingsError::Broken(_))));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "font = [");
    }

    #[test]
    fn a_missing_file_is_made() {
        let dir = ide_core::testing::scratch("settings-new");
        let path = dir.join("config.toml");
        apply_at(&path, |doc| {
            doc.set(key::CURSOR_BLINK, false);
            Ok(true)
        })
        .unwrap();
        let (config, warnings) = term_config::Config::load(&path).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(!config.cursor.blink);
    }

    #[test]
    fn a_refused_change_writes_nothing() {
        let text = |change| edited("version = 1\n", |_| change).map(|doc| doc.map(|doc| doc.text()));
        let refused = text(Err(Explained("no".into())));
        assert!(matches!(refused, Err(SettingsError::Refused(why)) if why.0 == "no"));
        assert!(text(Ok(true)).unwrap().is_none());
    }

    #[test]
    fn every_failure_says_what_happens_to_the_file() {
        let broken = Document::parse("font = [").unwrap_err();
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        for error in [
            SettingsError::Broken(broken),
            SettingsError::Unreadable(denied()),
            SettingsError::Unwritable(denied()),
        ] {
            assert!(error.explain().starts_with("Die Einstellungsdatei"), "{error}");
        }
    }
}
