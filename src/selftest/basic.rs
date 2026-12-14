//! The self-test's steps on the terminal in front, the settings and the clock, and helpers that fail a step instead.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use objc2::rc::Retained;

use super::registry::Done;
use crate::selftest::fail;
use crate::state::app;

/// Fails `step` without one.
pub(super) fn front(step: &str) -> Option<Rc<crate::window::Window>> {
    let window = app().front();
    if window.is_none() {
        fail(format!("no window for {step}"));
    }
    window
}

/// Fails `step` without one.
pub(super) fn view(step: &str) -> Option<Retained<ide_ui_terminal::TerminalView>> {
    let view = app().front().and_then(|window| window.focused_view());
    if view.is_none() {
        fail(format!("no terminal in front for {step}"));
    }
    view
}

/// Fails `step` when `text` is no number.
pub(super) fn number<T: std::str::FromStr>(step: &str, text: &str) -> Option<T> {
    let parsed = text.trim().parse().ok();
    if parsed.is_none() {
        fail(format!("{step} needs a number, not {text:?}"));
    }
    parsed
}

/// `<a><between><b>`; fails `step` otherwise.
pub(super) fn pair<T: std::str::FromStr>(step: &str, text: &str, between: char) -> Option<(T, T)> {
    let parsed = text
        .split_once(between)
        .and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)));
    if parsed.is_none() {
        fail(format!("{step} needs <number>{between}<number>, not {text:?}"));
    }
    parsed
}

pub(super) fn folder() -> PathBuf {
    std::env::var_os("TAPA_SELFTEST_DIR").map_or_else(|| PathBuf::from("target/selftest"), PathBuf::from)
}

pub(super) fn wait(ms: &str, done: Done) {
    let span = number("wait", ms).unwrap_or(0);
    ide_core::main_after(Duration::from_millis(span), done);
}

pub(super) fn after(time: Duration, done: Done) {
    ide_core::main_after(time, done);
}

pub(super) fn type_text(text: &str) {
    let text = text.replace("\\n", "\n");
    if let Some(view) = view("type") {
        view.with_session(|session| session.write(text.into_bytes()));
    }
}

pub(super) fn field(text: &str) {
    if let Some(view) = view("field")
        && !view.submit_command(text)
    {
        fail("the input field is not shown");
    }
}

pub(super) fn field_type(text: &str) {
    if let Some(view) = view("fieldtype") {
        view.type_into_field(text);
        let (text, hint) = view.field_contents();
        say!("field {text:?} hint {hint:?} chips {:?}", view.field_context());
    }
}

pub(super) fn search(text: &str) {
    if let Some(view) = view("search") {
        view.search_for(text);
    }
}

pub(super) fn text(name: &str) {
    report_text(name, false);
}

pub(super) fn lines(name: &str) {
    report_text(name, true);
}

pub(super) fn screen() -> Option<Vec<String>> {
    app()
        .front()
        .and_then(|window| window.focused_view())
        .and_then(|view| view.with_session(ide_terminal::Session::visible_text))
}

fn report_text(name: &str, all: bool) {
    let Some(view) = view("text") else { return };
    let lines = view
        .with_session(ide_terminal::Session::visible_text)
        .unwrap_or_default();
    if all {
        let _ = std::fs::write(folder().join(format!("{name}.txt")), lines.join("\n"));
    }
    let lines: Vec<&String> = lines.iter().filter(|line| all || !line.is_empty()).collect();
    say!(
        "text {name} (field {}): {lines:?}",
        if view.field_shown() { "shown" } else { "away" }
    );
}

pub(super) fn settings(pane: &str) {
    if !crate::settings::show_pane(pane) {
        fail(format!("no settings pane {pane}"));
    }
}

pub(super) fn settings_end(_: &str) {
    crate::settings::scroll_to_end();
}

pub(super) fn settings_size(name: &str) {
    match crate::settings::size_state() {
        Some(state) => say!("settingssize {name}: {state}"),
        None => fail("settingssize needs the settings window open".to_string()),
    }
}

pub(super) fn setting(assignment: &str) {
    let Some((path, value)) = assignment.split_once('=') else {
        return fail(format!("setting needs path=value, not {assignment}"));
    };
    let value = match value.trim().parse::<toml_edit::Value>() {
        Ok(value) => value,
        Err(error) => return fail(format!("{value} is no TOML value: {error}")),
    };
    let path: Vec<&str> = path.trim().split('.').collect();
    let written = crate::settings::apply(|doc| {
        doc.set_unchecked(&path, value);
        Ok(true)
    });
    if let Err(error) = written {
        fail(format!("setting {assignment}: {error}"));
    }
    let warnings: Vec<String> = app()
        .warnings
        .borrow()
        .iter()
        .map(|warning| warning.text().to_owned())
        .collect();
    say!("setting {assignment}: warnings {warnings:?}");
}

/// The plan's section 3 caps the longest block at 50 ms while a gigabyte scrolls by.
pub(super) fn stall(ms: &str, done: Done) {
    let Some(ms) = number("stall", ms) else { return done() };
    let now = Instant::now();
    watch(now + Duration::from_millis(ms), Duration::ZERO, now, done);
}

fn watch(until: Instant, worst: Duration, asked: Instant, done: Done) {
    let late = asked.elapsed().saturating_sub(Duration::from_millis(5));
    let worst = worst.max(late);
    if Instant::now() >= until {
        say!(
            "stall: longest block of the main thread {:.1} ms",
            worst.as_secs_f64() * 1000.0
        );
        return done();
    }
    let asked = Instant::now();
    ide_core::main_after(Duration::from_millis(5), move || watch(until, worst, asked, done));
}

pub(super) fn agent_perf(count: &str, done: Done) {
    match number("agentperf", count) {
        Some(count) => super::agent_perf::run(count, done),
        None => done(),
    }
}

pub(super) fn latency(count: &str, done: Done) {
    let Some(count) = number("latency", count) else {
        return done();
    };
    if view("latency").is_none() {
        return done();
    }
    let before = ide_ui_terminal_render::thread::counters();
    type_timed(count, 0, before, done);
}

/// One character per 30 ms, as the bench of the plan's section 3 types.
fn type_timed(left: usize, typed: usize, before: ide_ui_terminal_render::thread::Counters, done: Done) {
    let Some(view) = view("latency") else { return done() };
    let id = view.id();
    if left == 0 {
        ide_core::main_after(Duration::from_millis(200), move || {
            let Some(view) = ide_ui_terminal::find(id) else {
                fail("the terminal of latency closed");
                return done();
            };
            report_latency(&view, typed, before);
            view.with_session(|session| session.write(b"\x15".to_vec()));
            done();
        });
        return;
    }
    view.mark_key();
    view.with_session(|session| session.write(b"x".to_vec()));
    ide_core::main_after(Duration::from_millis(30), move || {
        type_timed(left - 1, typed + 1, before, done);
    });
}

fn report_latency(
    view: &ide_ui_terminal::TerminalView,
    typed: usize,
    before: ide_ui_terminal_render::thread::Counters,
) {
    let mut samples = view.take_latencies();
    samples.sort_unstable();
    if samples.is_empty() {
        fail("latency: no samples");
    } else {
        let median = samples[samples.len() / 2];
        let p99 = samples[(samples.len() * 99).div_ceil(100).saturating_sub(1)];
        say!(
            "latency: {} samples of {typed}, median {:.2} ms, p99 {:.2} ms",
            samples.len(),
            f64::from(median) / 1000.0,
            f64::from(p99) / 1000.0
        );
    }
    let now = ide_ui_terminal_render::thread::counters();
    say!(
        "latency: {} pictures, {} of them without the line's colours or suggestion",
        now.presented - before.presented,
        now.stale - before.stale
    );
}

/// The runner reads the line `shot <window number> <path>` from standard output and runs `screencapture`.
pub(super) fn shot(name: &str) {
    let terminal = app().front().and_then(|window| window.front_ns_window());
    let window = crate::settings::ns_window()
        .filter(|settings| in_front_of(settings, terminal.as_deref()))
        .or(terminal);
    let Some(window) = window else {
        return fail(format!("no window for {name}"));
    };
    let path = folder().join(format!("{name}.png"));
    say!("shot {} {}", window.windowNumber(), path.display());
}

fn in_front_of(window: &objc2_app_kit::NSWindow, other: Option<&objc2_app_kit::NSWindow>) -> bool {
    let Some(other) = other else { return true };
    let mtm = objc2::MainThreadMarker::new().expect("the self-test runs on the main thread");
    let order = objc2_app_kit::NSApplication::sharedApplication(mtm).orderedWindows();
    let place = |wanted: &objc2_app_kit::NSWindow| order.iter().position(|own| std::ptr::eq(&*own, wanted));
    match (place(window), place(other)) {
        (Some(window), Some(other)) => window < other,
        (found, _) => found.is_some(),
    }
}
