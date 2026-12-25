//! Putting a release's Cask into the tap, with a shell that stands in for git, gh and brew.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;
use crate::shell::fake::{Answer, Call, Fake, scratch};

const SHA: &str = "4714098d4ee2ff3e49c32d9c109052556edbd4fdde1e6e0ab3d5726dc63872c3";
const INTEL_SHA: &str = "91b2c7c3a1a4d1c36f0f4a4c8a4b1f7f6fdc9bb1c1de0e1a3a5f1c1a4cbb7d20";
const ORIGIN: &str = "https://github.com/sventmueller/homebrew-tap.git";

/// A dist folder with the Cask of 1.2.3 and an empty tap beside it.
fn prepared(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = scratch(name);
    let (dist, tap) = (dir.join("dist"), dir.join("homebrew-tap"));
    std::fs::create_dir_all(&dist).unwrap();
    std::fs::create_dir_all(tap.join("Casks")).unwrap();
    std::fs::write(dist.join(cask::file_name()), cask_text("1.2.3")).unwrap();
    (dir, dist, tap)
}

fn cask_text(version: &str) -> String {
    cask::cask(&cask::Release {
        version,
        arm: SHA,
        intel: INTEL_SHA,
        releases: term_product::RELEASES,
        homepage: term_product::HOMEPAGE,
    })
}

/// `intel` is the checksum GitHub serves for the Intel image, `status` what `git status` reports and `style` brew's
/// exit code.
fn stand_in(intel: &'static str, status: &'static str, style: i32) -> impl FnMut(&Command, &Call) -> Answer {
    move |_: &Command, call: &Call| {
        if call.is("gh", &["release", "view"]) {
            let arm = call.after("--jq").is_some_and(|jq| jq.contains("-arm64.dmg"));
            (0, format!("sha256:{}\n", if arm { SHA } else { intel }))
        } else if call.git(&["remote", "get-url", "origin"]) {
            (0, format!("{ORIGIN}\n"))
        } else if call.git(&["status", "--porcelain"]) {
            (0, status.to_string())
        } else if call.is("brew", &["style"]) {
            (style, String::new())
        } else {
            (0, String::new())
        }
    }
}

fn wrote(tap: &Path) -> Option<String> {
    std::fs::read_to_string(tap.join("Casks").join(cask::file_name())).ok()
}

#[test]
fn the_published_cask_goes_into_the_tap_checked_and_pushed() {
    let (dir, dist, tap) = prepared("tap-update");
    let mut sh = Fake::new(stand_in(INTEL_SHA, "", 0));
    update(&mut sh, &Git::at(&tap), &dist, "1.2.3").unwrap();
    assert_eq!(wrote(&tap), Some(cask_text("1.2.3")));
    let at = |part: &str| sh.commands.iter().position(|c| c.line().contains(part));
    let (style, commit, push) = (
        at("brew style"),
        at(" commit --quiet -m Tapa 1.2.3"),
        at(" push --quiet origin main"),
    );
    assert!(
        style.is_some() && commit.is_some() && push.is_some(),
        "{:?}",
        sh.commands
    );
    assert!(at(" pull --ff-only").unwrap() < style.unwrap() && style < commit && commit < push);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_cask_with_a_checksum_github_does_not_serve_is_refused() {
    let (dir, dist, tap) = prepared("tap-checksum");
    let mut sh = Fake::new(stand_in("0000", "", 0));
    let refused = update(&mut sh, &Git::at(&tap), &dist, "1.2.3").unwrap_err().to_string();
    assert!(refused.contains("GitHub serves sha256:0000"), "{refused}");
    assert_eq!(wrote(&tap), None);
    assert!(
        !sh.commands
            .iter()
            .any(|c| c.line().contains(" commit ") || c.line().contains(" push "))
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_cask_of_another_version_or_a_tap_with_changes_of_its_own_is_left_alone() {
    let (dir, dist, tap) = prepared("tap-refused");
    let mut sh = Fake::new(stand_in(INTEL_SHA, "", 0));
    assert!(
        update(&mut sh, &Git::at(&tap), &dist, "1.2.4")
            .unwrap_err()
            .to_string()
            .contains("not 1.2.4")
    );
    let mut sh = Fake::new(stand_in(INTEL_SHA, " M Casks/splat.rb\n", 0));
    assert!(
        update(&mut sh, &Git::at(&tap), &dist, "1.2.3")
            .unwrap_err()
            .to_string()
            .contains("changes of its own")
    );
    assert_eq!(wrote(&tap), None);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_tap_that_serves_the_version_already_gets_no_second_commit() {
    let (dir, dist, tap) = prepared("tap-same");
    std::fs::write(tap.join("Casks").join(cask::file_name()), cask_text("1.2.3")).unwrap();
    let mut sh = Fake::new(stand_in(INTEL_SHA, "", 0));
    update(&mut sh, &Git::at(&tap), &dist, "1.2.3").unwrap();
    assert!(
        !sh.commands
            .iter()
            .any(|c| c.line().contains(" commit ") || c.line().contains(" push "))
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_cask_brew_finds_fault_with_is_taken_back_and_not_pushed() {
    let (dir, dist, tap) = prepared("tap-style");
    let mut sh = Fake::new(stand_in(INTEL_SHA, "", 1));
    assert!(update(&mut sh, &Git::at(&tap), &dist, "1.2.3").is_err());
    assert!(
        sh.commands
            .iter()
            .any(|c| c.line().ends_with(" checkout -- Casks/tapa.rb"))
    );
    assert!(
        !sh.commands
            .iter()
            .any(|c| c.line().contains(" commit ") || c.line().contains(" push "))
    );
    std::fs::remove_dir_all(dir).unwrap();
}
