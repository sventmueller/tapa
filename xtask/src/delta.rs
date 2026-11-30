//! Sparkle's delta updates (F75): beside its disk image, a release offers a patch from each of the last `SOURCES`
//! published versions, made with Sparkle's `BinaryDelta` between the app in that version's image and the app in the
//! new image, checked by applying it, and signed for Sparkle as the image is. Sparkle downloads the patch from the
//! installed version and falls back to the image when there is none or it does not apply.
//!
//! Sparkle's `generate_appcast` would make them too, from the old archives laid beside the new one, but it writes the
//! whole feed itself; here the feed stays `updates::appcast`'s, which the deploy checks, and a delta starts only from
//! an image that is the published one.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use term_product::NAME;

use crate::deploy::{REPOSITORY, gh};
use crate::*;

/// How many of the published versions before a release get a delta to it.
pub(crate) const SOURCES: usize = 3;

/// A published version a release offers a delta from, and that version's disk image on this Mac.
pub(crate) struct Source {
    pub(crate) version: String,
    pub(crate) image: PathBuf,
}

/// A delta update the release offers.
pub(crate) struct Delta {
    /// The version it patches.
    pub(crate) from: String,
    pub(crate) file: PathBuf,
    /// The `sparkle:edSignature` and `length` attributes, a dry run's placeholder with the real length.
    pub(crate) signature: String,
}

/// How `create` makes the deltas.
pub(crate) struct Made<'a> {
    /// The release's version, which the deltas lead to.
    pub(crate) version: &'a str,
    /// The unpacked Sparkle release, whose `BinaryDelta` makes the deltas and `sign_update` signs them.
    pub(crate) sparkle: &'a Path,
    pub(crate) sign: bool,
    /// Where the images are mounted, downloaded and the deltas made.
    pub(crate) work: &'a Path,
}

/// The version's numbers, to compare by.
fn numbers(version: &str) -> Option<(u64, u64, u64)> {
    let mut parts = version.split('.').map(str::parse::<u64>);
    let numbers = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
    parts.next().is_none().then_some(numbers)
}

/// The `SOURCES` highest of `versions` below `version`, highest first.
pub(crate) fn latest_before(versions: &[String], version: &str) -> Vec<String> {
    let Some(release) = numbers(version) else {
        return Vec::new();
    };
    let mut earlier: Vec<(u64, u64, u64)> = versions
        .iter()
        .filter_map(|other| numbers(other))
        .filter(|other| *other < release)
        .collect();
    earlier.sort_unstable_by(|a, b| b.cmp(a));
    earlier.dedup();
    earlier
        .into_iter()
        .take(SOURCES)
        .map(|(major, minor, build)| format!("{major}.{minor}.{build}"))
        .collect()
}

/// Where the release of `version` finds the images it makes deltas from: in a dry run the images `dist` keeps of
/// earlier versions, with nothing asked of GitHub; otherwise the images of the last `SOURCES` published versions, each
/// `dist`'s if it is the published one, else downloaded into `work`. A notarized run calls it before the long build,
/// so a missing image stops it early.
pub(crate) fn sources(
    sh: &mut dyn Shell,
    version: &str,
    dry_run: bool,
    dist: &Path,
    work: &Path,
) -> Result<Vec<Source>, String> {
    if !dry_run {
        let chosen = latest_before(&published(sh)?, version);
        return chosen
            .into_iter()
            .map(|from| {
                let image = published_image(sh, &from, dist, work)?;
                Ok(Source { version: from, image })
            })
            .collect();
    }
    let kept: Vec<String> = files::read_dir(dist)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let version = name
                .strip_prefix(&format!("{}-", NAME.replace(' ', "-")))?
                .strip_suffix(".dmg")?;
            is_version(version).then(|| version.to_string())
        })
        .collect();
    let chosen = latest_before(&kept, version);
    if chosen.is_empty() {
        println!(
            "dry run without deltas: {} holds no image of a version before {version}",
            dist.display()
        );
    } else {
        println!(
            "dry run with deltas from {}, as {} keeps them",
            chosen.join(", "),
            dist.display()
        );
    }
    Ok(chosen
        .into_iter()
        .map(|from| Source {
            image: dist.join(updates::image_name(&from)),
            version: from,
        })
        .collect())
}

/// The versions published on GitHub, drafts left out.
fn published(sh: &mut dyn Shell) -> Result<Vec<String>, String> {
    let listed = sh.stdout(&mut gh(&[
        "release",
        "list",
        "--repo",
        REPOSITORY,
        "--limit",
        "1000",
        "--json",
        "tagName,isDraft",
        "--jq",
        ".[] | select(.isDraft | not) | .tagName",
    ]))?;
    Ok(listed
        .lines()
        .filter_map(|tag| tag.trim().strip_prefix('v'))
        .filter(|version| is_version(version))
        .map(str::to_string)
        .collect())
}

/// The image of the published `version`: `dist`'s if it has the checksum GitHub names for the release's, else the
/// release's, downloaded into `work`. `dist` may hold another build of a published version, which a notarized run
/// without a deploy leaves there, and a delta from it would not apply to the installed copies.
fn published_image(sh: &mut dyn Shell, version: &str, dist: &Path, work: &Path) -> Result<PathBuf, String> {
    let name = updates::image_name(version);
    let tag = format!("v{version}");
    let query = format!(".assets[] | select(.name == \"{name}\") | .digest");
    let digest = sh.stdout(&mut gh(&[
        "release", "view", &tag, "--repo", REPOSITORY, "--json", "assets", "--jq", &query,
    ]))?;
    let wanted = digest
        .trim()
        .strip_prefix("sha256:")
        .ok_or_else(|| format!("GitHub names no SHA-256 of {name} in the release {tag}"))?;
    let local = dist.join(&name);
    if local.is_file() && updates::sha256(sh, &local)? == wanted {
        return Ok(local);
    }
    let downloads = work.join("downloads");
    files::create_dir_all(&downloads)?;
    println!("downloading {name} from the release {tag}");
    sh.run(
        gh(&[
            "release",
            "download",
            &tag,
            "--repo",
            REPOSITORY,
            "--pattern",
            &name,
            "--clobber",
            "--dir",
        ])
        .arg(&downloads),
    )?;
    let fetched = downloads.join(&name);
    let actual = updates::sha256(sh, &fetched)?;
    if actual != wanted {
        return Err(format!(
            "{name} of {tag} downloaded with SHA-256 {actual}, GitHub names {wanted}"
        ));
    }
    Ok(fetched)
}

/// The deltas from each of `sources` to the app in `image`, each checked by applying it to the old app, signed as
/// `made` says.
pub(crate) fn create(sh: &mut dyn Shell, image: &Path, sources: &[Source], made: &Made) -> Result<Vec<Delta>, String> {
    if sources.is_empty() {
        return Ok(Vec::new());
    }
    let new = made.work.join("mounts/new");
    let patches = mounted(sh, image, &new, |sh, new| {
        let app = new.join(format!("{NAME}.app"));
        let mut patches = Vec::new();
        for source in sources {
            if let Some(file) = patch(sh, source, &app, made)? {
                patches.push((source.version.clone(), file));
            }
        }
        Ok(patches)
    })?;
    patches
        .into_iter()
        .map(|(from, file)| {
            let signature = if made.sign {
                updates::sign_update(sh, made.sparkle, &file)?.trim().to_string()
            } else {
                updates::unsigned(&file)?
            };
            Ok(Delta { from, file, signature })
        })
        .collect()
}

/// The delta from the app in `source`'s image to `new`, once applying it gave the new app; none if the old app's
/// Sparkle applies no delta this tool makes.
fn patch(sh: &mut dyn Shell, source: &Source, new: &Path, made: &Made) -> Result<Option<PathBuf>, String> {
    let mount = made.work.join("mounts").join(&source.version);
    mounted(sh, &source.image, &mount, |sh, mount| {
        let old = mount.join(format!("{NAME}.app"));
        let Some(format) = delta_format(sh, &old)? else {
            println!(
                "no delta from {}: its Sparkle applies none BinaryDelta makes",
                source.version
            );
            return Ok(None);
        };
        let file = made.work.join(updates::delta_name(&source.version, made.version));
        if file.exists() {
            files::remove_file(&file)?;
        }
        let tool = made.sparkle.join("bin/BinaryDelta");
        println!("making the delta from {} to {}", source.version, made.version);
        sh.run(
            Command::new(&tool)
                .args(["create", "--version", &format.to_string()])
                .arg(&old)
                .arg(new)
                .arg(&file),
        )?;
        let applied = made.work.join("applied").join(format!("{NAME}.app"));
        if applied.exists() {
            files::remove_dir_all(&applied)?;
        }
        files::create_dir_all(made.work.join("applied"))?;
        // Applying compares the patched app with the new one's checksum in the delta, as Sparkle does.
        sh.run(Command::new(&tool).arg("apply").arg(&old).arg(&applied).arg(&file))?;
        if applied.exists() {
            files::remove_dir_all(&applied)?;
        }
        Ok(Some(file))
    })
}

/// The newest delta format the Sparkle in `app` applies, by its version; none without Sparkle.
fn delta_format(sh: &mut dyn Shell, app: &Path) -> Result<Option<u32>, String> {
    let plist = updates::framework(app).join("Versions/B/Resources/Info.plist");
    if !plist.exists() {
        return Ok(None);
    }
    let version = sh.stdout(
        Command::new("plutil")
            .args(["-extract", "CFBundleShortVersionString", "raw", "-o", "-"])
            .arg(&plist),
    )?;
    Ok(format_for(version.trim()))
}

/// Format 4 needs Sparkle 2.7, format 3 Sparkle 2.1, as Sparkle's documentation of delta updates lists them.
fn format_for(sparkle: &str) -> Option<u32> {
    let mut parts = sparkle.split('.').map(|part| part.parse::<u32>().ok());
    let version = (parts.next().flatten()?, parts.next().flatten().unwrap_or(0));
    match version {
        (major, minor) if (major, minor) >= (2, 7) => Some(4),
        (major, minor) if (major, minor) >= (2, 1) => Some(3),
        _ => None,
    }
}

/// Runs `work` with the folder `image` is mounted at: read-only at `mount`, out of the Finder's sight, and unmounted
/// again however `work` ends; a mount left there by an interrupted run is unmounted first. An image the owner already
/// has mounted elsewhere is read where it is and left mounted, since `hdiutil` refuses to attach it a second time.
fn mounted<T>(
    sh: &mut dyn Shell,
    image: &Path,
    mount: &Path,
    work: impl FnOnce(&mut dyn Shell, &Path) -> Result<T, String>,
) -> Result<T, String> {
    let info = sh.stdout(Command::new("hdiutil").arg("info"))?;
    if let Some(elsewhere) = existing_mount(&info, image) {
        return work(sh, &elsewhere);
    }
    if mount.exists() {
        let _ = sh.run(
            Command::new("hdiutil")
                .args(["detach", "-force"])
                .arg(mount)
                .stdout(Stdio::null()),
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
    let done = work(sh, mount);
    let detached = sh.run(Command::new("hdiutil").arg("detach").arg(mount).stdout(Stdio::null()));
    let done = done?;
    detached.map(|()| done)
}

/// Where `hdiutil info` says `image` is mounted already, if it is.
pub(crate) fn existing_mount(info: &str, image: &Path) -> Option<PathBuf> {
    let wanted = std::fs::canonicalize(image).unwrap_or_else(|_| image.to_path_buf());
    info.split("================================================")
        .find(|block| {
            block.lines().any(|line| {
                line.strip_prefix("image-path")
                    .and_then(|rest| rest.trim_start().strip_prefix(':'))
                    .is_some_and(|path| Path::new(path.trim()) == wanted)
            })
        })?
        .lines()
        .filter_map(|line| line.rsplit('\t').next())
        .map(str::trim)
        .find(|last| last.starts_with('/') && !last.starts_with("/dev/"))
        .map(PathBuf::from)
}

#[cfg(test)]
#[path = "delta_tests.rs"]
mod tests;
