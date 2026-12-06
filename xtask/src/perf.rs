//! The bench (E6, section 3 of the plan) of the app against a pinned Ghostty; `perf suite` adds the r/CLI comparison
//! (E26). Meaningful only on an idle Mac on mains power.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::perf_terminal::Terminal;
use crate::run as execute;
use crate::{Shell, root, target_dir};

const RUNS: usize = 20;

/// The Ghostty version the gate measures against (R5); raising it is a decision of its own.
pub(crate) const GHOSTTY_PINNED: &str = "1.4.0";

pub(crate) fn main(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("crates") | None => crates(),
        Some("start") => start(args.get(1).map_or("tapa", String::as_str)),
        Some("spread") => spread(),
        Some("trace-start") => trace_start(args.get(1).map_or("tapa", String::as_str)),
        Some("suite") => crate::perf_suite::suite(&args[1..]),
        Some("probe") => crate::perf_probe::probe(&args[1..]),
        Some("throughput") => throughput(args.get(1).map_or("tapa", String::as_str)),
        Some(other) => Err(format!(
            "unknown perf task {other}; crates | start <terminal> | trace-start <app> | throughput <terminal> | spread | suite [--runs n] [--gate] [--baseline] <terminal>…; a terminal is tapa, ghostty, alacritty or an app's path"
        )),
    }
}

fn crates() -> Result<(), String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let dango = root().join("../dango/Cargo.toml");
    execute(Command::new(&cargo).current_dir(root()).args([
        "test",
        "--manifest-path",
        &dango.to_string_lossy(),
        "--release",
        "-p",
        "ide-terminal",
        "--test",
        "throughput",
        "--",
        "--ignored",
        "--test-threads=1",
    ]))?;
    Ok(execute(Command::new(&cargo).current_dir(root()).args([
        "test",
        "--manifest-path",
        &dango.to_string_lossy(),
        "--release",
        "-p",
        "ide-vim",
        "--",
        "--ignored",
        "--nocapture",
        "ten_megabyte",
    ]))?)
}

pub(crate) fn ghostty(sh: &mut dyn Shell) -> Result<PathBuf, String> {
    let app = PathBuf::from("/Applications/Sonstige Apps/Ghostty.app");
    let output = sh
        .output(
            Command::new("defaults")
                .arg("read")
                .arg(app.join("Contents/Info.plist"))
                .arg("CFBundleShortVersionString"),
        )
        .map_err(|e| e.to_string())?;
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if version != GHOSTTY_PINNED {
        return Err(format!(
            "Ghostty {version} is installed, the gate measures against {GHOSTTY_PINNED}; install that one or raise the pin"
        ));
    }
    Ok(app)
}

fn start(arg: &str) -> Result<(), String> {
    let terminal = Terminal::resolve(arg)?;
    let samples = terminal.starts(RUNS)?;
    report(&format!("{}: start to first window", terminal.name), &samples)
}

/// Stage by stage (P6d).
fn trace_start(arg: &str) -> Result<(), String> {
    let terminal = Terminal::resolve(arg)?;
    let stages = terminal.trace_start(RUNS)?;
    println!("{}: start, median of {RUNS} runs, ms after the launch", terminal.name);
    let mut previous = 0.0;
    for (stage, samples) in stages {
        let median = median(&samples);
        println!("  {stage:<16} {median:7.1}  (+{:.1})", median - previous);
        previous = median;
    }
    Ok(())
}

fn median(samples: &[f64]) -> f64 {
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted.get(sorted.len() / 2).copied().unwrap_or(f64::NAN)
}

/// The protocol's window, face and history (section 3): 200 × 60 cells of Menlo 13 in every terminal, 10,000 lines.
pub(crate) const COLUMNS: u32 = 200;
pub(crate) const ROWS: u32 = 60;
pub(crate) const FONT: &str = "Menlo";
pub(crate) const FONT_SIZE: u32 = 13;
pub(crate) const HISTORY_LINES: u32 = 10_000;

pub(crate) fn open_tapa(app: &std::path::Path, script: &std::path::Path) -> Result<Command, String> {
    let mut command = Command::new("open");
    command.arg("-n");
    for (name, value) in tapa_env()? {
        command.arg("--env").arg(format!("{name}={}", value.display()));
    }
    command.arg("-a").arg(app).arg(script);
    Ok(command)
}

/// A folder of its own for the windows, so a bench instance never touches the owner's.
pub(crate) fn tapa_env() -> Result<[(&'static str, PathBuf); 2], String> {
    let dir = target_dir().join("perf");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let settings = dir.join("tapa.toml");
    std::fs::write(
        &settings,
        format!(
            "version = 1\n[font]\nfamily = \"{FONT}\"\nsize = {FONT_SIZE}\n[window]\ncolumns = {COLUMNS}\nrows = {ROWS}\nconfirm_close = false\n[terminal]\nscrollback = {HISTORY_LINES}\n"
        ),
    )
    .map_err(|e| e.to_string())?;
    Ok([("TAPA_CONFIG", settings), ("TAPA_RESTORE_DIR", fresh_restore(&dir)?)])
}

/// An instance stores its windows when it quits, and the next would restore them and measure with more windows each
/// run.
fn fresh_restore(dir: &Path) -> Result<PathBuf, String> {
    let restore = dir.join("restore");
    if restore.exists() {
        std::fs::remove_dir_all(&restore).map_err(|e| format!("{}: {e}", restore.display()))?;
    }
    std::fs::create_dir_all(&restore).map_err(|e| format!("{}: {e}", restore.display()))?;
    Ok(restore)
}

fn vtebench() -> Result<(PathBuf, PathBuf), String> {
    let tools = crate::home().join(".cache/tapa-tools");
    let binary = tools.join("bin/vtebench");
    let benchmarks = tools.join("src/vtebench/benchmarks");
    if binary.exists() && benchmarks.exists() {
        Ok((binary, benchmarks))
    } else {
        Err(format!(
            "vtebench is missing: git clone https://github.com/alacritty/vtebench {} && cargo install --path {} --root {}",
            tools.join("src/vtebench").display(),
            tools.join("src/vtebench").display(),
            tools.display()
        ))
    }
}

/// The terminal's window must stay in front and unobstructed while it runs.
fn throughput(arg: &str) -> Result<(), String> {
    let terminal = Terminal::resolve(arg)?;
    let (binary, benchmarks) = vtebench()?;
    let dir = target_dir().join("perf");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dat = dir.join(format!("vtebench-{}.dat", terminal.name.replace(' ', "-")));
    let done = dir.join("vtebench.done");
    crate::files::remove_if_present(&dat)?;
    let script = dir.join("vtebench.command");
    let text = format!(
        "#!/bin/sh\ncd {}\n{} -s -b {} --dat {} --max-secs 10\ntouch {}\nexit 0\n",
        quoted(benchmarks.parent().unwrap_or(&benchmarks)),
        quoted(&binary),
        quoted(&benchmarks),
        quoted(&dat),
        quoted(&done)
    );
    std::fs::write(&script, text).map_err(|e| e.to_string())?;
    terminal.run_script(&script, &done, Duration::from_secs(900))?;
    let results = std::fs::read_to_string(&dat).map_err(|e| e.to_string())?;
    println!("{}: vtebench results in {}", terminal.name, dat.display());
    for line in results.lines().take(1) {
        println!("{line}");
    }
    for (benchmark, median) in dat_medians(&results) {
        println!("  {benchmark}: median {median:.2} ms");
    }
    Ok(())
}

/// The DAT file's first line names the benchmarks.
fn dat_medians(dat: &str) -> Vec<(String, f64)> {
    let header = dat.lines().next().unwrap_or_default();
    header
        .split_whitespace()
        .enumerate()
        .filter_map(|(column, benchmark)| {
            let samples: Vec<f64> = dat
                .lines()
                .skip(1)
                .filter_map(|line| line.split_whitespace().nth(column)?.parse().ok())
                .collect();
            (!samples.is_empty()).then(|| (benchmark.to_string(), median(&samples)))
        })
        .collect()
}

pub(crate) fn quoted(path: &std::path::Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', r"'\''"))
}

/// Its deviation sets the threshold for a regression.
fn spread() -> Result<(), String> {
    let mut samples = Vec::new();
    for _ in 0..RUNS {
        let started = Instant::now();
        let mut x: u64 = 1;
        for i in 0..50_000_000u64 {
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(i);
        }
        std::hint::black_box(x);
        samples.push(started.elapsed());
    }
    report("machine spread: busy loop", &samples)
}

fn report(name: &str, samples: &[Duration]) -> Result<(), String> {
    let spread = Spread::of(samples).ok_or_else(|| format!("{name}: no samples"))?;
    let Spread {
        median,
        p99,
        threshold,
        ref millis,
    } = spread;
    println!("{name}: median {median:.1} ms, p99 {p99:.1} ms, regression above +{threshold:.1} %");
    let dir = target_dir().join("perf");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("{}.json", name.replace([' ', ':', '/'], "-")));
    let json = serde_json::json!({
        "name": name,
        "median_ms": median,
        "p99_ms": p99,
        "threshold_percent": threshold,
        "samples": millis,
    });
    std::fs::write(file, format!("{json}\n")).map_err(|e| e.to_string())
}

struct Spread {
    millis: Vec<f64>,
    median: f64,
    p99: f64,
    /// In percent: three standard deviations relative to the mean, at least 5.
    threshold: f64,
}

impl Spread {
    fn of(samples: &[Duration]) -> Option<Spread> {
        let mut millis: Vec<f64> = samples.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
        millis.sort_by(f64::total_cmp);
        let count = millis.len();
        let median = *millis.get(count / 2)?;
        let p99 = millis[(count * 99).div_ceil(100).saturating_sub(1).min(count - 1)];
        #[expect(clippy::cast_precision_loss, reason = "twenty samples")]
        let n = count as f64;
        let mean = millis.iter().sum::<f64>() / n;
        let deviation = (millis.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt();
        let threshold = (3.0 * deviation / mean).max(0.05) * 100.0;
        Some(Spread {
            millis,
            median,
            p99,
            threshold,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spread_gives_median_p99_and_at_least_five_percent_of_threshold() {
        let samples: Vec<Duration> = (1..=20).rev().map(|ms| Duration::from_millis(ms * 10)).collect();
        let spread = Spread::of(&samples).unwrap();
        assert_eq!(spread.millis.first(), Some(&10.0), "sorted");
        assert_eq!(spread.median, 110.0, "the upper of the two middle samples");
        assert_eq!(spread.p99, 200.0);
        assert!((spread.threshold - 164.7).abs() < 0.1, "{}", spread.threshold);
        let steady = Spread::of(&[Duration::from_millis(100); 20]).unwrap();
        assert_eq!(steady.threshold, 5.0, "no spread still needs 5 % to call a regression");
        assert!(Spread::of(&[]).is_none());
    }

    #[test]
    fn vtebench_results_give_each_benchmarks_median() {
        let dat = "dense_cells scrolling unicode\n3.0 1.5 9\n1.0 2.5 x\n2.0 0.5\n";
        assert_eq!(
            dat_medians(dat),
            [
                ("dense_cells".to_string(), 2.0),
                ("scrolling".to_string(), 1.5),
                ("unicode".to_string(), 9.0)
            ]
        );
        assert!(dat_medians("only_a_header\n").is_empty());
        assert!(dat_medians("").is_empty());
    }

    #[test]
    fn the_gate_measures_only_against_the_pinned_ghostty() {
        let answering = |version: &'static str| {
            crate::shell::fake::Fake::new(move |_: &Command, _: &crate::shell::fake::Call| (0, format!("{version}\n")))
        };
        let mut pinned = answering(GHOSTTY_PINNED);
        assert!(ghostty(&mut pinned).unwrap().ends_with("Ghostty.app"));
        assert!(pinned.commands[0].is("defaults", &["read"]));
        let refused = ghostty(&mut answering("1.3.9")).unwrap_err();
        assert!(refused.starts_with("Ghostty 1.3.9 is installed"), "{refused}");
    }

    #[test]
    fn a_path_is_quoted_for_the_shell() {
        assert_eq!(quoted(Path::new("/a b/it's")), r"'/a b/it'\''s'");
        assert_eq!(median(&[3.0, 1.0, 2.0, 4.0]), 3.0);
        assert!(median(&[]).is_nan());
    }

    #[test]
    fn each_bench_start_gets_an_empty_folder_for_the_windows_kept() {
        let dir = std::env::temp_dir().join(format!("xtask-perf-restore-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("restore")).unwrap();
        std::fs::write(dir.join("restore/restore.sealed"), "windows of a run before").unwrap();
        let restore = super::fresh_restore(&dir).unwrap();
        assert_eq!(restore, dir.join("restore"));
        assert_eq!(std::fs::read_dir(&restore).unwrap().count(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
