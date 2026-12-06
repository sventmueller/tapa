//! Older layouts of the file brought up to `VERSION`, one step per version, on the user's own text so comments and order outlive a migration.

use toml_edit::{Item, Table, value};

use crate::Warning;

pub(crate) type Step = fn(&mut Table);

/// The first step turns version 1 into version 2.
pub(crate) const STEPS: &[Step] = &[];

pub(crate) fn version_after(steps: &[Step]) -> u32 {
    u32::try_from(steps.len() + 1).unwrap_or(u32::MAX)
}

/// Whether a step ran; a file from a newer build is left as it is, with a warning.
pub(crate) fn run(table: &mut Table, steps: &[Step], warnings: &mut Vec<Warning>) -> bool {
    let current = version_after(steps);
    let version = match table.get("version") {
        None => 1,
        Some(item) => match item.as_integer() {
            Some(n) => u32::try_from(n).unwrap_or(1).max(1),
            None => {
                warnings.push(Warning::at("version", "version: not a number"));
                1
            }
        },
    };
    if version > current {
        warnings.push(Warning::new(format!(
            "the file is of version {version}, written by a newer build; this one knows {current}"
        )));
        return false;
    }
    let first = usize::try_from(version - 1).unwrap_or(0);
    let pending = steps.get(first..).unwrap_or_default();
    for step in pending {
        step(table);
    }
    if pending.is_empty() {
        return false;
    }
    match table.get_mut("version") {
        Some(Item::Value(old)) => {
            let decor = old.decor().clone();
            *old = i64::from(current).into();
            *old.decor_mut() = decor;
        }
        _ => {
            table.insert("version", value(i64::from(current)));
        }
    }
    true
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::VERSION;

    #[test]
    fn steps_lead_to_the_current_version() {
        assert_eq!(version_after(STEPS), VERSION);
    }

    #[test]
    fn a_file_without_version_is_version_one_and_a_newer_one_warns() {
        let mut warnings = Vec::new();
        let mut table = Table::new();
        assert!(!run(&mut table, STEPS, &mut warnings));
        assert!(warnings.is_empty());
        let mut newer = Table::new();
        newer.insert("version", value(99));
        assert!(!run(&mut newer, STEPS, &mut warnings));
        assert_eq!(warnings.len(), 1);
    }

    /// A step of a version 2 that renamed `window.cols`, for the tests of the migration.
    pub(crate) fn rename_cols(table: &mut Table) {
        if let Some(window) = table.get_mut("window").and_then(Item::as_table_like_mut)
            && let Some(cols) = window.remove("cols")
        {
            window.insert("columns", cols);
        }
    }

    #[test]
    fn a_step_runs_once_and_stamps_its_version() {
        let mut warnings = Vec::new();
        let mut table: toml_edit::DocumentMut = "version = 1 # mine\n[window]\ncols = 90\n".parse().unwrap();
        assert!(run(table.as_table_mut(), &[rename_cols], &mut warnings));
        assert_eq!(table.to_string(), "version = 2 # mine\n[window]\ncolumns = 90\n");
        assert!(!run(table.as_table_mut(), &[rename_cols], &mut warnings));
        assert!(warnings.is_empty(), "{warnings:?}");
    }
}
