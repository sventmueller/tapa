//! The app bundle with its property list (F216, F217) and an ad-hoc signature for this Mac.

use std::path::{Path, PathBuf};
use std::process::Command;

use term_product::{BUNDLE_ID, NAME, URL_SCHEME};

use crate::mac_programs::{build_mac_programs, mac_program};
use crate::services::SERVICES;
use crate::*;

/// Assumption A2.
const MINIMUM_SYSTEM: &str = "14.0";

/// What macOS shows when a program in the terminal asks for a protected service; macOS charges the terminal with
/// whatever its children do, so without these keys their requests fail silently (F217).
pub(crate) const USAGE: &[(&str, &str)] = &[
    (
        "NSAppleEventsUsageDescription",
        "A program running in the terminal wants to control another app.",
    ),
    (
        "NSBluetoothAlwaysUsageDescription",
        "A program running in the terminal wants to use Bluetooth.",
    ),
    (
        "NSCalendarsUsageDescription",
        "A program running in the terminal wants to read your calendars.",
    ),
    (
        "NSCameraUsageDescription",
        "A program running in the terminal wants to use the camera.",
    ),
    (
        "NSContactsUsageDescription",
        "A program running in the terminal wants to read your contacts.",
    ),
    (
        "NSDesktopFolderUsageDescription",
        "A program running in the terminal wants to read files on the desktop.",
    ),
    (
        "NSDocumentsFolderUsageDescription",
        "A program running in the terminal wants to read your documents.",
    ),
    (
        "NSDownloadsFolderUsageDescription",
        "A program running in the terminal wants to read your downloads.",
    ),
    (
        "NSLocalNetworkUsageDescription",
        "A program running in the terminal wants to reach devices on your network.",
    ),
    (
        "NSLocationUsageDescription",
        "A program running in the terminal wants to know your location.",
    ),
    (
        "NSMicrophoneUsageDescription",
        "Dictation, and programs running in the terminal, use the microphone.",
    ),
    (
        "NSNetworkVolumesUsageDescription",
        "A program running in the terminal wants to read files on network volumes.",
    ),
    (
        "NSPhotoLibraryUsageDescription",
        "A program running in the terminal wants to read your photos.",
    ),
    (
        "NSRemindersUsageDescription",
        "A program running in the terminal wants to read your reminders.",
    ),
    (
        "NSRemovableVolumesUsageDescription",
        "A program running in the terminal wants to read files on removable volumes.",
    ),
    (
        "NSSpeechRecognitionUsageDescription",
        "A program running in the terminal wants to recognise speech.",
    ),
    (
        "NSSystemAdministrationUsageDescription",
        "A program running in the terminal wants to change system settings.",
    ),
];

pub(crate) fn languages(resources: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(resources)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.strip_suffix(".lproj").map(str::to_string))
        .collect();
    found.sort();
    found
}

pub(crate) fn info_plist(
    bundle_id: &str,
    name: &str,
    version: &str,
    scheme: &str,
    feed: Option<&updates::Feed>,
) -> String {
    let updates = updates::info_plist_keys(feed);
    let mut usage = String::new();
    for (key, text) in USAGE {
        usage.push_str(&format!("\t<key>{key}</key>\n\t<string>{text}</string>\n"));
    }
    let languages: String = languages(&root().join("resources"))
        .iter()
        .map(|language| format!("\t\t<string>{language}</string>\n"))
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>de</string>
	<key>CFBundleLocalizations</key>
	<array>
{languages}	</array>
	<key>CFBundleExecutable</key>
	<string>tapa</string>
	<key>CFBundleIdentifier</key>
	<string>{bundle_id}</string>
	<key>CFBundleName</key>
	<string>{name}</string>
	<key>CFBundleDisplayName</key>
	<string>{name}</string>
	<key>CFBundleIconFile</key><string>AppIcon</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>{version}</string>
	<key>CFBundleVersion</key>
	<string>{version}</string>
	<key>LSMinimumSystemVersion</key>
	<string>{MINIMUM_SYSTEM}</string>
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.developer-tools</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSPrincipalClass</key>
	<string>NSApplication</string>
	<key>NSSupportsAutomaticTermination</key>
	<false/>
	<key>NSSupportsSuddenTermination</key>
	<false/>
	<key>CFBundleURLTypes</key>
	<array>
		<dict>
			<key>CFBundleURLName</key>
			<string>Secure Shell</string>
			<key>CFBundleURLSchemes</key>
			<array>
				<string>ssh</string>
			</array>
			<key>LSHandlerRank</key>
			<string>Alternate</string>
		</dict>
		<dict>
			<key>CFBundleURLName</key>
			<string>{name}</string>
			<key>CFBundleURLSchemes</key>
			<array>
				<string>{scheme}</string>
			</array>
		</dict>
	</array>
	<key>CFBundleDocumentTypes</key>
	<array>
		<dict>
			<key>CFBundleTypeName</key>
			<string>Shell Script</string>
			<key>CFBundleTypeRole</key>
			<string>Shell</string>
			<key>LSHandlerRank</key>
			<string>Alternate</string>
			<key>LSItemContentTypes</key>
			<array>
				<string>com.apple.terminal.shell-script</string>
				<string>public.unix-executable</string>
				<string>public.shell-script</string>
			</array>
		</dict>
		<dict>
			<key>CFBundleTypeName</key>
			<string>Folder</string>
			<key>CFBundleTypeRole</key>
			<string>Shell</string>
			<key>LSHandlerRank</key>
			<string>Alternate</string>
			<key>LSItemContentTypes</key>
			<array>
				<string>public.folder</string>
			</array>
		</dict>
	</array>
{usage}{updates}</dict>
</plist>
"#
    )
}

pub(crate) struct Identity {
    pub(crate) name: String,
    pub(crate) bundle_id: String,
    pub(crate) scheme: String,
}

impl Identity {
    /// The distribution shares the release's identity; the debug build has its own.
    pub(crate) fn of(release: bool) -> Identity {
        if release {
            Identity {
                name: NAME.to_string(),
                bundle_id: BUNDLE_ID.to_string(),
                scheme: URL_SCHEME.to_string(),
            }
        } else {
            Identity {
                name: format!("{NAME} Debug"),
                bundle_id: format!("{BUNDLE_ID}.debug"),
                scheme: format!("{URL_SCHEME}-debug"),
            }
        }
    }
}

pub(crate) fn executable(app: &Path) -> PathBuf {
    app.join("Contents/MacOS").join(PROGRAM)
}

/// In the order `lay_out` takes them.
pub(crate) fn program_names() -> Vec<&'static str> {
    std::iter::once(PROGRAM)
        .chain(SERVICES.iter().map(|service| service.program))
        .collect()
}

pub(crate) fn bundle(release: bool) -> Result<PathBuf, Error> {
    bundle_with(&mut System, release)
}

fn bundle_with(sh: &mut dyn Shell, release: bool) -> Result<PathBuf, Error> {
    let mut cargo = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    cargo.current_dir(root()).args(["build", "-p", PACKAGE]);
    for name in program_names() {
        cargo.args(["--bin", name]);
    }
    if release {
        // Dictation builds whisper.cpp with cmake, which the debug app and its self-test leave out.
        cargo.args(["--release", "--features", "dictation"]);
    }
    if std::env::args().any(|arg| {
        matches!(
            arg.as_str(),
            "--selftest" | "selftest" | "selftest-suite" | "esctest" | "vttest"
        )
    }) {
        cargo.args(["--features", "selftest"]);
    }
    sh.run(&mut cargo)?;
    let profile = if release { "release" } else { "debug" };
    let identity = Identity::of(release);
    let app = target_dir().join(profile).join(format!("{}.app", identity.name));
    let programs: Vec<PathBuf> = program_names()
        .iter()
        .map(|name| target_dir().join(profile).join(name))
        .collect();
    let url = term_product::feed_url().filter(|_| release);
    let feed = url.as_deref().map(|url| updates::Feed {
        url,
        key: term_product::UPDATE_PUBLIC_KEY,
    });
    lay_out(
        sh,
        &app,
        &programs,
        &identity,
        &version()?,
        feed.as_ref().map(|feed| (feed, None)),
    )?;
    if std::env::args().any(|arg| arg == "--icloud") {
        return sign_for_icloud(sh, &app, &identity, release);
    }
    let signer = local_signer(sh).0;
    for service in SERVICES {
        sh.run(
            Command::new("codesign")
                .args(["--force", "--sign", &signer, "--timestamp=none", "--entitlements"])
                .arg(service.write_entitlements(&target_dir())?)
                .arg(service.bundle(&app)),
        )?;
    }
    for part in updates::nested_code(&app).into_iter().chain([app.clone()]) {
        sh.run(
            Command::new("codesign")
                .args(["--force", "--sign", &signer, "--timestamp=none"])
                .arg(&part),
        )?;
    }
    Ok(app)
}

/// Signs the built app with the profile that grants it the iPhone companion's CloudKit container: the debug build
/// with the Apple Development certificate the debug profile names, the release with the Developer ID.
fn sign_for_icloud(sh: &mut dyn Shell, app: &Path, identity: &Identity, release: bool) -> Result<PathBuf, Error> {
    let grant = crate::icloud::Grant::of(release).ok_or_else(|| {
        format!(
            "{} is missing: download the profile that grants {} the container from the developer portal",
            crate::icloud::profile(release).display(),
            identity.bundle_id
        )
    })?;
    let signer = if release {
        developer_id(sh)?.0
    } else {
        crate::icloud::development_identity(sh)?
    };
    grant.embed(app)?;
    for service in SERVICES {
        sh.run(
            Command::new("codesign")
                .args(["--force", "--sign", &signer, "--timestamp=none", "--entitlements"])
                .arg(service.write_entitlements(&target_dir())?)
                .arg(service.bundle(app)),
        )?;
    }
    for part in updates::nested_code(app) {
        sh.run(
            Command::new("codesign")
                .args(["--force", "--sign", &signer, "--timestamp=none"])
                .arg(&part),
        )?;
    }
    let claims = target_dir().join(format!("{}.icloud.entitlements", identity.bundle_id));
    files::write(&claims, grant.entitlements(&flags(), &identity.bundle_id))?;
    sh.run(
        Command::new("codesign")
            .args([
                "--force",
                "--sign",
                &signer,
                "--options",
                "runtime",
                "--timestamp=none",
                "--entitlements",
            ])
            .arg(&claims)
            .arg(app),
    )?;
    Ok(app.to_path_buf())
}

pub(crate) fn distribution(
    sh: &mut dyn Shell,
    version: &str,
    feed: &updates::Feed,
) -> Result<Vec<(Processor, PathBuf)>, Error> {
    build_mac_programs(sh, &program_names(), &["dictation"])?;
    let identity = Identity::of(true);
    Processor::ALL
        .into_iter()
        .map(|processor| {
            let app = distribution_app(processor);
            let programs: Vec<PathBuf> = program_names()
                .into_iter()
                .map(|name| mac_program(processor, name))
                .collect();
            lay_out(sh, &app, &programs, &identity, version, Some((feed, Some(processor))))?;
            Ok((processor, app))
        })
        .collect()
}

/// Where `distribution` lays out the app for `processor`.
pub(crate) fn distribution_app(processor: Processor) -> PathBuf {
    target_dir()
        .join("distribution")
        .join(processor.arch())
        .join(format!("{}.app", Identity::of(true).name))
}

/// `programs` holds the app's first, then its services' as `SERVICES` lists them; the feed comes with the processor
/// whose code alone Sparkle keeps.
fn lay_out(
    sh: &mut dyn Shell,
    app: &Path,
    programs: &[PathBuf],
    identity: &Identity,
    version: &str,
    feed: Option<(&updates::Feed, Option<Processor>)>,
) -> Result<(), Error> {
    let contents = app.join("Contents");
    if app.exists() {
        files::remove_dir_all(app)?;
    }
    for dir in ["MacOS", "Resources"] {
        files::create_dir_all(contents.join(dir))?;
    }
    let plist = info_plist(
        &identity.bundle_id,
        &identity.name,
        version,
        &identity.scheme,
        feed.map(|(feed, _)| feed),
    );
    files::write(contents.join("Info.plist"), plist)?;
    files::copy(&programs[0], executable(app))?;
    for (service, program) in SERVICES.iter().zip(&programs[1..]) {
        service.assemble(sh, app, program, &identity.bundle_id, version, MINIMUM_SYSTEM)?;
    }
    copy_tree(&root().join("resources"), &contents.join("Resources"))?;
    copy_specs(&root(), &contents.join("Resources"))?;
    crate::render_page::copy(&root().join("../splat/resources"), &contents.join("Resources"))?;
    if let Some((_, processor)) = feed {
        let sparkle = updates::sparkle(sh)?;
        updates::embed_sparkle(sh, app, &sparkle, processor)?;
    }
    Ok(())
}

/// The hardened runtime withholds these services from the app and every program it starts unless the signature
/// claims them; each matches a usage text of the property list (F217).
const RUNTIME_EXCEPTIONS: [(&str, &str); 7] = [
    (
        "NSAppleEventsUsageDescription",
        "com.apple.security.automation.apple-events",
    ),
    ("NSCameraUsageDescription", "com.apple.security.device.camera"),
    ("NSMicrophoneUsageDescription", "com.apple.security.device.audio-input"),
    (
        "NSContactsUsageDescription",
        "com.apple.security.personal-information.addressbook",
    ),
    (
        "NSCalendarsUsageDescription",
        "com.apple.security.personal-information.calendars",
    ),
    (
        "NSLocationUsageDescription",
        "com.apple.security.personal-information.location",
    ),
    (
        "NSPhotoLibraryUsageDescription",
        "com.apple.security.personal-information.photos-library",
    ),
];

/// The hardened runtime's exceptions the app needs, as entries of an entitlements file.
fn flags() -> String {
    RUNTIME_EXCEPTIONS
        .iter()
        .map(|(_, key)| format!("\t<key>{key}</key>\n\t<true/>\n"))
        .collect()
}

pub(crate) fn entitlements() -> String {
    let keys = flags();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n{keys}</dict>\n</plist>\n"
    )
}

/// Inside out as Sparkle's documentation prescribes instead of `--deep`; notarization needs the secure timestamp, a
/// request to Apple that a dry run skips.
pub(crate) fn sign(sh: &mut dyn Shell, app: &Path, identity: &str, timestamp: bool) -> Result<(), Error> {
    // Beside the app, since the apps for both processors are signed at the same time.
    let folder = app.parent().ok_or("the app has no parent folder")?;
    let claims = folder.join(format!("{BUNDLE_ID}.entitlements"));
    match crate::icloud::Grant::of(true) {
        Some(grant) => {
            grant.embed(app)?;
            files::write(&claims, grant.entitlements(&flags(), BUNDLE_ID))?;
        }
        None => files::write(&claims, entitlements())?,
    }
    let mut parts: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    for service in SERVICES {
        parts.push((service.bundle(app), Some(service.write_entitlements(folder)?)));
    }
    parts.extend(updates::nested_code(app).into_iter().map(|part| (part, None)));
    parts.push((app.to_path_buf(), Some(claims)));
    for (part, claims) in parts {
        let mut codesign = Command::new("codesign");
        codesign
            .args(["--force", "--sign", identity, "--options", "runtime"])
            .arg(if timestamp { "--timestamp" } else { "--timestamp=none" });
        if let Some(claims) = claims {
            codesign.arg("--entitlements").arg(claims);
        }
        sh.run(codesign.arg(part))?;
    }
    sh.run(
        Command::new("codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(app),
    )
}

pub(crate) fn developer_id(sh: &mut dyn Shell) -> Result<(String, String), Error> {
    let listed = sh.stdout(Command::new("security").args(["find-identity", "-v", "-p", "codesigning"]))?;
    first_developer_id(&listed).ok_or_else(|| "no Developer ID Application certificate in the keychain".into())
}

pub(crate) fn first_developer_id(listed: &str) -> Option<(String, String)> {
    listed.lines().find_map(|line| {
        let name = line.split('"').nth(1)?;
        let hash = line.split_whitespace().nth(1)?;
        name.starts_with("Developer ID Application:")
            .then(|| (hash.to_string(), name.to_string()))
    })
}

/// The Developer ID when the keychain holds one, else ad hoc (`-`), whose signature changes with every build, so the
/// keychain asks again for the restored state's key.
pub(crate) fn local_signer(sh: &mut dyn Shell) -> (String, String) {
    developer_id(sh).unwrap_or_else(|_| ("-".to_string(), "an ad hoc signature".to_string()))
}

/// Where Finder keeps a folder's window settings once it has shown the folder.
pub(crate) const FINDER_STORE: &str = ".DS_Store";

/// The Fig specs, which ide-suggest maps from the app's resources (E8), and their license.
const SPECS: [&str; 2] = [
    "../dango/crates/ide-suggest/specs/fig.specs",
    "../dango/crates/ide-suggest/specs/LICENSE-fig",
];

fn copy_specs(root: &Path, resources: &Path) -> Result<(), Error> {
    for file in SPECS {
        let from = root.join(file);
        let name = from.file_name().ok_or("a spec file without a name")?;
        files::copy(&from, resources.join(name))?;
    }
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), Error> {
    let Ok(entries) = std::fs::read_dir(from) else {
        return Ok(());
    };
    files::create_dir_all(to)?;
    for entry in entries.flatten() {
        if entry.file_name() == FINDER_STORE {
            continue;
        }
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &target)?;
        } else {
            files::copy(&path, &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::fake::Call;

    #[test]
    fn the_property_list_claims_ssh_scripts_and_folders_and_explains_every_service() {
        let plist = info_plist("local.x", "Tapa", "1.0", "tapa", None);
        assert!(plist.contains("<string>ssh</string>"));
        assert!(plist.contains("com.apple.terminal.shell-script"));
        assert!(plist.contains("public.folder"));
        for (key, _) in USAGE {
            assert!(plist.contains(key));
        }
    }

    #[test]
    fn each_runtime_exception_belongs_to_a_usage_text_of_the_property_list() {
        let plist = info_plist("local.x", "T", "1.0", "t", None);
        let text = entitlements();
        for (usage, key) in RUNTIME_EXCEPTIONS {
            assert!(plist.contains(&format!("<key>{usage}</key>")), "{usage}");
            assert!(text.contains(&format!("\t<key>{key}</key>\n\t<true/>\n")), "{key}");
        }
        assert!(!text.contains("disable-library-validation") && !text.contains("app-sandbox"));
    }

    #[test]
    fn the_developer_id_is_found_among_the_identities() {
        let listed = "  1) 1111111111111111111111111111111111111111 \"Apple Development: Someone (TEAM)\"\n  \
                      2) 2222222222222222222222222222222222222222 \"Developer ID Application: Someone (TEAM)\"\n     \
                      2 valid identities found\n";
        assert_eq!(
            first_developer_id(listed),
            Some((
                "2222222222222222222222222222222222222222".to_string(),
                "Developer ID Application: Someone (TEAM)".to_string()
            ))
        );
        assert_eq!(first_developer_id("     0 valid identities found\n"), None);
        let mut bare =
            crate::shell::fake::Fake::new(|_: &Command, _: &Call| (0, "     0 valid identities found\n".into()));
        assert_eq!(local_signer(&mut bare).0, "-");
    }

    #[test]
    fn the_resources_come_without_finders_folder_settings() {
        let dir = crate::shell::fake::scratch("bundle-resources");
        let (from, to) = (dir.join("resources"), dir.join("T.app/Contents/Resources"));
        std::fs::create_dir_all(from.join("de.lproj")).unwrap();
        for file in [
            ".DS_Store",
            "AppIcon.icns",
            "de.lproj/.DS_Store",
            "de.lproj/Localizable.strings",
        ] {
            std::fs::write(from.join(file), file).unwrap();
        }
        copy_tree(&from, &to).unwrap();
        assert!(to.join("AppIcon.icns").is_file() && to.join("de.lproj/Localizable.strings").is_file());
        assert!(!to.join(".DS_Store").exists() && !to.join("de.lproj/.DS_Store").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_fig_specs_lie_in_the_resources_under_their_own_name() {
        let resources = crate::shell::fake::scratch("bundle-specs");
        copy_specs(&root(), &resources).unwrap();
        let specs = root().join("../dango/crates/ide-suggest/specs");
        assert_eq!(
            std::fs::read(resources.join("fig.specs")).unwrap(),
            std::fs::read(specs.join("fig.specs")).unwrap()
        );
        assert!(resources.join("LICENSE-fig").is_file());
        std::fs::remove_dir_all(resources).unwrap();
    }

    #[test]
    fn the_distribution_is_signed_inside_out_with_the_hardened_runtime() {
        let dir = crate::shell::fake::scratch("bundle-sign");
        let app = &dir.join("T.app");
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        let mut sh = crate::shell::fake::Fake::new(|_: &Command, _: &Call| (0, String::new()));
        sign(&mut sh, app, "HASH", true).unwrap();
        assert_eq!(
            app.join("Contents/embedded.provisionprofile").is_file(),
            crate::icloud::Grant::of(true).is_some()
        );
        let signed = sh.of("codesign");
        assert_eq!(signed.len(), SERVICES.len() + 2);
        assert!(signed[0].ends_with(&SERVICES[0].bundle(app).display().to_string()));
        assert!(signed[0].contains("--sign HASH --options runtime --timestamp --entitlements"));
        let last_signed = &signed[signed.len() - 2];
        let app_text = app.display().to_string();
        assert!(
            last_signed.ends_with(&format!(" {app_text}"))
                && last_signed.contains(&format!("{BUNDLE_ID}.entitlements"))
        );
        assert_eq!(
            signed[signed.len() - 1],
            format!("codesign --verify --deep --strict {app_text}")
        );
        let mut sh = crate::shell::fake::Fake::new(|_: &Command, _: &Call| (0, String::new()));
        sign(&mut sh, app, "HASH", false).unwrap();
        assert!(sh.of("codesign")[0].contains("--timestamp=none"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
