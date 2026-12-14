//! G13 in Dango's docs/phase-15.md: what a host app must call for a shared crate to work is listed in Dango's
//! docs/host-duties.md, and Tapa's code must hold every call listed there; a missing one builds but leaves the
//! behaviour out.

use std::path::Path;

use crate::root;

/// The paths the list's lines name, each as ``- `path` — why``.
fn duties(list: &str) -> Vec<&str> {
    list.lines()
        .filter_map(|line| line.strip_prefix("- `"))
        .filter_map(|rest| rest.split_once('`'))
        .map(|(path, _)| path)
        .filter(|path| path.contains("::"))
        .collect()
}

/// The duties of `list` that none of `sources` holds.
fn missing<'a>(list: &'a str, sources: &[String]) -> Vec<&'a str> {
    duties(list)
        .into_iter()
        .filter(|path| !sources.iter().any(|source| source.contains(path)))
        .collect()
}

pub(crate) fn broken() -> Result<Vec<String>, String> {
    let list_path = root().join("../dango/docs/host-duties.md");
    let list = std::fs::read_to_string(&list_path).map_err(|e| format!("{}: {e}", list_path.display()))?;
    let mut files = Vec::new();
    crate::structure::rust_files(&root().join("src"), &mut files);
    let sources = files.iter().map(|file| read(file)).collect::<Result<Vec<_>, _>>()?;
    Ok(missing(&list, &sources)
        .into_iter()
        .map(|path| format!("src: the host duty `{path}` of Dango's docs/host-duties.md is never called (G13)"))
        .collect())
}

fn read(file: &Path) -> Result<String, String> {
    std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "# Duties\n\nIntro with `ide_core::not_a_duty` inline.\n\n- `ide_core::settings::all_written` — wait at quit.\n- `ide_ui_browser::relieve` — relieve.\n- `plain` — no path.\n";

    #[test]
    fn only_list_lines_naming_a_path_are_duties() {
        assert_eq!(
            duties(LIST),
            ["ide_core::settings::all_written", "ide_ui_browser::relieve"]
        );
    }

    #[test]
    fn a_duty_no_source_calls_is_missing() {
        let sources = ["fn quit() { while !ide_core::settings::all_written() {} }".to_string()];
        assert_eq!(missing(LIST, &sources), ["ide_ui_browser::relieve"]);
    }
}
