//! Notarize locally, stage every asset in a draft, atomically push the version and tag, then publish the draft once
//! GitHub holds exactly the notarized files. As Dango's deploy, without the CI seal Dango pushes along, since Tapa has
//! no `make ci`.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

use term_product::NAME;

use crate::source::{self, Git};
use crate::*;

/// The repository on GitHub that `term_product::REPOSITORY` names, as `gh` takes it.
pub(crate) const REPOSITORY: &str = "sventmueller/tapa";
const MANIFEST: &str = "deployment.json";

#[derive(Deserialize, Serialize)]
struct Deployment {
    version: String,
    source_commit: String,
    commit: String,
    fingerprint: String,
    files: BTreeMap<String, String>,
    /// The HEAD commit of each sibling checkout the release was built with.
    #[serde(default)]
    siblings: BTreeMap<String, String>,
}

impl Deployment {
    /// Whether it publishes a published version anew from a later commit, which needs no version commit.
    fn again(&self) -> bool {
        self.commit == self.source_commit
    }

    fn save(&self, dist: &Path) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        files::write(dist.join(MANIFEST), json)
    }

    /// The versions its delta updates start from.
    fn deltas(&self) -> Vec<String> {
        self.files
            .keys()
            .filter_map(|file| updates::delta_source(file, &self.version))
            .map(str::to_string)
            .collect()
    }

    fn verify(&self, sh: &mut dyn Shell, dist: &Path) -> Result<(), String> {
        let expected = assets(&self.version, &self.deltas());
        if self.files.len() != expected.len() || expected.iter().any(|file| !self.files.contains_key(file)) {
            return Err("the deployment manifest does not list exactly the release assets".into());
        }
        for (file, digest) in &self.files {
            if updates::sha256(sh, &dist.join(file))? != *digest {
                return Err(format!("{file} changed after notarization; refusing to upload or push"));
            }
        }
        Ok(())
    }

    /// The update feed offers exactly this release's image and its deltas: its version, and for each download its
    /// address, a real signature, its file's length and the version a delta starts from.
    fn check_feed(&self, dist: &Path) -> Result<(), String> {
        let feed = files::read_to_string(dist.join(updates::FEED))?;
        let version = &self.version;
        let length = |file: &str| {
            let path = dist.join(file);
            std::fs::metadata(&path)
                .map(|meta| meta.len().to_string())
                .map_err(|e| format!("{}: {e}", path.display()))
        };
        let releases = term_product::RELEASES;
        let mut expected = vec![(
            updates::image_url(releases, version),
            length(&updates::latest_image_name())?,
            None,
        )];
        for from in self.deltas() {
            let file = updates::delta_name(&from, version);
            expected.push((updates::delta_url(releases, &from, version), length(&file)?, Some(from)));
        }
        let mut offered: Vec<_> = updates::enclosures(&feed)
            .into_iter()
            .filter(|offer| !offer.signature.is_empty())
            .map(|offer| (offer.url, offer.length, offer.delta_from))
            .collect();
        expected.sort();
        offered.sort();
        if feed.contains("DRY-RUN")
            || !feed.contains(&format!("<sparkle:version>{version}</sparkle:version>"))
            || offered != expected
        {
            return Err(format!(
                "the update feed does not offer the notarized image and deltas of {version}"
            ));
        }
        Ok(())
    }
}

/// The files of the release of `version` with delta updates from `deltas`.
fn assets(version: &str, deltas: &[String]) -> Vec<String> {
    let mut assets = vec![
        updates::image_name(version),
        updates::latest_image_name(),
        release::notes_name(version),
        updates::FEED.into(),
        cask::file_name(),
    ];
    assets.extend(deltas.iter().map(|from| updates::delta_name(from, version)));
    assets
}

/// `cargo xtask deploy`. Normal builds and a standalone notarization never change the version; `--again` publishes
/// the version in `Cargo.toml`, published before, anew from HEAD, which only the owner's word allows.
pub(crate) fn deploy(args: &[String]) -> Result<(), String> {
    let [minor, major, again] = flags(args, ["--minor", "--major", "--again"])?;
    if [minor, major, again].into_iter().filter(|flag| *flag).count() > 1 {
        return Err("--minor, --major and --again exclude each other".into());
    }
    let sh: &mut dyn Shell = &mut System;
    let git = Git::at(&root());
    drop_uncommitted_version(sh, &git)?;
    let fp = source::ready(sh, &git)?;
    let siblings = source::siblings_ready(sh, &git)?;
    let origin = git.output(sh, &["remote", "get-url", "origin"])?;
    if !matches!(
        origin.trim(),
        "https://github.com/sventmueller/tapa.git" | "git@github.com:sventmueller/tapa.git"
    ) {
        return Err(format!("origin is {}, expected {REPOSITORY}", origin.trim()));
    }
    let access = sh.stdout(&mut gh(&[
        "api",
        &format!("repos/{REPOSITORY}"),
        "--jq",
        ".permissions.push",
    ]))?;
    if access.trim() != "true" {
        return Err(format!("gh has no write access to {REPOSITORY}"));
    }
    git.output(sh, &["fetch", "origin", "main"])?;
    git.output(sh, &["merge-base", "--is-ancestor", "FETCH_HEAD", "HEAD"])?;
    let dist = root().join("dist");
    let head = git.output(sh, &["rev-parse", "HEAD"])?;
    let current = version()?;
    let pending = pending(&dist, &fp, head.trim(), &current)?;
    let mut deployment = if let Some(pending) = pending {
        println!("resuming deploy {}", pending.version);
        pending.verify(sh, &dist)?;
        pending
    } else if again {
        let tag = format!("v{current}");
        if release_state(sh, &tag)?.as_deref() != Some("false") {
            return Err(format!("{tag} is not a published release; --again publishes one anew"));
        }
        rebuild(sh, &git, &fp, &head, &current)?;
        prepare(sh, &dist, &current, head.trim(), head.trim(), fp, siblings)?
    } else {
        let next = if major {
            following_major(&current)?
        } else if minor {
            following_minor(&current)?
        } else {
            following(&current)?
        };
        let tag = format!("v{next}");
        let tags = git.output(sh, &["tag", "--list", &tag])?;
        let remote = git.output(sh, &["ls-remote", "origin", &format!("refs/tags/{tag}")])?;
        if !tags.trim().is_empty() || !remote.trim().is_empty() {
            return Err(format!("{tag} already exists; refusing to replace a release"));
        }
        build(sh, &git, &fp, &head, &next)?;
        // Written before the version commit, so an interrupted upload/push can resume without a second bump.
        prepare(sh, &dist, &next, head.trim(), "", fp, siblings)?
    };
    let tag = format!("v{}", deployment.version);
    if deployment.again() {
        git.output(sh, &["tag", "--force", &tag, &deployment.commit])?;
    } else {
        commit_version(sh, &git, &mut deployment)?;
        deployment.save(&dist)?;
        ensure_tag(sh, &git, &tag, &deployment.commit)?;
    }
    deployment.check_feed(&dist)?;
    if deployment.again() {
        withdraw(sh, &tag)?;
    }
    stage(sh, &dist, &deployment)?;
    // Do not push if files or source changed during the upload.
    deployment.verify(sh, &dist)?;
    if git.output(sh, &["rev-parse", "HEAD"])?.trim() != deployment.commit {
        return Err("HEAD changed during the upload; nothing was pushed".into());
    }
    source::push(sh, &git, &tag, deployment.again())?;
    publish(sh, &git, &dist, &deployment)?;
    files::remove_file(dist.join(MANIFEST))?;
    println!("published https://github.com/{REPOSITORY}/releases/tag/{tag}");
    crate::tap::update(sh, &git.sibling(crate::tap::TAP), &dist, &deployment.version).map_err(|error| {
        format!("{tag} is published, but its Cask did not reach the tap: {error}; `cargo xtask tap` tries again")
    })
}

/// Writes `next` into `Cargo.toml` and notarizes the release of it, then checks that nothing but the version changed
/// meanwhile; puts the committed version back if either fails.
fn build(sh: &mut dyn Shell, git: &Git, fp: &str, head: &str, next: &str) -> Result<(), String> {
    version::write(sh, git, next)?;
    let built = release::release_version(
        release::Options {
            notarize: true,
            layout: true,
        },
        next,
    )
    .and_then(|_| {
        // A build must not sneak edits into the notarized content, nor may another process move HEAD or the version.
        if source::fingerprint(sh, git, source::Content::WorkingTree)? != fp
            || git.output(sh, &["rev-parse", "HEAD"])? != head
            || version()? != next
        {
            return Err("the source changed while notarizing; nothing was pushed".to_string());
        }
        Ok(())
    });
    if built.is_err() {
        version::restore(sh, git)?;
    }
    built
}

/// Notarizes the version in `Cargo.toml` once more, then checks that the source did not change meanwhile.
fn rebuild(sh: &mut dyn Shell, git: &Git, fp: &str, head: &str, current: &str) -> Result<(), String> {
    release::release_version(
        release::Options {
            notarize: true,
            layout: true,
        },
        current,
    )?;
    if source::fingerprint(sh, git, source::Content::WorkingTree)? != fp
        || git.output(sh, &["rev-parse", "HEAD"])? != head
        || version()? != current
    {
        return Err("the source changed while notarizing; nothing was pushed".into());
    }
    Ok(())
}

/// The deployment of `version`'s notarized files in `dist`, with the stable image beside them and the deltas its feed
/// offers, saved there.
fn prepare(
    sh: &mut dyn Shell,
    dist: &Path,
    version: &str,
    source_commit: &str,
    commit: &str,
    fingerprint: String,
    siblings: BTreeMap<String, String>,
) -> Result<Deployment, String> {
    files::copy(
        dist.join(updates::image_name(version)),
        dist.join(updates::latest_image_name()),
    )?;
    let feed = files::read_to_string(dist.join(updates::FEED))?;
    let deltas: Vec<String> = updates::enclosures(&feed)
        .into_iter()
        .filter_map(|offer| offer.delta_from)
        .collect();
    let mut hashes = BTreeMap::new();
    for file in assets(version, &deltas) {
        hashes.insert(file.clone(), updates::sha256(sh, &dist.join(&file))?);
    }
    let prepared = Deployment {
        version: version.into(),
        source_commit: source_commit.into(),
        commit: commit.into(),
        fingerprint,
        files: hashes,
        siblings,
    };
    prepared.save(dist)?;
    Ok(prepared)
}

/// Whether the release of `tag` is a draft, `true` or `false`, or `None` where there is none.
fn release_state(sh: &mut dyn Shell, tag: &str) -> Result<Option<String>, String> {
    let query = format!(".[] | select(.tagName == \"{tag}\") | .isDraft");
    let state = sh.stdout(&mut gh(&[
        "release",
        "list",
        "--repo",
        REPOSITORY,
        "--limit",
        "1000",
        "--json",
        "tagName,isDraft",
        "--jq",
        &query,
    ]))?;
    Ok(Some(state.trim().to_string()).filter(|state| !state.is_empty()))
}

/// Turns the published release of `tag` back into a draft, so its files are replaced and checked before it is
/// published again; a draft stays as it is.
fn withdraw(sh: &mut dyn Shell, tag: &str) -> Result<(), String> {
    if release_state(sh, tag)?.as_deref() == Some("false") {
        sh.run(&mut gh(&["release", "edit", tag, "--repo", REPOSITORY, "--draft=true"]))?;
    }
    Ok(())
}

fn pending(dist: &Path, fp: &str, head: &str, current: &str) -> Result<Option<Deployment>, String> {
    let file = dist.join(MANIFEST);
    if !file.exists() {
        return Ok(None);
    }
    let deployment: Deployment = serde_json::from_str(&files::read_to_string(&file)?).map_err(|e| e.to_string())?;
    if deployment.fingerprint != fp {
        return Err("a deploy is pending for different content; finish it or remove dist/deployment.json before starting a new deploy".into());
    }
    let next = [
        following(current)?,
        following_minor(current)?,
        following_major(current)?,
    ];
    if (head == deployment.source_commit && next.contains(&deployment.version))
        || (head == deployment.commit && current == deployment.version)
        // Recovery if committing the version succeeded but saving the resulting SHA was interrupted.
        || (deployment.commit.is_empty() && current == deployment.version)
    {
        Ok(Some(deployment))
    } else {
        Err("dist/deployment.json belongs to a different commit; inspect the pending deploy before continuing".into())
    }
}

/// Puts back a raised version that a deploy wrote but did not commit, as an interrupted one leaves it, so the source is
/// clean again; nothing else of the working tree differs from HEAD then.
fn drop_uncommitted_version(sh: &mut dyn Shell, git: &Git) -> Result<(), String> {
    let status = git.output(sh, &["status", "--porcelain"])?;
    let only_version = !status.trim().is_empty()
        && status
            .lines()
            .all(|line| line.get(3..).is_some_and(|path| version::FILES.contains(&path)));
    if only_version
        && source::fingerprint(sh, git, source::Content::WorkingTree)?
            == source::fingerprint(sh, git, source::Content::Head)?
    {
        version::restore(sh, git)?;
    }
    Ok(())
}

fn commit_version(sh: &mut dyn Shell, git: &Git, deployment: &mut Deployment) -> Result<(), String> {
    let head = git.output(sh, &["rev-parse", "HEAD"])?;
    if head.trim() == deployment.source_commit {
        version::write(sh, git, &deployment.version)?;
        let mut add = vec!["add", "--"];
        add.extend(version::FILES);
        git.output(sh, &add)?;
        let message = format!("Release {NAME} {}", deployment.version);
        let mut commit = vec!["commit", "-m", &message, "--"];
        commit.extend(version::FILES);
        if let Err(error) = git.output(sh, &commit) {
            // Undo only our own version edit after, for example, a failed commit hook or signing request.
            let manifest = files::read_to_string(git.dir().join(version::MANIFEST))?;
            if git.output(sh, &["rev-parse", "HEAD"])? == head
                && version::of_manifest(&manifest) == Some(deployment.version.as_str())
            {
                version::restore(sh, git)?;
            }
            return Err(error);
        }
    }
    let parent = git.output(sh, &["rev-parse", "HEAD^"])?;
    let changed = git.output(sh, &["diff", "--name-only", "HEAD^", "HEAD"])?;
    let manifest = git.output(sh, &["show", &format!("HEAD:{}", version::MANIFEST)])?;
    if parent.trim() != deployment.source_commit
        || !changed.lines().eq(version::FILES)
        || version::of_manifest(&manifest) != Some(deployment.version.as_str())
    {
        return Err(
            "the release commit must change only the version to the notarized one above its original source".into(),
        );
    }
    deployment.commit = git.output(sh, &["rev-parse", "HEAD"])?.trim().into();
    if source::ready(sh, git)? != deployment.fingerprint {
        return Err("the release commit changed the notarized content; nothing was pushed".into());
    }
    Ok(())
}

fn ensure_tag(sh: &mut dyn Shell, git: &Git, tag: &str, commit: &str) -> Result<(), String> {
    let listed = git.output(sh, &["tag", "--list", tag])?;
    if listed.trim().is_empty() {
        git.output(sh, &["tag", tag, commit])?;
    } else if git
        .output(sh, &["rev-parse", &format!("refs/tags/{tag}^{{commit}}")])?
        .trim()
        != commit
    {
        return Err(format!("{tag} points at another commit; refusing to replace it"));
    }
    Ok(())
}

pub(crate) fn gh(args: &[&str]) -> Command {
    let mut command = Command::new("gh");
    command.args(args).current_dir(root());
    command
}

fn stage(sh: &mut dyn Shell, dist: &Path, deployment: &Deployment) -> Result<(), String> {
    let tag = format!("v{}", deployment.version);
    match release_state(sh, &tag)?.as_deref() {
        Some("false") => return Err(format!("{tag} is already published; refusing to replace its assets")),
        Some("true") => drop_stale_assets(sh, &tag, deployment)?,
        None => {
            sh.run(
                gh(&[
                    "release",
                    "create",
                    &tag,
                    "--repo",
                    REPOSITORY,
                    "--draft",
                    "--target",
                    "main",
                    "--title",
                    &format!("{NAME} {}", deployment.version),
                    "--notes-file",
                ])
                .arg(dist.join(release::notes_name(&deployment.version))),
            )?;
        }
        Some(other) => return Err(format!("unexpected draft status {other:?}")),
    }
    let mut upload = gh(&["release", "upload", &tag, "--repo", REPOSITORY, "--clobber"]);
    for file in deployment.files.keys() {
        upload.arg(dist.join(file));
    }
    upload.arg(dist.join(MANIFEST));
    sh.run(&mut upload)
}

/// Removes the files of the draft of `tag` that `deployment` does not upload, such as a delta from a version no longer
/// among the last published, which a deploy before left there; publishing wants the draft to hold exactly these.
fn drop_stale_assets(sh: &mut dyn Shell, tag: &str, deployment: &Deployment) -> Result<(), String> {
    let listed = sh.stdout(&mut gh(&[
        "release",
        "view",
        tag,
        "--repo",
        REPOSITORY,
        "--json",
        "assets",
        "--jq",
        ".assets[].name",
    ]))?;
    for name in listed.lines().map(str::trim).filter(|name| !name.is_empty()) {
        if name != MANIFEST && !deployment.files.contains_key(name) {
            sh.run(&mut gh(&[
                "release",
                "delete-asset",
                tag,
                name,
                "--repo",
                REPOSITORY,
                "--yes",
            ]))?;
        }
    }
    Ok(())
}

/// Publishes the draft as latest, once origin's main is the release commit, so latest never moves backwards, and every
/// file of the draft has the checksum of its notarized original.
fn publish(sh: &mut dyn Shell, git: &Git, dist: &Path, deployment: &Deployment) -> Result<(), String> {
    let tag = format!("v{}", deployment.version);
    let main = git.output(sh, &["ls-remote", "origin", "refs/heads/main"])?;
    if main.split_whitespace().next() != Some(deployment.commit.as_str()) {
        return Err(format!("origin's main is not the release commit; {tag} stays a draft"));
    }
    let mut expected: BTreeMap<String, String> = deployment
        .files
        .iter()
        .map(|(file, digest)| (file.clone(), format!("sha256:{digest}")))
        .collect();
    let manifest = updates::sha256(sh, &dist.join(MANIFEST))?;
    expected.insert(MANIFEST.into(), format!("sha256:{manifest}"));
    let listed = sh.stdout(&mut gh(&[
        "release",
        "view",
        &tag,
        "--repo",
        REPOSITORY,
        "--json",
        "isDraft,assets",
        "--jq",
        r#"(.isDraft | tostring), (.assets[] | "\(.digest) \(.name)")"#,
    ]))?;
    let mut lines = listed.lines();
    if lines.next() != Some("true") {
        return Err(format!("{tag} is no longer a draft; refusing to publish it again"));
    }
    let uploaded: BTreeMap<String, String> = lines
        .filter_map(|line| line.split_once(' '))
        .map(|(digest, file)| (file.into(), digest.into()))
        .collect();
    if uploaded != expected {
        return Err(format!(
            "the draft's files differ from the notarized ones; {tag} stays a draft"
        ));
    }
    sh.run(&mut gh(&[
        "release",
        "edit",
        &tag,
        "--repo",
        REPOSITORY,
        "--target",
        &deployment.commit,
        "--draft=false",
        "--latest",
    ]))
}

#[cfg(test)]
#[path = "deploy_tests.rs"]
mod tests;
