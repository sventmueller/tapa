//! Whole deploys against real git in a scratch folder, with stand-ins for GitHub, the checks, the tap and the
//! notarized build: the order of the steps and what stops a deploy before it pushes or publishes.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use super::*;
use crate::shell::fake::{Answer, Call, Fake, for_real};

const TAP_ORIGIN: &str = "https://github.com/sventmueller/homebrew-tap.git";

#[derive(Default)]
struct GitHub {
    drafts: BTreeMap<String, bool>,
    assets: BTreeMap<String, BTreeMap<String, String>>,
    /// How many uploads fail before one succeeds.
    failing_uploads: usize,
    /// How many publications go through while `gh` reports a failure, as after a lost answer.
    unanswered_publications: usize,
    /// GitHub names another checksum for the feed than the one uploaded.
    tampered: bool,
    failing_check: bool,
    /// `make check` writes a file into the checkout, as a formatter would.
    writing_check: bool,
}

impl GitHub {
    fn listed(&self, jq: &str) -> String {
        match jq.split('"').nth(1) {
            Some(tag) => self
                .drafts
                .get(tag)
                .map(|draft| format!("{draft}\n"))
                .unwrap_or_default(),
            None => self
                .drafts
                .iter()
                .filter(|(_, draft)| !**draft)
                .map(|(tag, _)| format!("{tag}\n"))
                .collect(),
        }
    }

    fn release(&mut self, call: &Call) -> Answer {
        let tag = call.args[2].clone();
        match call.args[1].as_str() {
            "create" => {
                self.drafts.insert(tag.clone(), true);
                self.assets.insert(tag, BTreeMap::new());
            }
            "upload" if self.failing_uploads > 0 => {
                self.failing_uploads -= 1;
                return (1, String::new());
            }
            "upload" => {
                let files = self.assets.entry(tag).or_default();
                for path in call.args.iter().filter(|arg| arg.starts_with('/')) {
                    let name = Path::new(path).file_name().unwrap().to_string_lossy().into_owned();
                    files.insert(name, digest(Path::new(path)));
                }
            }
            "view" => return (0, self.view(&tag, call)),
            "edit" if call.has(&["--draft=false"]) => {
                self.drafts.insert(tag, false);
                if self.unanswered_publications > 0 {
                    self.unanswered_publications -= 1;
                    return (1, String::new());
                }
            }
            "edit" if call.has(&["--draft=true"]) => {
                self.drafts.insert(tag, true);
            }
            "delete-asset" => {
                self.assets.entry(tag).or_default().remove(&call.args[3]);
            }
            _ => panic!("GitHub does not know {call}"),
        }
        (0, String::new())
    }

    fn view(&self, tag: &str, call: &Call) -> String {
        let files = self.assets.get(tag).cloned().unwrap_or_default();
        let jq = call.after("--jq").unwrap_or_default();
        if call.after("--json") == Some("isDraft,assets") {
            let listed: String = files
                .iter()
                .map(|(name, digest)| {
                    let digest = if self.tampered && name == updates::FEED {
                        "other"
                    } else {
                        digest
                    };
                    format!("sha256:{digest} {name}\n")
                })
                .collect();
            format!("{}\n{listed}", self.drafts[tag])
        } else if jq == ".assets[].name" {
            files.keys().map(|name| format!("{name}\n")).collect()
        } else {
            let name = jq.split('"').nth(1).unwrap();
            files
                .get(name)
                .map(|digest| format!("sha256:{digest}\n"))
                .unwrap_or_default()
        }
    }
}

fn digest(path: &Path) -> String {
    let (_, listed) = for_real(Command::new("shasum").args(["-a", "256"]).arg(path));
    listed.split_whitespace().next().unwrap().to_string()
}

/// Git and shasum run for real, except what names origin and what goes to the tap; any other program fails the test.
fn answer(github: &RefCell<GitHub>, cmd: &Command, call: &Call) -> Answer {
    let tap = call.runs("git")
        && call
            .args
            .get(1)
            .is_some_and(|dir| Path::new(dir).ends_with(crate::tap::TAP));
    if call.git(&["remote", "get-url", "origin"]) {
        let origin = if tap {
            TAP_ORIGIN.to_string()
        } else {
            format!("{}.git", term_product::REPOSITORY)
        };
        return (0, format!("{origin}\n"));
    }
    if tap {
        return (0, String::new());
    }
    if call.runs("git") || call.runs("shasum") {
        return for_real(cmd);
    }
    let mut github = github.borrow_mut();
    if call.is("gh", &["api", "--paginate"]) {
        (0, github.listed(call.after("--jq").unwrap()))
    } else if call.is("gh", &["api"]) {
        (0, "true\n".into())
    } else if call.is("gh", &["release"]) {
        github.release(call)
    } else if call.is("make", &["check"]) {
        if github.writing_check {
            files::write(cmd.get_current_dir().unwrap().join("formatted.rs"), "fn main() {}\n").unwrap();
        }
        (if github.failing_check { 2 } else { 0 }, String::new())
    } else if call.args == ["coverage", "--check"]
        || call.args == ["selftest-suite"]
        || call.is("make", &["fuzz"])
        || call.is("brew", &["style"])
        || call.is("xcrun", &["notarytool"])
    {
        (0, String::new())
    } else {
        panic!("a deploy does not run {call}")
    }
}

/// A checkout at 0.1.0 pushed to its origin, with clean siblings, the tap beside it and an empty `dist`.
struct Scene {
    dir: PathBuf,
    git: Git,
    dist: PathBuf,
}

impl Scene {
    fn new(name: &str) -> Scene {
        let (dir, git) = source::tests::repository(name);
        git.output(&mut System, &["push", "--quiet", "origin", source::BRANCH])
            .unwrap();
        for sibling in source::SIBLINGS {
            source::tests::sibling(&dir, &git, sibling);
        }
        files::create_dir_all(dir.join(crate::tap::TAP).join("Casks")).unwrap();
        let dist = dir.join("dist");
        files::create_dir_all(&dist).unwrap();
        Scene { dir, git, dist }
    }

    /// Deploys as `options` ask; `notarize` stands in for the notarized build.
    fn deploy(
        &self,
        sh: &mut dyn Shell,
        notarize: &mut dyn FnMut(&mut dyn Shell, &str) -> Result<(), Error>,
        options: Options,
    ) -> Result<(), Error> {
        run(
            &mut Host {
                sh,
                git: self.git.clone(),
                dist: self.dist.clone(),
                notarize,
            },
            options,
        )
    }

    fn version(&self) -> String {
        version::current(self.git.dir()).unwrap()
    }

    fn origin(&self) -> String {
        self.git.output(&mut System, &["ls-remote", "origin"]).unwrap()
    }

    fn release_commits(&self, version: &str) -> usize {
        let subjects = self.git.output(&mut System, &["log", "--format=%s"]).unwrap();
        subjects
            .lines()
            .filter(|subject| *subject == format!("Release {NAME} {version}"))
            .count()
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            files::remove_dir_all(&self.dir).unwrap();
        }
    }
}

fn notarized_release(sh: &mut dyn Shell, dist: &Path, version: &str) -> Result<(), Error> {
    sh.run(Command::new("xcrun").args(["notarytool", "submit", "stand-in"]))?;
    let images = Processor::ALL.map(|processor| dist.join(updates::image_name(version, processor)));
    for (image, processor) in images.iter().zip(Processor::ALL) {
        files::write(image, format!("image of {version} for {}", processor.arch()))?;
    }
    files::write(dist.join(release::notes_name(version)), "- New.\n")?;
    let signatures = images.each_ref().map(|image| {
        let length = std::fs::metadata(image).unwrap().len();
        format!("sparkle:edSignature=\"c2ln\" length=\"{length}\"")
    });
    let downloads: Vec<updates::Download> = Processor::ALL
        .into_iter()
        .zip(&signatures)
        .map(|(processor, signature)| updates::Download {
            processor,
            url: updates::image_url(term_product::RELEASES, version, processor),
            signature,
            deltas: Vec::new(),
        })
        .collect();
    let feed = updates::appcast(&updates::Entry {
        version,
        date: "Sun, 06 Dec 2026 12:00:00 +0000",
        notes: &[("en".into(), "- New.\n".into())],
        downloads: &downloads,
    })?;
    files::write(dist.join(updates::FEED), feed)?;
    let cask = cask::cask(&cask::Release {
        version,
        arm: &updates::sha256(sh, &images[0])?,
        intel: &updates::sha256(sh, &images[1])?,
        releases: term_product::RELEASES,
        homepage: term_product::HOMEPAGE,
    });
    files::write(dist.join(cask::file_name()), cask)
}

fn is_publication(call: &Call) -> bool {
    call.is("gh", &["release", "edit"]) && call.has(&["--draft=false"])
}

fn is_push(call: &Call) -> bool {
    call.git(&["push", "--atomic"])
}

#[test]
fn a_deploy_tests_notarizes_commits_uploads_pushes_and_only_then_publishes() {
    let scene = Scene::new("deploy-run-order");
    let github = RefCell::new(GitHub::default());
    let mut sh = Fake::new(|cmd: &Command, call: &Call| answer(&github, cmd, call));
    let built = Cell::new(0);
    let mut notarize = |sh: &mut dyn Shell, version: &str| {
        built.set(built.get() + 1);
        notarized_release(sh, &scene.dist, version)
    };
    scene.deploy(&mut sh, &mut notarize, Options::default()).unwrap();

    let at = |wanted: &dyn Fn(&Call) -> bool| sh.position(wanted).expect("every step ran");
    let steps = [
        at(&|c| c.is("make", &["check"])),
        at(&|c| c.args == ["coverage", "--check"]),
        at(&|c| c.args == ["selftest-suite"]),
        at(&|c| c.is("make", &["fuzz"])),
        at(&|c| c.is("xcrun", &["notarytool", "submit"])),
        at(&|c| c.git(&["commit"])),
        at(&|c| c.is("gh", &["release", "create", "v0.1.1"])),
        at(&|c| c.is("gh", &["release", "upload", "v0.1.1"])),
        at(&is_push),
        at(&is_publication),
        at(&|c| c.is("brew", &["style"])),
    ];
    assert!(steps.is_sorted(), "{steps:?} in {:?}", sh.commands);
    assert_eq!(built.get(), 1);
    assert_eq!(scene.version(), "0.1.1");
    let head = scene.git.output(&mut System, &["rev-parse", "HEAD"]).unwrap();
    let origin = scene.origin();
    assert!(
        origin.contains(&format!("{}\trefs/heads/main", head.trim())),
        "{origin}"
    );
    assert!(origin.contains("refs/tags/v0.1.1"), "{origin}");
    assert_eq!(github.borrow().drafts.get("v0.1.1"), Some(&false));
    assert!(
        !scene.dist.join(MANIFEST).exists(),
        "a published deploy leaves nothing to resume"
    );
}

#[test]
fn a_failed_notarization_commits_uploads_and_pushes_nothing_and_puts_the_version_back() {
    let scene = Scene::new("deploy-run-refused");
    let github = RefCell::new(GitHub::default());
    let mut sh = Fake::new(|cmd: &Command, call: &Call| answer(&github, cmd, call));
    let mut notarize = |sh: &mut dyn Shell, _: &str| {
        sh.run(Command::new("xcrun").args(["notarytool", "submit", "stand-in"]))?;
        Err(Error::from("the notary service refused the app"))
    };
    let refused = scene.deploy(&mut sh, &mut notarize, Options::default()).unwrap_err();
    assert!(refused.contains("refused the app"), "{refused}");
    assert_eq!(
        sh.count(|c| c.git(&["commit"]) || c.is("gh", &["release"]) || is_push(c)),
        0
    );
    assert_eq!(scene.version(), "0.1.0");
    assert!(
        scene
            .git
            .output(&mut System, &["status", "--porcelain"])
            .unwrap()
            .is_empty()
    );
    assert!(!scene.origin().contains("refs/tags/"));
}

#[test]
fn an_interrupted_upload_resumes_without_a_second_notarization_or_version_bump() {
    let scene = Scene::new("deploy-run-resume");
    let github = RefCell::new(GitHub {
        failing_uploads: 1,
        ..GitHub::default()
    });
    let mut sh = Fake::new(|cmd: &Command, call: &Call| answer(&github, cmd, call));
    let built = Cell::new(0);
    let mut notarize = |sh: &mut dyn Shell, version: &str| {
        built.set(built.get() + 1);
        notarized_release(sh, &scene.dist, version)
    };
    assert!(scene.deploy(&mut sh, &mut notarize, Options::default()).is_err());
    assert!(scene.dist.join(MANIFEST).is_file(), "the manifest stays for the resume");
    assert!(
        !scene.origin().contains("refs/tags/v0.1.1"),
        "nothing is pushed before the upload"
    );
    assert_eq!(sh.count(is_push), 0);

    scene.deploy(&mut sh, &mut notarize, Options::default()).unwrap();
    assert_eq!(built.get(), 1, "the resume notarizes nothing");
    assert_eq!(
        sh.count(|c| c.is("make", &["check"])),
        1,
        "the resume tests nothing again"
    );
    assert_eq!(scene.version(), "0.1.1");
    assert_eq!(scene.release_commits("0.1.1"), 1);
    assert_eq!(github.borrow().drafts.get("v0.1.1"), Some(&false));
    assert!(scene.origin().contains("refs/tags/v0.1.1"));
}

#[test]
fn a_deploy_whose_publication_went_through_unheard_finishes_without_publishing_again() {
    let scene = Scene::new("deploy-run-unheard");
    let github = RefCell::new(GitHub {
        unanswered_publications: 1,
        ..GitHub::default()
    });
    let mut sh = Fake::new(|cmd: &Command, call: &Call| answer(&github, cmd, call));
    let mut notarize = |sh: &mut dyn Shell, version: &str| notarized_release(sh, &scene.dist, version);
    assert!(scene.deploy(&mut sh, &mut notarize, Options::default()).is_err());
    assert_eq!(github.borrow().drafts.get("v0.1.1"), Some(&false));
    assert!(scene.dist.join(MANIFEST).is_file());

    scene.deploy(&mut sh, &mut notarize, Options::default()).unwrap();
    assert_eq!(sh.count(is_publication), 1);
    assert_eq!(sh.count(is_push), 1);
    assert_eq!(sh.count(|c| c.is("gh", &["release", "upload"])), 1);
    assert_eq!(sh.count(|c| c.is("brew", &["style"])), 1, "the tap still gets the Cask");
    assert!(!scene.dist.join(MANIFEST).exists());
}

#[test]
fn a_draft_whose_checksums_differ_is_pushed_but_never_published() {
    let scene = Scene::new("deploy-run-tampered");
    let github = RefCell::new(GitHub {
        tampered: true,
        ..GitHub::default()
    });
    let mut sh = Fake::new(|cmd: &Command, call: &Call| answer(&github, cmd, call));
    let mut notarize = |sh: &mut dyn Shell, version: &str| notarized_release(sh, &scene.dist, version);
    let refused = scene.deploy(&mut sh, &mut notarize, Options::default()).unwrap_err();
    assert!(refused.contains("differ from the notarized ones"), "{refused}");
    assert_eq!(sh.count(is_publication), 0);
    assert_eq!(github.borrow().drafts.get("v0.1.1"), Some(&true));
    assert!(scene.dist.join(MANIFEST).is_file());
}

#[test]
fn an_existing_tag_or_failing_checks_stop_the_deploy_before_notarizing() {
    let scene = Scene::new("deploy-run-guards");
    let github = RefCell::new(GitHub {
        failing_check: true,
        ..GitHub::default()
    });
    let mut sh = Fake::new(|cmd: &Command, call: &Call| answer(&github, cmd, call));
    let built = Cell::new(0);
    let mut notarize = |sh: &mut dyn Shell, version: &str| {
        built.set(built.get() + 1);
        notarized_release(sh, &scene.dist, version)
    };
    let failed = scene.deploy(&mut sh, &mut notarize, Options::default()).unwrap_err();
    assert!(
        failed.contains("make check failed") && failed.contains("--skip-checks"),
        "{failed}"
    );
    assert_eq!(built.get(), 0);
    assert_eq!(scene.version(), "0.1.0");

    scene.git.output(&mut System, &["tag", "v0.1.1"]).unwrap();
    let replaced = scene.deploy(&mut sh, &mut notarize, Options::default()).unwrap_err();
    assert!(replaced.contains("v0.1.1 already exists"), "{replaced}");
    assert_eq!(built.get(), 0);
    assert_eq!(
        sh.count(|c| c.is("make", &["check"])),
        1,
        "the tag is refused before the checks"
    );

    let minor = Options {
        minor: true,
        skip_checks: true,
        ..Options::default()
    };
    scene.deploy(&mut sh, &mut notarize, minor).unwrap();
    assert_eq!(built.get(), 1);
    assert_eq!(scene.version(), "0.2.0");
    assert_eq!(
        sh.count(|c| c.is("make", &["check"])),
        1,
        "--skip-checks runs no checks"
    );
    assert_eq!(sh.count(|c| c.args == ["coverage", "--check"]), 0);
}

#[test]
fn a_check_that_changes_the_source_stops_the_deploy_before_notarizing() {
    let scene = Scene::new("deploy-run-writing-check");
    let github = RefCell::new(GitHub {
        writing_check: true,
        ..GitHub::default()
    });
    let mut sh = Fake::new(|cmd: &Command, call: &Call| answer(&github, cmd, call));
    let mut notarize = |_: &mut dyn Shell, _: &str| -> Result<(), Error> { panic!("nothing is notarized") };
    let refused = scene.deploy(&mut sh, &mut notarize, Options::default()).unwrap_err();
    assert!(refused.contains("make check changed the source"), "{refused}");
    assert_eq!(scene.version(), "0.1.0");
}

#[test]
fn the_options_exclude_each_other_and_name_the_next_version() {
    let args = |list: &[&str]| list.iter().map(|arg| arg.to_string()).collect::<Vec<_>>();
    assert!(Options::parse(&args(&["--minor", "--again"])).is_err());
    assert!(Options::parse(&args(&["--force"])).is_err());
    let options = Options::parse(&args(&["--major", "--skip-checks"])).unwrap();
    assert!(options.major && options.skip_checks && !options.again);
    assert_eq!(options.next("1.2.3").unwrap(), "2.0.0");
    assert_eq!(Options::default().next("1.2.3").unwrap(), "1.2.4");
}
