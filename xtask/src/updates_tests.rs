//! Sparkle's download, framework and keys and the update feed, with a shell that stands in for curl, tar and
//! Sparkle's tools.

use super::*;
use crate::shell::fake::{Call, Fake, arg, scratch};

fn notes() -> Vec<(String, String)> {
    vec![("en".into(), "- New.\n".into()), ("de".into(), "- Neu.\n".into())]
}

const RELEASES_PAGE: &str = "https://h.example/releases";

fn download(processor: Processor, deltas: Vec<DeltaEntry<'static>>) -> Download<'static> {
    Download {
        processor,
        url: image_url(RELEASES_PAGE, "1.0.11", processor),
        signature: "sparkle:edSignature=\"c2ln\" length=\"42\"",
        deltas,
    }
}

fn feed(notes: &[(String, String)], downloads: &[Download]) -> Result<String, Error> {
    appcast(&Entry {
        version: "1.0.11",
        date: "Sat, 07 Nov 2026 12:00:00 +0000",
        notes,
        downloads,
    })
}

#[test]
fn the_feed_offers_each_processor_its_signed_image_with_the_notes_in_each_language() {
    let both = || Processor::ALL.map(|processor| download(processor, Vec::new()));
    let written = feed(&notes(), &both()).unwrap();
    assert!(!written.contains("sparkle:deltas"));
    for arch in ["arm64", "x86_64"] {
        assert!(written.contains(&format!(
            "<enclosure url=\"{RELEASES_PAGE}/download/v1.0.11/{NAME}-1.0.11-{arch}.dmg\" \
             sparkle:edSignature=\"c2ln\" length=\"42\" type=\"application/octet-stream\"/>"
        )));
    }
    for part in [
        "<sparkle:version>1.0.11</sparkle:version>",
        "<sparkle:minimumSystemVersion>14.0</sparkle:minimumSystemVersion>",
        "      <description sparkle:format=\"markdown\" xml:lang=\"en\"><![CDATA[- New.]]></description>\n\
         \x20     <description sparkle:format=\"markdown\" xml:lang=\"de\"><![CDATA[- Neu.]]></description>\n",
    ] {
        assert_eq!(written.matches(part).count(), 2, "{part}");
    }
    let mut unsigned = both();
    unsigned[1].signature = "ERROR: no key";
    assert!(feed(&notes(), &unsigned).is_err());
    assert!(feed(&[("en".to_string(), "a ]]> b".to_string())], &both()).is_err());
}

#[test]
fn the_item_for_apple_silicon_comes_first_and_alone_requires_it() {
    let swapped = [Processor::Intel, Processor::AppleSilicon].map(|processor| download(processor, Vec::new()));
    let written = feed(&notes(), &swapped).unwrap();
    assert_eq!(
        written
            .matches("      <sparkle:hardwareRequirements>arm64</sparkle:hardwareRequirements>\n")
            .count(),
        1
    );
    let release = offered(&written).unwrap();
    let items: Vec<(Option<&str>, &str)> = release
        .items
        .iter()
        .map(|item| (item.hardware.as_deref(), item.enclosures[0].url.as_str()))
        .collect();
    let [arm, intel] = Processor::ALL.map(|processor| image_url(RELEASES_PAGE, "1.0.11", processor));
    assert_eq!(items, [(Some("arm64"), arm.as_str()), (None, intel.as_str())]);
    assert!(
        feed(&notes(), &swapped[..1]).is_err(),
        "a processor without a download would get none or the other's"
    );
}

#[test]
fn the_feed_offers_each_signed_delta_from_the_version_it_patches() {
    let deltas = |processor: Processor, signature: &'static str| -> Vec<DeltaEntry<'static>> {
        ["1.0.10", "1.0.9"]
            .map(|from| DeltaEntry {
                from,
                url: delta_url(RELEASES_PAGE, from, "1.0.11", processor),
                signature,
            })
            .into()
    };
    let signed = "sparkle:edSignature=\"ZGVsdGE=\" length=\"2110406\"";
    let written = feed(&notes(), &Processor::ALL.map(|p| download(p, deltas(p, signed)))).unwrap();
    assert!(
        written.contains(&format!(
            "type=\"application/octet-stream\"/>\n      <sparkle:deltas>\n        <enclosure \
             url=\"{RELEASES_PAGE}/download/v1.0.11/{NAME}-1.0.10-1.0.11-arm64.delta\" \
             sparkle:deltaFrom=\"1.0.10\" {signed} type=\"application/octet-stream\"/>\n"
        )),
        "{written}"
    );
    assert!(written.contains("</sparkle:deltas>\n    </item>"), "{written}");
    let release = offered(&written).unwrap();
    assert_eq!(release.version, "1.0.11");
    assert_eq!(release.items.len(), 2);
    for (processor, item) in Processor::ALL.into_iter().zip(release.items) {
        let delta = |from: &str| Enclosure {
            url: delta_url(RELEASES_PAGE, from, "1.0.11", processor),
            length: "2110406".into(),
            signature: "ZGVsdGE=".into(),
            delta_from: Some(from.into()),
        };
        assert_eq!(
            item.enclosures,
            [
                Enclosure {
                    url: image_url(RELEASES_PAGE, "1.0.11", processor),
                    length: "42".into(),
                    signature: "c2ln".into(),
                    delta_from: None
                },
                delta("1.0.10"),
                delta("1.0.9"),
            ]
        );
    }
    assert!(feed(&notes(), &Processor::ALL.map(|p| download(p, deltas(p, "ERROR")))).is_err());
}

#[test]
fn a_delta_is_named_after_both_versions_and_its_processor_and_only_such_a_name_reads_as_one() {
    for processor in Processor::ALL {
        let name = delta_name("1.0.10", "1.0.11", processor);
        assert_eq!(name, format!("{NAME}-1.0.10-1.0.11-{}.delta", processor.arch()));
        assert_eq!(delta_source(&name, "1.0.11"), Some((processor, "1.0.10")));
        assert_eq!(delta_source(&name, "1.0.12"), None);
        assert_eq!(delta_source(&image_name("1.0.11", processor), "1.0.11"), None);
        assert_eq!(delta_source(&delta_name("x", "1.0.11", processor), "1.0.11"), None);
    }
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
fn serving(checksum: &'static str) -> impl FnMut(&Command, &Call) -> (i32, String) {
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
    let mut sh = Fake::new(serving(SPARKLE_SHA256));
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
    let mut sh = Fake::new(serving("0bad"));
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
    let mut sh = Fake::new(|cmd: &Command, call: &Call| {
        if call.runs("lipo") {
            return (0, String::new());
        }
        let framework = arg(cmd, None);
        std::fs::create_dir_all(framework.join("Versions/B/XPCServices/Installer.xpc")).unwrap();
        std::fs::create_dir_all(framework.join("Versions/B/Autoupdate")).unwrap();
        std::fs::write(framework.join("XPCServices"), "link").unwrap();
        (0, String::new())
    });
    embed_sparkle(&mut sh, &app, &dir.join("sparkle"), Some(Processor::Intel)).unwrap();
    let framework = framework(&app);
    assert_eq!(
        sh.commands[0],
        format!(
            "ditto {} {}",
            dir.join("sparkle/Sparkle.framework").display(),
            framework.display()
        )
    );
    let thinned: Vec<String> = sparkle_programs(&app)
        .iter()
        .map(|program| program.display())
        .map(|program| format!("lipo {program} -thin x86_64 -output {program}"))
        .collect();
    assert_eq!(sh.commands[1..], thinned);
    assert!(framework.join("Versions/B/Autoupdate").exists());
    assert!(!framework.join("Versions/B/XPCServices").exists() && !framework.join("XPCServices").exists());
    assert!(app.join("Contents/Resources/LICENSE-sparkle").is_file());
    assert_eq!(sparkle_programs(&app)[0], framework.join("Versions/B/Sparkle"));
    assert_eq!(nested_code(&app).last(), Some(&framework));
    assert!(nested_code(&dir.join("B.app")).is_empty());
    let mut both = Fake::new(|_: &Command, _: &Call| (0, String::new()));
    std::fs::create_dir_all(framework.join("Versions/B/XPCServices")).unwrap();
    std::fs::write(framework.join("XPCServices"), "link").unwrap();
    embed_sparkle(&mut both, &app, &dir.join("sparkle"), None).unwrap();
    assert!(
        both.of("lipo").is_empty(),
        "a build for this Mac keeps both processors' code"
    );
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
    assert_eq!(universal_image_name("1.2.3"), format!("{}-1.2.3.dmg", file_stem()));
    assert!(!file_stem().contains(' '));
    assert_eq!(
        Processor::ALL.map(latest_image_name),
        ["arm64", "x86_64"].map(|arch| format!("{}-{arch}.dmg", file_stem()))
    );
}

#[test]
fn a_feed_is_read_as_xml_even_with_one_item_for_both_processors_and_a_broken_one_is_refused() {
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
        release.items,
        [Item {
            hardware: None,
            enclosures: vec![Enclosure {
                url: "https://h.example/T-1.0.4.dmg".into(),
                length: "9".into(),
                signature: "c2ln".into(),
                delta_from: None,
            }],
        }]
    );
    let item = &feed[feed.find("<item>").unwrap()..feed.find("</channel>").unwrap()];
    let two_versions = feed.replace("</channel>", &format!("{}</channel>", item.replace("1.0.4", "1.0.5")));
    for (broken, refusal) in [
        ("<rss><channel><item>", "the update feed: "),
        ("<rss><channel></channel></rss>", "offers no release"),
        (&two_versions, "offers 1.0.4 and 1.0.5"),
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
