//! `cargo xtask deploy --background`: the deploy in a session of its own, so it outlives the terminal or agent that
//! started it, with the time since its start before each line of target/deploy.log and a notification at its end.

use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use term_product::NAME;

use crate::*;

/// The flag of the process that runs the deploy and keeps its log.
pub(crate) const WORKER: &str = "--background-worker";

/// How long the deploy may print nothing before a notification says so.
const SILENCE: Duration = Duration::from_secs(20 * 60);

fn log_file() -> PathBuf {
    target_dir().join("deploy.log")
}

/// Starts the deploy with `options`, its other flags, and returns at once.
pub(crate) fn start(options: &[&str]) -> Result<(), Error> {
    drop(locked()?);
    let log = log_file();
    files::write(&log, "")?;
    let program = current_program()?;
    // macOS has no setsid program, and its perl reaches the call; exec keeps the process id.
    let mut worker = Command::new("/usr/bin/perl");
    worker
        .args(["-MPOSIX=setsid", "-e", "setsid() >= 0 or die; exec @ARGV or die"])
        .arg(program)
        .args(["deploy", WORKER])
        .args(options)
        .current_dir(root())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let worker = worker.spawn().map_err(|source| crate::shell::spawn(&worker, source))?;
    println!(
        "deploying in process {}; follow it with `tail -f {}`, whose last line starts with \"deploy: \"",
        worker.id(),
        log.display()
    );
    Ok(())
}

/// The lock a running deploy holds.
fn locked() -> Result<File, Error> {
    let path = target_dir().join("deploy.lock");
    let file = create(&path)?;
    file.try_lock()
        .map_err(|_| format!("a deploy is already running; {} shows it", log_file().display()))?;
    Ok(file)
}

fn create(path: &Path) -> Result<File, Error> {
    File::create(path).map_err(|source| io_at(path, source))
}

fn io_at(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        path: path.to_path_buf(),
        source,
    }
}

fn current_program() -> Result<PathBuf, Error> {
    std::env::current_exe().map_err(|source| io_at(Path::new("xtask"), source))
}

/// Runs the deploy and keeps its log, in the process `start` left behind.
pub(crate) fn work(options: &[&str]) -> Result<(), Error> {
    let lock = locked()?;
    let path = log_file();
    let mut log = create(&path)?;
    let mut deploy = Command::new("caffeinate");
    deploy
        .arg("-i")
        .arg(current_program()?)
        .arg("deploy")
        .args(options)
        .stdin(Stdio::null());
    let result = logged(&mut deploy, &mut log, SILENCE, &mut |text| notify(text));
    let last = match &result {
        Ok(took) => format!("deploy: done after {}", clock(*took)),
        Err(error) => format!("deploy: failed: {error}"),
    };
    writeln!(log, "{last}").map_err(|source| io_at(&path, source))?;
    notify(&last);
    drop(lock);
    result.map(drop)
}

/// Runs `command` with everything it prints in `log`, each line after the time since the start, and calls `silent`
/// once for each stretch of `patience` without a line.
fn logged(
    command: &mut Command,
    log: &mut impl Write,
    patience: Duration,
    silent: &mut dyn FnMut(&str),
) -> Result<Duration, Error> {
    let started = Instant::now();
    let (reader, writer) = std::io::pipe().map_err(piping)?;
    command.stdout(writer.try_clone().map_err(piping)?).stderr(writer);
    let mut child = command.spawn().map_err(|source| crate::shell::spawn(command, source))?;
    // The command keeps the pipe's writing ends, whose last copy has to close for the reader to end.
    command.stdout(Stdio::null()).stderr(Stdio::null());
    let (send, lines) = mpsc::channel();
    let reading = std::thread::spawn(move || {
        for line in BufReader::new(reader).split(b'\n').map_while(Result::ok) {
            if send.send(String::from_utf8_lossy(&line).into_owned()).is_err() {
                break;
            }
        }
    });
    let mut told = false;
    loop {
        match lines.recv_timeout(patience) {
            Ok(line) => {
                told = false;
                writeln!(log, "{} {line}", clock(started.elapsed())).map_err(piping)?;
            }
            Err(RecvTimeoutError::Timeout) if !told => {
                told = true;
                silent(&format!("deploy: no output for {} minutes", patience.as_secs() / 60));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    reading.join().map_err(|_| "reading the deploy's output panicked")?;
    let status = child.wait().map_err(piping)?;
    if status.success() {
        Ok(started.elapsed())
    } else {
        Err(format!("{status} after {}", clock(started.elapsed())).into())
    }
}

fn piping(source: std::io::Error) -> Error {
    Error::parse("keeping the deploy's log", source)
}

fn clock(time: Duration) -> String {
    format!("{:02}:{:02}", time.as_secs() / 60, time.as_secs() % 60)
}

/// Shows `text` as a notification where terminal-notifier is installed; the log says the same either way.
fn notify(text: &str) {
    let _ = Command::new("terminal-notifier")
        .args(["-title", NAME, "-message", text])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_gets_its_time_and_a_failure_its_status() {
        let mut log = Vec::new();
        let mut command = Command::new("sh");
        command.args(["-c", "echo one; echo two >&2; exit 3"]);
        let failed = logged(&mut command, &mut log, SILENCE, &mut |_| {}).unwrap_err();
        assert_eq!(failed.to_string(), "exit status: 3 after 00:00");
        assert_eq!(String::from_utf8(log).unwrap(), "00:00 one\n00:00 two\n");
    }

    #[test]
    fn silence_is_told_once() {
        let mut told = Vec::new();
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 0.5"]);
        let patience = Duration::from_millis(50);
        logged(&mut command, &mut Vec::new(), patience, &mut |text| {
            told.push(text.to_string())
        })
        .unwrap();
        assert_eq!(told, ["deploy: no output for 0 minutes"]);
    }

    #[test]
    fn the_clock_counts_minutes_past_the_hour() {
        assert_eq!(clock(Duration::from_secs(3723)), "62:03");
    }
}
