//! Recovery and publication boundaries without Apple or GitHub.

use super::*;
use crate::shell::fake::{Call, Fake, scratch};

fn prepared_repository(name: &str) -> (std::path::PathBuf, Git, Deployment) {
    let (dir, git) = source::tests::repository(name);
    let fp = source::fingerprint(&mut System, &git, source::Content::Head).unwrap();
    let prepared = Deployment {
        version: "0.1.1".into(),
        source_commit: git.output(&mut System, &["rev-parse", "HEAD"]).unwrap().trim().into(),
        commit: String::new(),
        fingerprint: fp,
        files: BTreeMap::new(),
        siblings: BTreeMap::new(),
    };
    (dir, git, prepared)
}

/// The version in the working tree's `Cargo.toml`.
fn working_tree_version(git: &Git) -> Option<String> {
    let manifest = files::read_to_string(git.dir().join(version::MANIFEST)).unwrap();
    version::of_manifest(&manifest)
}

#[test]
fn a_raised_version_left_by_an_interrupted_deploy_is_put_back_and_nothing_else() {
    let (dir, git, prepared) = prepared_repository("deploy-interrupted");
    version::write(&mut System, &git, "0.1.1").unwrap();
    drop_uncommitted_version(&mut System, &git).unwrap();
    assert_eq!(working_tree_version(&git), Some("0.1.0".into()));
    assert_eq!(source::ready(&mut System, &git).unwrap(), prepared.fingerprint);

    version::write(&mut System, &git, "0.1.1").unwrap();
    let lock = git.dir().join(version::LOCK);
    let edited = files::read_to_string(&lock).unwrap().replace(
        "name = \"other\"\nversion = \"0.1.0\"",
        "name = \"other\"\nversion = \"0.2.0\"",
    );
    files::write(&lock, edited).unwrap();
    drop_uncommitted_version(&mut System, &git).unwrap();
    assert_eq!(
        working_tree_version(&git),
        Some("0.1.1".into()),
        "another change in Cargo.lock stays"
    );
    files::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_version_commit_keeps_the_fingerprint_and_a_retry_never_bumps_it_again() {
    let (dir, git, mut prepared) = prepared_repository("deploy-version-commit");
    commit_version(&mut System, &git, &mut prepared).unwrap();
    let committed = prepared.commit.clone();
    assert_ne!(committed, prepared.source_commit);
    assert_eq!(working_tree_version(&git), Some("0.1.1".into()));
    assert_eq!(
        git.output(&mut System, &["diff", "--name-only", "HEAD^", "HEAD"])
            .unwrap(),
        "Cargo.lock\nCargo.toml\n"
    );
    assert_eq!(source::ready(&mut System, &git).unwrap(), prepared.fingerprint);
    commit_version(&mut System, &git, &mut prepared).unwrap();
    assert_eq!(prepared.commit, committed);
    assert!(
        git.output(&mut System, &["ls-remote", "origin"]).unwrap().is_empty(),
        "committing the version pushes nothing"
    );
    files::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_failed_version_commit_restores_the_clean_source_for_a_retry() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, git, mut prepared) = prepared_repository("deploy-failed-commit");
    let hook = git.dir().join(".git/hooks/pre-commit");
    files::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(commit_version(&mut System, &git, &mut prepared).is_err());
    assert_eq!(
        git.output(&mut System, &["rev-parse", "HEAD"]).unwrap().trim(),
        prepared.source_commit
    );
    assert_eq!(working_tree_version(&git), Some("0.1.0".into()));
    assert!(git.output(&mut System, &["status", "--porcelain"]).unwrap().is_empty());
    assert_eq!(source::ready(&mut System, &git).unwrap(), prepared.fingerprint);
    files::remove_file(&hook).unwrap();
    commit_version(&mut System, &git, &mut prepared).unwrap();
    files::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_version_tag_is_reused_only_for_the_same_commit() {
    let (dir, git, mut prepared) = prepared_repository("deploy-tags");
    commit_version(&mut System, &git, &mut prepared).unwrap();
    ensure_tag(&mut System, &git, "v0.1.1", &prepared.commit).unwrap();
    ensure_tag(&mut System, &git, "v0.1.1", &prepared.commit).unwrap();
    assert!(ensure_tag(&mut System, &git, "v0.1.1", &prepared.source_commit).is_err());
    files::remove_dir_all(&dir).unwrap();
}

const ARM: Processor = Processor::AppleSilicon;

fn deltas() -> Vec<(Processor, String)> {
    Processor::ALL
        .into_iter()
        .flat_map(|processor| ["0.1.1", "0.1.2"].map(|from| (processor, from.to_string())))
        .collect()
}

fn deployment() -> Deployment {
    Deployment {
        version: "0.1.3".into(),
        source_commit: "source".into(),
        commit: "release".into(),
        fingerprint: "green".into(),
        files: assets("0.1.3", &deltas())
            .into_iter()
            .map(|name| (name, "digest".into()))
            .collect(),
        siblings: BTreeMap::new(),
    }
}

#[test]
fn interrupted_uploads_resume_the_same_version_only_for_the_same_content() {
    let dir = scratch("deploy-resume");
    deployment().save(&dir).unwrap();
    assert!(pending(&dir, "green", "source", "0.1.2").unwrap().is_some());
    assert!(pending(&dir, "green", "release", "0.1.3").unwrap().is_some());
    assert!(pending(&dir, "different", "release", "0.1.3").is_err());
    assert!(pending(&dir, "green", "another-commit", "0.1.3").is_err());
    assert!(pending(&dir, "green", "source", "0.1.1").is_err());
    files::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_version_published_anew_resumes_without_a_version_commit() {
    let dir = scratch("deploy-again");
    let again = Deployment {
        source_commit: "fixed".into(),
        commit: "fixed".into(),
        ..deployment()
    };
    assert!(again.again() && !deployment().again());
    again.save(&dir).unwrap();
    assert!(pending(&dir, "green", "fixed", "0.1.3").unwrap().is_some());
    assert!(pending(&dir, "green", "later", "0.1.3").is_err());
    files::remove_dir_all(&dir).unwrap();
}

#[test]
fn only_a_published_release_is_withdrawn_into_a_draft() {
    let mut published = Fake::new(|_: &Command, _: &Call| (0, "false\n".into()));
    withdraw(&mut published, "v0.1.3").unwrap();
    let edit = published.commands.last().unwrap();
    assert!(
        edit.is("gh", &["release", "edit", "v0.1.3"]) && edit.has(&["--draft=true"]),
        "{edit}"
    );
    let mut draft = Fake::new(|_: &Command, _: &Call| (0, "true\n".into()));
    withdraw(&mut draft, "v0.1.3").unwrap();
    assert_eq!(draft.commands.len(), 1, "a draft stays as it is");
}

#[test]
fn changed_or_missing_assets_stop_a_resumed_deploy() {
    let mut sh = Fake::new(|_: &Command, _: &Call| (0, "digest  file\n".into()));
    deployment().verify(&mut sh, Path::new("/dist")).unwrap();
    let mut changed = Fake::new(|_: &Command, _: &Call| (0, "changed  file\n".into()));
    assert!(
        deployment()
            .verify(&mut changed, Path::new("/dist"))
            .unwrap_err()
            .contains("changed after notarization")
    );
    let mut incomplete = deployment();
    incomplete.files.remove(&updates::latest_image_name(Processor::Intel));
    assert!(incomplete.verify(&mut sh, Path::new("/dist")).is_err());
    let mut foreign = deployment();
    foreign.files.insert("notes.txt".into(), "digest".into());
    assert!(foreign.verify(&mut sh, Path::new("/dist")).is_err());
    let mut fewer = deployment();
    fewer.files.remove(&updates::delta_name("0.1.1", "0.1.3", ARM));
    assert!(
        fewer.verify(&mut sh, Path::new("/dist")).is_ok(),
        "the feed check sees a delta missing"
    );
}

#[test]
fn staging_uploads_every_file_into_a_draft_and_never_publishes_it() {
    let mut sh = Fake::new(|_: &Command, _: &Call| (0, String::new()));
    stage(&mut sh, Path::new("/dist"), &deployment()).unwrap();
    assert!(sh.commands[1].is("gh", &["release", "create", "v0.1.3"]));
    assert!(sh.commands[1].has(&["--draft", "--target", "main"]));
    let upload = sh.commands.last().unwrap();
    assert!(upload.is("gh", &["release", "upload", "v0.1.3"]), "{upload}");
    for file in deployment().files.into_keys().chain([MANIFEST.into()]) {
        assert!(upload.args.contains(&format!("/dist/{file}")), "{upload}");
    }
    assert!(
        !sh.commands
            .iter()
            .any(|c| c.has(&["--draft=false"]) || c.git(&["push"]))
    );
}

#[test]
fn a_published_release_is_never_overwritten_and_a_failed_upload_stops() {
    let mut published = Fake::new(|_: &Command, _: &Call| (0, "false\n".into()));
    assert!(
        stage(&mut published, Path::new("/dist"), &deployment())
            .unwrap_err()
            .contains("already published")
    );
    assert_eq!(published.commands.len(), 1);
    let mut failed = Fake::new(|_: &Command, call: &Call| {
        if call.is("gh", &["release", "upload"]) {
            (1, String::new())
        } else if call.is("gh", &["release", "view"]) {
            (0, String::new())
        } else {
            (0, "true\n".into())
        }
    });
    assert!(stage(&mut failed, Path::new("/dist"), &deployment()).is_err());
    assert_eq!(failed.commands.len(), 3, "the existing draft is reused");
}

#[test]
fn a_draft_keeps_only_the_files_the_deploy_uploads() {
    let stale = updates::delta_name("0.1.0", "0.1.3", ARM);
    let held = format!("{}\n{MANIFEST}\n{stale}\n", updates::image_name("0.1.3", ARM));
    let mut sh = Fake::new(move |_: &Command, call: &Call| {
        if call.is("gh", &["release", "view"]) {
            (0, held.clone())
        } else {
            (0, "true\n".into())
        }
    });
    stage(&mut sh, Path::new("/dist"), &deployment()).unwrap();
    let removed: Vec<String> = sh
        .commands
        .iter()
        .filter(|c| c.is("gh", &["release", "delete-asset"]))
        .map(Call::line)
        .collect();
    assert_eq!(
        removed,
        [format!(
            "gh release delete-asset v0.1.3 {stale} --repo {REPOSITORY} --yes"
        )]
    );
    assert!(sh.commands.last().unwrap().is("gh", &["release", "upload"]));
}

fn github(
    main: &'static str,
    draft: &'static str,
    changed: Option<&'static str>,
) -> impl FnMut(&Command, &Call) -> (i32, String) {
    move |_: &Command, call: &Call| {
        if call.git(&["ls-remote", "origin", "refs/heads/main"]) {
            (0, format!("{main}\trefs/heads/main\n"))
        } else if call.runs("shasum") {
            (0, "manifest  /dist/deployment.json\n".into())
        } else if call.is("gh", &["release", "view"]) {
            let files = deployment().files.into_keys().map(|file| {
                let digest = if Some(file.as_str()) == changed {
                    "other"
                } else {
                    "digest"
                };
                format!("sha256:{digest} {file}\n")
            });
            (
                0,
                format!("{draft}\n{}sha256:manifest {MANIFEST}\n", files.collect::<String>()),
            )
        } else {
            (0, String::new())
        }
    }
}

#[test]
fn publishing_needs_the_release_commit_on_origin_and_every_notarized_file_in_the_draft() {
    let git = Git::at(Path::new("/repo"));
    let mut sh = Fake::new(github("release", "true", None));
    publish(&mut sh, &git, Path::new("/dist"), &deployment()).unwrap();
    let edit = sh.commands.last().unwrap();
    assert!(
        edit.is("gh", &["release", "edit", "v0.1.3"])
            && edit.has(&["--target", "release", "--draft=false", "--latest"]),
        "{edit}"
    );
    for (main, draft, changed, refusal) in [
        ("newer", "true", None, "not the release commit"),
        ("release", "true", Some("appcast.xml"), "differ from the notarized ones"),
        ("release", "false", None, "no longer a draft"),
    ] {
        let mut sh = Fake::new(github(main, draft, changed));
        let error = publish(&mut sh, &git, Path::new("/dist"), &deployment()).unwrap_err();
        assert!(error.contains(refusal), "{error}");
        assert!(!sh.commands.iter().any(|c| c.is("gh", &["release", "edit"])));
    }
}

/// A feed for 0.1.3 as `appcast` writes it, with images of `length` bytes and deltas of 7 bytes from `deltas`.
fn feed(version: &str, signature: &str, length: u64, deltas: &[&str]) -> String {
    let releases = term_product::RELEASES;
    let signature = format!("sparkle:edSignature=\"{signature}\" length=\"{length}\"");
    updates::appcast(&updates::Entry {
        version,
        date: "Sat, 07 Nov 2026 12:00:00 +0000",
        notes: &[("en".into(), "- New.\n".into())],
        downloads: &Processor::ALL.map(|processor| updates::Download {
            processor,
            url: updates::image_url(releases, "0.1.3", processor),
            signature: &signature,
            deltas: deltas
                .iter()
                .map(|from| updates::DeltaEntry {
                    from,
                    url: updates::delta_url(releases, from, "0.1.3", processor),
                    signature: "sparkle:edSignature=\"ZGVs\" length=\"7\"",
                })
                .collect(),
        }),
    })
    .unwrap()
}

#[test]
fn only_a_feed_that_offers_the_signed_images_and_deltas_of_the_version_passes() {
    let dir = scratch("deploy-feed");
    for processor in Processor::ALL {
        files::write(dir.join(updates::image_name("0.1.3", processor)), [0u8; 42]).unwrap();
    }
    for (processor, from) in deltas() {
        files::write(dir.join(updates::delta_name(&from, "0.1.3", processor)), [0u8; 7]).unwrap();
    }
    let right = feed("0.1.3", "c2ln", 42, &["0.1.2", "0.1.1"]);
    files::write(dir.join(updates::FEED), &right).unwrap();
    deployment().check_feed(&dir).unwrap();
    let start = right.find("    <item>").unwrap();
    let middle = right.rfind("    <item>").unwrap();
    let end = right.find("  </channel>").unwrap();
    let (arm, intel) = (&right[start..middle], &right[middle..end]);
    let around = |items: &str| format!("{}{items}{}", &right[..start], &right[end..]);
    assert_eq!(around(&[arm, intel].concat()), right);
    for wrong in [
        around(arm),
        around(&[intel, arm].concat()),
        right.replace("hardwareRequirements>arm64<", "hardwareRequirements>x86_64<"),
        feed("0.1.2", "c2ln", 42, &["0.1.1", "0.1.2"]),
        feed("0.1.3", "DRY-RUN-NOT-SIGNED", 42, &["0.1.1", "0.1.2"]),
        feed("0.1.3", "c2ln", 41, &["0.1.1", "0.1.2"]),
        feed("0.1.3", "c2ln", 42, &["0.1.1"]),
        feed("0.1.3", "c2ln", 42, &["0.1.0", "0.1.1", "0.1.2"]),
    ] {
        files::write(dir.join(updates::FEED), wrong).unwrap();
        assert!(deployment().check_feed(&dir).is_err());
    }
    files::write(dir.join(updates::delta_name("0.1.1", "0.1.3", ARM)), [0u8; 8]).unwrap();
    files::write(dir.join(updates::FEED), feed("0.1.3", "c2ln", 42, &["0.1.1", "0.1.2"])).unwrap();
    assert!(deployment().check_feed(&dir).is_err(), "a delta of another length");
    files::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_manifest_lists_the_deltas_the_feed_offers() {
    let dist = scratch("deploy-prepare");
    for processor in Processor::ALL {
        files::write(dist.join(updates::image_name("0.1.3", processor)), "image").unwrap();
    }
    let from = Processor::ALL.map(|processor| (processor, "0.1.2".to_string()));
    files::write(dist.join(updates::FEED), feed("0.1.3", "c2ln", 5, &["0.1.2"])).unwrap();
    let mut sh = Fake::new(|_: &Command, _: &Call| (0, "digest  file\n".into()));
    let prepared = prepare(&mut sh, &dist, "0.1.3", "source", "", "green".into(), BTreeMap::new()).unwrap();
    assert_eq!(prepared.files.keys().cloned().collect::<Vec<_>>(), {
        let mut listed = assets("0.1.3", &from);
        listed.sort();
        listed
    });
    assert_eq!(prepared.deltas(), from);
    assert!(dist.join(MANIFEST).is_file());
    for processor in Processor::ALL {
        assert!(dist.join(updates::latest_image_name(processor)).is_file());
    }
    files::remove_dir_all(&dist).unwrap();
}

#[test]
fn the_repository_is_the_products_and_the_assets_carry_its_name() {
    assert_eq!(term_product::REPOSITORY, format!("https://github.com/{REPOSITORY}"));
    assert_eq!(
        assets("0.1.3", &[(ARM, "0.1.2".into())]),
        [
            format!("{NAME}-0.1.3.md"),
            "appcast.xml".to_string(),
            format!("{}.rb", term_product::CASK),
            format!("{NAME}-0.1.3-arm64.dmg"),
            format!("{NAME}-arm64.dmg"),
            format!("{NAME}-0.1.3-x86_64.dmg"),
            format!("{NAME}-x86_64.dmg"),
            format!("{NAME}-0.1.2-0.1.3-arm64.delta"),
        ]
    );
    assert_eq!(assets("0.1.3", &[]).len(), 7);
}

#[test]
fn the_release_commit_and_the_draft_carry_the_products_name() {
    let (dir, git, mut prepared) = prepared_repository("deploy-names");
    commit_version(&mut System, &git, &mut prepared).unwrap();
    let subject = git.output(&mut System, &["log", "-1", "--format=%s"]).unwrap();
    assert_eq!(subject.trim(), format!("Release {NAME} 0.1.1"));
    files::remove_dir_all(&dir).unwrap();
    let mut sh = Fake::new(|_: &Command, _: &Call| (0, String::new()));
    stage(&mut sh, Path::new("/dist"), &deployment()).unwrap();
    let title = format!("{NAME} 0.1.3");
    let notes = format!("/dist/{NAME}-0.1.3.md");
    assert!(
        sh.commands[1].has(&["--title", &title, "--notes-file", &notes]),
        "{}",
        sh.commands[1]
    );
}
