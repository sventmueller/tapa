//! The shape rules of the sources: no Rust file over 1000 lines, no type over the bounds of [`crate::shape`], the
//! product's name only in `term-product` (E19), no dependency that no code uses, and no name left over from Dango's
//! copy (E2).

use std::path::{Path, PathBuf};

use crate::root;

/// The most lines a Rust file may have; a longer one is two files.
const MOST_LINES: usize = 1000;

fn rust_files(dir: &Path, into: &mut Vec<PathBuf>) {
    files_with(dir, &["rs"], into);
}

fn files_with(dir: &Path, extensions: &[&str], into: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if name == "target" || name == "vendor" || name == "fuzz" || name.to_string_lossy().starts_with('.') {
            continue;
        }
        if path.is_dir() {
            files_with(&path, extensions, into);
        } else if path
            .extension()
            .is_some_and(|ext| extensions.iter().any(|wanted| ext == *wanted))
        {
            into.push(path);
        }
    }
}

/// Fails with every file that breaks a rule.
pub(crate) fn check() -> Result<(), String> {
    let mut files = Vec::new();
    for dir in ["src", "crates", "xtask"] {
        rust_files(&root().join(dir), &mut files);
    }
    let mut broken = Vec::new();
    for file in &files {
        let checks_names = !file.ends_with("xtask/src/structure.rs");
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let lines = text.lines().count();
        if lines > MOST_LINES {
            broken.push(format!("{}: {lines} lines, at most {MOST_LINES}", file.display()));
        }
        for (number, line) in text.lines().enumerate() {
            if checks_names && leftover(line) {
                broken.push(format!(
                    "{}:{}: a name from Dango: {}",
                    file.display(),
                    number + 1,
                    line.trim()
                ));
            }
        }
    }
    broken.extend(crate::shape::broken(&root(), &files)?);
    broken.extend(product_names()?);
    broken.extend(crate::deps::unused()?);
    if broken.is_empty() {
        println!("structure: {} files fine", files.len());
        Ok(())
    } else {
        Err(broken.join("\n"))
    }
}

/// Every line of the app and its crates outside `term-product` that holds the product's name (E19), in code or in a
/// shell script, comments aside.
fn product_names() -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    for dir in ["src", "crates"] {
        files_with(&root().join(dir), &["rs", "sh", "zsh", "bash", "fish"], &mut files);
    }
    let own = root().join("crates/term-product");
    let mut broken = Vec::new();
    for file in files.iter().filter(|file| !file.starts_with(&own)) {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let comment = if file.extension().is_some_and(|ext| ext == "rs") {
            "//"
        } else {
            "#"
        };
        for (line, code) in crate::shape::product_names(&text, term_product::NAME, comment) {
            broken.push(format!(
                "{}:{line}: the product's name outside term-product (E19): {code}",
                file.display()
            ));
        }
    }
    Ok(broken)
}

/// Whether `line` names one of Dango's crates, which the copy renamed.
fn leftover(line: &str) -> bool {
    [
        "ide_document",
        "ide_git",
        "ide_lsp",
        "ide_product",
        "ide_project",
        "ide_terminal",
        "ide_ui_browser",
        "ide_ui_dictation",
        "ide-document",
        "ide-git",
        "ide-lsp",
        "ide-project",
        "ide-ui-browser",
        "ide-ui-dictation",
        "ide-decoder",
        "ide-workspace-hack",
        "ideBrowser",
        "ideDictat",
        "IDEDictation",
        "IDEBrowser",
        "IDEEditor",
        "IDEFileTree",
        "ideLoadWebPictures",
        "ideMarkdown",
        "IDEPreviewPage",
        "ideShowPreview",
        "ide_decoder",
        "ide_workspace_hack",
    ]
    .iter()
    .any(|name| line.contains(name))
        || ["ide_ui_", "ide-ui-"].iter().any(|ui| {
            line.match_indices(ui).any(|(at, _)| {
                !["common", "agent", "remote"]
                    .iter()
                    .any(|shared| line[at + ui.len()..].starts_with(shared))
            })
        })
}

#[cfg(test)]
mod tests {
    #[test]
    fn dangos_crate_names_are_found_and_shell_variables_are_not() {
        assert!(super::leftover("use ide_git::status;"));
        assert!(
            !super::leftover("use ide_core::paths;"),
            "shared since phase 15 stage 2"
        );
        assert!(super::leftover("#[unsafe(method(ideBrowserReload:))]"));
        assert!(
            !super::leftover("use ide_ui_common::workspace_host::Workspace;"),
            "shared since phase 15 stage 2 (d)"
        );
        assert!(!super::leftover(
            "ide-ui-common = { path = \"../dango/crates/ide-ui-common\" }"
        ));
        assert!(
            !super::leftover("use ide_thread::Thread;"),
            "shared since phase 15 stage 3"
        );
        assert!(
            !super::leftover("use ide_claude::Session;") && !super::leftover("ide-acp.workspace = true"),
            "shared since phase 15 stage 3 (core, ACP, Claude)"
        );
        assert!(
            !super::leftover("use ide_session::Registry;") && !super::leftover("ide-session.workspace = true"),
            "shared since phase 15 stage 3 (session)"
        );
        assert!(
            !super::leftover("use ide_ui_agent::AgentTab;") && !super::leftover("ide-ui-agent.workspace = true"),
            "shared since phase 15 stage 3 (agent UI)"
        );
        assert!(
            !super::leftover("use ide_ui_remote::Remote;") && !super::leftover("ide-ui-remote.workspace = true"),
            "shared since phase 16 stage 1"
        );
        assert!(super::leftover("ide-ui-git.workspace = true"));
        assert!(!super::leftover("IDE_ZSH_ZDOTDIR"));
    }
}
