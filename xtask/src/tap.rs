//! The owner's Homebrew tap beside this checkout (F75): once a release is public, its Cask goes there, checked
//! against the checksum GitHub has for the published disk image, and is pushed, so `brew install --cask` and
//! `brew upgrade` get the new version without a step by hand.

use std::path::Path;
use std::process::Command;

use term_product::NAME;

use crate::deploy::{REPOSITORY, gh};
use crate::source::Git;
use crate::{Shell, System, cask, files, root, updates, version};

/// The tap's checkout, beside this one.
pub(crate) const TAP: &str = "homebrew-tap";

const TAP_ORIGINS: [&str; 2] = [
    "https://github.com/sventmueller/homebrew-tap.git",
    "git@github.com:sventmueller/homebrew-tap.git",
];

/// `cargo xtask tap`: the Cask of the current version into the tap, as a deploy does once it published.
pub(crate) fn main() -> Result<(), String> {
    let git = Git::at(&root());
    update(&mut System, &git.sibling(TAP), &root().join("dist"), &version()?)
}

/// Puts the Cask of `version` from `dist` into `tap` and pushes it, once it names `version` and the checksum GitHub
/// serves for the published disk image; a tap that already serves it is left as it is.
pub(crate) fn update(sh: &mut dyn Shell, tap: &Git, dist: &Path, version: &str) -> Result<(), String> {
    let name = cask::file_name();
    let text = std::fs::read_to_string(dist.join(&name)).map_err(|e| format!("{}: {e}", dist.join(&name).display()))?;
    let (named, sha256) = fields(&text).ok_or_else(|| format!("{name} names no version or checksum"))?;
    if named != version {
        return Err(format!("{name} is for {named}, not {version}"));
    }
    let image = updates::image_name(version);
    let served = sh.stdout(&mut gh(&[
        "release",
        "view",
        &format!("v{version}"),
        "--repo",
        REPOSITORY,
        "--json",
        "assets",
        "--jq",
        &format!(".assets[] | select(.name == \"{image}\") | .digest"),
    ]))?;
    if served.trim() != format!("sha256:{sha256}") {
        return Err(format!(
            "{name} names the checksum {sha256}, GitHub serves {} for {image}",
            served.trim()
        ));
    }
    let origin = tap.output(sh, &["remote", "get-url", "origin"])?;
    if !TAP_ORIGINS.contains(&origin.trim()) {
        return Err(format!(
            "{} pushes to {}, not the tap",
            tap.dir().display(),
            origin.trim()
        ));
    }
    if !tap
        .output(sh, &["status", "--porcelain", "--untracked-files=no"])?
        .trim()
        .is_empty()
    {
        return Err(format!("{} has changes of its own", tap.dir().display()));
    }
    tap.output(sh, &["pull", "--ff-only", "--quiet", "origin", "main"])?;
    let relative = format!("Casks/{name}");
    let path = tap.dir().join(&relative);
    if std::fs::read_to_string(&path).ok().as_deref() == Some(text.as_str()) {
        println!("the tap already serves {NAME} {version}");
        return Ok(());
    }
    files::write(&path, &text)?;
    if let Err(fault) = sh.run(Command::new("brew").arg("style").arg(&path)) {
        let _ = tap.output(sh, &["checkout", "--", &relative]);
        return Err(fault);
    }
    tap.output(sh, &["add", "--", &relative])?;
    tap.output(sh, &["commit", "--quiet", "-m", &format!("{NAME} {version}")])?;
    tap.output(sh, &["push", "--quiet", "origin", "main"])?;
    println!("the tap serves {NAME} {version}");
    Ok(())
}

/// The version and the checksum a Cask names.
fn fields(text: &str) -> Option<(String, String)> {
    let quoted = |key: &str| {
        text.lines()
            .map(str::trim)
            .find_map(|line| line.strip_prefix(key)?.trim().strip_prefix('"')?.strip_suffix('"'))
            .map(str::to_string)
    };
    Some((quoted("version ")?, quoted("sha256 ")?))
}

#[cfg(test)]
#[path = "tap_tests.rs"]
mod tests;
