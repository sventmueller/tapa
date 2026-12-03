//! The self-test's measure of switching (O25): `switchtime:<tab|workspace>.<count>` shows the next tab or
//! workspace of the window in front `count` times, 150 ms apart, and prints how long each switch held the main thread
//! until the window in front had drawn, and how late the main queue's next turn came after it; `selecttab:<index>`
//! brings the tab at that index of the workspace in front forward as its sidebar row does, which a self-test running
//! behind another app cannot do through the tab bar. After the switches it prints what the render thread made meanwhile
//! (pictures drawn into atlases, atlases, pipelines) and the GPU memory before and after. `keytime:<count>` times only
//! the app's part of a tab taking the keyboard, `count` times through the front group's tabs. `footprint:<name>` prints
//! the app's physical footprint, what Activity Monitor shows as its memory.

use std::time::{Duration, Instant};

use term_config::Action;

use crate::state::app;

/// How long the steps wait between two switches.
const APART: Duration = Duration::from_millis(150);

/// Whether `step` is one of this module's.
pub(super) fn handles(step: &str) -> bool {
    ["switchtime:", "selecttab:", "keytime:", "footprint:"]
        .iter()
        .any(|prefix| step.starts_with(prefix))
}

/// Runs the selection or the full series of switches before starting the next step.
pub(super) fn run(step: &str, done: impl FnOnce() + Send + 'static) {
    if let Some(index) = step.strip_prefix("selecttab:") {
        select_tab(index.parse().unwrap_or(0));
        return done();
    }
    if let Some(name) = step.strip_prefix("footprint:") {
        let bytes = ide_core::system::physical_footprint(std::process::id()).unwrap_or_default();
        println!("footprint {name}: {:.1} MiB", bytes as f64 / (1024.0 * 1024.0));
        return done();
    }
    if let Some(count) = step.strip_prefix("keytime:") {
        return key(count.parse().unwrap_or(8), 0, Vec::new(), done);
    }
    let Some(spec) = step.strip_prefix("switchtime:") else {
        return done();
    };
    let (what, count) = spec.split_once('.').unwrap_or((spec, "8"));
    let count = count.parse().unwrap_or(8);
    let action = match what {
        "tab" => Action::NextTab,
        "workspace" => Action::NextWorkspace,
        other => {
            crate::selftest::fail(format!("switchtime:{other} is not tab or workspace"));
            return done();
        }
    };
    let before = ide_ui_terminal_render::thread::counters();
    switch(action, what.to_string(), count, Vec::new(), move || {
        report_renderer(before);
        done();
    });
}

/// One switch, then the next after `APART`; prints the samples, each the held and the late milliseconds, at the end.
fn switch(action: Action, what: String, left: u32, mut samples: Vec<(f64, f64)>, done: impl FnOnce() + Send + 'static) {
    if left == 0 {
        report(&what, &samples);
        return done();
    }
    let start = Instant::now();
    crate::menu::perform(action);
    if let Some(window) = app().front().and_then(|window| window.front_ns_window()) {
        window.displayIfNeeded();
    }
    let held = start.elapsed();
    let asked = Instant::now();
    ide_core::main_after(Duration::ZERO, move || {
        samples.push((ms(held), ms(asked.elapsed())));
        ide_core::main_after(APART, move || switch(action, what, left - 1, samples, done));
    });
}

/// Has the next tab of the front group take the keyboard as its window does, `left` more times, timing only the app's
/// part, which runs where AppKit cannot make a window key, as for an app behind another.
fn key(left: u32, at: usize, mut samples: Vec<(f64, f64)>, done: impl FnOnce() + Send + 'static) {
    let Some(window) = app().front() else { return done() };
    let tabs = window.probe().front_group_tabs();
    if left == 0 || tabs.is_empty() {
        report("key", &samples);
        return done();
    }
    let tab = tabs[(at + 1) % tabs.len()];
    let start = Instant::now();
    window.probe().take_key(tab);
    let held = start.elapsed();
    let asked = Instant::now();
    ide_core::main_after(Duration::ZERO, move || {
        samples.push((ms(held), ms(asked.elapsed())));
        ide_core::main_after(APART, move || key(left - 1, at + 1, samples, done));
    });
}

fn select_tab(index: usize) {
    let Some(window) = app().front() else { return };
    let tab = window
        .selected_workspace()
        .and_then(|workspace| workspace.tabs().get(index).map(|tab| tab.id));
    match tab {
        Some(tab) => window.select(tab),
        None => println!("selecttab {index}: no such tab"),
    }
}

fn ms(span: Duration) -> f64 {
    span.as_secs_f64() * 1000.0
}

fn report(what: &str, samples: &[(f64, f64)]) {
    let mut held: Vec<f64> = samples.iter().map(|sample| sample.0).collect();
    held.sort_by(f64::total_cmp);
    let late = samples.iter().map(|sample| sample.1).fold(0.0, f64::max);
    let median = held.get(held.len() / 2).copied().unwrap_or_default();
    let worst = held.last().copied().unwrap_or_default();
    println!(
        "switchtime {what}: {} switches, held median {median:.1} ms, worst {worst:.1} ms, next turn late at most {late:.1} ms; each {:?}",
        samples.len(),
        samples
            .iter()
            .map(|(held, late)| format!("{held:.1}+{late:.1}"))
            .collect::<Vec<_>>()
    );
}

fn report_renderer(before: ide_ui_terminal_render::thread::Counters) {
    let now = ide_ui_terminal_render::thread::counters();
    let mb = |bytes: usize| bytes as f64 / 1_048_576.0;
    println!(
        "switchtime renderer: {} pictures drawn, {} atlases made ({} alive), {} pipelines compiled; GPU {:.1} MB before, {:.1} MB after",
        now.rasterized - before.rasterized,
        now.atlases.0 - before.atlases.0,
        now.atlases.1,
        now.pipelines - before.pipelines,
        mb(before.gpu_bytes),
        mb(now.gpu_bytes),
    );
}
