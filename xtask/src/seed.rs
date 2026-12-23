//! Fills a new worktree's build folder with the main checkout's dependencies as APFS clones, so the worktree builds
//! only its own crates. Run by the post-checkout hook in `xtask/hooks`, and by Claude Code's PreToolUse hook, since
//! Claude Code creates worktrees without git's hooks.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Read as _;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::sweep::{self, POLICY};
use crate::{Error, Shell, System, files};

/// Names the worktree, so that the sweep, Dango's too, removes the folder with it.
pub(crate) const WORKTREE: &str = ".xtask-worktree";

/// The file in a worktree's git folder that says it was filled, whatever came of it.
const SEEDED: &str = "xtask-seeded";

pub(crate) fn seed(args: &[String]) -> Result<(), Error> {
    match args {
        [flag] if flag == "--hook" => from_hook(),
        [worktree] if !worktree.starts_with("--") => seed_worktree(Path::new(worktree)),
        _ => Err("usage: cargo xtask seed <worktree>|--hook".into()),
    }
}

fn from_hook() -> Result<(), Error> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| format!("hook input: {e}"))?;
    let hook: serde_json::Value = serde_json::from_str(&input).map_err(|e| format!("hook input: {e}"))?;
    let Some((worktree, git_dir)) = hook["cwd"]
        .as_str()
        .and_then(|cwd| linked_worktree(Path::new(cwd), &crate::root()))
    else {
        return Ok(());
    };
    if git_dir.join(SEEDED).exists() {
        return Ok(());
    }
    seed_worktree(&worktree)
}

fn seed_worktree(worktree: &Path) -> Result<(), Error> {
    let main = crate::root();
    let Some((worktree, git_dir)) = linked_worktree(worktree, &main) else {
        return Err(format!("{} is no worktree of {}", worktree.display(), main.display()).into());
    };
    files::write(git_dir.join(SEEDED), "")?;
    let from = sweep::build_dir(&main)?;
    let to = sweep::build_dir(&worktree)?;
    if from == to || sweep::shared_root(&to).is_none() {
        println!("seed: {} has no build folder of its own", worktree.display());
        return Ok(());
    }
    match fill(&from, &to, &worktree, &registry_packages()?)? {
        Some(units) => println!("seed: cloned {units} dependency units into {}", to.display()),
        None => println!(
            "seed: a build holds {}; the worktree builds its dependencies itself",
            from.display()
        ),
    }
    Ok(())
}

fn linked_worktree(dir: &Path, main: &Path) -> Option<(PathBuf, PathBuf)> {
    let dir = dir.canonicalize().ok()?;
    let root = dir.ancestors().find(|d| d.join(".git").exists())?;
    let link = fs::read_to_string(root.join(".git")).ok()?;
    let git_dir = root.join(link.strip_prefix("gitdir:")?.trim()).canonicalize().ok()?;
    let worktrees = main.join(".git/worktrees").canonicalize().ok()?;
    git_dir.starts_with(worktrees).then(|| (root.to_path_buf(), git_dir))
}

fn registry_packages() -> Result<HashSet<String>, Error> {
    let shown = System.stdout(sweep::cargo().current_dir(crate::root()).args([
        "metadata",
        "--format-version",
        "1",
        "--offline",
    ]))?;
    let metadata: serde_json::Value = serde_json::from_str(&shown).map_err(|e| format!("cargo metadata: {e}"))?;
    Ok(metadata["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|package| !package["source"].is_null())
        .filter_map(|package| package["name"].as_str().map(str::to_owned))
        .collect())
}

/// `None` while a build holds either folder.
pub(crate) fn fill(
    from: &Path,
    to: &Path,
    worktree: &Path,
    packages: &HashSet<String>,
) -> Result<Option<usize>, Error> {
    let source = from.join("debug");
    if !source.join("build").is_dir() {
        return Ok(Some(0));
    }
    let dest = to.join("debug");
    files::create_dir_all(&dest)?;
    let tag = to.join("CACHEDIR.TAG");
    if !tag.exists() {
        files::copy(from.join("CACHEDIR.TAG"), &tag)?;
    }
    files::write(to.join(WORKTREE), worktree.as_os_str().as_bytes())?;
    let (Some(_reading), Some(_writing)) = (sweep::lock(&source), sweep::lock(&dest)) else {
        return Ok(None);
    };
    let mut cloned = 0;
    for (package, units) in recent_units(&source.join("build"), packages) {
        let into = dest.join("build").join(package);
        for unit in units {
            let clone = into.join(sweep::name(&unit));
            if clone.exists() {
                continue;
            }
            if let Err(e) = clone_dir(&unit, &clone) {
                let _ = fs::remove_dir_all(&clone);
                return Err(e);
            }
            cloned += 1;
        }
    }
    Ok(Some(cloned))
}

/// On APFS `fs::copy` clones each file, which keeps the times cargo compares.
fn clone_dir(from: &Path, to: &Path) -> Result<(), Error> {
    files::create_dir_all(to)?;
    for entry in files::read_dir(from)? {
        let entry = entry.map_err(|e| format!("{}: {e}", from.display()))?;
        let (source, dest) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type().map_err(|e| format!("{}: {e}", source.display()))?;
        if kind.is_dir() {
            clone_dir(&source, &dest)?;
        } else if kind.is_symlink() {
            let target = fs::read_link(&source).map_err(|e| format!("{}: {e}", source.display()))?;
            symlink(target, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        } else {
            files::copy(&source, &dest)?;
        }
    }
    Ok(())
}

/// Older units are of an earlier compiler or dependency version, which the sweep removes anyway.
fn recent_units(build: &Path, packages: &HashSet<String>) -> BTreeMap<String, Vec<PathBuf>> {
    let read = |unit: &Path| sweep::last_read(&unit.join("fingerprint")).or_else(|| sweep::last_read(unit));
    let units: Vec<(String, SystemTime, PathBuf)> = sweep::subdirs(build)
        .into_iter()
        .flat_map(|package| {
            let name = sweep::name(&package).to_owned();
            sweep::subdirs(&package)
                .into_iter()
                .map(move |unit| (name.clone(), unit))
        })
        .filter(|(_, unit)| sweep::is_hex(sweep::name(unit), 16))
        .filter_map(|(name, unit)| Some((name, read(&unit)?, unit)))
        .collect();
    let Some(newest) = units.iter().map(|(_, read, _)| *read).max() else {
        return BTreeMap::new();
    };
    let mut found: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for (name, read, unit) in units {
        if packages.contains(&name) && sweep::age(newest, read) <= POLICY.max_age {
            found.entry(name).or_default().push(unit);
        }
    }
    found
}

#[cfg(test)]
#[path = "seed_tests.rs"]
mod tests;
