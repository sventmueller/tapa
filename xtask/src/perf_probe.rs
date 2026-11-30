//! What `perf suite` measures from inside the terminal under test, where it runs as `perf probe <program> <folder>`:
//! the terminal's answers to a device attributes query (DA1) on the probe's own tty, its memory through `footprint`
//! and `ps`, and its CPU time through `ps`.

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

/// Answers timed while the terminal has nothing else to do.
const IDLE_REPLIES: usize = 500;
/// The output under which answers are timed, as in the r/CLI table.
const FLOOD_BYTES: usize = 140_000_000;
/// The steady trickle whose CPU cost is measured.
const TRICKLE_RATE: u32 = 250;
const TRICKLE_SECONDS: u32 = 20;
/// How long the terminal gets before its memory is read.
const SETTLE: Duration = Duration::from_secs(3);

/// The kinds of output whose throughput is measured, each a file the suite made.
pub(crate) const KINDS: [&str; 5] = ["ascii", "sgr", "sgr256", "cjk", "cursor"];
/// The ASCII file once more, each run after `IMAGE` was left in the history; measured last, so no other row runs
/// after it.
pub(crate) const AFTER_IMAGE: &str = "ascii_image";
/// A 1 × 1 kitty image, sent directly as raw RGBA pixels (`f=32`) so no terminal needs a decoder, and placed at the
/// cursor without an answer.
const IMAGE: &[u8] = b"\x1b_Ga=T,f=32,s=1,v=1,q=2;/wAA/w==\x1b\\";
/// The pause between two measurements, so the terminal has drawn the last one.
const PAUSE: Duration = Duration::from_millis(500);

/// Runs the measurements and leaves `probe.json` or `probe.err` and then `probe.done` in the folder.
pub(crate) fn probe(args: &[String]) -> Result<(), String> {
    let [program, dir, runs] = args else {
        return Err("usage: cargo xtask perf probe <program> <folder> <runs>".into());
    };
    let dir = Path::new(dir);
    let runs: usize = runs.parse().map_err(|_| format!("not a number of runs: {runs}"))?;
    let outcome = measure(program, dir, runs.max(1));
    let (file, text) = match &outcome {
        Ok(value) => ("probe.json", value.to_string()),
        Err(error) => ("probe.err", error.clone()),
    };
    std::fs::write(dir.join(file), text).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("probe.done"), "").map_err(|e| e.to_string())?;
    outcome.map(|_| ())
}

/// Memory idle and after the first flood of `FLOOD_BYTES`, then each kind of output and the flood `runs` times, and
/// the trickle once per seven runs, as each of its runs already averages over `TRICKLE_SECONDS`.
fn measure(program: &str, dir: &Path, runs: usize) -> Result<Value, String> {
    let pid = terminal(program)?;
    // Some terminals start the program before their window has its size, and resize it a moment later.
    let wanted = format!("{} {}", crate::perf::ROWS, crate::perf::COLUMNS);
    let waited = Instant::now();
    let mut size = stty(&["size"])?;
    while size.trim() != wanted && waited.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(100));
        size = stty(&["size"])?;
    }
    if size.trim() != wanted {
        return Err(format!(
            "the terminal has {} rows and columns, not {wanted}; its window did not open at the protocol's size",
            size.trim()
        ));
    }
    let _keyboard = Keyboard::raw()?;
    let mut tty = tty()?;
    settle(&mut tty, SETTLE)?;
    let idle_memory = memory(pid)?;
    let mut idle = (0..IDLE_REPLIES)
        .map(|_| reply(&mut tty))
        .collect::<Result<Vec<_>, _>>()?;
    let ascii = read(dir, "ascii")?;
    let mut flooded = vec![median(&mut flood(&mut tty, &ascii)?)];
    settle(&mut tty, SETTLE)?;
    let after_output = memory(pid)?;
    let mut throughput = Map::new();
    for name in KINDS {
        let data = read(dir, name)?;
        let mut samples = Vec::new();
        for _ in 0..runs {
            settle(&mut tty, PAUSE)?;
            samples.push(millis(swallow(&mut tty, &data)?));
        }
        throughput.insert(name.into(), json!({ "bytes": data.len(), "ms": samples }));
    }
    for _ in 1..runs {
        settle(&mut tty, PAUSE)?;
        flooded.push(median(&mut flood(&mut tty, &ascii)?));
    }
    let mut cpu = Vec::new();
    for _ in 0..runs.div_ceil(7) {
        settle(&mut tty, PAUSE)?;
        cpu.push(trickle(&mut tty, pid)?);
    }
    let mut samples = Vec::new();
    for _ in 0..runs {
        settle(&mut tty, PAUSE)?;
        leave_image(&mut tty)?;
        samples.push(millis(swallow(&mut tty, &ascii)?));
    }
    throughput.insert(AFTER_IMAGE.into(), json!({ "bytes": ascii.len(), "ms": samples }));
    settle(&mut tty, Duration::ZERO)?;
    Ok(json!({
        "pid": pid,
        "idle_memory": idle_memory,
        "memory_after_output": after_output,
        "reply_idle_ms": [median(&mut idle)],
        "reply_flood_ms": flooded,
        "throughput": throughput,
        "trickle_cpu_percent": cpu,
    }))
}

fn read(dir: &Path, name: &str) -> Result<Vec<u8>, String> {
    std::fs::read(dir.join(format!("{name}.txt"))).map_err(|e| e.to_string())
}

/// The pid of the nearest ancestor whose executable is called `program`: the terminal the probe runs in.
fn terminal(program: &str) -> Result<u32, String> {
    let mut pid = std::process::id();
    while pid > 1 {
        pid = ps(pid, "ppid=")?
            .trim()
            .parse()
            .map_err(|_| format!("no parent of {pid}"))?;
        if Path::new(ps(pid, "comm=")?.trim())
            .file_name()
            .is_some_and(|name| name == program)
        {
            return Ok(pid);
        }
    }
    Err(format!("the probe does not run inside {program}"))
}

fn ps(pid: u32, format: &str) -> Result<String, String> {
    let output = Command::new("ps")
        .args(["-o", format, "-p", &pid.to_string()])
        .output()
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The tty switched to reading byte by byte without echo, so the terminal's answers reach the probe unseen; output
/// processing stays as it was. Dropping it restores the settings.
struct Keyboard(String);

impl Keyboard {
    fn raw() -> Result<Keyboard, String> {
        let saved = stty(&["-g"])?;
        stty(&["-icanon", "-echo", "min", "1", "time", "0"])?;
        Ok(Keyboard(saved.trim().to_string()))
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        let _ = stty(&[&self.0]);
    }
}

fn stty(args: &[&str]) -> Result<String, String> {
    let output = Command::new("stty")
        .args(args)
        .stdin(tty()?)
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!("stty {args:?} failed"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The controlling terminal, unbuffered in both directions.
fn tty() -> Result<File, String> {
    File::options()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .map_err(|e| e.to_string())
}

/// Resets the attributes, clears the screen and waits `pause`.
fn settle(tty: &mut File, pause: Duration) -> Result<(), String> {
    tty.write_all(b"\x1b[0m\x1b[2J\x1b[H").map_err(|e| e.to_string())?;
    reply(tty)?;
    std::thread::sleep(pause);
    Ok(())
}

/// The time from asking for the primary device attributes until the terminal's answer has arrived; everything
/// written before the question has been processed by then.
fn reply(tty: &mut File) -> Result<Duration, String> {
    let asked = Instant::now();
    tty.write_all(b"\x1b[c").map_err(|e| e.to_string())?;
    let mut answer = Vec::new();
    let mut buffer = [0u8; 256];
    loop {
        let read = tty.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            return Err("the tty closed".into());
        }
        answer.extend_from_slice(&buffer[..read]);
        if let Some(start) = answer.windows(3).position(|w| w == b"\x1b[?")
            && answer[start..].contains(&b'c')
        {
            return Ok(asked.elapsed());
        }
    }
}

/// How long the terminal took to take in and process all of `data`.
fn swallow(tty: &mut File, data: &[u8]) -> Result<Duration, String> {
    let started = Instant::now();
    for chunk in data.chunks(64 * 1024) {
        tty.write_all(chunk).map_err(|e| e.to_string())?;
    }
    reply(tty)?;
    Ok(started.elapsed())
}

/// Places `IMAGE` on the screen's first row, which `settle` left the cursor on, and lets as many lines follow as the
/// screen has, which push that row into the history.
fn leave_image(tty: &mut File) -> Result<(), String> {
    let rows = usize::try_from(crate::perf::ROWS).map_err(|e| e.to_string())?;
    tty.write_all(&[IMAGE, &b"\n".repeat(rows)].concat())
        .map_err(|e| e.to_string())?;
    reply(tty).map(drop)
}

/// Answers timed while a second writer pours `FLOOD_BYTES` of `data` into the terminal.
fn flood(tty: &mut File, data: &[u8]) -> Result<Vec<Duration>, String> {
    let mut writer = self::tty()?;
    std::thread::scope(|scope| {
        let pouring = scope.spawn(move || -> Result<(), String> {
            let mut left = FLOOD_BYTES;
            for chunk in data.chunks(16 * 1024).cycle() {
                if left == 0 {
                    break;
                }
                let part = &chunk[..chunk.len().min(left)];
                writer.write_all(part).map_err(|e| e.to_string())?;
                left -= part.len();
            }
            Ok(())
        });
        let mut samples = Vec::new();
        while !pouring.is_finished() {
            samples.push(reply(tty)?);
            std::thread::sleep(Duration::from_millis(10));
        }
        pouring
            .join()
            .map_err(|_| "the flood's writer panicked".to_string())??;
        Ok(samples)
    })
}

/// The terminal's CPU, in percent of one core, while lines arrive at `TRICKLE_RATE` per second.
fn trickle(tty: &mut File, pid: u32) -> Result<f64, String> {
    let line = format!(
        "{}\n",
        "steady output at a quarter thousand lines per second ".repeat(2)
    );
    let before = cpu(pid)?;
    let started = Instant::now();
    for n in 0..TRICKLE_RATE * TRICKLE_SECONDS {
        let due = started + Duration::from_secs(1) * n / TRICKLE_RATE;
        if let Some(wait) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
        tty.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    }
    reply(tty)?;
    let wall = started.elapsed();
    let used = cpu(pid)? - before;
    Ok(used / wall.as_secs_f64() * 100.0)
}

/// The CPU time `pid` has used, in seconds, as `ps` reports it to the hundredth.
fn cpu(pid: u32) -> Result<f64, String> {
    let text = ps(pid, "time=")?;
    text.trim()
        .split(':')
        .try_fold(0.0, |total, part| part.parse::<f64>().map(|value| total * 60.0 + value))
        .map_err(|_| format!("unreadable CPU time {text:?}"))
}

/// The physical footprint (what Activity Monitor shows as memory, macOS's nearest to Linux's PSS) and the resident
/// size of `pid`, in bytes.
fn memory(pid: u32) -> Result<Value, String> {
    let output = Command::new("footprint")
        .args(["-f", "bytes", "-p", &pid.to_string()])
        .output()
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&output.stdout);
    let footprint: u64 = text
        .split("Footprint: ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|bytes| bytes.parse().ok())
        .ok_or(format!("footprint gave no footprint of {pid}"))?;
    let rss: u64 = ps(pid, "rss=")?
        .trim()
        .parse()
        .map_err(|_| format!("ps gave no resident size of {pid}"))?;
    Ok(json!({ "footprint": footprint, "rss": rss * 1024 }))
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn median(samples: &mut [Duration]) -> f64 {
    samples.sort();
    samples.get(samples.len() / 2).map_or(f64::NAN, |d| millis(*d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_image_is_one_pixel_of_raw_rgba_placed_without_an_answer() {
        let text = std::str::from_utf8(IMAGE).unwrap();
        let command = text.strip_prefix("\x1b_G").and_then(|t| t.strip_suffix("\x1b\\"));
        let (control, payload) = command.and_then(|t| t.split_once(';')).unwrap();
        let keys: Vec<&str> = control.split(',').collect();
        for key in ["a=T", "f=32", "s=1", "v=1", "q=2"] {
            assert!(keys.contains(&key), "{key} in {control}");
        }
        let padding = payload.bytes().filter(|b| *b == b'=').count();
        assert_eq!(payload.len() / 4 * 3 - padding, 4, "one pixel of four bytes");
        assert!(!KINDS.contains(&AFTER_IMAGE), "it has no file of its own");
    }
}
