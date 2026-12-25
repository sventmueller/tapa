//! Deploy: test, notarize locally, stage every asset in a draft, atomically push the version and tag, then publish the
//! draft once GitHub holds exactly the notarized files.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use term_product::NAME;

use crate::error::report_cleanup;
use crate::source::{self, Git};
use crate::*;

pub(crate) const REPOSITORY: &str = github_path(term_product::REPOSITORY);

/// Another address than one on GitHub fails the build.
#[expect(
    clippy::panic,
    reason = "evaluated at compile time, where a panic is the build's error"
)]
const fn github_path(address: &'static str) -> &'static str {
    let prefix = b"https://github.com/";
    let bytes = address.as_bytes();
    assert!(bytes.len() > prefix.len(), "the repository is not on GitHub");
    let mut at = 0;
    while at < prefix.len() {
        assert!(bytes[at] == prefix[at], "the repository is not on GitHub");
        at += 1;
    }
    match std::str::from_utf8(bytes.split_at(prefix.len()).1) {
        Ok(path) => path,
        Err(_) => panic!("the repository's address is not UTF-8"),
    }
}
/// Runs the deploy in a session of its own and returns at once.
const BACKGROUND: &str = "--background";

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
    /// A published version published anew from a later commit, which needs no version commit.
    fn again(&self) -> bool {
        self.commit == self.source_commit
    }

    fn save(&self, dist: &Path) -> Result<(), Error> {
        let json = serde_json::to_vec_pretty(self).map_err(|e| Error::parse(MANIFEST, e))?;
        files::write(dist.join(MANIFEST), json)
    }

    fn deltas(&self) -> Vec<(Processor, String)> {
        self.files
            .keys()
            .filter_map(|file| updates::delta_source(file, &self.version))
            .map(|(processor, from)| (processor, from.to_string()))
            .collect()
    }

    fn verify(&self, sh: &mut dyn Shell, dist: &Path) -> Result<(), Error> {
        let expected = assets(&self.version, &self.deltas());
        if self.files.len() != expected.len() || expected.iter().any(|file| !self.files.contains_key(file)) {
            return Err("the deployment manifest does not list exactly the release assets".into());
        }
        for (file, digest) in &self.files {
            if updates::sha256(sh, &dist.join(file))? != *digest {
                return Err(format!("{file} changed after notarization; refusing to upload or push").into());
            }
        }
        Ok(())
    }

    fn check_feed(&self, dist: &Path) -> Result<(), Error> {
        let release = updates::offered(&files::read_to_string(dist.join(updates::FEED))?)?;
        let mut complete = release.version == self.version && release.items.len() == Processor::ALL.len();
        for (item, processor) in release.items.into_iter().zip(Processor::ALL) {
            complete = complete && self.offers(dist, item, processor)?;
        }
        if !complete {
            return Err(format!(
                "the update feed does not offer the notarized images and deltas of {}",
                self.version
            )
            .into());
        }
        Ok(())
    }

    /// Whether the feed's `item` offers the Macs with `processor`, and no others where it can say so, exactly its files.
    fn offers(&self, dist: &Path, item: updates::Item, processor: Processor) -> Result<bool, Error> {
        let version = &self.version;
        let length = |file: &str| {
            let path = dist.join(file);
            files::metadata(&path).map(|meta| meta.len().to_string())
        };
        let releases = term_product::RELEASES;
        let mut expected = vec![(
            updates::image_url(releases, version, processor),
            length(&updates::image_name(version, processor))?,
            None,
        )];
        for (_, from) in self.deltas().into_iter().filter(|(of, _)| *of == processor) {
            let file = updates::delta_name(&from, version, processor);
            expected.push((
                updates::delta_url(releases, &from, version, processor),
                length(&file)?,
                Some(from),
            ));
        }
        let mut offered: Vec<_> = item
            .enclosures
            .into_iter()
            .filter(|offer| !offer.signature.is_empty() && !offer.signature.starts_with("DRY-RUN"))
            .map(|offer| (offer.url, offer.length, offer.delta_from))
            .collect();
        expected.sort();
        offered.sort();
        let hardware = (processor == Processor::AppleSilicon).then_some(updates::APPLE_SILICON_ONLY);
        Ok(offered == expected && item.hardware.as_deref() == hardware)
    }
}

fn assets(version: &str, deltas: &[(Processor, String)]) -> Vec<String> {
    let mut assets = vec![release::notes_name(version), updates::FEED.into(), cask::file_name()];
    for processor in Processor::ALL {
        assets.push(updates::image_name(version, processor));
        assets.push(updates::latest_image_name(processor));
    }
    assets.extend(
        deltas
            .iter()
            .map(|(processor, from)| updates::delta_name(from, version, *processor)),
    );
    assets
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Options {
    pub(crate) minor: bool,
    pub(crate) major: bool,
    /// Publishes the version in `Cargo.toml` anew from HEAD; only on the owner's word.
    pub(crate) again: bool,
    /// Notarizes without `make check`, the coverage floors, the self-test scenarios and the fuzz targets; only on the owner's word.
    pub(crate) skip_checks: bool,
}

impl Options {
    fn parse(args: &[String]) -> Result<Options, Error> {
        let [minor, major, again, skip_checks] = flags(args, ["--minor", "--major", "--again", "--skip-checks"])?;
        if [minor, major, again].into_iter().filter(|flag| *flag).count() > 1 {
            return Err("--minor, --major and --again exclude each other".into());
        }
        Ok(Options {
            minor,
            major,
            again,
            skip_checks,
        })
    }

    fn next(&self, current: &str) -> Result<String, Error> {
        Ok(if self.major {
            following_major(current)?
        } else if self.minor {
            following_minor(current)?
        } else {
            following(current)?
        })
    }
}

pub(crate) struct Host<'a> {
    pub(crate) sh: &'a mut dyn Shell,
    pub(crate) git: Git,
    pub(crate) dist: PathBuf,
    pub(crate) notarize: &'a mut dyn FnMut(&mut dyn Shell, &str) -> Result<(), Error>,
}

/// Normal builds and a standalone notarization never change the version.
pub(crate) fn deploy(args: &[String]) -> Result<(), Error> {
    let (own, rest): (Vec<&String>, Vec<&String>) = args
        .iter()
        .partition(|arg| [BACKGROUND, detached::WORKER].contains(&arg.as_str()));
    let rest: Vec<String> = rest.into_iter().cloned().collect();
    let options = Options::parse(&rest)?;
    if let Some(own) = own.first() {
        let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
        return if *own == BACKGROUND {
            detached::start(&rest)
        } else {
            detached::work(&rest)
        };
    }
    let mut notarize = |sh: &mut dyn Shell, version: &str| {
        let options = release::Options {
            notarize: true,
            layout: true,
        };
        release::release_version(sh, options, version).map(|_| ())
    };
    run(
        &mut Host {
            sh: &mut System,
            git: Git::at(&root()),
            dist: root().join("dist"),
            notarize: &mut notarize,
        },
        options,
    )
}

pub(crate) fn run(host: &mut Host, options: Options) -> Result<(), Error> {
    drop_uncommitted_version(host.sh, &host.git)?;
    let fp = source::ready(host.sh, &host.git)?;
    let siblings = source::siblings_ready(host.sh, &host.git)?;
    check_origin(host.sh, &host.git)?;
    let head = host.git.output(host.sh, &["rev-parse", "HEAD"])?.trim().to_string();
    let mut deployment = deployment(host, options, fp, siblings, &head)?;
    ship(host, &mut deployment)
}

fn check_origin(sh: &mut dyn Shell, git: &Git) -> Result<(), Error> {
    let origin = git.output(sh, &["remote", "get-url", "origin"])?;
    let expected = [
        format!("{}.git", term_product::REPOSITORY),
        format!("git@github.com:{REPOSITORY}.git"),
    ];
    if !expected.iter().any(|address| address == origin.trim()) {
        return Err(format!("origin is {}, expected {REPOSITORY}", origin.trim()).into());
    }
    let access = sh.stdout(&mut gh(&[
        "api",
        &format!("repos/{REPOSITORY}"),
        "--jq",
        ".permissions.push",
    ]))?;
    if access.trim() != "true" {
        return Err(format!("gh has no write access to {REPOSITORY}").into());
    }
    git.output(sh, &["fetch", "origin", "main"])?;
    git.output(sh, &["merge-base", "--is-ancestor", "FETCH_HEAD", "HEAD"])
        .context("origin's main has commits HEAD lacks; pull them first")?;
    Ok(())
}

fn deployment(
    host: &mut Host,
    options: Options,
    fp: String,
    siblings: BTreeMap<String, String>,
    head: &str,
) -> Result<Deployment, Error> {
    let current = version::current(host.git.dir())?;
    if let Some(pending) = pending(&host.dist, &fp, head, &current)? {
        println!("resuming deploy {}", pending.version);
        pending.verify(host.sh, &host.dist)?;
        return Ok(pending);
    }
    let (version, commit) = if options.again {
        let tag = format!("v{current}");
        if release_state(host.sh, &tag)?.as_deref() != Some("false") {
            return Err(format!("{tag} is not a published release; --again publishes one anew").into());
        }
        (current, head)
    } else {
        let next = options.next(&current)?;
        let tag = format!("v{next}");
        let tags = host.git.output(host.sh, &["tag", "--list", &tag])?;
        let remote = host
            .git
            .output(host.sh, &["ls-remote", "origin", &format!("refs/tags/{tag}")])?;
        if !tags.trim().is_empty() || !remote.trim().is_empty() {
            return Err(format!("{tag} already exists; refusing to replace a release").into());
        }
        (next, "")
    };
    if options.skip_checks {
        println!(
            "not running make check, the coverage floors, the self-test scenarios and the fuzz targets, as --skip-checks asks"
        );
    } else {
        check(host.sh, host.git.dir())?;
        if source::fingerprint(host.sh, &host.git, source::Content::WorkingTree)? != fp {
            return Err("make check changed the source; commit what it wrote, then deploy again".into());
        }
    }
    notarized(host, &fp, head, &version, !options.again)?;
    // Written before the version commit, so an interrupted upload/push can resume without a second bump.
    prepare(host.sh, &host.dist, &version, head, commit, fp, siblings)
}

const CHECK_HINT: &str = "a deploy notarizes only what passes; fix it, or on the owner's word pass --skip-checks";

/// How long each fuzz target of the app's parsers runs before a release.
const FUZZ_SECONDS: &str = "FUZZ_SECONDS=20";

fn check(sh: &mut dyn Shell, dir: &Path) -> Result<(), Error> {
    println!("running make check, the coverage floors, the self-test scenarios and the fuzz targets before notarizing");
    sh.run(Command::new("make").arg("check").current_dir(dir))
        .with_context(|| format!("make check failed; {CHECK_HINT}"))?;
    sh.run(&mut xtask(dir, &["coverage", "--check"]))
        .with_context(|| format!("the coverage fell below its floors; {CHECK_HINT}"))?;
    sh.run(&mut xtask(dir, &["selftest-suite"]))
        .with_context(|| format!("a self-test scenario failed; {CHECK_HINT}"))?;
    sh.run(Command::new("make").args(["fuzz", FUZZ_SECONDS]).current_dir(dir))
        .with_context(|| format!("a fuzz target found a crash; {CHECK_HINT}"))
}

fn xtask(dir: &Path, args: &[&str]) -> Command {
    let xtask = std::env::current_exe().unwrap_or_else(|_| "xtask".into());
    let mut command = Command::new(xtask);
    command.current_dir(dir).args(args);
    command
}

fn notarized(host: &mut Host, fp: &str, head: &str, version: &str, raise: bool) -> Result<(), Error> {
    if raise {
        version::write(host.sh, &host.git, version)?;
    }
    let built = (host.notarize)(&mut *host.sh, version).and_then(|()| {
        // A build must not sneak edits into the notarized content, nor may another process move HEAD or the version.
        if source::fingerprint(host.sh, &host.git, source::Content::WorkingTree)? != fp
            || host.git.output(host.sh, &["rev-parse", "HEAD"])?.trim() != head
            || version::current(host.git.dir())? != version
        {
            return Err("the source changed while notarizing; nothing was pushed".into());
        }
        Ok(())
    });
    if raise && built.is_err() {
        report_cleanup(
            "putting the committed version back",
            version::restore(host.sh, &host.git),
        );
    }
    built
}

fn ship(host: &mut Host, deployment: &mut Deployment) -> Result<(), Error> {
    let (sh, git, dist) = (&mut *host.sh, &host.git, host.dist.as_path());
    let tag = format!("v{}", deployment.version);
    if is_out(sh, git, dist, deployment)? {
        println!("{tag} was published already; only what follows the release is left");
        return finish(sh, git, dist, deployment);
    }
    if deployment.again() {
        git.output(sh, &["tag", "--force", &tag, &deployment.commit])?;
    } else {
        commit_version(sh, git, deployment)?;
        deployment.save(dist)?;
        ensure_tag(sh, git, &tag, &deployment.commit)?;
    }
    deployment.check_feed(dist)?;
    if deployment.again() {
        withdraw(sh, &tag)?;
    }
    stage(sh, dist, deployment)?;
    // Do not push if files or source changed during the upload.
    deployment.verify(sh, dist)?;
    if git.output(sh, &["rev-parse", "HEAD"])?.trim() != deployment.commit {
        return Err("HEAD changed during the upload; nothing was pushed".into());
    }
    source::push(sh, git, &tag, deployment.again())?;
    publish(sh, git, dist, deployment)?;
    finish(sh, git, dist, deployment)
}

/// Whether an earlier run published this very deployment and broke off before it forgot it.
fn is_out(sh: &mut dyn Shell, git: &Git, dist: &Path, deployment: &Deployment) -> Result<bool, Error> {
    let tag = format!("v{}", deployment.version);
    // Without its commit the deployment cannot have been pushed.
    if deployment.commit.is_empty() || release_state(sh, &tag)?.as_deref() != Some("false") {
        return Ok(false);
    }
    let holds = Uploaded::read(sh, &tag)?.files == expected(sh, dist, deployment)?;
    Ok(holds && origin_main(sh, git)?.as_deref() == Some(deployment.commit.as_str()))
}

fn finish(sh: &mut dyn Shell, git: &Git, dist: &Path, deployment: &Deployment) -> Result<(), Error> {
    let tag = format!("v{}", deployment.version);
    files::remove_file(dist.join(MANIFEST))?;
    println!("published https://github.com/{REPOSITORY}/releases/tag/{tag}");
    crate::tap::update(sh, &git.sibling(crate::tap::TAP), dist, &deployment.version).with_context(|| {
        format!("{tag} is published, but its Cask did not reach the tap, which `cargo xtask tap` tries again")
    })
}

fn prepare(
    sh: &mut dyn Shell,
    dist: &Path,
    version: &str,
    source_commit: &str,
    commit: &str,
    fingerprint: String,
    siblings: BTreeMap<String, String>,
) -> Result<Deployment, Error> {
    for processor in Processor::ALL {
        files::copy(
            dist.join(updates::image_name(version, processor)),
            dist.join(updates::latest_image_name(processor)),
        )?;
    }
    let feed = files::read_to_string(dist.join(updates::FEED))?;
    let deltas: Vec<(Processor, String)> = Processor::ALL
        .into_iter()
        .zip(updates::offered(&feed)?.items)
        .flat_map(|(processor, item)| {
            let from = item.enclosures.into_iter().filter_map(|offer| offer.delta_from);
            from.map(move |from| (processor, from))
        })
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

/// `true` or `false`, or `None` where there is no release.
fn release_state(sh: &mut dyn Shell, tag: &str) -> Result<Option<String>, Error> {
    let state = releases(sh, &format!(".[] | select(.tag_name == \"{tag}\") | .draft"))?;
    Ok(Some(state.trim().to_string()).filter(|state| !state.is_empty()))
}

/// Read page by page, so that no release is missed.
pub(crate) fn releases(sh: &mut dyn Shell, jq: &str) -> Result<String, Error> {
    sh.stdout(&mut gh(&[
        "api",
        "--paginate",
        &format!("repos/{REPOSITORY}/releases?per_page=100"),
        "--jq",
        jq,
    ]))
}

/// Back to a draft, so its files are replaced and checked before it is published again.
fn withdraw(sh: &mut dyn Shell, tag: &str) -> Result<(), Error> {
    if release_state(sh, tag)?.as_deref() == Some("false") {
        sh.run(&mut gh(&["release", "edit", tag, "--repo", REPOSITORY, "--draft=true"]))?;
    }
    Ok(())
}

fn pending(dist: &Path, fp: &str, head: &str, current: &str) -> Result<Option<Deployment>, Error> {
    let file = dist.join(MANIFEST);
    if !file.exists() {
        return Ok(None);
    }
    let deployment: Deployment = serde_json::from_str(&files::read_to_string(&file)?)
        .map_err(|e| Error::parse(file.display().to_string(), e))?;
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

/// An interrupted deploy leaves the raised version uncommitted.
fn drop_uncommitted_version(sh: &mut dyn Shell, git: &Git) -> Result<(), Error> {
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

fn commit_version(sh: &mut dyn Shell, git: &Git, deployment: &mut Deployment) -> Result<(), Error> {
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
                && version::of_manifest(&manifest).as_deref() == Some(deployment.version.as_str())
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
        || version::of_manifest(&manifest).as_deref() != Some(deployment.version.as_str())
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

fn ensure_tag(sh: &mut dyn Shell, git: &Git, tag: &str, commit: &str) -> Result<(), Error> {
    let listed = git.output(sh, &["tag", "--list", tag])?;
    if listed.trim().is_empty() {
        git.output(sh, &["tag", tag, commit])?;
    } else if git
        .output(sh, &["rev-parse", &format!("refs/tags/{tag}^{{commit}}")])?
        .trim()
        != commit
    {
        return Err(format!("{tag} points at another commit; refusing to replace it").into());
    }
    Ok(())
}

pub(crate) fn gh(args: &[&str]) -> Command {
    let mut command = Command::new("gh");
    command.args(args).current_dir(root());
    command
}

fn stage(sh: &mut dyn Shell, dist: &Path, deployment: &Deployment) -> Result<(), Error> {
    let tag = format!("v{}", deployment.version);
    match release_state(sh, &tag)?.as_deref() {
        Some("false") => return Err(format!("{tag} is already published; refusing to replace its assets").into()),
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
        Some(other) => return Err(format!("unexpected draft status {other:?}").into()),
    }
    let mut upload = gh(&["release", "upload", &tag, "--repo", REPOSITORY, "--clobber"]);
    for file in deployment.files.keys() {
        upload.arg(dist.join(file));
    }
    upload.arg(dist.join(MANIFEST));
    sh.run(&mut upload)
}

/// Publishing wants the draft to hold exactly the files `deployment` uploads.
fn drop_stale_assets(sh: &mut dyn Shell, tag: &str, deployment: &Deployment) -> Result<(), Error> {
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

fn origin_main(sh: &mut dyn Shell, git: &Git) -> Result<Option<String>, Error> {
    let main = git.output(sh, &["ls-remote", "origin", "refs/heads/main"])?;
    Ok(main.split_whitespace().next().map(str::to_string))
}

/// The files a release of `deployment` holds, with their digests as GitHub names them.
fn expected(sh: &mut dyn Shell, dist: &Path, deployment: &Deployment) -> Result<BTreeMap<String, String>, Error> {
    let mut expected: BTreeMap<String, String> = deployment
        .files
        .iter()
        .map(|(file, digest)| (file.clone(), format!("sha256:{digest}")))
        .collect();
    let manifest = updates::sha256(sh, &dist.join(MANIFEST))?;
    expected.insert(MANIFEST.into(), format!("sha256:{manifest}"));
    Ok(expected)
}

/// What GitHub holds of a release.
struct Uploaded {
    draft: bool,
    files: BTreeMap<String, String>,
}

impl Uploaded {
    fn read(sh: &mut dyn Shell, tag: &str) -> Result<Uploaded, Error> {
        let listed = sh.stdout(&mut gh(&[
            "release",
            "view",
            tag,
            "--repo",
            REPOSITORY,
            "--json",
            "isDraft,assets",
            "--jq",
            r#"(.isDraft | tostring), (.assets[] | "\(.digest) \(.name)")"#,
        ]))?;
        let mut lines = listed.lines();
        Ok(Uploaded {
            draft: lines.next() == Some("true"),
            files: lines
                .filter_map(|line| line.split_once(' '))
                .map(|(digest, file)| (file.into(), digest.into()))
                .collect(),
        })
    }
}

/// Only once origin's main is the release commit, so latest never moves backwards.
fn publish(sh: &mut dyn Shell, git: &Git, dist: &Path, deployment: &Deployment) -> Result<(), Error> {
    let tag = format!("v{}", deployment.version);
    if origin_main(sh, git)?.as_deref() != Some(deployment.commit.as_str()) {
        return Err(format!("origin's main is not the release commit; {tag} stays a draft").into());
    }
    let uploaded = Uploaded::read(sh, &tag)?;
    if !uploaded.draft {
        return Err(format!("{tag} is no longer a draft; refusing to publish it again").into());
    }
    if uploaded.files != expected(sh, dist, deployment)? {
        return Err(format!("the draft's files differ from the notarized ones; {tag} stays a draft").into());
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

#[cfg(test)]
#[path = "deploy_run_tests.rs"]
mod run_tests;
