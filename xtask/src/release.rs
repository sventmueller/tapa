//! The release (F75): the app for Apple Silicon and the one for Intel, each signed and notarized, in a disk image of
//! its own with a link to /Applications, with the update feed, delta updates and the Homebrew Cask for both.
//!
//! A dry run, the default, stays on this Mac and writes into `target/release-dry-run/`; `--notarize` writes the release
//! into `dist/`. Only deploy raises the version and uploads the release.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};

use term_product::NAME;

use crate::bundle::{developer_id, languages, local_signer, program_names};
use crate::error::report_cleanup;
use crate::mac_programs::{check_processor, mac_dsym};
use crate::updates::{Download, Entry, appcast, image_name, image_url};
use crate::*;

pub(crate) struct Options {
    /// Signs with the Developer ID and sends the app and the image to Apple's notary service.
    pub(crate) notarize: bool,
    /// Opens the image on screen for Finder to lay out its window; a notarized release always does.
    pub(crate) layout: bool,
}

const NOTES: &str = "RELEASE_NOTES.md";

const TRANSLATED_NOTES: &str = "assets/readme";

fn translated_notes(language: &str) -> String {
    format!("{TRANSLATED_NOTES}/{language}/{NOTES}")
}

/// A notarized release refuses notes that begin so; a dry run leaves them out of the feed.
const DRAFT: &str = "<!-- DRAFT";

pub(crate) fn release(options: Options) -> Result<PathBuf, Error> {
    release_version(&mut System, options, &version()?)
}

/// Deploy writes `version` into `Cargo.toml` first and commits it only once notarization succeeded.
pub(crate) fn release_version(sh: &mut dyn Shell, options: Options, version: &str) -> Result<PathBuf, Error> {
    let compiled = crate::version()?;
    if compiled != version {
        return Err(format!("Cargo.toml holds {compiled}, so the programs could not carry {version}").into());
    }
    let dry_run = !options.notarize;
    let releases = updates::releases(dry_run)?;
    let homepage = cask::homepage(dry_run)?;
    let out = if dry_run {
        target_dir().join("release-dry-run")
    } else {
        root().join("dist")
    };
    let previous = if dry_run {
        Vec::new()
    } else {
        previous_notes(&out, version)?
    };
    let notes = notes(&root(), dry_run, &previous)?;
    let (identity, name) = if dry_run {
        print!("{}", preflight(sh));
        local_signer(sh)
    } else {
        developer_id(sh)?
    };
    let key = updates::update_key(sh, dry_run)?;
    let login = notary::Login::of_this_mac();
    if !dry_run {
        notary::check_login(sh, &login)?;
    }
    check_translations(sh)?;
    let dist = root().join("dist");
    let sources = Processor::ALL
        .into_iter()
        .map(|processor| delta::sources(sh, version, dry_run, processor, (&dist, &deltas_work(processor))))
        .collect::<Result<Vec<_>, Error>>()?;
    let feed = updates::feed_url(releases);
    let apps = bundle::distribution(sh, version, &updates::Feed { url: &feed, key })?;
    crate::size::check(apps.iter().map(|(_, app)| app.as_path()), None)?;
    println!("signing {version} with {name}");
    let sparkle = updates::sparkle(sh)?;
    let finder = Mutex::new(());
    let signing = Signing {
        identity: &identity,
        notarize: options.notarize,
        layout: options.layout.then_some(&finder),
        login: &login,
        sparkle: &sparkle,
    };
    let packed = package_all(version, &apps, &sources, &signing)?;
    publish(
        sh,
        &out,
        dry_run,
        &Published {
            version,
            packed: &packed,
            releases,
            homepage,
            notes: &notes,
        },
    )?;
    for processor in Processor::ALL {
        let symbols = keep_dsyms(sh, &out, version, processor)?;
        println!("debug symbols in {}", symbols.display());
    }
    Ok(out)
}

fn deltas_work(processor: Processor) -> PathBuf {
    target_dir().join("release-deltas").join(processor.arch())
}

/// Kept outside the image, for symbolicating this version's crash reports.
fn keep_dsyms(sh: &mut dyn Shell, out: &Path, version: &str, processor: Processor) -> Result<PathBuf, Error> {
    let kept = out.join(format!("{NAME}-{version}-{}-dSYMs", processor.arch()));
    for name in program_names() {
        sh.run(
            Command::new("ditto")
                .arg(mac_dsym(processor, name))
                .arg(kept.join(format!("{name}.dSYM"))),
        )?;
    }
    Ok(kept)
}

struct Signing<'a> {
    identity: &'a str,
    notarize: bool,
    /// Held while an image is laid out, since both volumes have the name Finder knows them by.
    layout: Option<&'a Mutex<()>>,
    login: &'a notary::Login,
    sparkle: &'a Path,
}

#[derive(Debug)]
struct Packed {
    processor: Processor,
    image: PathBuf,
    /// The feed attributes with the image's signature and length.
    signature: String,
    deltas: Vec<delta::Delta>,
}

/// Both apps at the same time, since most of the work is waiting for Apple.
fn package_all(
    version: &str,
    apps: &[(Processor, PathBuf)],
    sources: &[Vec<delta::Source>],
    signing: &Signing,
) -> Result<Vec<Packed>, Error> {
    let pack = |processor: Processor, app: &Path, sources: &[delta::Source]| -> Result<Packed, Error> {
        let (image, signature) = package(&mut System, app, processor, signing)?;
        let made = delta::Made {
            version,
            processor,
            sparkle: signing.sparkle,
            sign: signing.notarize,
            work: &deltas_work(processor),
        };
        let deltas = delta::create(&mut System, &image, sources, &made)?;
        Ok(Packed {
            processor,
            image,
            signature: signature.trim().to_string(),
            deltas,
        })
    };
    std::thread::scope(|scope| {
        let running: Vec<_> = apps
            .iter()
            .zip(sources)
            .map(|((processor, app), sources)| {
                let packing = scope.spawn(move || pack(*processor, app, sources));
                (processor.arch(), packing)
            })
            .collect();
        running
            .into_iter()
            .map(|(arch, packing)| {
                packing
                    .join()
                    .unwrap_or_else(|_| Err("packing the disk image panicked".into()))
                    .context(arch)
            })
            .collect()
    })
}

fn package(
    sh: &mut dyn Shell,
    app: &Path,
    processor: Processor,
    signing: &Signing,
) -> Result<(PathBuf, String), Error> {
    check_processor(sh, app, processor)?;
    bundle::sign(sh, app, signing.identity, signing.notarize)?;
    if signing.notarize {
        notary::notarize_app(sh, signing.login, app)?;
    }
    let image = disk_image(sh, app, signing.layout)?;
    sh.run(
        Command::new("codesign")
            .args(["--force", "--sign", signing.identity])
            .arg(if signing.notarize {
                "--timestamp"
            } else {
                "--timestamp=none"
            })
            .arg(&image),
    )?;
    check_image(sh, &image, &app.with_extension("mount"), processor)?;
    if !signing.notarize {
        // Sparkle's tool would need the private key from the keychain.
        let signature = updates::unsigned(&image)?;
        return Ok((image, signature));
    }
    notary::notarize(sh, signing.login, &image)?;
    sh.run(Command::new("xcrun").args(["stapler", "staple"]).arg(&image))?;
    assess(sh, &image)?;
    let signature = updates::sign_update(sh, signing.sparkle, &image)?;
    Ok((image, signature))
}

/// Asks the keychain only for items' attributes and Apple for nothing.
fn preflight(sh: &mut dyn Shell) -> String {
    let mark = |ok: bool| if ok { "ok     " } else { "MISSING" };
    let developer = developer_id(sh);
    let key_present = updates::update_key_present(sh);
    [
        "dry run; a release with --notarize needs:".to_string(),
        format!(
            "  {} Developer ID Application certificate{}",
            mark(developer.is_ok()),
            developer.map(|(_, name)| format!(": {name}")).unwrap_or_default()
        ),
        "  ?       notarization login (checked by a notarized run, which asks Apple)".to_string(),
        format!(
            "  ?       gh reading the releases of {} for the delta updates (checked by a notarized run)",
            crate::deploy::REPOSITORY
        ),
        format!(
            "  {} Sparkle update key of Splat and Lowspeak under the keychain account {}",
            mark(key_present),
            updates::UPDATE_KEY_ACCOUNT,
        ),
        format!(
            "  {} UPDATE_PUBLIC_KEY in crates/term-product/src/lib.rs, the public half of that key",
            mark(!term_product::UPDATE_PUBLIC_KEY.is_empty())
        ),
        format!(
            "  {} RELEASES in crates/term-product/src/lib.rs",
            mark(!term_product::RELEASES.is_empty())
        ),
        format!(
            "  {} HOMEPAGE in crates/term-product/src/lib.rs",
            mark(!term_product::HOMEPAGE.is_empty())
        ),
        format!(
            "  {} {NOTES} and {TRANSLATED_NOTES}/<language>/{NOTES}",
            mark(root().join(NOTES).exists())
        ),
    ]
    .map(|line| line + "\n")
    .concat()
}

fn check_translations(sh: &mut dyn Shell) -> Result<(), Error> {
    println!("checking that every interface language translates every text");
    sh.run(&mut translation_check()).context(
        "the interface is not translated completely; the output above names each text, and `cargo xtask strings` \
         runs the check again",
    )
}

fn translation_check() -> Command {
    let xtask = std::env::current_exe().unwrap_or_else(|_| "xtask".into());
    let mut command = Command::new(xtask);
    command.current_dir(root()).arg("strings");
    command
}

/// A feed of `version` itself comes from a repeated run, whose notes are not the release before's.
fn previous_notes(out: &Path, version: &str) -> Result<Vec<String>, Error> {
    let file = out.join(updates::FEED);
    if !file.exists() {
        return Ok(Vec::new());
    }
    let feed = updates::offered(&files::read_to_string(&file)?)
        .with_context(|| format!("reading the release before from {}", file.display()))?;
    Ok(if feed.version == version {
        Vec::new()
    } else {
        feed.notes.into_iter().map(|(_, text)| text).collect()
    })
}

fn notes(root: &Path, dry_run: bool, previous: &[String]) -> Result<Vec<(String, String)>, Error> {
    let languages = languages(&root.join("resources"));
    let others = languages
        .iter()
        .filter(|l| *l != "en")
        .map(|l| (l.clone(), translated_notes(l)));
    let (mut notes, mut missing) = (Vec::new(), Vec::new());
    for (language, file) in std::iter::once(("en".to_string(), NOTES.to_string())).chain(others) {
        let Ok(written) = std::fs::read_to_string(root.join(&file)) else {
            missing.push(language);
            continue;
        };
        let (text, draft) = without_draft(&written);
        if draft && !dry_run {
            return Err(format!(
                "{file} is still a draft: review it, then delete the comment it begins with ({DRAFT} …)"
            )
            .into());
        }
        if draft {
            println!("dry run with {file}, still a draft");
        }
        notes.push((language, checked_notes(&file, text, previous)?));
    }
    if !missing.is_empty() {
        let list = missing.join(", ");
        if !dry_run {
            return Err(format!(
                "release notes missing for {list}; the update dialog shows them in every interface language: write \
                 {NOTES} for en and {TRANSLATED_NOTES}/<language>/{NOTES} for the others"
            )
            .into());
        }
        println!("dry run without release notes for {list}");
    }
    if notes.first().is_none_or(|(language, _)| language != "en") {
        notes.insert(0, ("en".to_string(), "Dry run.\n".to_string()));
    }
    Ok(notes)
}

fn without_draft(written: &str) -> (&str, bool) {
    let trimmed = written.trim_start();
    if !trimmed.starts_with(DRAFT) {
        return (written, false);
    }
    match trimmed.find("-->") {
        Some(end) => (&trimmed[end + 3..], true),
        None => ("", true),
    }
}

fn checked_notes(file: &str, written: &str, previous: &[String]) -> Result<String, Error> {
    let written = written.trim();
    if written.is_empty() {
        return Err(format!("{file} is empty; write what this release brings").into());
    }
    if previous.iter().any(|notes| notes.contains(written)) {
        return Err(format!("{file} still holds the notes of the previous release").into());
    }
    Ok(format!("{written}\n"))
}

fn assess(sh: &mut dyn Shell, image: &Path) -> Result<(), Error> {
    sh.run(
        Command::new("spctl")
            .args([
                "--assess",
                "--type",
                "open",
                "--context",
                "context:primary-signature",
                "--verbose",
            ])
            .arg(image),
    )
}

fn check_image(sh: &mut dyn Shell, image: &Path, mount: &Path, processor: Processor) -> Result<(), Error> {
    sh.run(Command::new("hdiutil").arg("verify").arg(image).stdout(Stdio::null()))?;
    if crate::delta::is_mount_point(mount) {
        report_cleanup(
            "detaching a mount left from before",
            sh.run(
                Command::new("hdiutil")
                    .args(["detach", "-force"])
                    .arg(mount)
                    .stdout(Stdio::null()),
            ),
        );
    }
    files::create_dir_all(mount)?;
    sh.run(
        Command::new("hdiutil")
            .args([
                "attach",
                "-readonly",
                "-nobrowse",
                "-noverify",
                "-noautoopen",
                "-mountpoint",
            ])
            .arg(mount)
            .arg(image)
            .stdout(Stdio::null()),
    )?;
    let app = mount.join(format!("{NAME}.app"));
    let mut checked = || {
        sh.run(
            Command::new("codesign")
                .args(["--verify", "--deep", "--strict"])
                .arg(&app),
        )?;
        check_processor(sh, &app, processor)?;
        let link = files::read_link(mount.join("Applications"))?;
        if link != Path::new("/Applications") {
            return Err(format!("the Applications link leads to {}", link.display()).into());
        }
        Ok(())
    };
    let checked = checked();
    let detached = sh.run(Command::new("hdiutil").arg("detach").arg(mount).stdout(Stdio::null()));
    if checked.is_err() {
        report_cleanup(&format!("detaching {}", image.display()), detached);
        return checked;
    }
    detached
}

struct Published<'a> {
    version: &'a str,
    /// In the order of `Processor::ALL`.
    packed: &'a [Packed],
    releases: &'a str,
    homepage: &'a str,
    notes: &'a [(String, String)],
}

fn publish(sh: &mut dyn Shell, out: &Path, dry_run: bool, release: &Published) -> Result<(), Error> {
    if dry_run && out.exists() {
        files::remove_dir_all(out)?;
    }
    files::create_dir_all(out)?;
    for entry in files::read_dir(out)?.flatten() {
        if updates::delta_source(&entry.file_name().to_string_lossy(), release.version).is_some() {
            files::remove_file(entry.path())?;
        }
    }
    let mut downloads = Vec::new();
    let mut checksums = Vec::new();
    for packed in release.packed {
        let image = out.join(image_name(release.version, packed.processor));
        // Copied rather than renamed: target/ may be a link to another volume.
        files::copy(&packed.image, &image)?;
        files::remove_file(&packed.image)?;
        checksums.push(updates::sha256(sh, &image)?);
        downloads.push(download(out, release, packed)?);
    }
    let [arm, intel] = checksums.as_slice() else {
        return Err("a release needs one disk image for each processor".into());
    };
    let english = release.notes.first().map_or("", |(_, text)| text.as_str());
    files::write(out.join(notes_name(release.version)), english)?;
    let date = sh.stdout(
        Command::new("date")
            .env("LC_ALL", "C")
            .args(["-u", "+%a, %d %b %Y %H:%M:%S +0000"]),
    )?;
    let feed = appcast(&Entry {
        version: release.version,
        date: date.trim(),
        notes: release.notes,
        downloads: &downloads,
    })?;
    let feed_file = out.join(updates::FEED);
    files::write(&feed_file, feed)?;
    sh.run(Command::new("xmllint").arg("--noout").arg(&feed_file))?;
    let cask_file = out.join(cask::file_name());
    files::write(
        &cask_file,
        cask::cask(&cask::Release {
            version: release.version,
            arm,
            intel,
            releases: release.releases,
            homepage: release.homepage,
        }),
    )?;
    sh.run(Command::new("ruby").arg("-c").arg(&cask_file).stdout(Stdio::null()))
}

/// The feed's entry of `packed`, whose deltas go into `out`.
fn download<'a>(out: &Path, release: &Published, packed: &'a Packed) -> Result<Download<'a>, Error> {
    let (version, processor) = (release.version, packed.processor);
    let mut deltas = Vec::new();
    for delta in &packed.deltas {
        files::copy(
            &delta.file,
            out.join(updates::delta_name(&delta.from, version, processor)),
        )?;
        files::remove_file(&delta.file)?;
        deltas.push(updates::DeltaEntry {
            from: &delta.from,
            url: updates::delta_url(release.releases, &delta.from, version, processor),
            signature: &delta.signature,
        });
    }
    Ok(Download {
        processor,
        url: image_url(release.releases, version, processor),
        signature: &packed.signature,
        deltas,
    })
}

pub(crate) fn notes_name(version: &str) -> String {
    format!("{}-{version}.md", NAME.replace(' ', "-"))
}

fn disk_image(sh: &mut dyn Shell, app: &Path, layout: Option<&Mutex<()>>) -> Result<PathBuf, Error> {
    let out = app.parent().ok_or("the app has no parent folder")?;
    let staging = out.join("dmg-staging");
    let writable = out.join(format!("{NAME}-writable.dmg"));
    let image = out.join(format!("{NAME}.dmg"));
    for file in [&writable, &image] {
        if file.exists() {
            files::remove_file(file)?;
        }
    }
    if staging.exists() {
        files::remove_dir_all(&staging)?;
    }
    files::create_dir_all(&staging)?;
    sh.run(Command::new("ditto").arg(app).arg(staging.join(format!("{NAME}.app"))))?;
    files::symlink("/Applications", staging.join("Applications"))?;
    // From here on, since hdiutil mounts the volume while it fills the image too.
    let alone = layout.map(|finder| finder.lock().unwrap_or_else(PoisonError::into_inner));
    sh.run(
        Command::new("hdiutil")
            .args(["create", "-volname", NAME, "-format", "UDRW", "-ov", "-srcfolder"])
            .arg(&staging)
            .arg(&writable)
            .stdout(Stdio::null()),
    )?;
    if alone.is_some() {
        lay_out_image(sh, &writable)?;
    }
    drop(alone);
    // ULMO (LZMA) opens on macOS 10.15 and later, so on every Mac the app runs on, and is a quarter smaller than UDZO.
    sh.run(
        Command::new("hdiutil")
            .args(["convert", "-format", "ULMO", "-o"])
            .arg(&image)
            .arg(&writable)
            .stdout(Stdio::null()),
    )?;
    files::remove_file(&writable)?;
    files::remove_dir_all(&staging)?;
    Ok(image)
}

fn lay_out_image(sh: &mut dyn Shell, writable: &Path) -> Result<(), Error> {
    let attached = sh.stdout(
        Command::new("hdiutil")
            .args(["attach", "-readwrite", "-noverify", "-noautoopen"])
            .arg(writable),
    )?;
    let mount = mount_point(&attached).ok_or("hdiutil attach reported no mount point")?;
    let laid_out = lay_out(sh, &root().join("assets/dmg-background.tiff"), &mount);
    let detached = sh.run(Command::new("hdiutil").arg("detach").arg(&mount).stdout(Stdio::null()));
    if detached.is_err() {
        sh.run(
            Command::new("hdiutil")
                .args(["detach", "-force"])
                .arg(&mount)
                .stdout(Stdio::null()),
        )?;
    }
    laid_out.context("laying out the disk image window")
}

fn mount_point(attached: &str) -> Option<PathBuf> {
    attached
        .lines()
        .find_map(|l| l.split('\t').map(str::trim).find(|f| f.starts_with("/Volumes/")))
        .map(PathBuf::from)
}

/// Icon centres in points from the top left of the window's content, either side of the background's arrow.
const APP_ICON_AT: (u32, u32) = (120, 150);
const APPLICATIONS_ICON_AT: (u32, u32) = (380, 150);

/// Finder keeps window size, icon positions and background in the image's .DS_Store, so only Finder itself can
/// write them, on the mounted image. Needs the Automation permission for Finder.
///
/// `assets/dmg-background.tiff` is `assets/dmg-background.svg` rendered by resvg at 500 × 300 and 1000 × 600 pixels and
/// joined with `tiffutil -cathidpicheck`; a single size shows blurred on Retina screens.
fn lay_out(sh: &mut dyn Shell, background: &Path, mount: &Path) -> Result<(), Error> {
    files::create_dir_all(mount.join(".background"))?;
    files::copy(background, mount.join(".background/background.tiff"))?;
    let disk = mount
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("mount point without a name")?;
    sh.run(Command::new("osascript").args(["-e", &finder_script(disk)]))?;
    // Finder saves the .DS_Store in the background once the window has closed.
    let store = mount.join(".DS_Store");
    let mut checked = Err(format!("Finder wrote no {}", store.display()).into());
    for _ in 0..20 {
        if let Ok(bytes) = std::fs::read(&store) {
            checked = check_layout(&bytes);
            if checked.is_ok() {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    checked
}

fn finder_script(disk: &str) -> String {
    format!(
        r#"tell application "Finder"
  tell disk "{disk}"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set bounds of container window to {{400, 200, 900, 500}}
    set viewOptions to the icon view options of container window
    set arrangement of viewOptions to not arranged
    set icon size of viewOptions to 96
    set background picture of viewOptions to file ".background:background.tiff"
    set position of item "{NAME}.app" of container window to {{{app_x}, {app_y}}}
    set position of item "Applications" of container window to {{{applications_x}, {applications_y}}}
    close
    open
    update without registering applications
    delay 1
    close
  end tell
end tell"#,
        app_x = APP_ICON_AT.0,
        app_y = APP_ICON_AT.1,
        applications_x = APPLICATIONS_ICON_AT.0,
        applications_y = APPLICATIONS_ICON_AT.1,
    )
}

fn check_layout(store: &[u8]) -> Result<(), Error> {
    for hidden in [".background", ".fseventsd"] {
        if icon_position(store, hidden).is_some() {
            return Err(format!(
                "Finder placed the hidden {hidden} in the window, which it does only while it shows hidden files; \
                 hide them with ⇧⌘. in a Finder window and build again"
            )
            .into());
        }
    }
    for (name, expected) in [
        (format!("{NAME}.app"), APP_ICON_AT),
        ("Applications".to_string(), APPLICATIONS_ICON_AT),
    ] {
        let found = icon_position(store, &name);
        if found != Some(expected) {
            return Err(format!("Finder placed {name} at {found:?} instead of {expected:?}").into());
        }
    }
    Ok(())
}

/// An icon's place in a .DS_Store: an `Iloc` record after the file name in UTF-16, holding a 16-byte `blob` that
/// starts with x and y as big-endian integers.
fn icon_position(store: &[u8], name: &str) -> Option<(u32, u32)> {
    let mut key: Vec<u8> = name.encode_utf16().flat_map(u16::to_be_bytes).collect();
    key.extend_from_slice(b"Ilocblob");
    let start = store.windows(key.len()).position(|window| window == key)? + key.len() + 4;
    let coordinate = |at: usize| {
        let bytes = store.get(at..at + 4)?;
        Some(u32::from_be_bytes(bytes.try_into().ok()?))
    };
    Some((coordinate(start)?, coordinate(start + 4)?))
}

#[cfg(test)]
#[path = "release_tests.rs"]
mod package_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::fake::Call;

    #[test]
    fn the_notes_must_be_new_and_not_empty() {
        assert_eq!(checked_notes(NOTES, "- New.\n\n", &[]).unwrap(), "- New.\n");
        assert!(checked_notes(NOTES, " \n", &[]).is_err());
        let before = ["- New.".to_string()];
        let stale = checked_notes(&translated_notes("de"), "- New.\n", &before).unwrap_err();
        assert!(stale.contains("assets/readme/de/RELEASE_NOTES.md"), "{stale}");
        assert!(checked_notes(NOTES, "- Newer.\n", &before).is_ok());
    }

    #[test]
    fn a_version_published_anew_is_not_its_own_release_before() {
        let out = crate::shell::fake::scratch("release-previous-notes");
        assert!(
            previous_notes(&out, "1.0.4").unwrap().is_empty(),
            "the first release has none before it"
        );
        let feed = appcast(&Entry {
            version: "1.0.3",
            date: "Sat, 07 Nov 2026 12:00:00 +0000",
            notes: &[("en".into(), "- Old.\n".into()), ("de".into(), "- Alt.\n".into())],
            downloads: &Processor::ALL.map(|processor| Download {
                processor,
                url: image_url("https://h.example", "1.0.3", processor),
                signature: "sparkle:edSignature=\"c2ln\" length=\"5\"",
                deltas: Vec::new(),
            }),
        })
        .unwrap();
        files::write(out.join(updates::FEED), feed).unwrap();
        assert_eq!(previous_notes(&out, "1.0.4").unwrap(), ["- Old.", "- Alt."]);
        assert!(previous_notes(&out, "1.0.3").unwrap().is_empty());
        assert_eq!(previous_notes(&out, "1.0.30").unwrap().len(), 2);
        files::write(out.join(updates::FEED), "<rss><item>").unwrap();
        assert!(
            previous_notes(&out, "1.0.4")
                .unwrap_err()
                .contains("reading the release before")
        );
        std::fs::remove_dir_all(out).unwrap();
    }

    #[test]
    fn a_draft_comment_is_left_out_and_marked() {
        let draft = "<!-- DRAFT for review,\nover two lines. -->\nT 0.1.0 is the first release.\n";
        assert_eq!(without_draft(draft), ("\nT 0.1.0 is the first release.\n", true));
        assert_eq!(without_draft("- New.\n"), ("- New.\n", false));
        assert_eq!(without_draft("<!-- DRAFT never closed"), ("", true));
        assert!(checked_notes(NOTES, without_draft("<!-- DRAFT -->\n").0, &[]).is_err());
    }

    #[test]
    fn the_drafted_notes_are_notes() {
        let languages = languages(&root().join("resources"));
        assert_eq!(languages, crate::strings::LANGUAGES);
        let files = languages.iter().map(|language| match language.as_str() {
            "en" => NOTES.to_string(),
            other => translated_notes(other),
        });
        for file in files {
            let written = files::read_to_string(root().join(&file)).unwrap();
            let (text, _) = without_draft(&written);
            let notes = checked_notes(&file, text, &[]).unwrap();
            assert!(!notes.contains("]]>") && !notes.contains("<!--"), "{file}");
        }
    }

    #[test]
    fn the_release_checks_every_language_with_this_tools_strings_task() {
        let command = translation_check();
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args, ["strings"]);
        assert_eq!(command.get_program(), std::env::current_exe().unwrap().as_os_str());
        assert_eq!(command.get_current_dir(), Some(root().as_path()));
    }

    fn placed(name: &str, (x, y): (u32, u32)) -> Vec<u8> {
        let mut record = u32::try_from(name.encode_utf16().count())
            .unwrap()
            .to_be_bytes()
            .to_vec();
        record.extend(name.encode_utf16().flat_map(u16::to_be_bytes));
        record.extend_from_slice(b"Ilocblob");
        record.extend_from_slice(&16u32.to_be_bytes());
        record.extend_from_slice(&x.to_be_bytes());
        record.extend_from_slice(&y.to_be_bytes());
        record.extend_from_slice(&[0xff; 8]);
        record
    }

    #[test]
    fn the_stored_layout_must_match_the_background() {
        let app = format!("{NAME}.app");
        let intended = [placed(&app, APP_ICON_AT), placed("Applications", APPLICATIONS_ICON_AT)].concat();
        assert_eq!(icon_position(&intended, &app), Some(APP_ICON_AT));
        assert!(check_layout(&intended).is_ok());
        let hidden = [placed(".background", (95, 64)), intended.clone()].concat();
        assert!(check_layout(&hidden).unwrap_err().contains("hidden .background"));
        let moved = [placed(&app, (120, 177)), placed("Applications", APPLICATIONS_ICON_AT)].concat();
        assert!(check_layout(&moved).is_err());
        assert!(finder_script("Disk").contains(&format!("item \"{app}\"")));
    }

    #[test]
    fn finder_lays_out_the_window_on_the_background_and_its_store_is_checked() {
        let mount = crate::shell::fake::scratch("release-lay-out");
        let background = root().join("assets/dmg-background.tiff");
        let store = mount.join(".DS_Store");
        let mut sh = crate::shell::fake::Fake::new(|_: &Command, _: &Call| {
            let app = format!("{NAME}.app");
            let laid_out = [placed(&app, APP_ICON_AT), placed("Applications", APPLICATIONS_ICON_AT)].concat();
            std::fs::write(&store, laid_out).unwrap();
            (0, String::new())
        });
        lay_out(&mut sh, &background, &mount).unwrap();
        assert_eq!(
            std::fs::read(mount.join(".background/background.tiff")).unwrap(),
            std::fs::read(&background).unwrap()
        );
        let disk = mount.file_name().unwrap().to_str().unwrap();
        assert_eq!(sh.commands, [format!("osascript -e {}", finder_script(disk))]);
        std::fs::remove_dir_all(mount).unwrap();
    }

    #[test]
    fn the_background_the_layout_needs_is_there() {
        assert!(root().join("assets/dmg-background.tiff").is_file());
    }
}
