//! Rounds of the sync against a folder standing in for iCloud Drive.

use std::path::{Path, PathBuf};

use ide_core::explain::{Explain, Explained};
use ide_settings_sync::DeviceFile;
use serde_json::json;

use super::round::{Decision, decide, keep};
use super::{Status, SyncError, apply};

/// A round whose decision reaches the settings file at `config`, as the app's writer has it.
fn round_in(folder: &Path, device: &str, config: &Path) -> Result<Decision, SyncError> {
    let decision = decide(folder, device, config)?;
    keep(&decision)?;
    Ok(decision)
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("tapa-sync-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("folder")).unwrap();
        Scratch(dir)
    }

    fn folder(&self) -> PathBuf {
        self.0.join("folder")
    }

    fn config(&self, device: &str, text: &str) -> PathBuf {
        let path = self.0.join(format!("{device}.toml"));
        std::fs::write(&path, text).unwrap();
        path
    }

    fn file_of(&self, device: &str) -> DeviceFile {
        let bytes = std::fs::read(self.folder().join(format!("{device}.json"))).unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn modified(path: &Path) -> std::time::SystemTime {
    std::fs::metadata(path).unwrap().modified().unwrap()
}

#[test]
fn a_mac_that_joins_takes_the_settings_another_mac_wrote() {
    let scratch = Scratch::new("join");
    let first = scratch.config("b", "[font]\nsize = 15\n\n[window]\ncolumns = 100\n");
    let outcome = round_in(&scratch.folder(), "b", &first).unwrap();
    assert!(outcome.round.apply.is_empty(), "{:?}", outcome.round.apply);
    assert_eq!(scratch.file_of("b").device, "b");

    let second = scratch.config("a", "");
    let outcome = round_in(&scratch.folder(), "a", &second).unwrap();
    assert!(
        outcome
            .round
            .apply
            .contains(&("font.size".to_string(), Some(json!(15)))),
        "{:?}",
        outcome.round.apply
    );
    assert!(
        outcome.round.apply.iter().all(|(name, _)| name != "window.columns"),
        "the window's size stays on the Mac it was set on"
    );
    assert!(outcome.round.newer.is_empty());
    assert_eq!(scratch.file_of("a").device, "a");
}

#[test]
fn a_round_that_changes_nothing_leaves_the_own_file_alone() {
    let scratch = Scratch::new("unchanged");
    let config = scratch.config("a", "[font]\nsize = 13\n");
    round_in(&scratch.folder(), "a", &config).unwrap();
    let own = scratch.folder().join("a.json");
    let before = modified(&own);
    std::thread::sleep(std::time::Duration::from_millis(20));
    round_in(&scratch.folder(), "a", &config).unwrap();
    assert_eq!(modified(&own), before);
}

#[test]
fn files_that_are_not_a_macs_are_passed_over() {
    let scratch = Scratch::new("strangers");
    std::fs::write(scratch.folder().join("notes.txt"), "hello").unwrap();
    std::fs::write(scratch.folder().join("broken.json"), "{ not json").unwrap();
    let config = scratch.config("a", "[font]\nsize = 13\n");
    let outcome = round_in(&scratch.folder(), "a", &config).unwrap();
    assert!(outcome.round.apply.is_empty());
    assert_eq!(outcome.local.get("font.size"), Some(&json!(13)));
}

/// Another Mac's value set before this Mac's own.
fn older_and_newer(scratch: &Scratch) -> PathBuf {
    let other = scratch.config("b", "[font]\nsize = 15\n");
    round_in(&scratch.folder(), "b", &other).unwrap();
    let config = scratch.config("a", "");
    round_in(&scratch.folder(), "a", &config).unwrap();
    let config = scratch.config("a", "[font]\nsize = 15\n");
    round_in(&scratch.folder(), "a", &config).unwrap();
    let config = scratch.config("a", "[font]\nsize = 20\n");
    round_in(&scratch.folder(), "a", &config).unwrap();
    config
}

#[test]
fn an_own_file_that_cannot_be_read_ends_the_round_instead_of_making_older_values_win() {
    let scratch = Scratch::new("own-unreadable");
    let config = older_and_newer(&scratch);
    let own = scratch.folder().join("a.json");
    let good = std::fs::read(&own).unwrap();
    for damaged in ["{ not json", "", r#"{"schema":1,"device":"c"}"#] {
        std::fs::write(&own, damaged).unwrap();
        assert!(matches!(decide(&scratch.folder(), "a", &config), Err(SyncError::OwnFile(path)) if path == own));
        assert_eq!(
            std::fs::read_to_string(&own).unwrap(),
            damaged,
            "the file stays as it is"
        );
    }
    std::fs::remove_file(&own).unwrap();
    std::fs::create_dir(&own).unwrap();
    assert!(matches!(decide(&scratch.folder(), "a", &config), Err(SyncError::Io(_))));
    std::fs::remove_dir(&own).unwrap();
    std::fs::write(&own, good).unwrap();
    assert!(decide(&scratch.folder(), "a", &config).unwrap().round.apply.is_empty());
}

#[test]
fn a_decision_that_is_given_up_writes_nothing() {
    let scratch = Scratch::new("given-up");
    let other = scratch.config("b", "[font]\nsize = 15\n");
    round_in(&scratch.folder(), "b", &other).unwrap();
    let config = scratch.config("a", "");
    let decision = decide(&scratch.folder(), "a", &config).unwrap();
    assert!(!decision.round.apply.is_empty());
    drop(decision);
    assert!(!scratch.folder().join("a.json").exists());
}

#[test]
fn what_could_not_be_applied_comes_again_instead_of_going_out_as_a_change_of_this_mac() {
    let scratch = Scratch::new("not-applied");
    let config = scratch.config("a", "[font]\nsize = 13\n");
    round_in(&scratch.folder(), "a", &config).unwrap();
    let other = scratch.config("b", "[font]\nsize = 13\n");
    round_in(&scratch.folder(), "b", &other).unwrap();
    let other = scratch.config("b", "[font]\nsize = 15\n");
    round_in(&scratch.folder(), "b", &other).unwrap();

    let mut decision = decide(&scratch.folder(), "a", &config).unwrap();
    let status = apply(&mut decision, |_| Err(Explained("the disk is full".into())));
    assert_eq!(status, Status::Failed("the disk is full".into()));
    keep(&decision).unwrap();

    let mut again = decide(&scratch.folder(), "a", &config).unwrap();
    assert_eq!(again.round.apply, [("font.size".to_string(), Some(json!(15)))]);
    let status = apply(&mut again, |change| {
        let mut doc = term_config::Document::parse(&std::fs::read_to_string(&config).unwrap()).unwrap();
        assert!(change(&mut doc)?);
        doc.save(&config).map_err(|error| Explained(error.to_string()))
    });
    assert_eq!(status, Status::Running);
    keep(&again).unwrap();
    assert!(std::fs::read_to_string(&config).unwrap().contains("size = 15"));
    assert!(decide(&scratch.folder(), "b", &other).unwrap().round.apply.is_empty());
}

#[test]
fn a_missing_settings_file_counts_as_one_without_settings() {
    let scratch = Scratch::new("no-config");
    let outcome = round_in(&scratch.folder(), "a", &scratch.0.join("missing.toml")).unwrap();
    assert_eq!(outcome.local, super::values::flatten("").unwrap());
}

#[test]
fn a_folder_or_settings_file_that_cannot_be_read_ends_the_round_with_why() {
    let scratch = Scratch::new("failures");
    let config = scratch.config("a", "");
    let gone = round_in(&scratch.0.join("gone"), "a", &config);
    assert!(matches!(gone, Err(SyncError::Io(_))));

    let broken = scratch.config("b", "[font\nsize = ");
    match round_in(&scratch.folder(), "b", &broken) {
        Err(SyncError::Settings(why)) => assert!(!why.to_string().is_empty()),
        other => panic!("{:?}", other.map(|outcome| outcome.round.apply)),
    }
}

#[test]
fn every_failure_says_why_in_words() {
    let io = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied");
    let encode = serde_json::from_str::<u8>("x").unwrap_err();
    for error in [
        SyncError::TimedOut,
        SyncError::NotWritten,
        SyncError::Io(io),
        SyncError::Encode(encode),
        SyncError::NotRead,
        SyncError::OwnFile("/folder/a.json".into()),
        SyncError::Coordinator("refused".into()),
    ] {
        assert!(!error.explain().is_empty(), "{error:?}");
    }
}
