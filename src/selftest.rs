//! The self-test (F208); the steps are the table of [`registry`].
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "the self-test runs only in its own build, on the main thread, and a failed step ends it"
)]

/// Also keeps the line for `expectout:`.
macro_rules! say {
    ($($arg:tt)*) => {
        crate::selftest::say(format!($($arg)*))
    };
}

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;

use crate::state::app;

mod accessibility;
mod agent;
mod agent_install;
mod agent_perf;
mod basic;
mod browser;
mod checks;
mod dictation;
mod editor_git;
mod files;
mod looks;
mod memory_rounds;
pub(crate) mod menus;
mod modal;
mod mouse;
mod preview;
mod registry;
mod remote;
pub(crate) mod stand_in;
mod steps;
mod switching;
mod wheel;
mod workspace;

use registry::{Done, Run};

/// How long a step's effects get before the runner looks whether the app settled.
const FLOOR: Duration = Duration::from_millis(50);
const POLL: Duration = Duration::from_millis(50);
/// How long the runner waits at most for the app to settle after a step.
const MOST: Duration = Duration::from_secs(2);

static FAILED: AtomicUsize = AtomicUsize::new(0);

static CURRENT: Mutex<String> = Mutex::new(String::new());

/// What the steps printed since the last step that was no check.
static OUTPUT: Mutex<String> = Mutex::new(String::new());

pub(crate) fn fail(message: impl std::fmt::Display) {
    FAILED.fetch_add(1, Ordering::Relaxed);
    let step = CURRENT.lock().map(|step| step.clone()).unwrap_or_default();
    eprintln!("selftest: FAILED at {step}: {message}");
}

pub(crate) fn say(line: String) {
    println!("{line}");
    if let Ok(mut output) = OUTPUT.lock() {
        output.push_str(&line);
        output.push('\n');
    }
}

fn output() -> String {
    OUTPUT.lock().map(|output| output.clone()).unwrap_or_default()
}

fn clear_output() {
    if let Ok(mut output) = OUTPUT.lock() {
        output.clear();
    }
}

pub(crate) fn start() {
    let Ok(steps) = std::env::var("TAPA_SELFTEST") else {
        return;
    };
    ide_ui_common::unattended::set();
    agent::prepare();
    agent_install::prepare();
    ide_ui_git::probe::isolate_git_config();
    let separator = if steps.contains('\n') { '\n' } else { ',' };
    let steps: Vec<String> = steps
        .split(separator)
        .map(|step| step.trim().to_string())
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .collect();
    let started = Instant::now();
    ide_core::main_after(Duration::from_millis(300), move || first(steps, started));
}

fn first(steps: Vec<String>, started: Instant) {
    let ready = app().front().is_some_and(|window| {
        window.focused_view().is_none_or(|view| {
            view.with_session(ide_terminal::Session::visible_text)
                .is_some_and(|lines| lines.iter().any(|line| !line.trim().is_empty()))
        })
    });
    if ready || started.elapsed() > Duration::from_secs(5) {
        return next(steps, 0);
    }
    ide_core::main_after(POLL, move || first(steps, started));
}

fn next(steps: Vec<String>, at: usize) {
    let Some(step) = steps.get(at).cloned() else {
        return finish(steps.len());
    };
    if let Ok(mut current) = CURRENT.lock() {
        *current = format!("step {} `{step}`", at + 1);
    }
    let go_on: Done = Box::new(move || settle(Box::new(move || next(steps, at + 1))));
    let Some((entry, argument)) = registry::find(&step) else {
        clear_output();
        registry::set_probe(None);
        if !registry::perform_action(&step) {
            fail(format!("unknown step {step}"));
        }
        return go_on();
    };
    if !matches!(entry.run, Run::Check(_)) {
        clear_output();
        registry::set_probe(None);
    }
    match entry.run {
        Run::Act(run) => {
            run(argument);
            go_on();
        }
        Run::Probe(run) => {
            registry::set_probe(Some((run, argument.to_string())));
            run(argument);
            go_on();
        }
        Run::Then(run) | Run::Check(run) => run(argument, go_on),
    }
}

fn finish(count: usize) {
    let mtm = MainThreadMarker::new().expect("the self-test runs on the main thread");
    crate::quit::end_all();
    let failed = FAILED.load(Ordering::Relaxed);
    if failed > 0 {
        eprintln!("selftest: {failed} failures in {count} steps");
        std::process::exit(1);
    }
    NSApplication::sharedApplication(mtm).terminate(None);
}

fn settle(then: Done) {
    let started = Instant::now();
    let asked = Instant::now();
    ide_core::main_after(FLOOR, move || settle_poll(look(), asked, started, then));
}

fn settle_poll(before: u64, asked: Instant, started: Instant, then: Done) {
    let late = asked.elapsed() > FLOOR.max(POLL) * 3;
    let now = look();
    if (now == before && !late) || started.elapsed() > MOST {
        return then();
    }
    let asked = Instant::now();
    ide_core::main_after(POLL, move || settle_poll(now, asked, started, then));
}

fn look() -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    let Some(mtm) = MainThreadMarker::new() else {
        return 0;
    };
    let shared = NSApplication::sharedApplication(mtm);
    for window in shared.windows().iter() {
        (
            window.windowNumber(),
            window.isVisible(),
            window.attachedSheet().is_some(),
        )
            .hash(&mut hasher);
    }
    shared.keyWindow().map(|window| window.windowNumber()).hash(&mut hasher);
    shared
        .modalWindow()
        .map(|window| window.windowNumber())
        .hash(&mut hasher);
    if let Some(window) = app().front() {
        window.id().hash(&mut hasher);
        window.selected_tab_id().hash(&mut hasher);
        if let Some(view) = window.focused_view() {
            view.with_session(ide_terminal::Session::visible_text).hash(&mut hasher);
        }
    }
    hasher.finish()
}
