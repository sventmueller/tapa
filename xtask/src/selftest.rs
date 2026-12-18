//! The self-test runner: one list of steps in the debug app, or every saved scenario of `xtask/scenarios`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::{bundle, root, target_dir};

const SCENARIO_LIMIT: Duration = Duration::from_secs(180);

/// The line of a scenario that macOS lets pass only while the screen is unlocked.
const NEEDS_UNLOCKED: &str = "# needs: unlocked screen";

struct Scenario {
    name: String,
    steps: String,
    needs_unlocked: bool,
}

pub(crate) fn main(args: &[String]) -> Result<(), String> {
    if args.iter().any(|arg| arg == "--list") {
        print!("{}", crate::selftest_docs::list());
        return Ok(());
    }
    selftest(
        args.iter()
            .find(|arg| !arg.starts_with("--"))
            .map_or("shot:start", String::as_str),
        args.iter().any(|arg| arg == "--release"),
        std::env::var_os("TAPA_SELFTEST_CONFIG").map(PathBuf::from).as_deref(),
        Duration::from_secs(120),
    )
}

pub(crate) fn selftest(steps: &str, release: bool, config: Option<&Path>, limit: Duration) -> Result<(), String> {
    let app = bundle::bundle(release).map_err(|error| error.to_string())?;
    run_app(&app, steps, &target_dir().join("selftest"), config, limit, false)
}

fn run_app(
    app: &Path,
    steps: &str,
    dir: &Path,
    config: Option<&Path>,
    limit: Duration,
    quiet: bool,
) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let settings = dir.join("config.toml");
    if let Some(own) = config {
        std::fs::copy(own, &settings).map_err(|e| format!("{}: {e}", own.display()))?;
    }
    let mut child = Command::new(app.join("Contents/MacOS").join(crate::PROGRAM))
        .env("TAPA_SELFTEST", steps)
        .env("TAPA_SELFTEST_DIR", dir)
        .env("TAPA_CONFIG", &settings)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let log = quiet.then(|| dir.join("output.txt"));
    let readers = [
        child.stdout.take().map(|out| forward(out, log.clone(), false)),
        child.stderr.take().map(|err| forward(err, log, true)),
    ];
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("the self-test took longer than {} s", limit.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    for reader in readers.into_iter().flatten() {
        let _ = reader.join();
    }
    if !quiet {
        println!("selftest: done ({status}), pictures in {}", dir.display());
    }
    if status.success() {
        Ok(())
    } else {
        Err(format!("the self-test failed ({status}); its output names the steps"))
    }
}

/// `screencapture` takes the pictures the app asks for.
fn forward(
    from: impl std::io::Read + Send + 'static,
    log: Option<PathBuf>,
    errors: bool,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        use std::io::{BufRead, Write};
        let mut file = log.and_then(|log| std::fs::OpenOptions::new().create(true).append(true).open(log).ok());
        for line in std::io::BufReader::new(from).lines().map_while(Result::ok) {
            let mut parts = line.splitn(3, ' ');
            if let (Some("shot"), Some(window), Some(path)) = (parts.next(), parts.next(), parts.next()) {
                let _ = Command::new("screencapture")
                    .args(["-x", "-o", "-l", window, path])
                    .status();
            }
            match &mut file {
                Some(file) => {
                    let _ = writeln!(file, "{line}");
                    if line.starts_with("selftest: FAILED") || line.contains(" failures in ") {
                        eprintln!("    {line}");
                    }
                }
                None if errors => eprintln!("{line}"),
                None => println!("{line}"),
            }
        }
    })
}

fn scenarios_dir() -> PathBuf {
    root().join("xtask/scenarios")
}

fn scenarios(only: Option<&str>) -> Result<Vec<Scenario>, String> {
    let dir = scenarios_dir();
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_none_or(|ext| ext != "steps") {
            continue;
        }
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if only.is_some_and(|only| !name.contains(only)) {
            continue;
        }
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        found.push(Scenario {
            name,
            steps: steps_of(&text),
            needs_unlocked: text.lines().any(|line| line.trim() == NEEDS_UNLOCKED),
        });
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

/// Each step ends with a line break, which has the app take commas as part of a step.
fn steps_of(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| format!("{line}\n"))
        .collect()
}

pub(crate) fn suite(args: &[String]) -> Result<(), String> {
    let only = args.iter().find(|arg| !arg.starts_with("--")).map(String::as_str);
    let scenarios = scenarios(only)?;
    if scenarios.is_empty() {
        return Err(format!("no scenario in {}", scenarios_dir().display()));
    }
    let app = bundle::bundle(args.iter().any(|arg| arg == "--release")).map_err(|error| error.to_string())?;
    let started = Instant::now();
    let (mut failed, mut skipped) = (Vec::new(), Vec::new());
    for scenario in &scenarios {
        let Scenario { name, steps, .. } = scenario;
        if scenario.needs_unlocked && crate::screen::locked() {
            println!("selftest-suite: {name} SKIPPED: the screen is locked");
            skipped.push(name.clone());
            continue;
        }
        let dir = target_dir().join("selftest-suite").join(name);
        let begun = Instant::now();
        let result = run_app(&app, steps, &dir, None, SCENARIO_LIMIT, true);
        let took = begun.elapsed().as_secs_f64();
        match result {
            Ok(()) => println!("selftest-suite: {name} passed in {took:.1} s"),
            Err(_) if scenario.needs_unlocked && crate::screen::locked() => {
                println!("selftest-suite: {name} SKIPPED after {took:.1} s: the screen was locked meanwhile");
                skipped.push(name.clone());
            }
            Err(error) => {
                println!(
                    "selftest-suite: {name} FAILED in {took:.1} s: {error}; {}",
                    dir.join("output.txt").display()
                );
                failed.push(name.clone());
            }
        }
    }
    println!(
        "selftest-suite: {} of {} scenarios passed in {:.1} s",
        scenarios.len() - failed.len() - skipped.len(),
        scenarios.len(),
        started.elapsed().as_secs_f64()
    );
    if !skipped.is_empty() {
        println!(
            "selftest-suite: NOT checked, as the screen is locked: {}",
            skipped.join(", ")
        );
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("failed: {}", failed.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenario_lines_become_steps() {
        assert_eq!(
            steps_of("# a comment\ntype:echo a,b\\n\n\n  expect:a,b  \n"),
            "type:echo a,b\\n\nexpect:a,b\n"
        );
    }

    #[test]
    fn every_scenario_uses_known_steps() {
        let known = crate::selftest_docs::stems();
        for Scenario { name, steps, .. } in scenarios(None).expect("the scenarios") {
            for step in steps.lines() {
                let stem = step.split_once(':').map_or(step, |(stem, _)| stem);
                assert!(
                    known.contains(&stem)
                        || (!step.contains(':') && stem.chars().all(|c| c.is_ascii_lowercase() || c == '_')),
                    "{name}: unknown step {step}"
                );
            }
        }
    }
}
