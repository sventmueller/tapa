//! The release's steps with a shell that stands in for codesign, hdiutil, ditto, lipo, Apple's notary service and
//! Sparkle's tools, leaving the files behind the real ones would.

use std::path::{Path, PathBuf};
use std::process::Command;

use term_product::NAME;

use super::*;
use crate::services::SERVICES;
use crate::shell::fake::{Answer, Call, Fake, arg, scratch};

const ARM: Processor = Processor::AppleSilicon;

const SIGNATURE: &str = "sparkle:edSignature=\"c2ln\" length=\"11\"\n";

fn write(path: &Path, content: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn stand_in(cmd: &Command, call: &Call) -> Answer {
    let program = Path::new(&call.program)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    match (program, call.args.first().map_or("", String::as_str)) {
        ("lipo", "-archs") => (0, "arm64\n".into()),
        ("hdiutil", "create") => {
            let staging = arg(cmd, Some("-srcfolder"));
            let link = std::fs::read_link(staging.join("Applications"));
            if link.ok().as_deref() != Some(Path::new("/Applications")) {
                return (1, String::new());
            }
            write(&arg(cmd, None), "writable");
            (0, String::new())
        }
        ("hdiutil", "convert") => {
            write(&arg(cmd, Some("-o")), "image bytes");
            (0, String::new())
        }
        ("hdiutil", "attach") if call.has(&["-mountpoint"]) => {
            let mount = arg(cmd, Some("-mountpoint"));
            let _ = std::os::unix::fs::symlink("/Applications", mount.join("Applications"));
            (0, String::new())
        }
        ("hdiutil", "detach") => {
            let _ = std::fs::remove_file(arg(cmd, None).join("Applications"));
            (0, String::new())
        }
        ("ditto", "-c") => {
            write(&arg(cmd, None), "zip");
            (0, String::new())
        }
        ("xcrun", "notarytool") => (0, r#"{"id":"5e1f-07","status":"Accepted"}"#.into()),
        ("sign_update", _) => (0, SIGNATURE.into()),
        _ => (0, String::new()),
    }
}

/// An app as `bundle::distribution` leaves it, in a folder of its own.
fn assembled(test: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(test);
    let app = dir.join(format!("{NAME}.app"));
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    (dir, app)
}

fn signing<'a>(dir: &'a Path, notarize: bool, login: &'a notary::Login) -> Signing<'a> {
    Signing {
        identity: "HASH",
        notarize,
        layout: None,
        login,
        sparkle: dir,
    }
}

fn verbs<'a>(sh: &'a Fake<impl FnMut(&Command, &Call) -> Answer>, program: &str) -> Vec<&'a str> {
    sh.commands
        .iter()
        .filter(|call| call.runs(program))
        .filter_map(|call| call.args.first().map(String::as_str))
        .collect()
}

#[test]
fn a_dry_run_packs_the_signed_app_into_a_checked_image_without_asking_apple() {
    let (dir, app) = assembled("release-dry-run");
    let mut sh = Fake::new(stand_in);
    let (image, signature) = package(&mut sh, &app, ARM, &signing(&dir, false, &notary::Login::profile())).unwrap();

    assert_eq!(image, dir.join(format!("{NAME}.dmg")));
    assert_eq!(signature, "sparkle:edSignature=\"DRY-RUN-NOT-SIGNED\" length=\"11\"");
    assert!(sh.of("xcrun").is_empty() && sh.of("spctl").is_empty());
    assert_eq!(
        verbs(&sh, "hdiutil"),
        ["create", "convert", "verify", "attach", "detach"]
    );
    let converted = &sh.of("hdiutil")[1];
    assert!(
        converted.starts_with("hdiutil convert -format ULMO -o "),
        "LZMA, which macOS reads since 10.15: {converted}"
    );
    let signed: Vec<String> = sh
        .commands
        .iter()
        .filter(|call| call.is("codesign", &[]) && call.has(&["--sign", "HASH"]))
        .map(Call::line)
        .collect();
    assert!(signed.iter().all(|l| l.contains("--timestamp=none")), "{signed:?}");
    assert_eq!(
        signed.last().cloned(),
        Some(format!(
            "codesign --force --sign HASH --timestamp=none {}",
            image.display()
        ))
    );
    let verified = format!(
        "codesign --verify --deep --strict {}",
        app.with_extension("mount").join(format!("{NAME}.app")).display()
    );
    assert!(sh.commands.iter().any(|call| *call == verified), "{:?}", sh.commands);
    let checked_twice = 2 * (1 + SERVICES.len());
    assert_eq!(sh.of("lipo").len(), checked_twice);
    assert!(!dir.join("dmg-staging").exists() && !dir.join(format!("{NAME}-writable.dmg")).exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_notarized_release_staples_the_app_and_the_image_and_signs_the_image_for_sparkle() {
    let (dir, app) = assembled("release-notarized");
    let mut sh = Fake::new(stand_in);
    let (image, signature) = package(&mut sh, &app, ARM, &signing(&dir, true, &notary::Login::profile())).unwrap();

    assert_eq!(signature, SIGNATURE);
    let archive = app.with_extension("zip");
    let xcrun = sh.of("xcrun");
    assert_eq!(xcrun.len(), 4, "{xcrun:?}");
    assert!(xcrun[0].starts_with("xcrun notarytool submit --keychain-profile notary --wait --output-format json"));
    assert!(xcrun[0].ends_with(&archive.display().to_string()));
    assert_eq!(xcrun[1], format!("xcrun stapler staple {}", app.display()));
    assert!(xcrun[2].ends_with(&image.display().to_string()) && xcrun[2].contains("submit"));
    assert_eq!(xcrun[3], format!("xcrun stapler staple {}", image.display()));
    assert!(!archive.exists(), "the archive only carries the app to Apple");
    let signed: Vec<String> = sh
        .commands
        .iter()
        .filter(|call| call.is("codesign", &[]) && call.has(&["--sign", "HASH"]))
        .map(Call::line)
        .collect();
    assert!(signed.iter().all(|l| l.contains("--timestamp ")), "{signed:?}");
    let assessed = sh.of("spctl");
    assert_eq!(assessed.len(), 1);
    assert!(assessed[0].contains("--type open") && assessed[0].ends_with(&image.display().to_string()));
    let last = sh.commands.last().unwrap();
    assert_eq!(
        last,
        &format!(
            "{} --account {} {}",
            dir.join("bin/sign_update").display(),
            updates::UPDATE_KEY_ACCOUNT,
            image.display()
        )
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_rejected_notarization_fetches_the_log_and_fails() {
    let mut sh = Fake::new(|_: &Command, call: &Call| {
        if call.is("xcrun", &["notarytool", "submit"]) {
            (
                0,
                r#"{"id": "77-ab", "message": "Processing complete", "status": "Invalid"}"#.into(),
            )
        } else {
            (0, String::new())
        }
    });
    let failed = notary::notarize(&mut sh, &notary::Login::profile(), Path::new("/x/T.dmg"))
        .unwrap_err()
        .to_string();
    assert!(failed.contains("status Invalid"), "{failed}");
    assert_eq!(sh.commands[1], "xcrun notarytool log 77-ab --keychain-profile notary");

    let mut refused = Fake::new(|_: &Command, _: &Call| (1, r#"{"status":"Accepted"}"#.into()));
    let failed = notary::notarize(&mut refused, &notary::Login::profile(), Path::new("/x/T.dmg"))
        .unwrap_err()
        .to_string();
    assert!(
        failed.contains("status Accepted, notarytool exit status: 1"),
        "{failed}"
    );
    assert_eq!(refused.commands.len(), 1, "no id, no log to fetch");
}

#[test]
fn an_image_whose_applications_link_leads_elsewhere_fails_and_is_still_unmounted() {
    let dir = scratch("release-check-image");
    let mount = dir.join("mount");
    let mut sh = Fake::new(|cmd: &Command, call: &Call| {
        if call.is("hdiutil", &["attach"]) {
            let _ = std::os::unix::fs::symlink("/Users", arg(cmd, Some("-mountpoint")).join("Applications"));
        }
        stand_in(cmd, call)
    });
    let failed = check_image(&mut sh, &dir.join("T.dmg"), &mount, ARM)
        .unwrap_err()
        .to_string();
    assert_eq!(failed, "the Applications link leads to /Users");
    assert_eq!(verbs(&sh, "hdiutil").last(), Some(&"detach"));

    let mut sh = Fake::new(stand_in);
    std::fs::create_dir_all(&mount).unwrap();
    assert!(check_image(&mut sh, &dir.join("T.dmg"), &mount, ARM).is_ok());
    assert_eq!(
        verbs(&sh, "hdiutil"),
        ["verify", "attach", "detach"],
        "an empty folder left from before is no mount to detach"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// What `package_all` leaves for each processor in a folder of its own, with a delta from `from` if given.
fn packed(dir: &Path, from: Option<&str>) -> [Packed; 2] {
    Processor::ALL.map(|processor| {
        let folder = dir.join(processor.arch());
        write(&folder.join("image.dmg"), processor.arch());
        write(&folder.join("made.delta"), &format!("patch {}", processor.arch()));
        Packed {
            processor,
            image: folder.join("image.dmg"),
            signature: SIGNATURE.trim().into(),
            deltas: from
                .map(|from| delta::Delta {
                    from: from.into(),
                    file: folder.join("made.delta"),
                    signature: "sparkle:edSignature=\"ZGVs\" length=\"5\"".into(),
                })
                .into_iter()
                .collect(),
        }
    })
}

#[test]
fn publishing_writes_both_images_their_deltas_the_notes_the_feed_and_the_cask() {
    let dir = scratch("release-publish");
    let out = dir.join("out");
    write(&out.join("stale.txt"), "from the run before");
    let packed = packed(&dir, Some("1.2.2"));
    let notes = vec![
        ("en".to_string(), "- New.\n".to_string()),
        ("de".to_string(), "- Neu.\n".to_string()),
    ];
    let mut sh = Fake::new(|_: &Command, call: &Call| {
        if call.runs("date") {
            (0, "Fri, 13 Nov 2026 12:00:00 +0000\n".into())
        } else if call.runs("shasum") {
            let arm = call.args.last().is_some_and(|image| image.ends_with("-arm64.dmg"));
            (
                0,
                if arm {
                    "abc123  some/path\n"
                } else {
                    "def456  some/path\n"
                }
                .into(),
            )
        } else {
            (0, String::new())
        }
    });
    let mut release = Published {
        version: "1.2.3",
        packed: &packed,
        releases: "https://h.example/r",
        homepage: "https://h.example/",
        notes: &notes,
    };
    publish(&mut sh, &out, true, &release).unwrap();

    assert!(!out.join("stale.txt").exists());
    let read = |name: String| std::fs::read_to_string(out.join(name)).unwrap();
    assert_eq!(read(format!("{NAME}-1.2.3.md")), "- New.\n");
    let feed = read(updates::FEED.into());
    assert!(
        feed.contains("<pubDate>Fri, 13 Nov 2026 12:00:00 +0000</pubDate>"),
        "{feed}"
    );
    assert!(feed.contains("xml:lang=\"de\"><![CDATA[- Neu.]]>"));
    let offered = updates::offered(&feed).unwrap();
    assert_eq!(offered.notes[1], ("de".to_string(), "- Neu.".to_string()));
    assert_eq!(offered.items.len(), 2, "{feed}");
    for ((packed, processor), item) in packed.iter().zip(Processor::ALL).zip(offered.items) {
        assert!(!packed.image.exists() && !packed.deltas[0].file.exists());
        assert_eq!(read(updates::image_name("1.2.3", processor)), processor.arch());
        assert_eq!(
            read(updates::delta_name("1.2.2", "1.2.3", processor)),
            format!("patch {}", processor.arch())
        );
        let [image, delta] = item.enclosures.as_slice() else {
            panic!("{feed}");
        };
        assert_eq!(image.url, updates::image_url("https://h.example/r", "1.2.3", processor));
        assert_eq!(
            delta.url,
            updates::delta_url("https://h.example/r", "1.2.2", "1.2.3", processor)
        );
        assert_eq!(delta.delta_from.as_deref(), Some("1.2.2"));
    }
    let cask = read(cask::file_name());
    assert!(
        cask.contains("sha256 arm:   \"abc123\",\n         intel: \"def456\"") && cask.contains("version \"1.2.3\""),
        "{cask}"
    );
    assert_eq!(
        sh.of("xmllint"),
        [format!("xmllint --noout {}", out.join(updates::FEED).display())]
    );
    assert_eq!(
        sh.of("ruby"),
        [format!("ruby -c {}", out.join(cask::file_name()).display())]
    );
    release.packed = &[];
    let missing = publish(&mut sh, &out, true, &release).unwrap_err();
    assert!(
        missing.contains("a release needs one disk image for each processor"),
        "{missing}"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_notarized_release_replaces_the_deltas_of_a_run_of_its_version_before() {
    let dir = scratch("release-publish-again");
    let out = dir.join("dist");
    let kept = [
        updates::delta_name("1.2.1", "1.2.2", ARM),
        updates::image_name("1.2.2", ARM),
        updates::universal_image_name("1.2.1"),
    ];
    for file in &kept {
        write(&out.join(file), "an earlier release");
    }
    let stale = Processor::ALL.map(|processor| out.join(updates::delta_name("1.2.0", "1.2.3", processor)));
    for file in &stale {
        write(file, "a run of 1.2.3 before");
    }
    let mut sh = Fake::new(|_: &Command, call: &Call| {
        if call.runs("shasum") {
            (0, "abc123  some/path\n".into())
        } else {
            (0, String::new())
        }
    });
    let notes = vec![("en".to_string(), "- New.\n".to_string())];
    let release = Published {
        version: "1.2.3",
        packed: &packed(&dir, None),
        releases: "https://h.example/r",
        homepage: "https://h.example/",
        notes: &notes,
    };
    publish(&mut sh, &out, false, &release).unwrap();
    assert!(!stale.iter().any(|file| file.exists()));
    assert!(
        kept.iter().all(|file| out.join(file).is_file()),
        "the files of other versions stay"
    );
    let feed = std::fs::read_to_string(out.join(updates::FEED)).unwrap();
    assert!(!feed.contains("sparkle:deltas"), "{feed}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// A workspace with three interface languages, notes for English and a draft for German.
fn workspace(test: &str) -> PathBuf {
    let root = scratch(test);
    for language in ["de", "en", "fr"] {
        std::fs::create_dir_all(root.join(format!("resources/{language}.lproj"))).unwrap();
    }
    write(&root.join(NOTES), "- New.\n");
    write(&root.join(translated_notes("de")), "<!-- DRAFT -->\n- Neu.\n");
    root
}

#[test]
fn a_dry_run_takes_the_notes_there_are_and_a_release_wants_all_of_them_reviewed() {
    let root = workspace("release-notes");
    assert_eq!(
        notes(&root, true, &[]).unwrap(),
        [
            ("en".to_string(), "- New.\n".to_string()),
            ("de".to_string(), "- Neu.\n".to_string())
        ]
    );
    let draft = notes(&root, false, &[]).unwrap_err().to_string();
    assert!(
        draft.starts_with("assets/readme/de/RELEASE_NOTES.md is still a draft"),
        "{draft}"
    );

    write(&root.join(translated_notes("de")), "- Neu.\n");
    let missing = notes(&root, false, &[]).unwrap_err().to_string();
    assert!(missing.starts_with("release notes missing for fr;"), "{missing}");
    write(&root.join(translated_notes("fr")), "- Nouveau.\n");
    assert_eq!(notes(&root, false, &[]).unwrap().len(), 3);
    let stale = notes(&root, false, &["- Nouveau.".to_string()])
        .unwrap_err()
        .to_string();
    assert!(
        stale.contains("assets/readme/fr/RELEASE_NOTES.md still holds"),
        "{stale}"
    );

    std::fs::remove_file(root.join(NOTES)).unwrap();
    let without_english = notes(&root, true, &[]).unwrap();
    assert_eq!(without_english[0], ("en".to_string(), "Dry run.\n".to_string()));
    assert_eq!(without_english.len(), 3);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_dry_run_lists_what_a_notarized_release_still_lacks() {
    let mut sh = Fake::new(|_: &Command, call: &Call| {
        if call.is("security", &["find-identity"]) {
            (0, "  1) 2222 \"Developer ID Application: Someone (TEAM)\"\n".into())
        } else {
            (44, String::new())
        }
    });
    let listed = preflight(&mut sh);
    assert!(listed.starts_with("dry run; a release with --notarize needs:\n"));
    assert!(
        listed.contains("  ok      Developer ID Application certificate: Developer ID Application: Someone (TEAM)\n")
    );
    assert!(listed.contains(&format!(
        "  MISSING Sparkle update key of Splat and Lowspeak under the keychain account {}",
        updates::UPDATE_KEY_ACCOUNT
    )));
    assert_eq!(
        sh.commands[1],
        format!(
            "security find-generic-password -s https://sparkle-project.org -a {}",
            updates::UPDATE_KEY_ACCOUNT
        )
    );

    let mut bare = Fake::new(|_: &Command, _: &Call| (0, "     0 valid identities found\n".into()));
    let listed = preflight(&mut bare);
    assert!(
        listed.contains("  MISSING Developer ID Application certificate\n"),
        "{listed}"
    );
    assert!(listed.contains("  ok      Sparkle update key"), "{listed}");
    assert_eq!(
        developer_id(&mut bare).unwrap_err().to_string(),
        "no Developer ID Application certificate in the keychain"
    );
    assert_eq!(local_signer(&mut bare).0, "-", "a dry run without one signs ad hoc");
}

#[test]
fn a_failed_check_before_the_build_says_how_to_put_it_right() {
    let mut failing = Fake::new(|_: &Command, _: &Call| (1, String::new()));
    let untranslated = check_translations(&mut failing).unwrap_err().to_string();
    assert!(
        untranslated.contains("the interface is not translated completely"),
        "{untranslated}"
    );
    assert!(
        failing.commands[0].line().ends_with(" strings"),
        "{}",
        failing.commands[0]
    );
    let profile = notary::Login::profile();
    let login = notary::check_login(&mut failing, &profile).unwrap_err().to_string();
    assert!(
        login.contains("xcrun notarytool store-credentials notary --apple-id"),
        "{login}"
    );
    assert_eq!(
        failing.commands[1],
        "xcrun notarytool history --keychain-profile notary"
    );
    assert!(notary::check_login(&mut Fake::new(stand_in), &profile).is_ok());
}

#[test]
fn finder_lays_out_only_an_image_it_can_see_mounted() {
    let attached = "/dev/disk4\tGUID_partition_scheme\t\n/dev/disk4s1\tApple_HFS\t/Volumes/T 1\n";
    assert_eq!(mount_point(attached), Some(PathBuf::from("/Volumes/T 1")));
    assert_eq!(mount_point("/dev/disk4\tGUID_partition_scheme\t\n"), None);

    let (dir, app) = assembled("release-layout");
    let mut sh = Fake::new(stand_in);
    let failed = disk_image(&mut sh, &app, Some(&Mutex::new(())))
        .unwrap_err()
        .to_string();
    assert_eq!(failed, "hdiutil attach reported no mount point");
    assert_eq!(verbs(&sh, "hdiutil"), ["create", "attach"]);
    assert!(sh.of("hdiutil")[1].starts_with("hdiutil attach -readwrite -noverify -noautoopen"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_debug_symbols_of_every_program_stay_beside_the_release() {
    let mut sh = Fake::new(|_: &Command, _: &Call| (0, String::new()));
    let kept = keep_dsyms(&mut sh, Path::new("/dist"), "1.2.3", Processor::Intel).unwrap();
    assert_eq!(kept, PathBuf::from(format!("/dist/{NAME}-1.2.3-x86_64-dSYMs")));
    let names = program_names();
    assert_eq!(sh.commands.len(), names.len());
    for (line, name) in sh.commands.iter().zip(names) {
        let copied = format!(
            "ditto {} {}",
            mac_dsym(Processor::Intel, name).display(),
            kept.join(format!("{name}.dSYM")).display()
        );
        assert_eq!(*line, copied);
    }
}

#[test]
fn a_release_stops_before_the_long_build_when_a_check_fails() {
    let dry_run = Options {
        notarize: false,
        layout: false,
    };
    let mut sh = Fake::new(|_: &Command, _: &Call| (0, String::new()));
    let other = release_version(&mut sh, Options { ..dry_run }, "0.0.1").unwrap_err();
    assert!(other.contains("could not carry 0.0.1"), "{other}");
    assert!(
        sh.commands.is_empty(),
        "nothing runs for a version the programs cannot carry"
    );

    let mut untranslated = Fake::new(|_: &Command, call: &Call| {
        let code = if call.args == ["strings"] { 1 } else { 44 };
        (code, String::new())
    });
    let refused = release_version(&mut untranslated, dry_run, &crate::version().unwrap()).unwrap_err();
    assert!(refused.contains("not translated completely"), "{refused}");
    assert_eq!(untranslated.commands.last().unwrap().args, ["strings"]);
    let built = ["cargo", "rustup", "lipo", "codesign", "hdiutil", "ditto"];
    assert!(
        !untranslated
            .commands
            .iter()
            .any(|call| built.iter().any(|program| call.runs(program))),
        "{:?}",
        untranslated.commands
    );
}
