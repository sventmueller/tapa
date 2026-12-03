//! The gate of G8 in Dango's docs/phase-15.md (E28): what Tapa takes from `../dango/crates` is marked
//! `[package.metadata.shared]` there, and no crate of Tapa's own is a copy of a shared one. Names of the apps in the
//! shared crates are Dango's gate to find, since `product_names` reads only Tapa's own sources.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use crate::root;

/// The table in a crate's `Cargo.toml` that makes it shared.
const MARKER: &str = "[package.metadata.shared]";

/// Dango's workspace-hack: every shared crate depends on it, and it is no crate of either app (G7).
const DANGO_HACK: &str = "ide-workspace-hack";

/// What the README of a copy said of it (E2).
const COPY_NOTE: &str = "copied from dango";

/// A crate as the gate compares it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Crate {
    name: String,
    /// The paths of its Rust files below `src`, with `/`.
    modules: BTreeSet<String>,
    readme: String,
}

/// Everything that breaks the gate.
pub(crate) fn broken() -> Result<Vec<String>, String> {
    let dango = root().join("../dango/crates");
    let dango = std::fs::canonicalize(&dango).map_err(|e| format!("{}: {e}", dango.display()))?;
    let shared = crates_in(&dango, true);
    let names: BTreeSet<&str> = shared.iter().map(|krate| krate.name.as_str()).collect();
    let mut broken = unshared(&from_dango(&tree()?, &dango), &names);
    broken.extend(copies(&crates_in(&root().join("crates"), false), &shared));
    Ok(broken)
}

/// Every package of every build of Tapa, tests and all features of its members included, one per line as
/// `name vX.Y.Z (path)`. `cargo metadata` would list optional dependencies that only a weak feature (`dep?/f`) names,
/// which no build takes; `cargo tree` resolves features as a build does.
fn tree() -> Result<String, String> {
    let output = Command::new(env!("CARGO"))
        .current_dir(root())
        .args([
            "tree",
            "--workspace",
            "--all-features",
            "--all-targets",
            "--offline",
            "--locked",
            "--edges",
            "normal,build,dev",
            "--prefix",
            "none",
            "--format",
            "{p}",
        ])
        .output()
        .map_err(|e| format!("cargo tree: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo tree: {}", String::from_utf8_lossy(&output.stderr)));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The names of the packages in `tree` whose folder lies in `dango`.
fn from_dango(tree: &str, dango: &Path) -> BTreeSet<String> {
    tree.lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once(' ')?;
            let (_, path) = rest.split_once(" (")?;
            let path = Path::new(path.split_once(')')?.0);
            path.starts_with(dango).then(|| name.to_string())
        })
        .collect()
}

/// What breaks the gate among the packages `found` in Dango, `shared` naming the crates marked shared there.
fn unshared(found: &BTreeSet<String>, shared: &BTreeSet<&str>) -> Vec<String> {
    found
        .iter()
        .filter(|name| !shared.contains(name.as_str()) && *name != DANGO_HACK)
        .map(|name| {
            format!(
                "Tapa builds {name} from ../dango/crates, where it is not marked {MARKER}; only shared crates come \
                 from there (G8)"
            )
        })
        .collect()
}

/// The crates in the folders of `dir`, only those marked shared when `only_shared`.
fn crates_in(dir: &Path, only_shared: bool) -> Vec<Crate> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut crates: Vec<Crate> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            std::fs::read_to_string(path.join("Cargo.toml"))
                .is_ok_and(|manifest| !only_shared || manifest.lines().any(|line| line.trim() == MARKER))
        })
        .map(|path| {
            let src = path.join("src");
            let mut files = Vec::new();
            crate::structure::rust_files(&src, &mut files);
            Crate {
                name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                modules: files
                    .iter()
                    .filter_map(|file| file.strip_prefix(&src).ok())
                    .map(|file| file.to_string_lossy().replace('\\', "/"))
                    .collect(),
                readme: std::fs::read_to_string(path.join("README.md")).unwrap_or_default(),
            }
        })
        .collect();
    crates.sort_by(|a, b| a.name.cmp(&b.name));
    crates
}

/// Each of Tapa's `own` crates that is a copy of one of the `shared`: its README says so, it bears the shared one's
/// name under Tapa's prefix, or it has nearly the shared one's module tree.
fn copies(own: &[Crate], shared: &[Crate]) -> Vec<String> {
    let mut broken = Vec::new();
    for mine in own {
        if mine.readme.to_lowercase().contains(COPY_NOTE) {
            broken.push(format!(
                "crates/{}: its README calls it copied from Dango; take the shared crate from ../dango instead (G8)",
                mine.name
            ));
        }
        for theirs in shared {
            let twin = mine
                .name
                .strip_prefix("term-")
                .is_some_and(|rest| theirs.name.strip_prefix("ide-") == Some(rest));
            if twin || same_tree(&mine.modules, &theirs.modules) {
                broken.push(format!(
                    "crates/{}: a copy of the shared {} by its {}; take that from ../dango instead (G8)",
                    mine.name,
                    theirs.name,
                    if twin { "name" } else { "module tree" }
                ));
            }
        }
    }
    broken
}

/// Whether two module trees of more than one file share at least four fifths of their files.
fn same_tree(a: &BTreeSet<String>, b: &BTreeSet<String>) -> bool {
    let common = a.intersection(b).count();
    common > 1 && common * 5 >= a.len().max(b.len()) * 4
}

#[cfg(test)]
mod tests {
    use super::*;

    fn krate(name: &str, modules: &[&str], readme: &str) -> Crate {
        Crate {
            name: name.into(),
            modules: modules.iter().map(ToString::to_string).collect(),
            readme: readme.into(),
        }
    }

    #[test]
    fn only_shared_crates_and_dangos_hack_come_from_dango() {
        let tree = "tapa v1.0.18 (/t)\nide-core v1.0.0 (/d/crates/ide-core)\nide-core v1.0.0 (/d/crates/ide-core) (*)\n\
                    ide-lsp v1.0.0 (/d/crates/ide-lsp)\nide-workspace-hack v1.0.10 (/d/crates/ide-workspace-hack)\n\
                    modalkit v0.0.24 (/d/vendor/modalkit)\nserde v1.0.229\n";
        let found = from_dango(tree, Path::new("/d/crates"));
        assert_eq!(found, ["ide-core", "ide-lsp", DANGO_HACK].map(String::from).into());
        let broken = unshared(&found, &["ide-core"].into());
        assert_eq!(broken.len(), 1, "{broken:?}");
        assert!(broken[0].starts_with("Tapa builds ide-lsp from ../dango/crates"));
    }

    #[test]
    fn a_copy_is_found_by_its_readme_its_name_or_its_module_tree() {
        let shared = [
            krate("ide-vim", &["lib.rs"], ""),
            krate(
                "ide-git",
                &["lib.rs", "diff.rs", "status.rs", "policy.rs", "stash.rs"],
                "",
            ),
        ];
        let own = [
            krate("term-seal", &["lib.rs"], "Tapa's own."),
            krate("term-notes", &["lib.rs"], "Copied from Dango at commit 01bba21."),
            krate("term-vim", &["lib.rs", "keys.rs"], ""),
            krate(
                "term-repo",
                &["lib.rs", "diff.rs", "status.rs", "policy.rs", "stash.rs", "extra.rs"],
                "",
            ),
            krate("term-small", &["lib.rs", "diff.rs"], ""),
        ];
        let broken = copies(&own, &shared);
        assert_eq!(broken.len(), 3, "{broken:?}");
        assert!(broken[0].starts_with("crates/term-notes: its README calls it copied from Dango"));
        assert!(broken[1].starts_with("crates/term-vim: a copy of the shared ide-vim by its name"));
        assert!(broken[2].starts_with("crates/term-repo: a copy of the shared ide-git by its module tree"));
    }
}
