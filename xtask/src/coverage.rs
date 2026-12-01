//! `cargo xtask coverage`: line coverage of the workspace's tests by cargo-llvm-cov, with rustup's pinned toolchain,
//! which has llvm-tools, in a build folder of its own; per crate and in total into `target/coverage/summary.md`.
//! `--check` fails below the floors in `xtask/coverage-floors.toml`, `--raise` lifts them to what was measured, so
//! coverage can only go up. Test files, `vendor/`, `fuzz/` and `xtask/` do not count; the self-test does not run.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::{root, run, target_dir};

/// Where the floors are kept.
const FLOORS: &str = "xtask/coverage-floors.toml";

/// Files llvm-cov leaves out of the report: tests, fuzz targets and code that is not the product's.
const IGNORED: &str =
    r"(/vendor/|/fuzz/|/xtask/|/tests/|/tests\.rs$|_tests\.rs$|/selftest|/fuzzing\.rs$|/testing\.rs$)";

/// Covered and total lines.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Lines {
    covered: u64,
    total: u64,
}

impl Lines {
    fn percent(self) -> f64 {
        if self.total == 0 {
            100.0
        } else {
            #[expect(clippy::cast_precision_loss, reason = "line counts are far below 2^52")]
            let percent = self.covered as f64 * 100.0 / self.total as f64;
            percent
        }
    }
}

pub(crate) fn main(args: &[String]) -> Result<(), String> {
    let [check, raise] = crate::flags(args, ["--check", "--raise"])?;
    let root = root();
    let out = target_dir().join("coverage");
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let export = out.join("llvm-cov.json");
    measure(&root, &export)?;
    let text = std::fs::read_to_string(&export).map_err(|e| format!("{}: {e}", export.display()))?;
    let by_crate = by_crate(
        &root,
        &serde_json::from_str(&text).map_err(|e| format!("llvm-cov: {e}"))?,
    )?;
    let summary = summary(&by_crate);
    std::fs::write(out.join("summary.md"), &summary).map_err(|e| format!("{}: {e}", out.display()))?;
    print!("{summary}");
    let floors_path = root.join(FLOORS);
    let floors = floors(&std::fs::read_to_string(&floors_path).unwrap_or_default())?;
    if raise {
        let raised = raised(&floors, &by_crate);
        std::fs::write(&floors_path, written(&raised)).map_err(|e| format!("{}: {e}", floors_path.display()))?;
        println!("floors raised in {FLOORS}");
    }
    if check {
        let problems = below(&floors, &by_crate);
        if !problems.is_empty() {
            return Err(problems.join("\n"));
        }
        println!("coverage at or above every floor of {FLOORS}");
    }
    Ok(())
}

/// Runs the tests instrumented and exports llvm-cov's summary to `export`.
fn measure(root: &Path, export: &Path) -> Result<(), String> {
    let toolchain = crate::toolchain::channel(
        &std::fs::read_to_string(root.join("rust-toolchain.toml")).map_err(|e| format!("rust-toolchain.toml: {e}"))?,
    )?;
    let cargo = Command::new("rustup")
        .args(["which", "--toolchain", &toolchain, "cargo"])
        .output()
        .map_err(|e| format!("rustup: {e}"))?;
    if !cargo.status.success() {
        return Err(format!(
            "rustup has no toolchain {toolchain}: rustup toolchain install {toolchain} --component llvm-tools"
        ));
    }
    let cargo = PathBuf::from(String::from_utf8_lossy(&cargo.stdout).trim());
    let mut path = OsString::from(cargo.parent().unwrap_or(Path::new("/")));
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap_or_default());
    let mut command = Command::new("cargo");
    command
        .current_dir(root)
        .env("PATH", path)
        .env("RUSTUP_TOOLCHAIN", &toolchain)
        .env("CARGO_TARGET_DIR", target_dir().join("llvm-cov-target"))
        .env_remove("CARGO")
        .env_remove("RUSTC")
        .env_remove("RUSTC_WRAPPER")
        .env_remove("RUSTFLAGS")
        .args(["llvm-cov", "--workspace", "--locked", "--json", "--summary-only"])
        .args(["--ignore-filename-regex", IGNORED])
        .arg("--output-path")
        .arg(export);
    run(&mut command)
}

/// Covered and total lines of each crate's files in llvm-cov's `export`, by the crate's folder name.
fn by_crate(root: &Path, export: &Value) -> Result<BTreeMap<String, Lines>, String> {
    let files = export["data"][0]["files"]
        .as_array()
        .ok_or("llvm-cov's export holds no files")?;
    let mut crates: BTreeMap<String, Lines> = BTreeMap::new();
    for file in files {
        let name = Path::new(file["filename"].as_str().unwrap_or_default());
        let Ok(relative) = name.strip_prefix(root) else {
            continue;
        };
        let krate = crate::shape::crate_of(Path::new(""), relative);
        let lines = &file["summary"]["lines"];
        let entry = crates.entry(krate).or_default();
        entry.covered += lines["covered"].as_u64().unwrap_or(0);
        entry.total += lines["count"].as_u64().unwrap_or(0);
    }
    Ok(crates)
}

/// The total of every crate in `crates`.
fn total(crates: &BTreeMap<String, Lines>) -> Lines {
    crates.values().fold(Lines::default(), |sum, lines| Lines {
        covered: sum.covered + lines.covered,
        total: sum.total + lines.total,
    })
}

/// A Markdown table of `crates`, lowest first, and the total.
fn summary(crates: &BTreeMap<String, Lines>) -> String {
    let mut rows: Vec<(&String, &Lines)> = crates.iter().collect();
    rows.sort_by(|a, b| a.1.percent().total_cmp(&b.1.percent()));
    let mut text = String::from("| crate | lines | covered | percent |\n|---|---:|---:|---:|\n");
    for (name, lines) in rows {
        text.push_str(&format!(
            "| {name} | {} | {} | {:.1} |\n",
            lines.total,
            lines.covered,
            lines.percent()
        ));
    }
    let all = total(crates);
    text.push_str(&format!(
        "| **total** | {} | {} | {:.1} |\n",
        all.total,
        all.covered,
        all.percent()
    ));
    text
}

/// The floors in `text`, `name = percent` per line, `total` for all crates together.
fn floors(text: &str) -> Result<BTreeMap<String, f64>, String> {
    let mut floors = BTreeMap::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, value) = line
            .split_once('=')
            .ok_or_else(|| format!("{FLOORS}: {line:?} is no `name = percent`"))?;
        let value: f64 = value
            .trim()
            .parse()
            .map_err(|_| format!("{FLOORS}: {line:?} has no number"))?;
        floors.insert(name.trim().trim_matches('"').to_string(), value);
    }
    Ok(floors)
}

/// Every crate, and the total, below its floor.
fn below(floors: &BTreeMap<String, f64>, crates: &BTreeMap<String, Lines>) -> Vec<String> {
    let mut problems = Vec::new();
    for (name, floor) in floors {
        let measured = if name == "total" {
            total(crates).percent()
        } else {
            crates.get(name).map_or(0.0, |lines| lines.percent())
        };
        if measured + 0.05 < *floor {
            problems.push(format!(
                "{name}: {measured:.1} % of lines covered, below its floor of {floor:.1} %"
            ));
        }
    }
    problems
}

/// `floors` lifted to what `crates` measured, a tenth below it, never lowered.
fn raised(floors: &BTreeMap<String, f64>, crates: &BTreeMap<String, Lines>) -> BTreeMap<String, f64> {
    let down = |percent: f64| (percent * 10.0).floor() / 10.0;
    let mut raised = floors.clone();
    let mut lift = |name: &str, percent: f64| {
        let floor = raised.entry(name.to_string()).or_insert(0.0);
        *floor = floor.max(down(percent));
    };
    for (name, lines) in crates {
        lift(name, lines.percent());
    }
    lift("total", total(crates).percent());
    raised
}

/// `floors` as the file keeps them.
fn written(floors: &BTreeMap<String, f64>) -> String {
    let mut text = String::from(
        "# Line coverage each crate's tests keep at least, in percent; `cargo xtask coverage --raise` lifts them.\n",
    );
    for (name, floor) in floors {
        text.push_str(&format!("\"{name}\" = {floor:.1}\n"));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(covered: u64, total: u64) -> Lines {
        Lines { covered, total }
    }

    #[test]
    fn the_export_is_summed_by_crate_and_files_elsewhere_are_left_out() {
        let export = serde_json::json!({"data": [{"files": [
            {"filename": "/r/crates/term-vt/src/a.rs", "summary": {"lines": {"count": 10, "covered": 5}}},
            {"filename": "/r/crates/term-vt/src/b.rs", "summary": {"lines": {"count": 10, "covered": 10}}},
            {"filename": "/r/src/main.rs", "summary": {"lines": {"count": 4, "covered": 1}}},
            {"filename": "/splat/x.rs", "summary": {"lines": {"count": 4, "covered": 1}}}
        ]}]});
        let crates = by_crate(Path::new("/r"), &export).unwrap();
        assert_eq!(crates["term-vt"], lines(15, 20));
        assert_eq!(crates["src"], lines(1, 4));
        assert_eq!(crates.len(), 2);
    }

    #[test]
    fn a_crate_below_its_floor_is_named_and_the_floors_only_rise() {
        let crates = BTreeMap::from([("a".to_string(), lines(50, 100)), ("b".to_string(), lines(90, 100))]);
        let floors = floors("# kept\n\"a\" = 60.0\nb = 80\ntotal = 70\n").unwrap();
        let problems = below(&floors, &crates);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with("a: 50.0 %"), "{problems:?}");
        let raised = raised(&floors, &crates);
        assert_eq!((raised["a"], raised["b"], raised["total"]), (60.0, 90.0, 70.0));
        assert_eq!(super::floors(&written(&raised)).unwrap(), raised);
    }

    #[test]
    fn a_floor_without_a_number_is_refused() {
        assert!(floors("a = many\n").is_err());
        assert!(floors("a\n").is_err());
    }
}
