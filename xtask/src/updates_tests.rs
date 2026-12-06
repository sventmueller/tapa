//! Sparkle's download, framework and keys and the update feed, with a shell that stands in for curl, tar and
//! Sparkle's tools.

use super::*;
use crate::shell::fake::{Call, Fake, arg, scratch};

fn notes() -> Vec<(String, String)> {
    vec![("en".into(), "- New.\n".into()), ("de".into(), "- Neu.\n".into())]
}

#[test]
fn the_feed_offers_the_signed_image_with_its_notes_in_each_language() {
    let signature = "sparkle:edSignature=\"c2ln\" length=\"42\"";
    let url = image_url("https://h.example/releases", "1.0.4");
    let notes = notes();
    let entry = Entry {
        version: "1.0.4",
        url: &url,
        signature,
        date: "Sat, 07 Nov 2026 12:00:00 +0000",
        notes: &notes,
        deltas: &[],
    };
    let feed = appcast(&entry).unwrap();
    assert!(!feed.contains("sparkle:deltas"));
    assert!(feed.contains(&format!(
        "<enclosure url=\"https://h.example/releases/download/v1.0.4/{}\" \
         sparkle:edSignature=\"c2ln\" length=\"42\" type=\"application/octet-stream\"/>",
        image_name("1.0.4")
    )));
    assert!(feed.contains("<sparkle:version>1.0.4</sparkle:version>"));
    assert!(feed.contains("<sparkle:minimumSystemVersion>14.0</sparkle:minimumSystemVersion>"));
    assert!(feed.contains(
        "      <description sparkle:format=\"markdown\" xml:lang=\"en\"><![CDATA[- New.]]></description>\n\
         \x20     <description sparkle:format=\"markdown\" xml:lang=\"de\"><![CDATA[- Neu.]]></description>\n"
    ));
    assert!(
        appcast(&Entry {
            signature: "ERROR: no key",
            ..entry
        })
        .is_err()
    );
    let broken = vec![("en".to_string(), "a ]]> b".to_string())];
    assert!(
        appcast(&Entry {
            notes: &broken,
            ..entry
        })
        .is_err()
    );
}

#[test]
fn the_feed_offers_each_signed_delta_from_the_version_it_patches() {
    let releases = "https://h.example/releases";
    let url = image_url(releases, "1.0.11");
    let notes = notes();
    let deltas = [
        DeltaEntry {
            from: "1.0.10",
            url: delta_url(releases, "1.0.10", "1.0.11"),
            signature: "sparkle:edSignature=\"ZGVsdGE=\" length=\"2110406\"",
        },
        DeltaEntry {
            from: "1.0.9",
            url: delta_url(releases, "1.0.9", "1.0.11"),
            signature: "sparkle:edSignature=\"ZA==\" length=\"3300000\"",
        },
    ];
    let entry = Entry {
        version: "1.0.11",
        url: &url,
        signature: "sparkle:edSignature=\"c2ln\" length=\"42\"",
        date: "Sun, 29 Nov 2026 08:48:53 +0000",
        notes: &notes,
        deltas: &deltas,
    };
    let feed = appcast(&entry).unwrap();
    assert!(
        feed.contains(&format!(
            "type=\"application/octet-stream\"/>\n      <sparkle:deltas>\n        <enclosure \
             url=\"{releases}/download/v1.0.11/{NAME}-1.0.10-1.0.11.delta\" sparkle:deltaFrom=\"1.0.10\" \
             sparkle:edSignature=\"ZGVsdGE=\" length=\"2110406\" type=\"application/octet-stream\"/>\n"
        )),
        "{feed}"
    );
    assert!(feed.contains("</sparkle:deltas>\n    </item>"), "{feed}");
    let release = offered(&feed).unwrap();
    assert_eq!(release.version, "1.0.11");
    let offered = release.enclosures;
    assert_eq!(
        offered,
        [
            Enclosure {
                url: url.clone(),
                length: "42".into(),
                signature: "c2ln".into(),
                delta_from: None
            },
            Enclosure {
                url: delta_url(releases, "1.0.10", "1.0.11"),
                length: "2110406".into(),
                signature: "ZGVsdGE=".into(),
                delta_from: Some("1.0.10".into())
            },
            Enclosure {
                url: delta_url(releases, "1.0.9", "1.0.11"),
                length: "3300000".into(),
                signature: "ZA==".into(),
                delta_from: Some("1.0.9".into())
            },
        ]
    );
    let unsigned = [DeltaEntry {
        signature: "ERROR",
        ..deltas[0].clone()
    }];
    assert!(
        appcast(&Entry {
            deltas: &unsigned,
            ..entry
        })
        .is_err()
    );
}

#[test]
fn a_delta_is_named_after_both_versions_and_only_such_a_name_reads_as_one() {
    assert_eq!(delta_name("1.0.10", "1.0.11"), format!("{NAME}-1.0.10-1.0.11.delta"));
    assert_eq!(delta_source(&delta_name("1.0.10", "1.0.11"), "1.0.11"), Some("1.0.10"));
    assert_eq!(delta_source(&delta_name("1.0.10", "1.0.11"), "1.0.12"), None);
    assert_eq!(delta_source(&image_name("1.0.11"), "1.0.11"), None);
    assert_eq!(delta_source(&format!("{NAME}-x-1.0.11.delta"), "1.0.11"), None);
    let dir = scratch("updates-unsigned");
    std::fs::write(dir.join("d.delta"), [0u8; 9]).unwrap();
    assert_eq!(
        unsigned(&dir.join("d.delta")).unwrap(),
        "sparkle:edSignature=\"DRY-RUN-NOT-SIGNED\" length=\"9\""
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_app_signs_its_updates_with_the_key_splat_and_lowspeak_use() {
    assert_eq!(
        UPDATE_KEY_ACCOUNT, "ed25519",
        "Sparkle's default account, shared with Splat and Lowspeak"
    );
    assert_eq!(
        UPDATE_PUBLIC_KEY, "21sUy80rKTKlgQLPk+T7UrAkoqVQ+VV+6rfHKVAL4EU=",
        "Splat's and Lowspeak's key"
    );
    assert_eq!(update_key(&mut System, true).unwrap(), UPDATE_PUBLIC_KEY);
    let import = missing_key(false);
    assert!(
        import.contains("generate_keys --account ed25519 -f <file>`"),
        "{import}"
    );
    assert!(import.contains("UPDATE_PUBLIC_KEY in crates/term-product/src/lib.rs"));
    assert!(!missing_key(true).contains("import"));
}

#[test]
fn the_updater_is_on_only_with_a_feed() {
    assert!(info_plist_keys(None).is_empty());
    let keys = info_plist_keys(Some(&Feed {
        url: "https://h.example/appcast.xml",
        key: "KEY",
    }));
    assert_eq!(
        keys,
        "\t<key>SUFeedURL</key>\n\t<string>https://h.example/appcast.xml</string>\n\t<key>SUPublicEDKey</key>\n\t\
         <string>KEY</string>\n"
    );
}

/// curl, shasum and tar as they behave for Sparkle's archive whose checksum is `checksum`.
fn download(checksum: &'static str) -> impl FnMut(&Command, &Call) -> (i32, String) {
    move |cmd: &Command, call: &Call| match call.program.as_str() {
        "curl" => {
            std::fs::write(arg(cmd, Some("-o")), "archive").unwrap();
            (0, String::new())
        }
        "shasum" => (0, format!("{checksum}  archive\n")),
        "tar" => {
            std::fs::create_dir_all(arg(cmd, Some("-C")).join("Sparkle.framework")).unwrap();
            (0, String::new())
        }
        _ => (0, String::new()),
    }
}

#[test]
fn sparkle_is_downloaded_once_checked_against_its_checksum_and_unpacked() {
    let target = scratch("sparkle-download");
    let mut sh = Fake::new(download(SPARKLE_SHA256));
    let dir = sparkle_in(&mut sh, &target).unwrap();
    assert_eq!(dir, target.join(format!("sparkle-{SPARKLE_VERSION}")));
    assert!(dir.join("Sparkle.framework").is_dir());
    let archive = target.join(format!("Sparkle-{SPARKLE_VERSION}.tar.xz"));
    assert!(!archive.exists() && !target.join(format!("sparkle-{SPARKLE_VERSION}.partial")).exists());
    assert!(
        sh.commands[0]
            .line()
            .starts_with("curl -fsSL --proto =https --proto-redir =https -o")
    );
    assert!(
        sh.commands[0]
            .line()
            .ends_with(&format!("{SPARKLE_VERSION}/Sparkle-{SPARKLE_VERSION}.tar.xz"))
    );
    assert_eq!(sh.commands.len(), 3);
    assert_eq!(sparkle_in(&mut sh, &target).unwrap(), dir);
    assert_eq!(sh.commands.len(), 3, "an unpacked release is not downloaded again");
    std::fs::remove_dir_all(target).unwrap();

    let target = scratch("sparkle-tampered");
    let mut sh = Fake::new(download("0bad"));
    let failed = sparkle_in(&mut sh, &target).unwrap_err().to_string();
    assert!(
        failed.ends_with(&format!("has checksum 0bad, expected {SPARKLE_SHA256}")),
        "{failed}"
    );
    assert!(!target.join(format!("Sparkle-{SPARKLE_VERSION}.tar.xz")).exists());
    assert!(sh.of("tar").is_empty());
    std::fs::remove_dir_all(target).unwrap();
}

#[test]
fn the_embedded_framework_leaves_out_the_xpc_services_of_sandboxed_apps() {
    let dir = scratch("sparkle-embed");
    let app = dir.join("A.app");
    std::fs::create_dir_all(app.join("Contents/Resources")).unwrap();
    std::fs::create_dir_all(dir.join("sparkle")).unwrap();
    std::fs::write(dir.join("sparkle/LICENSE"), "MIT").unwrap();
    let mut sh = Fake::new(|cmd: &Command, _: &Call| {
        let framework = arg(cmd, None);
        std::fs::create_dir_all(framework.join("Versions/B/XPCServices/Installer.xpc")).unwrap();
        std::fs::create_dir_all(framework.join("Versions/B/Autoupdate")).unwrap();
        std::fs::write(framework.join("XPCServices"), "link").unwrap();
        (0, String::new())
    });
    embed_sparkle(&mut sh, &app, &dir.join("sparkle")).unwrap();
    let framework = framework(&app);
    assert_eq!(
        sh.commands,
        [format!(
            "ditto {} {}",
            dir.join("sparkle/Sparkle.framework").display(),
            framework.display()
        )]
    );
    assert!(framework.join("Versions/B/Autoupdate").exists());
    assert!(!framework.join("Versions/B/XPCServices").exists() && !framework.join("XPCServices").exists());
    assert!(app.join("Contents/Resources/LICENSE-sparkle").is_file());
    assert_eq!(sparkle_programs(&app)[0], framework.join("Versions/B/Sparkle"));
    assert_eq!(nested_code(&app).last(), Some(&framework));
    assert!(nested_code(&dir.join("B.app")).is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_notarized_release_needs_the_keychains_key_to_be_the_published_one() {
    let target = scratch("sparkle-key");
    std::fs::create_dir_all(target.join(format!("sparkle-{SPARKLE_VERSION}/Sparkle.framework"))).unwrap();
    let answering = |present: i32, key: &'static str| {
        move |_: &Command, call: &Call| {
            if call.is("security", &["find-generic-password"]) {
                (present, String::new())
            } else {
                (0, format!("{key}\n"))
            }
        }
    };
    let mut sh = Fake::new(answering(0, "PUBLIC"));
    assert_eq!(update_key_of(&mut sh, false, "PUBLIC", &target).unwrap(), "PUBLIC");
    assert_eq!(
        sh.commands[0],
        format!("security find-generic-password -s {UPDATE_KEY_SERVICE} -a {UPDATE_KEY_ACCOUNT}")
    );
    assert_eq!(
        sh.commands[1],
        format!("{} -p --account {UPDATE_KEY_ACCOUNT}", generate_keys(&target).display())
    );
    let mut other = Fake::new(answering(0, "OTHER"));
    let wrong = update_key_of(&mut other, false, "PUBLIC", &target)
        .unwrap_err()
        .to_string();
    assert!(
        wrong.starts_with("the keychain's update signing key OTHER under"),
        "{wrong}"
    );
    let mut absent = Fake::new(answering(44, ""));
    assert_eq!(
        update_key_of(&mut absent, false, "PUBLIC", &target)
            .unwrap_err()
            .to_string(),
        missing_key(false)
    );
    let mut unpublished = Fake::new(answering(0, ""));
    assert_eq!(
        update_key_of(&mut unpublished, false, "", &target)
            .unwrap_err()
            .to_string(),
        missing_key(true)
    );
    assert_eq!(
        update_key_of(&mut unpublished, true, "", &target).unwrap(),
        DRY_RUN_UPDATE_KEY
    );
    let mut asked = Fake::new(answering(0, ""));
    assert_eq!(update_key_of(&mut asked, true, "PUBLIC", &target).unwrap(), "PUBLIC");
    assert!(asked.commands.is_empty(), "a dry run asks the keychain nothing");

    let mut signer = Fake::new(|_: &Command, _: &Call| (0, "sparkle:edSignature=\"x\" length=\"1\"\n".into()));
    let signed = sign_update(&mut signer, &target, Path::new("/i.dmg")).unwrap();
    assert_eq!(signed, "sparkle:edSignature=\"x\" length=\"1\"\n");
    assert_eq!(
        signer.commands,
        [format!(
            "{} --account {UPDATE_KEY_ACCOUNT} /i.dmg",
            target.join("bin/sign_update").display()
        )]
    );
    let mut empty = Fake::new(|_: &Command, _: &Call| (0, String::new()));
    assert_eq!(
        sha256(&mut empty, Path::new("/i.dmg")).unwrap_err().to_string(),
        "no checksum for /i.dmg"
    );
    std::fs::remove_dir_all(target).unwrap();
}

#[test]
fn a_release_is_built_for_real_only_once_its_address_is_known() {
    assert_eq!(releases(true).unwrap(), term_product::RELEASES);
    assert_eq!(releases_of("", true).unwrap(), DRY_RUN_RELEASES);
    assert!(releases_of("", false).is_err());
    assert_eq!(
        feed_url("https://h.example/r"),
        "https://h.example/r/latest/download/appcast.xml"
    );
    assert_eq!(
        term_product::feed_url().as_deref(),
        Some(feed_url(term_product::RELEASES).as_str())
    );
    assert!(image_name("1.2.3").ends_with("-1.2.3.dmg") && !image_name("1.2.3").contains(' '));
    assert_eq!(latest_image_name(), format!("{NAME}.dmg"));
}

#[test]
fn a_feed_is_read_as_xml_and_anything_but_one_release_with_its_downloads_is_refused() {
    let feed = r#"<?xml version="1.0"?>
<rss xmlns:s="http://www.andymatuschak.org/xml-namespaces/sparkle" version="2.0"><channel><item>
  <s:version> 1.0.4 </s:version>
  <description xml:lang="de"><![CDATA[- Neu & "besser".]]></description>
  <enclosure type="application/octet-stream" length='9' s:edSignature="c2ln" url="https://h.example/T-1.0.4.dmg"/>
</item></channel></rss>"#;
    let release = offered(feed).unwrap();
    assert_eq!(
        release.version, "1.0.4",
        "another prefix for Sparkle's namespace reads the same"
    );
    assert_eq!(release.notes, [("de".to_string(), "- Neu & \"besser\".".to_string())]);
    assert_eq!(
        release.enclosures,
        [Enclosure {
            url: "https://h.example/T-1.0.4.dmg".into(),
            length: "9".into(),
            signature: "c2ln".into(),
            delta_from: None,
        }]
    );
    for (broken, refusal) in [
        ("<rss><channel><item>", "the update feed: "),
        ("<rss><channel></channel></rss>", "offers 0 releases"),
        ("<rss><channel><item/><item/></channel></rss>", "offers 2 releases"),
        (
            "<rss><channel><item><enclosure url=\"u\" length=\"1\"/></item></channel></rss>",
            "no sparkle:version",
        ),
        (
            &feed.replace(" length='9'", ""),
            "an enclosure of the update feed has no length",
        ),
    ] {
        let error = offered(broken).unwrap_err();
        assert!(error.contains(refusal), "{error}");
    }
}
