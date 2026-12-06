//! The product's one version, in `[workspace.package]`, which every package takes, and in `Cargo.lock`; only deploy
//! raises it.

use std::collections::BTreeSet;
use std::path::Path;

use toml_edit::{DocumentMut, Item, Value};

use crate::source::Git;
use crate::*;

pub(crate) const MANIFEST: &str = "Cargo.toml";
pub(crate) const LOCK: &str = "Cargo.lock";

/// In the order `git diff --name-only` prints them.
pub(crate) const FILES: [&str; 2] = [LOCK, MANIFEST];

/// So that raising the version changes no fingerprint.
const NEUTRAL: &str = "0.0.0";

pub(crate) fn of_manifest(manifest: &str) -> Option<String> {
    let document = manifest.parse::<DocumentMut>().ok()?;
    Some(
        document
            .get("workspace")?
            .get("package")?
            .get("version")?
            .as_str()?
            .to_string(),
    )
}

pub(crate) fn current(dir: &Path) -> Result<String, Error> {
    let path = dir.join(MANIFEST);
    let text = files::read_to_string(&path)?;
    match of_manifest(&text) {
        Some(version) if is_version(&version) => Ok(version),
        Some(version) => Err(format!("{}: {version:?} is not major.minor.build", path.display()).into()),
        None => Err(format!("{}: no version in [workspace.package]", path.display()).into()),
    }
}

pub(crate) fn member(manifest: &str) -> Option<String> {
    let document = manifest.parse::<DocumentMut>().ok()?;
    let package = document.get("package")?;
    let inherits = package.get("version")?.get("workspace")?.as_bool()?;
    inherits.then(|| package.get("name")?.as_str().map(str::to_string))?
}

/// Keeps the spaces and comments around the value.
fn set_version(item: &mut Item, version: &str) {
    let mut raised = Value::from(version);
    if let Some(old) = item.as_value() {
        *raised.decor_mut() = old.decor().clone();
    }
    *item = Item::Value(raised);
}

pub(crate) fn manifest_with(manifest: &str, version: &str) -> Result<String, Error> {
    let mut document = manifest.parse::<DocumentMut>().map_err(|e| Error::parse(MANIFEST, e))?;
    let item = document
        .get_mut("workspace")
        .and_then(|workspace| workspace.get_mut("package"))
        .and_then(|package| package.get_mut("version"))
        .filter(|item| item.is_str())
        .ok_or_else(|| format!("{MANIFEST} has no version in [workspace.package]"))?;
    set_version(item, version);
    Ok(document.to_string())
}

pub(crate) fn lock_with(lock: &str, members: &BTreeSet<String>, version: &str) -> Result<String, Error> {
    let mut document = lock.parse::<DocumentMut>().map_err(|e| Error::parse(LOCK, e))?;
    if let Some(packages) = document.get_mut("package").and_then(Item::as_array_of_tables_mut) {
        for package in packages.iter_mut() {
            let member = package
                .get("name")
                .and_then(Item::as_str)
                .is_some_and(|name| members.contains(name));
            if let Some(item) = package.get_mut("version").filter(|_| member) {
                set_version(item, version);
            }
        }
    }
    Ok(document.to_string())
}

pub(crate) fn members<'a>(manifests: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    manifests.into_iter().filter_map(member).collect()
}

pub(crate) fn neutral(path: &str, text: &str, members: &BTreeSet<String>) -> Result<Option<String>, Error> {
    match path {
        MANIFEST => manifest_with(text, NEUTRAL).map(Some),
        LOCK => lock_with(text, members, NEUTRAL).map(Some),
        _ => Ok(None),
    }
}

pub(crate) fn manifest_paths(listed: &str) -> Vec<&str> {
    listed
        .lines()
        .filter(|path| *path == MANIFEST || path.ends_with("/Cargo.toml"))
        .collect()
}

pub(crate) fn write(sh: &mut dyn Shell, git: &Git, version: &str) -> Result<(), Error> {
    if !is_version(version) {
        return Err(format!("{version:?} is not major.minor.build").into());
    }
    let listed = git.output(sh, &["ls-files", "--", MANIFEST, "*/Cargo.toml"])?;
    let mut manifests = Vec::new();
    for path in manifest_paths(&listed) {
        manifests.push(files::read_to_string(git.dir().join(path))?);
    }
    let members = members(manifests.iter().map(String::as_str));
    let manifest = git.dir().join(MANIFEST);
    let raised = manifest_with(&files::read_to_string(&manifest)?, version)?;
    files::write(&manifest, raised)?;
    let lock = git.dir().join(LOCK);
    if lock.exists() {
        let raised = lock_with(&files::read_to_string(&lock)?, &members, version)?;
        files::write(&lock, raised)?;
    }
    Ok(())
}

pub(crate) fn restore(sh: &mut dyn Shell, git: &Git) -> Result<(), Error> {
    git.output(
        sh,
        &[
            "restore",
            "--source=HEAD",
            "--staged",
            "--worktree",
            "--",
            MANIFEST,
            LOCK,
        ],
    )
    .map(|_| ())
}

#[cfg(test)]
#[path = "version_tests.rs"]
pub(crate) mod tests;
