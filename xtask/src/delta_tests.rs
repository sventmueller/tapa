//! Choosing the versions, finding their images and making, checking and signing the deltas, with a shell that stands
//! in for hdiutil, plutil, gh, shasum and Sparkle's tools.

use std::path::{Path, PathBuf};
use std::process::Command;

use term_product::NAME;

use super::*;
use crate::shell::fake::{Answer, Call, Fake, arg, scratch};

const ARM: Processor = Processor::AppleSilicon;

fn versions(listed: &[&str]) -> Vec<String> {
    listed.iter().map(|version| version.to_string()).collect()
}

#[test]
fn the_sources_are_the_last_three_versions_before_the_release() {
    let published = versions(&[
        "1.0.8", "1.0.9", "1.0.10", "1.0.11", "1.0.12", "0.9.20", "1.0.x", "1.0.10",
    ]);
    assert_eq!(latest_before(&published, "1.0.11"), ["1.0.10", "1.0.9", "1.0.8"]);
    assert_eq!(latest_before(&published, "1.1.0"), ["1.0.12", "1.0.11", "1.0.10"]);
    assert_eq!(latest_before(&published, "1.0.9"), ["1.0.8", "0.9.20"]);
    assert!(latest_before(&published, "0.9.20").is_empty());
    assert!(latest_before(&published, "not a version").is_empty());
}

#[test]
fn the_format_is_the_newest_the_installed_sparkle_applies() {
    assert_eq!(format_for("2.10.1"), Some(4));
    assert_eq!(format_for("2.7"), Some(4));
    assert_eq!(format_for("3.0.0"), Some(4));
    assert_eq!(format_for("2.6.4"), Some(3));
    assert_eq!(format_for("2.1.0"), Some(3));
    assert_eq!(format_for("2.0.0"), None);
    assert_eq!(format_for("1.27.3"), None);
    assert_eq!(format_for(""), None);
}

#[test]
fn a_dry_run_takes_the_images_dist_keeps_and_asks_github_nothing() {
    let dist = scratch("delta-dry-run");
    for version in ["1.0.8", "1.0.9", "1.0.10", "1.0.11", "1.0.12"] {
        std::fs::write(dist.join(updates::image_name(version, ARM)), version).unwrap();
    }
    std::fs::write(dist.join(updates::latest_image_name(ARM)), "latest").unwrap();
    let mut sh = Fake::new(|_: &Command, _: &Call| (0, String::new()));
    let chosen = sources(&mut sh, "1.0.11", true, ARM, (&dist, &dist.join("work"))).unwrap();
    let chosen: Vec<(&str, &Path)> = chosen.iter().map(|s| (s.version.as_str(), s.image.as_path())).collect();
    let image = |version: &str| dist.join(updates::image_name(version, ARM));
    assert_eq!(
        chosen,
        [
            ("1.0.10", image("1.0.10").as_path()),
            ("1.0.9", image("1.0.9").as_path()),
            ("1.0.8", image("1.0.8").as_path())
        ]
    );
    assert!(sh.commands.is_empty(), "{:?}", sh.commands);
    let mut none = Fake::new(|_: &Command, _: &Call| (0, String::new()));
    assert!(
        sources(&mut none, "1.0.0", true, ARM, (&dist.join("missing"), &dist))
            .unwrap()
            .is_empty()
    );
    std::fs::remove_dir_all(dist).unwrap();
}

/// GitHub's answers for the published versions 1.0.8 to 1.0.11, those before 1.0.10 with one image for both
/// processors, each image's checksum `published-<version>`; `dist` holds 1.0.10 as published, 1.0.9 as another build of
/// it and no 1.0.8, and a download has `downloaded`'s checksum.
fn github(downloaded: &'static str) -> impl FnMut(&Command, &Call) -> Answer {
    move |cmd: &Command, call: &Call| {
        if call.is("gh", &["api", "--paginate"]) {
            (0, "v1.0.11\nv1.0.10\nv1.0.9\nv1.0.8\nv0.1.0-beta\n".into())
        } else if call.is("gh", &["release", "view"]) {
            let version = &call.args[2][1..];
            let name = if version == "1.0.9" {
                updates::universal_image_name(version)
            } else {
                updates::image_name(version, ARM)
            };
            (0, format!("{name} sha256:published-{version}\n"))
        } else if call.is("gh", &["release", "download"]) {
            let name = arg(cmd, Some("--pattern"));
            std::fs::write(arg(cmd, Some("--dir")).join(name), "downloaded").unwrap();
            (0, String::new())
        } else if call.is("shasum", &["-a", "256"]) {
            let path = call.args[2].as_str();
            let digest = if path.contains("/downloads/") {
                let name = path.rsplit('/').next().unwrap();
                downloaded.replace("{}", name.split('-').nth(1).unwrap().trim_end_matches(".dmg"))
            } else if path.ends_with("1.0.10-arm64.dmg") {
                "published-1.0.10".into()
            } else {
                "another-build".into()
            };
            (0, format!("{digest}  {path}\n"))
        } else {
            (0, String::new())
        }
    }
}

#[test]
fn an_image_for_both_processors_is_copied_for_each() {
    let dist = scratch("delta-universal");
    std::fs::write(dist.join(updates::universal_image_name("1.0.9")), "both").unwrap();
    for processor in Processor::ALL {
        let work = dist.join(processor.arch());
        let mut sh = Fake::new(|_: &Command, _: &Call| (0, String::new()));
        let chosen = sources(&mut sh, "1.0.10", true, processor, (&dist, &work)).unwrap();
        let copy = work.join("downloads").join(updates::universal_image_name("1.0.9"));
        assert_eq!(chosen[0].image, copy);
        assert_eq!(std::fs::read_to_string(copy).unwrap(), "both");
    }
    std::fs::remove_dir_all(dist).unwrap();
}

#[test]
fn a_notarized_run_takes_dists_image_only_where_it_is_the_published_one() {
    let dist = scratch("delta-published");
    std::fs::write(dist.join(updates::universal_image_name("1.0.9")), "1.0.9").unwrap();
    std::fs::write(dist.join(updates::image_name("1.0.10", ARM)), "1.0.10").unwrap();
    let work = dist.join("work");
    let mut sh = Fake::new(github("published-{}"));
    let chosen = sources(&mut sh, "1.0.12", false, ARM, (&dist, &work)).unwrap();
    let chosen: Vec<(&str, PathBuf)> = chosen.iter().map(|s| (s.version.as_str(), s.image.clone())).collect();
    let downloads = work.join("downloads");
    assert_eq!(
        chosen,
        [
            ("1.0.11", downloads.join(updates::image_name("1.0.11", ARM))),
            ("1.0.10", dist.join(updates::image_name("1.0.10", ARM))),
            ("1.0.9", downloads.join(updates::universal_image_name("1.0.9")))
        ]
    );
    assert!(sh.commands[0].is(
        "gh",
        &["api", "--paginate", "repos/sventmueller/tapa/releases?per_page=100"]
    ));
    assert_eq!(
        sh.commands[0].after("--jq"),
        Some(".[] | select(.draft | not) | .tag_name"),
        "drafts are left out"
    );
    let fetched = sh
        .commands
        .iter()
        .filter(|c| c.line().contains("release download"))
        .count();
    assert_eq!(fetched, 2, "1.0.10 is not downloaded");
    assert!(sh.commands.iter().any(|c| {
        c.line()
            .starts_with("gh release download v1.0.9 --repo sventmueller/tapa --pattern Tapa-1.0.9.dmg")
    }));

    let mut tampered = Fake::new(github("tampered"));
    let refused = sources(&mut tampered, "1.0.12", false, ARM, (&dist, &work))
        .err()
        .expect("refused")
        .to_string();
    assert!(refused.contains("downloaded with SHA-256 tampered"), "{refused}");
    std::fs::remove_dir_all(dist).unwrap();
}

const SIGNATURE: &str = "sparkle:edSignature=\"c2ln\" length=\"5\"";

/// hdiutil mounting an image whose app carries Sparkle `sparkle`, and Sparkle's tools; `failing` makes BinaryDelta
/// fail to create.
fn stand_in(sparkle: &'static str, failing: bool) -> impl FnMut(&Command, &Call) -> Answer {
    move |cmd: &Command, call: &Call| {
        let program = Path::new(&call.program)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        match (program, call.args.first().map_or("", String::as_str)) {
            ("hdiutil", "attach") => {
                let app = arg(cmd, Some("-mountpoint")).join(format!("{NAME}.app"));
                let resources = updates::framework(&app).join("Versions/B/Resources");
                std::fs::create_dir_all(&resources).unwrap();
                std::fs::write(resources.join("Info.plist"), "plist").unwrap();
                (0, String::new())
            }
            ("plutil", _) => (0, format!("{sparkle}\n")),
            ("BinaryDelta", "create") if failing => (1, String::new()),
            ("BinaryDelta", "create") => {
                std::fs::write(arg(cmd, None), "patch").unwrap();
                (0, String::new())
            }
            ("BinaryDelta", "apply") => {
                let args: Vec<&std::ffi::OsStr> = cmd.get_args().collect();
                std::fs::create_dir_all(args[2]).unwrap();
                (0, String::new())
            }
            ("sign_update", _) => (0, format!("{SIGNATURE}\n")),
            _ => (0, String::new()),
        }
    }
}

fn two_sources(dir: &Path) -> Vec<Source> {
    ["1.0.10", "1.0.9"]
        .map(|version| Source {
            version: version.into(),
            image: dir.join(updates::image_name(version, ARM)),
        })
        .into()
}

#[test]
fn each_delta_is_made_checked_by_applying_it_and_signed_and_every_image_unmounted() {
    let dir = scratch("delta-create");
    let (work, sparkle) = (dir.join("work"), dir.join("sparkle"));
    let made = Made {
        version: "1.0.11",
        processor: ARM,
        sparkle: &sparkle,
        sign: true,
        work: &work,
    };
    let image = dir.join("Tapa.dmg");
    let mut sh = Fake::new(stand_in("2.10.1", false));
    let deltas = create(&mut sh, &image, &two_sources(&dir), &made).unwrap();

    let delta = |from: &str| work.join(updates::delta_name(from, "1.0.11", ARM));
    let made: Vec<(&str, &Path, &str)> = deltas
        .iter()
        .map(|d| (d.from.as_str(), d.file.as_path(), d.signature.as_str()))
        .collect();
    assert_eq!(
        made,
        [
            ("1.0.10", delta("1.0.10").as_path(), SIGNATURE),
            ("1.0.9", delta("1.0.9").as_path(), SIGNATURE)
        ]
    );
    let (new, old) = (work.join("mounts/new"), work.join("mounts/1.0.10"));
    sh.commands.retain(|command| command != "hdiutil info");
    let app = |mount: &Path| mount.join(format!("{NAME}.app")).display().to_string();
    let tool = sparkle.join("bin/BinaryDelta").display().to_string();
    let attach = "hdiutil attach -readonly -nobrowse -noverify -noautoopen -mountpoint";
    assert_eq!(
        sh.commands[0],
        format!("{attach} {} {}", new.display(), image.display())
    );
    assert_eq!(
        sh.commands[1],
        format!(
            "{attach} {} {}",
            old.display(),
            dir.join(updates::image_name("1.0.10", ARM)).display()
        )
    );
    assert!(
        sh.commands[2]
            .line()
            .starts_with("plutil -extract CFBundleShortVersionString raw -o - ")
    );
    assert_eq!(
        sh.commands[3],
        format!(
            "{tool} create --version 4 {} {} {}",
            app(&old),
            app(&new),
            delta("1.0.10").display()
        )
    );
    assert_eq!(
        sh.commands[4],
        format!(
            "{tool} apply {} {} {}",
            app(&old),
            work.join(format!("applied/{NAME}.app")).display(),
            delta("1.0.10").display()
        )
    );
    assert_eq!(sh.commands[5], format!("hdiutil detach {}", old.display()));
    assert_eq!(sh.commands[11], format!("hdiutil detach {}", new.display()));
    assert_eq!(sh.commands.len(), 14, "the two signatures last");
    assert_eq!(sh.of(&sparkle.join("bin/sign_update").display().to_string()).len(), 2);
    assert!(!work.join("applied").join(format!("{NAME}.app")).exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_dry_run_leaves_the_deltas_unsigned_and_an_old_sparkle_gets_none() {
    let dir = scratch("delta-unsigned");
    let (work, sparkle) = (dir.join("work"), dir.join("sparkle"));
    let made = Made {
        version: "1.0.11",
        processor: ARM,
        sparkle: &sparkle,
        sign: false,
        work: &work,
    };
    let mut sh = Fake::new(stand_in("2.10.1", false));
    let deltas = create(&mut sh, &dir.join("Tapa.dmg"), &two_sources(&dir), &made).unwrap();
    assert_eq!(
        deltas[0].signature,
        "sparkle:edSignature=\"DRY-RUN-NOT-SIGNED\" length=\"5\""
    );
    assert!(sh.of(&sparkle.join("bin/sign_update").display().to_string()).is_empty());

    let mut old = Fake::new(stand_in("2.0.0", false));
    assert!(
        create(&mut old, &dir.join("Tapa.dmg"), &two_sources(&dir), &made)
            .unwrap()
            .is_empty()
    );
    assert!(!old.commands.iter().any(|c| c.runs("BinaryDelta")));
    assert_eq!(
        old.commands
            .iter()
            .filter(|c| c.is("hdiutil", &["detach"]) && c.args.get(1).is_some_and(|mount| mount.starts_with('/')))
            .count(),
        3
    );

    let mut none = Fake::new(stand_in("2.10.1", false));
    assert!(create(&mut none, &dir.join("Tapa.dmg"), &[], &made).unwrap().is_empty());
    assert!(none.commands.is_empty(), "no image is mounted without sources");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_failing_delta_stops_the_release_with_both_images_unmounted() {
    let dir = scratch("delta-failing");
    let (work, sparkle) = (dir.join("work"), dir.join("sparkle"));
    std::fs::create_dir_all(work.join("mounts/new")).unwrap();
    let made = Made {
        version: "1.0.11",
        processor: ARM,
        sparkle: &sparkle,
        sign: true,
        work: &work,
    };
    let mut sh = Fake::new(stand_in("2.10.1", true));
    assert!(create(&mut sh, &dir.join("Tapa.dmg"), &two_sources(&dir), &made).is_err());
    sh.commands.retain(|command| command != "hdiutil info");
    let hdiutil: Vec<&str> = sh
        .commands
        .iter()
        .filter(|c| c.runs("hdiutil"))
        .filter_map(|c| c.args.first().map(String::as_str))
        .collect();
    assert_eq!(
        hdiutil,
        ["attach", "attach", "detach", "detach"],
        "an empty folder a run before left is no mount to detach"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// What `hdiutil info` printed with a release image open in a folder of the owner's own.
const INFO: &str = "framework       : 710\ndriver          : 710\n================================================\nimage-path      : IMAGE\nimage-alias     : IMAGE\nshadow-path     : <none>\nwriteable       : false\nprocess ID      : 77261\n/dev/disk4\tGUID_partition_scheme\t\n/dev/disk4s1\t7C3457EF-0000-11AA-AA11-00306543ECAC\t\n/dev/disk5\tEF57347C-0000-11AA-AA11-00306543ECAC\t\n/dev/disk5s1\t41504653-0000-11AA-AA11-00306543ECAC\tMOUNT\n";

#[test]
fn an_image_already_mounted_is_found_where_it_is() {
    let image = Path::new("/nowhere/dist/Tapa-1.0.10.dmg");
    let info = INFO
        .replace("IMAGE", "/nowhere/dist/Tapa-1.0.10.dmg")
        .replace("MOUNT", "/private/tmp/opened");
    assert_eq!(existing_mount(&info, image), Some(PathBuf::from("/private/tmp/opened")));
    assert_eq!(existing_mount(&info, Path::new("/nowhere/dist/Tapa-1.0.9.dmg")), None);
    assert_eq!(existing_mount("framework : 710\n", image), None);
}

#[test]
fn an_old_image_the_owner_has_open_is_read_where_it_is_and_left_mounted() {
    let dir = scratch("delta-opened");
    let (work, sparkle, opened) = (dir.join("work"), dir.join("sparkle"), dir.join("opened"));
    let resources = updates::framework(&opened.join(format!("{NAME}.app"))).join("Versions/B/Resources");
    std::fs::create_dir_all(&resources).unwrap();
    std::fs::write(resources.join("Info.plist"), "plist").unwrap();
    let made = Made {
        version: "1.0.11",
        processor: ARM,
        sparkle: &sparkle,
        sign: true,
        work: &work,
    };
    let sources = two_sources(&dir);
    let info = INFO
        .replace("IMAGE", &sources[0].image.display().to_string())
        .replace("MOUNT", &opened.display().to_string());
    let mut stand_in = stand_in("2.10.1", false);
    let mut sh = Fake::new(move |cmd: &Command, call: &Call| {
        if call.is("hdiutil", &["info"]) {
            (0, info.clone())
        } else {
            stand_in(cmd, call)
        }
    });
    let deltas = create(&mut sh, &dir.join("Tapa.dmg"), &sources, &made).unwrap();
    assert_eq!(deltas.len(), 2);
    let opened_image = sources[0].image.display().to_string();
    assert!(
        !sh.commands.iter().any(|command| command.line().contains(&opened_image)),
        "the open image is neither attached nor detached: {:?}",
        sh.commands
    );
    let old_app = opened.join(format!("{NAME}.app")).display().to_string();
    assert!(
        sh.commands
            .iter()
            .any(|command| command.line().contains(" create ") && command.line().contains(&old_app)),
        "the delta is made from the app where the owner has it open"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// `TAPA_DELTA_IMAGES=<old image>,<new image> cargo test -p xtask -- --ignored a_real_delta`: the delta step alone
/// with the real hdiutil and BinaryDelta, mounting below `/tmp`, unsigned.
#[test]
#[ignore = "makes a real delta between the two disk images TAPA_DELTA_IMAGES names"]
fn a_real_delta_between_two_images_applies_and_is_small() {
    let images = std::env::var("TAPA_DELTA_IMAGES").expect("TAPA_DELTA_IMAGES=<old image>,<new image>");
    let (old, new) = images.split_once(',').unwrap();
    let work = PathBuf::from(format!("/tmp/xtask-delta-{}", std::process::id()));
    let sparkle = updates::sparkle(&mut System).unwrap();
    let made = Made {
        version: "new",
        processor: ARM,
        sparkle: &sparkle,
        sign: false,
        work: &work,
    };
    let source = Source {
        version: "old".into(),
        image: old.into(),
    };
    let started = std::time::Instant::now();
    let deltas = create(&mut System, Path::new(new), &[source], &made).unwrap();
    let size = std::fs::metadata(&deltas[0].file).unwrap().len();
    let image = std::fs::metadata(new).unwrap().len();
    println!(
        "delta {size} bytes against an image of {image}, in {:?}",
        started.elapsed()
    );
    assert!(size < image / 4);
    let mounted = System.stdout(&mut Command::new("mount")).unwrap();
    assert!(!mounted.contains(&work.display().to_string()), "{mounted}");
    std::fs::remove_dir_all(work).unwrap();
}

#[test]
fn a_format_4_delta_that_does_not_apply_is_made_again_in_format_3() {
    let dir = scratch("delta-fallback");
    let (work, sparkle) = (dir.join("work"), dir.join("sparkle"));
    let made = Made {
        version: "1.0.11",
        processor: ARM,
        sparkle: &sparkle,
        sign: true,
        work: &work,
    };
    let mut normal = stand_in("2.10.1", false);
    let mut format = String::new();
    let mut sh = Fake::new(move |cmd: &Command, call: &Call| {
        match call.args.first().map(String::as_str) {
            Some("create") => format.clone_from(&call.args[2]),
            Some("apply") if format == "4" => return (1, String::new()),
            _ => {}
        }
        normal(cmd, call)
    });
    let sources = &two_sources(&dir)[..1];
    let deltas = create(&mut sh, &dir.join("Tapa.dmg"), sources, &made).unwrap();
    assert_eq!(deltas.len(), 1);
    let tool = sparkle.join("bin/BinaryDelta").display().to_string();
    let creates: Vec<String> = sh
        .of(&tool)
        .iter()
        .filter(|line| line.contains(" create "))
        .map(|line| line.split_whitespace().nth(3).unwrap_or_default().to_string())
        .collect();
    assert_eq!(creates, ["4", "3"]);
    assert!(!work.join("applied").join(format!("{NAME}.app")).exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_format_3_delta_that_does_not_apply_stops_the_release() {
    let dir = scratch("delta-no-fallback");
    let (work, sparkle) = (dir.join("work"), dir.join("sparkle"));
    let made = Made {
        version: "1.0.11",
        processor: ARM,
        sparkle: &sparkle,
        sign: true,
        work: &work,
    };
    let mut normal = stand_in("2.10.1", false);
    let mut sh = Fake::new(move |cmd: &Command, call: &Call| {
        if call.args.first().map(String::as_str) == Some("apply") {
            return (1, String::new());
        }
        normal(cmd, call)
    });
    let sources = &two_sources(&dir)[..1];
    assert!(create(&mut sh, &dir.join("Tapa.dmg"), sources, &made).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
