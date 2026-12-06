//! The r/CLI comparison on this Mac (E26) of Tapa, the pinned Ghostty and Alacritty; `perf probe` measures inside each
//! terminal.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use crate::perf::{COLUMNS, ROWS, quoted};
use crate::perf_terminal::Terminal;
use crate::target_dir;

const THROUGHPUT_BYTES: usize = 64 << 20;
const CURSOR_BYTES: usize = 4 << 20;

/// The gate wants Tapa ahead of the best of the others in every row (E26), or where `own` says so within
/// `OWN_TOLERANCE` of another row of its own; the theoretical foot applies foot's ratio to Alacritty in the r/CLI table
/// to this run's Alacritty value.
struct Row {
    key: &'static str,
    label: &'static str,
    unit: &'static str,
    decimals: usize,
    lower_is_better: bool,
    /// foot's value over Alacritty's in the r/CLI table.
    foot: Option<f64>,
    /// Gated against this row of Tapa's own in the same run instead of the others' best.
    own: Option<&'static str>,
}

const OWN_TOLERANCE: f64 = 0.05;

const fn row(key: &'static str, label: &'static str, unit: &'static str, decimals: usize, lower: bool) -> Row {
    Row {
        key,
        label,
        unit,
        decimals,
        lower_is_better: lower,
        foot: None,
        own: None,
    }
}

const fn against(mut row: Row, own: &'static str) -> Row {
    row.own = Some(own);
    row
}

const fn foot(mut row: Row, foot: f64, alacritty: f64) -> Row {
    row.foot = Some(foot / alacritty);
    row
}

/// foot's and Alacritty's values are the r/CLI table's, measured on Linux on another machine.
const TABLE: [Row; 14] = [
    foot(row("start_ms", "Start to first window", "ms", 0, true), 28.0, 82.0),
    foot(
        row(
            "idle_footprint_mb",
            "Idle memory (footprint; PSS on Linux)",
            "MB",
            0,
            true,
        ),
        9.0,
        38.0,
    ),
    foot(row("idle_rss_mb", "Idle memory (RSS)", "MB", 0, true), 19.0, 91.0),
    row(
        "output_footprint_mb",
        "Memory after 140 MB of output (footprint)",
        "MB",
        0,
        true,
    ),
    foot(
        row("output_rss_mb", "Memory after 140 MB of output (RSS)", "MB", 0, true),
        24.0,
        113.0,
    ),
    foot(
        row("ascii_mbs", "Plain ASCII throughput", "MB/s", 0, false),
        134.0,
        72.0,
    ),
    against(
        row(
            "ascii_image_mbs",
            "Plain ASCII throughput after an image",
            "MB/s",
            0,
            false,
        ),
        "ascii_mbs",
    ),
    foot(
        row("sgr_mbs", "SGR-heavy throughput, 24-bit colours", "MB/s", 0, false),
        151.0,
        99.0,
    ),
    row("sgr256_mbs", "SGR-heavy throughput, 256 colours", "MB/s", 0, false),
    foot(row("cjk_mbs", "CJK/Unicode throughput", "MB/s", 0, false), 90.0, 98.0),
    foot(
        row("cursor_ms", "Random cursor addressing (4 MiB)", "ms", 0, true),
        22.0,
        30.0,
    ),
    foot(
        row("answer_idle_ms", "Answer latency, idle", "ms", 3, true),
        0.021,
        0.045,
    ),
    foot(
        row("answer_flood_ms", "Answer latency, under flood", "ms", 3, true),
        122.0,
        307.0,
    ),
    foot(row("cpu_percent", "CPU at steady 250 lines/s", "%", 1, true), 7.5, 3.4),
];

type Metrics = BTreeMap<String, Vec<f64>>;

struct Options {
    runs: usize,
    gate: bool,
    baseline: bool,
    terminals: Vec<String>,
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        runs: 20,
        gate: false,
        baseline: false,
        terminals: Vec::new(),
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--runs" => {
                let runs = args.next().ok_or("--runs needs a number")?;
                options.runs = runs.parse().map_err(|_| format!("not a number of runs: {runs}"))?;
            }
            "--gate" => options.gate = true,
            "--baseline" => options.baseline = true,
            terminal => options.terminals.push(terminal.into()),
        }
    }
    if options.terminals.is_empty() {
        options.terminals.push("tapa".into());
    }
    Ok(options)
}

pub(crate) fn suite(args: &[String]) -> Result<(), String> {
    let options = options(args)?;
    let terminals = options
        .terminals
        .iter()
        .map(|arg| Terminal::resolve(arg))
        .collect::<Result<Vec<_>, _>>()?;
    let dir = target_dir().join("perf/suite");
    data(&dir)?;
    let mut columns = Vec::new();
    for terminal in &terminals {
        println!("{}: {} starts", terminal.name, options.runs);
        let starts = terminal.starts(options.runs)?;
        println!("{}: probe, {} runs", terminal.name, options.runs);
        let result = probe(terminal, &dir, options.runs)?;
        let metrics = metrics(&result, &starts);
        let file = dir.join(format!("{}.json", terminal.name.replace(' ', "-")));
        let json = serde_json::to_string(&metrics).map_err(|e| e.to_string())?;
        std::fs::write(&file, json).map_err(|e| e.to_string())?;
        columns.push((terminal.name.clone(), terminal.is_tapa(), metrics));
    }
    let baseline = baseline(&dir, &columns, options.baseline)?;
    let (table, failures) = table(&columns, baseline.as_ref(), options.gate);
    println!("{table}");
    std::fs::write(dir.join("table.md"), &table).map_err(|e| e.to_string())?;
    if failures.is_empty() {
        return Ok(());
    }
    Err(format!("the gate failed in: {}", failures.join(", ")))
}

/// Tapa's results the first run or `--baseline` kept in `baseline.json`, to compare the later runs with.
fn baseline(dir: &Path, columns: &[(String, bool, Metrics)], renew: bool) -> Result<Option<(String, Metrics)>, String> {
    let file = dir.join("baseline.json");
    if !renew && let Ok(text) = std::fs::read_to_string(&file) {
        return serde_json::from_str(&text).map(Some).map_err(|e| e.to_string());
    }
    let Some((name, _, metrics)) = columns.iter().find(|(_, tapa, _)| *tapa) else {
        return Ok(None);
    };
    let kept = (name.clone(), metrics.clone());
    let json = serde_json::to_string(&kept).map_err(|e| e.to_string())?;
    std::fs::write(&file, json).map_err(|e| e.to_string())?;
    Ok(None)
}

fn probe(terminal: &Terminal, dir: &Path, runs: usize) -> Result<Value, String> {
    for file in ["probe.json", "probe.err"] {
        crate::files::remove_if_present(dir.join(file))?;
    }
    let program = terminal.program.file_name().ok_or("no program name")?;
    let script = dir.join("probe.command");
    let xtask = std::env::current_exe().map_err(|e| e.to_string())?;
    let text = format!(
        "#!/bin/sh\nexec {} perf probe {} {} {runs}\n",
        quoted(&xtask),
        quoted(Path::new(program)),
        quoted(dir)
    );
    std::fs::write(&script, text).map_err(|e| e.to_string())?;
    let limit = Duration::from_secs(600 + 120 * u64::try_from(runs).unwrap_or(u64::MAX / 240));
    let before = terminal.run_script(&script, &dir.join("probe.done"), limit)?;
    if let Ok(text) = std::fs::read_to_string(dir.join("probe.json")) {
        let result: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        if result["pid"]
            .as_u64()
            .is_some_and(|pid| before.iter().any(|b| u64::from(*b) == pid))
        {
            return Err(format!(
                "the probe ran in an instance of {} that was already open",
                terminal.name
            ));
        }
        return Ok(result);
    }
    Err(std::fs::read_to_string(dir.join("probe.err")).unwrap_or_else(|_| "the probe left no result".into()))
}

fn metrics(result: &Value, starts: &[Duration]) -> Metrics {
    let numbers = |v: &Value| -> Vec<f64> { v.as_array().into_iter().flatten().filter_map(Value::as_f64).collect() };
    let megabytes = |v: &Value| vec![v.as_f64().unwrap_or(f64::NAN) / 1e6];
    let mut metrics = Metrics::new();
    metrics.insert(
        "start_ms".into(),
        starts.iter().map(|d| d.as_secs_f64() * 1000.0).collect(),
    );
    metrics.insert(
        "idle_footprint_mb".into(),
        megabytes(&result["idle_memory"]["footprint"]),
    );
    metrics.insert("idle_rss_mb".into(), megabytes(&result["idle_memory"]["rss"]));
    let after = &result["memory_after_output"];
    metrics.insert("output_footprint_mb".into(), megabytes(&after["footprint"]));
    metrics.insert("output_rss_mb".into(), megabytes(&after["rss"]));
    for kind in crate::perf_probe::KINDS
        .into_iter()
        .chain([crate::perf_probe::AFTER_IMAGE])
    {
        let run = &result["throughput"][kind];
        let samples = numbers(&run["ms"]);
        if kind == "cursor" {
            metrics.insert("cursor_ms".into(), samples);
        } else {
            let mb = run["bytes"].as_f64().unwrap_or(f64::NAN) / 1e6;
            let speeds = samples.iter().map(|ms| mb / (ms / 1000.0)).collect();
            metrics.insert(format!("{kind}_mbs"), speeds);
        }
    }
    metrics.insert("answer_idle_ms".into(), numbers(&result["reply_idle_ms"]));
    metrics.insert("answer_flood_ms".into(), numbers(&result["reply_flood_ms"]));
    metrics.insert("cpu_percent".into(), numbers(&result["trickle_cpu_percent"]));
    metrics
}

/// Half the range is relative to the median, in percent.
fn summary(samples: &[f64]) -> (f64, f64) {
    let mut sorted: Vec<f64> = samples.iter().copied().filter(|v| v.is_finite()).collect();
    sorted.sort_by(f64::total_cmp);
    let Some(&median) = sorted.get(sorted.len() / 2) else {
        return (f64::NAN, 0.0);
    };
    let spread = match (sorted.first(), sorted.last()) {
        (Some(low), Some(high)) if median != 0.0 => (high - low) / 2.0 / median * 100.0,
        _ => 0.0,
    };
    (median, spread)
}

fn table(
    columns: &[(String, bool, Metrics)],
    baseline: Option<&(String, Metrics)>,
    gate: bool,
) -> (String, Vec<String>) {
    let mut header = vec!["Metric".to_string()];
    header.extend(columns.iter().map(|(name, _, _)| name.clone()));
    if let Some((name, _)) = baseline {
        header.push(format!("{name} (baseline)"));
    }
    header.push("Theoretical foot".into());
    if gate {
        header.push("Gate: ahead of the best".into());
    }
    let mut table = format!("| {} |\n|{}\n", header.join(" | "), "---|".repeat(header.len()));
    let mut failures = Vec::new();
    for row in &TABLE {
        let cell = |metrics: &Metrics| {
            let (median, spread) = summary(metrics.get(row.key).map_or(&[][..], Vec::as_slice));
            let value = format!("{median:.prec$} {}", row.unit, prec = row.decimals);
            if spread >= 0.5 {
                format!("{value} ±{spread:.0} %")
            } else {
                value
            }
        };
        let mut cells = vec![row.label.to_string()];
        cells.extend(columns.iter().map(|(_, _, metrics)| cell(metrics)));
        if let Some((_, metrics)) = baseline {
            cells.push(cell(metrics));
        }
        let verdict = judge(row, columns);
        cells.push(verdict.foot);
        if gate {
            if !verdict.ahead {
                failures.push(row.label.to_string());
            }
            cells.push(verdict.lead);
        }
        table.push_str(&format!("| {} |\n", cells.join(" | ")));
    }
    (table, failures)
}

struct Verdict {
    ahead: bool,
    lead: String,
    foot: String,
}

fn judge(row: &Row, columns: &[(String, bool, Metrics)]) -> Verdict {
    let median = |metrics: &Metrics| summary(metrics.get(row.key).map_or(&[][..], Vec::as_slice)).0;
    let better = |a: f64, b: f64| if row.lower_is_better { a < b } else { a > b };
    let show = |value: f64| format!("{value:.prec$} {}", row.unit, prec = row.decimals);
    let tapa = columns.iter().find(|(_, tapa, _)| *tapa).map(|(_, _, m)| median(m));
    if let Some(own) = row.own {
        let reference = columns
            .iter()
            .find(|(_, tapa, _)| *tapa)
            .map(|(_, _, m)| summary(m.get(own).map_or(&[][..], Vec::as_slice)).0);
        return judge_own(row, own, tapa, reference);
    }
    let best = columns
        .iter()
        .filter(|(_, tapa, _)| !*tapa)
        .map(|(_, _, m)| median(m))
        .reduce(|a, b| if better(a, b) { a } else { b });
    let foot = row.foot.zip(
        columns
            .iter()
            .find(|(name, _, _)| name.starts_with("Alacritty"))
            .map(|(_, _, m)| median(m)),
    );
    let foot = foot.map(|(ratio, alacritty)| alacritty * ratio);
    let ahead = match (tapa, best) {
        (Some(tapa), Some(best)) => better(tapa, best),
        (Some(_), None) => true,
        _ => false,
    };
    let lead = match (tapa, best) {
        (Some(tapa), Some(best)) if ahead => format!("✓ {:+.0} %", (tapa / best - 1.0) * 100.0),
        (Some(_), Some(best)) => format!("✗ best {}", show(best)),
        (Some(_), None) => "✓".into(),
        _ => format!("✗ no {}", term_product::NAME),
    };
    let foot = match (foot, tapa) {
        (Some(foot), Some(tapa)) => format!("{} {}", show(foot), if better(tapa, foot) { "✓" } else { "✗" }),
        (Some(foot), None) => show(foot),
        (None, _) => "–".into(),
    };
    Verdict { ahead, lead, foot }
}

fn judge_own(row: &Row, own: &str, value: Option<f64>, reference: Option<f64>) -> Verdict {
    let label = TABLE
        .iter()
        .find(|other| other.key == own)
        .map_or(own, |other| other.label);
    let (ahead, lead) = match value.zip(reference) {
        Some((value, reference)) => {
            let ahead = if row.lower_is_better {
                value <= reference * (1.0 + OWN_TOLERANCE)
            } else {
                value >= reference * (1.0 - OWN_TOLERANCE)
            };
            let change = format!("{:+.0} % against {label}", (value / reference - 1.0) * 100.0);
            (ahead, format!("{} {change}", if ahead { "✓" } else { "✗" }))
        }
        None => (false, format!("✗ no {}", term_product::NAME)),
    };
    Verdict {
        ahead,
        lead,
        foot: "–".into(),
    }
}

type Piece = fn(&mut Random, &mut Vec<u8>);

/// A tiny xorshift generator, so the files are the same on every run.
struct Random(u64);

impl Random {
    fn below(&mut self, bound: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        u32::try_from(self.0 % u64::from(bound)).unwrap_or(0)
    }

    fn printable(&mut self) -> u8 {
        b' ' + u8::try_from(self.below(95)).unwrap_or(0)
    }
}

fn data(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let kinds: [(&str, usize, Piece); 5] = [
        ("ascii", THROUGHPUT_BYTES, ascii_line),
        ("sgr", THROUGHPUT_BYTES, sgr_line),
        ("sgr256", THROUGHPUT_BYTES, sgr256_line),
        ("cjk", THROUGHPUT_BYTES, cjk_line),
        ("cursor", CURSOR_BYTES, cursor_jump),
    ];
    for (name, size, piece) in kinds {
        let path = dir.join(format!("{name}.txt"));
        if std::fs::metadata(&path).is_ok_and(|meta| meta.len() >= size as u64) {
            continue;
        }
        let mut random = Random(0x9e37_79b9_7f4a_7c15);
        let mut out = Vec::with_capacity(size + 4096);
        while out.len() < size {
            piece(&mut random, &mut out);
        }
        std::fs::write(&path, out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn ascii_line(random: &mut Random, out: &mut Vec<u8>) {
    for _ in 0..40 + random.below(150) {
        out.push(random.printable());
    }
    out.push(b'\n');
}

fn sgr_line(random: &mut Random, out: &mut Vec<u8>) {
    colour_line(random, out, true);
}

fn sgr256_line(random: &mut Random, out: &mut Vec<u8>) {
    colour_line(random, out, false);
}

fn colour_line(random: &mut Random, out: &mut Vec<u8>, true_colour: bool) {
    for _ in 0..8 + random.below(24) {
        let _ = match random.below(4) {
            0 => write!(out, "\x1b[38;5;{}m", random.below(256)),
            1 if true_colour => write!(
                out,
                "\x1b[38;2;{};{};{}m",
                random.below(256),
                random.below(256),
                random.below(256)
            ),
            1 => write!(out, "\x1b[3{}m", random.below(8)),
            2 => write!(out, "\x1b[48;5;{};1m", random.below(256)),
            _ => write!(out, "\x1b[0;4m"),
        };
        for _ in 0..1 + random.below(6) {
            out.push(random.printable());
        }
    }
    out.extend_from_slice(b"\x1b[0m\n");
}

fn cjk_line(random: &mut Random, out: &mut Vec<u8>) {
    for _ in 0..40 + random.below(40) {
        let (first, span) = match random.below(5) {
            0 | 1 => (0x4e00, 0x5000),
            2 => (0x3041, 86),
            3 => (0xac00, 11_172),
            _ => (0x1f600, 80),
        };
        let mut buffer = [0u8; 4];
        let c = char::from_u32(first + random.below(span)).unwrap_or('?');
        out.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
        if random.below(8) == 0 {
            out.push(b'a' + u8::try_from(random.below(26)).unwrap_or(0));
            out.extend_from_slice("\u{301}".as_bytes());
        }
    }
    out.push(b'\n');
}

fn cursor_jump(random: &mut Random, out: &mut Vec<u8>) {
    let _ = write!(out, "\x1b[{};{}H", 1 + random.below(ROWS), 1 + random.below(COLUMNS));
    out.push(random.printable());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In MB/s.
    fn columns(ascii: f64, after_image: f64) -> Vec<(String, bool, Metrics)> {
        let metrics = |ascii: f64, image: f64| {
            Metrics::from([
                ("ascii_mbs".into(), vec![ascii]),
                ("ascii_image_mbs".into(), vec![image]),
            ])
        };
        vec![
            ("Tapa".into(), true, metrics(ascii, after_image)),
            ("Ghostty".into(), false, metrics(250.0, 400.0)),
        ]
    }

    #[test]
    fn ascii_after_an_image_is_gated_against_plain_ascii_of_the_same_run() {
        let row = TABLE.iter().find(|row| row.key == "ascii_image_mbs").unwrap();
        assert_eq!(row.label, "Plain ASCII throughput after an image");
        let within = judge(row, &columns(260.0, 248.0));
        assert!(
            within.ahead,
            "within 5 % although Ghostty is faster there: {}",
            within.lead
        );
        assert_eq!(within.lead, "✓ -5 % against Plain ASCII throughput");
        assert_eq!(within.foot, "–");
        assert!(!judge(row, &columns(260.0, 246.0)).ahead);
        let (_, failures) = table(&columns(260.0, 246.0), None, true);
        assert!(failures.contains(&row.label.to_string()), "{failures:?}");
        assert!(
            !failures.contains(&"Plain ASCII throughput".to_string()),
            "plain ASCII keeps its gate against the others"
        );
    }

    #[test]
    fn the_probes_runs_after_an_image_fill_their_row() {
        let result = serde_json::json!({
            "throughput": { "ascii_image": { "bytes": 64_000_000, "ms": [250.0, 200.0] } }
        });
        assert_eq!(metrics(&result, &[])["ascii_image_mbs"], [256.0, 320.0]);
    }

    #[test]
    fn a_rows_summary_is_the_median_of_the_finite_samples_and_half_their_range() {
        assert_eq!(summary(&[10.0, 30.0, 20.0, f64::NAN]), (20.0, 50.0));
        assert_eq!(summary(&[0.0, 0.0]), (0.0, 0.0), "no spread around a median of zero");
        let (median, spread) = summary(&[]);
        assert!(median.is_nan() && spread == 0.0);
    }

    #[test]
    fn the_options_take_runs_the_gate_the_baseline_and_terminals() {
        let args = |list: &[&str]| list.iter().map(|arg| arg.to_string()).collect::<Vec<_>>();
        let plain = options(&[]).unwrap();
        assert_eq!((plain.runs, plain.gate, plain.baseline), (20, false, false));
        assert_eq!(plain.terminals, ["tapa"]);
        let given = options(&args(&["--runs", "5", "--gate", "ghostty", "--baseline", "alacritty"])).unwrap();
        assert_eq!((given.runs, given.gate, given.baseline), (5, true, true));
        assert_eq!(given.terminals, ["ghostty", "alacritty"]);
        assert!(options(&args(&["--runs"])).is_err());
        assert!(options(&args(&["--runs", "many"])).is_err());
    }

    #[test]
    fn the_table_has_a_column_per_terminal_the_baseline_and_the_gate_and_a_line_per_row() {
        let start = |ms: Vec<f64>| Metrics::from([("start_ms".to_string(), ms)]);
        let columns = vec![
            ("Tapa".to_string(), true, start(vec![90.0, 100.0, 110.0])),
            ("Alacritty".to_string(), false, start(vec![120.0])),
        ];
        let baseline = ("Tapa".to_string(), start(vec![95.0]));
        let (text, failures) = table(&columns, Some(&baseline), true);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            "| Metric | Tapa | Alacritty | Tapa (baseline) | Theoretical foot | Gate: ahead of the best |"
        );
        assert_eq!(lines[1], format!("|{}", "---|".repeat(6)));
        assert_eq!(lines.len(), 2 + TABLE.len());
        let first = TABLE[0].label;
        let start_line = lines
            .iter()
            .find(|line| line.starts_with(&format!("| {first} |")))
            .unwrap();
        assert!(
            start_line.contains("±10 %"),
            "the spread of Tapa's starts: {start_line}"
        );
        assert!(start_line.contains("✓ -17 %"), "{start_line}");
        assert!(!failures.contains(&first.to_string()));
        assert!(
            failures.contains(&TABLE[1].label.to_string()),
            "a row without samples fails the gate"
        );
        let (ungated, none) = table(&columns, None, false);
        assert!(none.is_empty() && !ungated.lines().next().unwrap().contains("Gate"));
    }

    #[test]
    fn the_output_files_are_the_same_on_every_run_and_well_formed() {
        let made = |piece: Piece| {
            let mut random = Random(0x9e37_79b9_7f4a_7c15);
            let mut out = Vec::new();
            for _ in 0..50 {
                piece(&mut random, &mut out);
            }
            out
        };
        for piece in [ascii_line as Piece, sgr_line, sgr256_line, cjk_line] {
            let out = made(piece);
            assert_eq!(out, made(piece), "deterministic");
            assert_eq!(out.iter().filter(|b| **b == b'\n').count(), 50, "one line per piece");
            assert!(std::str::from_utf8(&out).is_ok());
        }
        let coloured = String::from_utf8(made(sgr256_line)).unwrap();
        assert!(
            coloured.lines().all(|line| line.ends_with("\x1b[0m")),
            "every line resets its colours"
        );
        assert!(!coloured.contains("38;2;"), "no 24-bit colour in the 256-colour file");
        assert!(String::from_utf8(made(sgr_line)).unwrap().contains("38;2;"));
        let jumps = String::from_utf8(made(cursor_jump)).unwrap();
        for jump in jumps.split("\x1b[").skip(1) {
            let (row, rest) = jump.split_once(';').unwrap();
            let column: u32 = rest.split_once('H').unwrap().0.parse().unwrap();
            assert!((1..=ROWS).contains(&row.parse().unwrap()) && (1..=COLUMNS).contains(&column));
        }
    }
}
