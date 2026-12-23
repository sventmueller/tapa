//! esctest (E11 point 4, E4's gate) run inside the app: the maintained fork is cloned into the tool
//! cache, never into the repository; `crates/ide-vt/tests/ref/esctest.md` records the outcome and the flags.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::{Error, files, home, run, selftest, target_dir};

const REPOSITORY: &str = "https://github.com/ThomasDickey/esctest2";

/// What the run claims to be: a recent xterm, whose checksums count empty cells as blanks (patch 334) and whose
/// reverse wrap is mode 1045 (patch 383); window operations and 8-bit controls stay off.
const FLAGS: &[&str] = &[
    "--expected-terminal=xterm",
    "--max-vt-level=5",
    "--xterm-checksum=334",
    "--xterm-reverse-wrap=383",
    "--timeout=1",
    "--no-print-logs",
    "--v=3",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Passed,
    Failed,
    KnownBug,
    Skipped,
}

pub(crate) fn main(args: &[String]) -> Result<(), Error> {
    let value = |name: &str| {
        args.iter()
            .position(|arg| arg == name)
            .and_then(|at| args.get(at + 1))
            .map(String::as_str)
    };
    let include = value("--include").unwrap_or(".*");
    if include.contains([',', '\'']) {
        return Err("the --include pattern may hold neither a comma nor a single quote".into());
    }
    let checkout = checkout()?;
    let commit = Command::new("git")
        .arg("-C")
        .arg(&checkout)
        .args(["rev-parse", "HEAD"])
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default();
    println!("esctest {commit}, flags {}", FLAGS.join(" "));
    let outcomes = run_in_app(&checkout, include)?;
    let count = |which: Outcome| outcomes.values().filter(|&&o| o == which).count();
    println!(
        "{} passed, {} failed, {} known bugs, {} skipped",
        count(Outcome::Passed),
        count(Outcome::Failed),
        count(Outcome::KnownBug),
        count(Outcome::Skipped)
    );
    for (name, _) in outcomes.iter().filter(|(_, o)| **o == Outcome::Failed) {
        println!("  failed {name}");
    }
    Ok(())
}

fn checkout() -> Result<PathBuf, Error> {
    let source = home().join(".cache/tapa-tools/src/esctest2");
    if !source.join("esctest/esctest.py").exists() {
        crate::files::create_dir_all(source.parent().unwrap_or(&source))?;
        run(Command::new("git").args(["clone", "-q", REPOSITORY]).arg(&source))?;
    }
    Ok(source)
}

fn run_in_app(checkout: &Path, include: &str) -> Result<BTreeMap<String, Outcome>, Error> {
    let dir = target_dir().join("esctest");
    crate::files::create_dir_all(&dir)?;
    let config = dir.join("settings.toml");
    let settings = "version = 1\n[window]\ncolumns = 80\nrows = 25\nconfirm_close = false\n\
         [terminal]\nshell_integration = false\n[input]\nfield = false\n";
    crate::files::write(&config, settings)?;
    let log = dir.join("esctest.log");
    let done = dir.join("esctest.done");
    for stale in [&log, &done] {
        let _ = std::fs::remove_file(stale);
    }
    let script = checkout.join("esctest/esctest.py");
    for path in [&script, &log, &done] {
        if path.to_string_lossy().contains([',', ' ', '\'']) {
            return Err(format!(
                "{}: the self-test cannot type a path with commas or spaces",
                path.display()
            )
            .into());
        }
    }
    let command = format!(
        "python3 {} {} --logfile={} --include='{include}'; touch {}",
        script.display(),
        FLAGS.join(" "),
        log.display(),
        done.display()
    );
    let steps = format!("wait:1000,type:clear; {command}\\n,until:{}", done.display());
    selftest(&steps, false, Some(&config), Duration::from_secs(3600))?;
    let text = files::read_to_string(&log)?;
    Ok(outcomes(&text))
}

/// From the lines esctest logs at level 2.
fn outcomes(log: &str) -> BTreeMap<String, Outcome> {
    let mut outcomes = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in log.lines() {
        if let Some(name) = line.strip_prefix("Run test: ") {
            current = Some(name.to_string());
            continue;
        }
        let outcome = if line == "Passed." {
            Outcome::Passed
        } else if line.starts_with("*** TEST ") && line.ends_with(" FAILED:") {
            Outcome::Failed
        } else if line.starts_with("Fails as expected") {
            Outcome::KnownBug
        } else if line.starts_with("Skipped because") {
            Outcome::Skipped
        } else {
            continue;
        };
        if let Some(name) = current.take() {
            outcomes.insert(name, outcome);
        }
    }
    outcomes
}

#[cfg(test)]
mod tests {
    use super::{Outcome, outcomes};

    #[test]
    fn the_log_gives_each_test_its_outcome() {
        let log = "Run test: A.test_one\nPassed.\n\nRun test: A.test_two\n*** TEST A.test_two FAILED:\nTraceback\n\n\
                   Run test: A.test_three\nSkipped because terminal lacks requisite capability: 4\n";
        let found = outcomes(log);
        assert_eq!(found["A.test_one"], Outcome::Passed);
        assert_eq!(found["A.test_two"], Outcome::Failed);
        assert_eq!(found["A.test_three"], Outcome::Skipped);
    }
}
