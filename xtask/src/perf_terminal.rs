//! The terminals the bench measures, and how it starts and stops them: Tapa with the bench's settings file, the pinned
//! Ghostty and Alacritty as programs of their own. It only ever stops an instance it started itself, since the owner's
//! own Tapa may run the bench.

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::perf::{COLUMNS, FONT, FONT_SIZE, HISTORY_LINES, ROWS};
use crate::{home, run as execute, target_dir};

/// Ghostty bounds its history in bytes; a cell takes eight, so this holds `HISTORY_LINES` rows of `COLUMNS` cells.
const GHOSTTY_HISTORY_BYTES: u32 = HISTORY_LINES * COLUMNS * 8;

/// A terminal under test: Tapa with the bench's settings file, or a program started directly with `options`, as
/// Ghostty 1.4 opens no window when `open -n` starts it from here.
pub(crate) struct Terminal {
    pub(crate) name: String,
    pub(crate) bundle: Option<PathBuf>,
    pub(crate) program: PathBuf,
    options: Vec<String>,
}

impl Terminal {
    /// `tapa` for the release build, `ghostty` for the pinned Ghostty, `alacritty`, or the path of an app bundle.
    pub(crate) fn resolve(arg: &str) -> Result<Terminal, String> {
        if arg == "alacritty" {
            return alacritty();
        }
        let bundle = match arg {
            "ghostty" => crate::perf::ghostty()?,
            term_product::COMMAND => target_dir().join(format!("release/{}.app", term_product::NAME)),
            path => PathBuf::from(path),
        };
        let info = bundle.join("Contents/Info.plist");
        let read = |key: &str| output(Command::new("defaults").arg("read").arg(&info).arg(key));
        let stem = bundle.file_stem().and_then(|s| s.to_str()).ok_or("no app name")?;
        let program = bundle.join("Contents/MacOS").join(read("CFBundleExecutable")?);
        let name = format!("{stem} {}", read("CFBundleShortVersionString")?);
        if !stem.contains("Ghostty") {
            return Ok(Terminal {
                name,
                bundle: Some(bundle),
                program,
                options: Vec::new(),
            });
        }
        Ok(Terminal {
            name,
            bundle: None,
            program,
            options: vec![
                format!("--window-width={COLUMNS}"),
                format!("--window-height={ROWS}"),
                format!("--font-family={FONT}"),
                format!("--font-size={FONT_SIZE}"),
                format!("--scrollback-limit={GHOSTTY_HISTORY_BYTES}"),
                "--window-save-state=never".into(),
            ],
        })
    }

    /// Whether this is Tapa, whose column the gate judges.
    pub(crate) fn is_tapa(&self) -> bool {
        self.bundle.is_some()
    }

    /// Opens a new instance with the protocol's window and face, running `script` if given. Without a script every
    /// terminal starts as a program of its own, so the starts compare like with like; Tapa takes a script only as a
    /// file Launch Services opens.
    pub(crate) fn launch(&self, script: Option<&Path>) -> Result<(), String> {
        let mut command = Command::new(&self.program);
        if let Some(bundle) = &self.bundle {
            if let Some(script) = script {
                return execute(&mut crate::perf::open_tapa(bundle, script)?);
            }
            command.envs(crate::perf::tapa_env()?);
        }
        command.args(&self.options);
        if let Some(script) = script {
            command.arg("-e").arg(script);
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(drop)
            .map_err(|e| e.to_string())
    }

    /// The running processes of this terminal.
    pub(crate) fn pids(&self) -> Result<Vec<u32>, String> {
        let list = output(Command::new("ps").args(["-axo", "pid=,comm="]))?;
        Ok(list
            .lines()
            .filter_map(|line| {
                let (pid, command) = line.trim().split_once(' ')?;
                (Path::new(command.trim()) == self.program).then(|| pid.parse().ok())?
            })
            .collect())
    }

    /// Ends every instance that is not in `before`, the instances that ran before the bench.
    pub(crate) fn stop_new(&self, before: &[u32]) -> Result<(), String> {
        let started: Vec<u32> = self.pids()?.into_iter().filter(|pid| !before.contains(pid)).collect();
        for pid in &started {
            let _ = Command::new("kill").args(["-TERM", &pid.to_string()]).status();
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline && self.pids()?.iter().any(|pid| started.contains(pid)) {
            std::thread::sleep(Duration::from_millis(50));
        }
        for pid in self.pids()?.iter().filter(|pid| started.contains(pid)) {
            let _ = Command::new("kill").args(["-KILL", &pid.to_string()]).status();
        }
        std::thread::sleep(Duration::from_millis(600));
        Ok(())
    }

    /// Start until the new instance's first window shows, warm, `runs` times. The watcher runs before the launch, so
    /// its own start does not count.
    pub(crate) fn starts(&self, runs: usize) -> Result<Vec<Duration>, String> {
        let mut samples = Vec::new();
        for _ in 0..runs {
            let before = self.pids()?;
            let mut watcher = Command::new("osascript")
                .args(["-l", "JavaScript", "-e", &first_window(&self.program, &before)])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| e.to_string())?;
            let mut ready = String::new();
            if let Some(stderr) = watcher.stderr.take() {
                std::io::BufReader::new(stderr)
                    .read_line(&mut ready)
                    .map_err(|e| e.to_string())?;
            }
            let started = Instant::now();
            self.launch(None)?;
            let shown = watcher.wait_with_output().map_err(|e| e.to_string())?;
            let took = started.elapsed();
            self.stop_new(&before)?;
            if String::from_utf8_lossy(&shown.stdout).trim() != "shown" {
                return Err(format!("{} showed no window within 10 s", self.name));
            }
            samples.push(took);
        }
        Ok(samples)
    }

    /// Runs `script` in a new instance until it leaves `done`, for at most `limit`, then stops that instance; the pid
    /// of the instance, which must not be one that ran before.
    pub(crate) fn run_script(&self, script: &Path, done: &Path, limit: Duration) -> Result<Vec<u32>, String> {
        let _ = std::fs::remove_file(done);
        execute(Command::new("chmod").arg("+x").arg(script))?;
        let before = self.pids()?;
        self.launch(Some(script))?;
        let started = Instant::now();
        while !done.exists() && started.elapsed() < limit {
            std::thread::sleep(Duration::from_millis(200));
        }
        self.stop_new(&before)?;
        if !done.exists() {
            return Err(format!("{} did not finish within {} s", self.name, limit.as_secs()));
        }
        Ok(before)
    }
}

impl Terminal {
    /// Starts Tapa `runs` times with its start traced (`TERM_TRACE_START`) until its first frame, and returns for
    /// each stage the milliseconds after the launch of every run, in the order the stages came.
    pub(crate) fn trace_start(&self, runs: usize) -> Result<Vec<(String, Vec<f64>)>, String> {
        if self.bundle.is_none() {
            return Err(format!("{} has no start trace", self.name));
        }
        let mut stages: Vec<(String, Vec<f64>)> = Vec::new();
        for _ in 0..runs {
            let before = self.pids()?;
            let launched = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| e.to_string())?
                .as_nanos();
            let mut child = Command::new(&self.program)
                .envs(crate::perf::tapa_env()?)
                .env("TERM_TRACE_START", launched.to_string())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| e.to_string())?;
            let stderr = child.stderr.take().ok_or("no standard error")?;
            let (sender, receiver) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                for line in std::io::BufReader::new(stderr).lines().map_while(Result::ok) {
                    let done = line.starts_with("startup first frame");
                    if sender.send(line).is_err() || done {
                        break;
                    }
                }
            });
            let deadline = Instant::now() + Duration::from_secs(10);
            while let Some(left) = deadline.checked_duration_since(Instant::now()) {
                let Ok(line) = receiver.recv_timeout(left) else { break };
                let Some(rest) = line.strip_prefix("startup ") else {
                    continue;
                };
                let Some((stage, ms)) = rest.rsplit_once(' ') else {
                    continue;
                };
                let ms: f64 = ms.parse().map_err(|_| format!("unreadable trace {line}"))?;
                match stages.iter_mut().find(|(known, _)| known == stage) {
                    Some((_, samples)) => samples.push(ms),
                    None => stages.push((stage.to_string(), vec![ms])),
                }
                if stage == "first frame" {
                    break;
                }
            }
            self.stop_new(&before)?;
            let _ = child.wait();
        }
        Ok(stages)
    }
}

fn alacritty() -> Result<Terminal, String> {
    let program = home().join(".cache/tapa-tools/bin/alacritty");
    if !program.exists() {
        return Err(format!(
            "Alacritty is missing: cargo install alacritty --locked --root {}",
            home().join(".cache/tapa-tools").display()
        ));
    }
    let version = output(Command::new(&program).arg("--version"))?;
    let options = [
        format!("window.dimensions.columns={COLUMNS}"),
        format!("window.dimensions.lines={ROWS}"),
        format!("font.normal.family=\"{FONT}\""),
        format!("font.size={FONT_SIZE}"),
        format!("scrolling.history={HISTORY_LINES}"),
    ];
    Ok(Terminal {
        name: format!("Alacritty {}", version.split_whitespace().nth(1).unwrap_or("?")),
        bundle: None,
        program,
        options: options.into_iter().flat_map(|option| ["-o".into(), option]).collect(),
    })
}

fn output(command: &mut Command) -> Result<String, String> {
    let out = command.output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("{command:?} failed"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// A JavaScript for Automation that says `ready`, then returns `shown` once a process of `program` that is not in
/// `before` has a window on screen, polling every 2 ms for at most 10 s. It asks CoreGraphics, which needs no
/// accessibility permission, unlike System Events.
fn first_window(program: &Path, before: &[u32]) -> String {
    let program = serde_json::to_string(&program.to_string_lossy()).unwrap_or_default();
    format!(
        "ObjC.import(\"CoreGraphics\");
ObjC.import(\"AppKit\");
const before = {before:?};
const paths = {{}};
function ours(pid) {{
  if (before.includes(pid)) return false;
  if (!(pid in paths)) {{
    const app = $.NSRunningApplication.runningApplicationWithProcessIdentifier(pid);
    paths[pid] = app.isNil() || app.executableURL.isNil() ? \"\" : app.executableURL.path.js;
  }}
  return paths[pid] === {program};
}}
console.log(\"ready\");
const until = Date.now() + 10000;
let result = \"none\";
while (Date.now() < until) {{
  const all = ObjC.deepUnwrap(ObjC.castRefToObject(
    $.CGWindowListCopyWindowInfo($.kCGWindowListOptionOnScreenOnly, $.kCGNullWindowID))) || [];
  if (all.some(w => w.kCGWindowLayer == 0 && ours(w.kCGWindowOwnerPID))) {{ result = \"shown\"; break; }}
  delay(0.002);
}}
result"
    )
}
