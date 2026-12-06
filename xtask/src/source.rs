//! The source a deploy builds the release from, and its fingerprint: the git tree without the version, with the state
//! of the siblings.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::report_cleanup;
use crate::*;

pub(crate) const BRANCH: &str = "main";

pub(crate) const SIBLINGS: [&str; 3] = ["splat", "lowspeak", "dango"];

/// Records the siblings as gitlinks, which a tree holds without the objects they name.
const SIBLINGS_DIR: &str = ".siblings";

#[derive(Clone)]
pub(crate) struct Git {
    dir: PathBuf,
    env: Vec<(String, String)>,
}

impl Git {
    pub(crate) fn at(dir: &Path) -> Git {
        Git {
            dir: dir.to_path_buf(),
            env: Vec::new(),
        }
    }

    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    pub(crate) fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new("git");
        cmd.arg("-C")
            .arg(&self.dir)
            .args(args)
            .envs(self.env.iter().map(|(key, value)| (key, value)));
        cmd
    }

    pub(crate) fn output(&self, sh: &mut dyn Shell, args: &[&str]) -> Result<String, Error> {
        sh.stdout(&mut self.command(args))
    }

    pub(crate) fn sibling(&self, name: &str) -> Git {
        Git {
            dir: self.dir.join("..").join(name),
            env: self.env.clone(),
        }
    }

    fn object(&self, sh: &mut dyn Shell, args: &[&str]) -> Result<String, Error> {
        let name = self.output(sh, args)?;
        let name = name.trim();
        if is_object_name(name) {
            Ok(name.to_string())
        } else {
            Err(format!("git {} printed {name:?}, not an object name", args.join(" ")).into())
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Content {
    /// HEAD with every change of the working tree, untracked files that are not ignored included.
    WorkingTree,
    Head,
}

/// The tree is written to the repository's objects.
pub(crate) fn fingerprint(sh: &mut dyn Shell, git: &Git, content: Content) -> Result<String, Error> {
    let index = scratch_index();
    let tree = sibling_entries(sh, git).and_then(|siblings| tree_without_version(sh, git, content, &siblings, &index));
    discard(&index);
    tree
}

fn discard(file: &Path) {
    report_cleanup("removing a scratch file", files::remove_if_present(file));
}

/// Git creates the file on first use.
fn scratch_index() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "xtask-source-{}-{}.index",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

fn indexed(sh: &mut dyn Shell, git: &Git, index: &Path, args: &[&str]) -> Result<String, Error> {
    let mut cmd = git.command(args);
    cmd.env("GIT_INDEX_FILE", index);
    sh.stdout(&mut cmd)
}

fn tree_without_version(
    sh: &mut dyn Shell,
    git: &Git,
    content: Content,
    siblings: &[(String, String)],
    index: &Path,
) -> Result<String, Error> {
    indexed(sh, git, index, &["read-tree", "HEAD"])?;
    if content == Content::WorkingTree {
        indexed(sh, git, index, &["add", "--all"])?;
    }
    without_version(sh, git, index)?;
    for (path, object) in siblings {
        let entry = format!("160000,{object},{path}");
        indexed(sh, git, index, &["update-index", "--add", "--cacheinfo", &entry])?;
    }
    let tree = indexed(sh, git, index, &["write-tree"])?;
    let tree = tree.trim();
    if is_object_name(tree) {
        Ok(tree.to_string())
    } else {
        Err(format!("git write-tree printed {tree:?}, not an object name").into())
    }
}

fn without_version(sh: &mut dyn Shell, git: &Git, index: &Path) -> Result<(), Error> {
    let listed = indexed(
        sh,
        git,
        index,
        &["ls-files", "--", version::MANIFEST, version::LOCK, "*/Cargo.toml"],
    )?;
    let mut manifests = Vec::new();
    for path in version::manifest_paths(&listed) {
        manifests.push(indexed(sh, git, index, &["show", &format!(":{path}")])?);
    }
    let members = version::members(manifests.iter().map(String::as_str));
    for path in version::FILES {
        if !listed.lines().any(|listed| listed == path) {
            continue;
        }
        let text = indexed(sh, git, index, &["show", &format!(":{path}")])?;
        let Some(neutral) = version::neutral(path, &text, &members)? else {
            continue;
        };
        let file = scratch_index();
        files::write(&file, neutral)?;
        let file_arg = file.display().to_string();
        let object = indexed(sh, git, index, &["hash-object", "-w", "--no-filters", &file_arg]);
        discard(&file);
        let object = object?;
        let entry = format!("100644,{},{path}", object.trim());
        indexed(sh, git, index, &["update-index", "--cacheinfo", &entry])?;
    }
    Ok(())
}

/// Writing a sibling's working tree stores the changed files in its objects, as `git add` would, and leaves its index
/// alone.
fn sibling_entries(sh: &mut dyn Shell, git: &Git) -> Result<Vec<(String, String)>, Error> {
    let mut entries = Vec::new();
    for name in SIBLINGS {
        let sibling = git.sibling(name);
        if !sibling.dir.exists() {
            continue;
        }
        let head = sibling.object(sh, &["rev-parse", "HEAD"])?;
        let committed = sibling.object(sh, &["rev-parse", "HEAD^{tree}"])?;
        let index = scratch_index();
        let working = indexed(sh, &sibling, &index, &["read-tree", "HEAD"])
            .and_then(|_| indexed(sh, &sibling, &index, &["add", "--all"]))
            .and_then(|_| indexed(sh, &sibling, &index, &["write-tree"]));
        discard(&index);
        let working = working?.trim().to_string();
        if !is_object_name(&working) {
            return Err(format!("git write-tree printed {working:?} in ../{name}, not an object name").into());
        }
        entries.push((format!("{SIBLINGS_DIR}/{name}"), head));
        if working != committed {
            entries.push((format!("{SIBLINGS_DIR}/{name}-changes"), working));
        }
    }
    Ok(entries)
}

fn is_object_name(name: &str) -> bool {
    matches!(name.len(), 40 | 64) && name.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(crate) fn ready(sh: &mut dyn Shell, git: &Git) -> Result<String, Error> {
    let branch = git.output(sh, &["branch", "--show-current"])?;
    if branch.trim() != BRANCH {
        return Err(format!("deploy pushes {BRANCH}, but {:?} is checked out", branch.trim()).into());
    }
    let status = git.output(sh, &["status", "--porcelain"])?;
    if !status.trim().is_empty() {
        return Err(format!(
            "the working tree has changes that are not committed, which a push would leave out:\n{status}"
        )
        .into());
    }
    fingerprint(sh, git, Content::Head)
}

/// So the release can be built again from what others can fetch.
pub(crate) fn siblings_ready(sh: &mut dyn Shell, git: &Git) -> Result<BTreeMap<String, String>, Error> {
    let mut commits = BTreeMap::new();
    for name in SIBLINGS {
        let sibling = git.sibling(name);
        if !sibling.dir.exists() {
            return Err(format!("../{name} is missing, which the release builds crates from").into());
        }
        let status = sibling.output(sh, &["status", "--porcelain"])?;
        if !status.trim().is_empty() {
            return Err(format!(
                "../{name} has changes that are not committed, which no one could build the release from again:\n{status}"
            ).into());
        }
        sibling.output(sh, &["fetch", "--quiet"])?;
        let upstream = sibling
            .output(
                sh,
                &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{upstream}"],
            )
            .with_context(|| format!("../{name}'s branch has no upstream to fetch the release's sources from"))?;
        if sibling
            .output(sh, &["merge-base", "--is-ancestor", "HEAD", "@{upstream}"])
            .is_err()
        {
            return Err(format!("../{name} has commits that {} lacks; push them first", upstream.trim()).into());
        }
        commits.insert(name.to_string(), sibling.object(sh, &["rev-parse", "HEAD"])?);
    }
    Ok(commits)
}

/// Only after all draft assets have been uploaded; `moved` lets the tag replace origin's.
pub(crate) fn push(sh: &mut dyn Shell, git: &Git, tag: &str, moved: bool) -> Result<(), Error> {
    ready(sh, git)?;
    let tag = format!("{}refs/tags/{tag}", if moved { "+" } else { "" });
    sh.run(&mut git.command(&["push", "--atomic", "origin", BRANCH, &tag]))?;
    println!("pushed {BRANCH} {tag}");
    Ok(())
}

#[cfg(test)]
#[path = "source_tests.rs"]
pub(crate) mod tests;
