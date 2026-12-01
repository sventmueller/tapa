//! The bench (E6, section 3 of the plan): start and vtebench throughput of the app and of a pinned Ghostty, each 20
//! times, median and p99, written to `target/perf`; `perf suite` adds the r/CLI comparison (E26). Meaningful only on
//! an idle Mac on mains power.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::perf_terminal::Terminal;
use crate::run as execute;
use crate::{root, target_dir};

/// How often each measurement runs.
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

/// The budgets the crates measure themselves: throughput of the session, the slowest key of the vim copy.
fn crates() -> Result<(), String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let dango = root().join("../dango/Cargo.toml");
    execute(Command::new(&cargo).current_dir(root()).args([
        "test",
        "--manifest-path",
        &dango.to_string_lossy(),
        "--release",
        "-p",
        "term-session",
        "--test",
        "throughput",
        "--",
        "--ignored",
        "--test-threads=1",
    ]))?;
    execute(Command::new(&cargo).current_dir(root()).args([
        "test",
        "--manifest-path",
        &dango.to_string_lossy(),
        "--release",
        "-p",
        "term-vim",
        "--",
        "--ignored",
        "--nocapture",
        "ten_megabyte",
    ]))
}

/// The Ghostty the gate measures against, which must be the pinned version.
pub(crate) fn ghostty() -> Result<PathBuf, String> {
    let app = PathBuf::from("/Applications/Sonstige Apps/Ghostty.app");
    let output = Command::new("defaults")
        .arg("read")
        .arg(app.join("Contents/Info.plist"))
        .arg("CFBundleShortVersionString")
        .output()
        .map_err(|e| e.to_string())?;
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if version != GHOSTTY_PINNED {
        return Err(format!(
            "Ghostty {version} is installed, the gate measures against {GHOSTTY_PINNED}; install that one or raise the pin"
        ));
    }
    Ok(app)
}

/// Start until the terminal's first window shows, warm, `RUNS` times.
fn start(arg: &str) -> Result<(), String> {
    let terminal = Terminal::resolve(arg)?;
    let samples = terminal.starts(RUNS)?;
    report(&format!("{}: start to first window", terminal.name), &samples)
}

/// Where Tapa's start goes, stage by stage, as the median of `RUNS` starts (P6d).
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

/// The command that has Launch Services open `script` in a new instance of Tapa with the bench's settings.
pub(crate) fn open_tapa(app: &std::path::Path, script: &std::path::Path) -> Result<Command, String> {
    let mut command = Command::new("open");
    command.arg("-n");
    for (name, value) in tapa_env()? {
        command.arg("--env").arg(format!("{name}={}", value.display()));
    }
    command.arg("-a").arg(app).arg(script);
    Ok(command)
}

/// The environment that gives a bench instance of Tapa the protocol's settings and a folder of its own for the windows
/// it keeps, so it never touches the owner's.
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

/// An empty folder for the windows a bench instance keeps: an instance stores its windows when it quits, and the next
/// would restore all of them and start and measure with more windows each run.
fn fresh_restore(dir: &Path) -> Result<PathBuf, String> {
    let restore = dir.join("restore");
    if restore.exists() {
        std::fs::remove_dir_all(&restore).map_err(|e| format!("{}: {e}", restore.display()))?;
    }
    std::fs::create_dir_all(&restore).map_err(|e| format!("{}: {e}", restore.display()))?;
    Ok(restore)
}

/// Where `cargo xtask perf` finds vtebench and its benchmarks: built once from alacritty/vtebench.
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

/// vtebench's benchmarks inside the terminal, which runs a script of ours: the median time per benchmark, written as
/// a DAT file beside the other measurements. The terminal's window must stay in front and unobstructed while it runs.
fn throughput(arg: &str) -> Result<(), String> {
    let terminal = Terminal::resolve(arg)?;
    let (binary, benchmarks) = vtebench()?;
    let dir = target_dir().join("perf");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dat = dir.join(format!("vtebench-{}.dat", terminal.name.replace(' ', "-")));
    let done = dir.join("vtebench.done");
    let _ = std::fs::remove_file(&dat);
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
    for (column, benchmark) in results
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .enumerate()
    {
        let mut samples: Vec<f64> = results
            .lines()
            .skip(1)
            .filter_map(|line| line.split_whitespace().nth(column)?.parse().ok())
            .collect();
        samples.sort_by(f64::total_cmp);
        if let Some(median) = samples.get(samples.len() / 2) {
            println!("  {benchmark}: median {median:.2} ms");
        }
    }
    Ok(())
}

pub(crate) fn quoted(path: &std::path::Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', r"'\''"))
}

/// The spread of the machine: the same busy loop `RUNS` times, whose deviation sets the threshold for a regression.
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

/// Prints and stores the median and p99 of `samples` and the threshold for a regression: three times the spread,
/// at least 5 %.
fn report(name: &str, samples: &[Duration]) -> Result<(), String> {
    let mut millis: Vec<f64> = samples.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
    millis.sort_by(f64::total_cmp);
    let count = millis.len();
    let median = millis[count / 2];
    let p99 = millis[(count * 99).div_ceil(100).saturating_sub(1).min(count - 1)];
    #[expect(clippy::cast_precision_loss, reason = "twenty samples")]
    let n = count as f64;
    let mean = millis.iter().sum::<f64>() / n;
    let deviation = (millis.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt();
    let threshold = (3.0 * deviation / mean).max(0.05) * 100.0;
    println!("{name}: median {median:.1} ms, p99 {p99:.1} ms, regression above +{threshold:.1} %");
    let dir = target_dir().join("perf");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("{}.json", name.replace([' ', ':', '/'], "-")));
    let json = format!(
        "{{\"name\":\"{name}\",\"median_ms\":{median},\"p99_ms\":{p99},\"threshold_percent\":{threshold},\"samples\":{millis:?}}}\n"
    );
    std::fs::write(file, json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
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
