//! The self-test's measure of switching (O25).

use std::time::{Duration, Instant};

use term_config::Action;

use super::basic::number;
use super::registry::Done;
use crate::state::app;

const APART: Duration = Duration::from_millis(150);

pub(super) fn select_tab_step(index: &str) {
    if let Some(index) = number("selecttab", index) {
        select_tab(index);
    }
}

pub(super) fn footprint(name: &str) {
    let bytes = ide_core::system::physical_footprint(std::process::id()).unwrap_or_default();
    say!("footprint {name}: {:.1} MiB", bytes as f64 / (1024.0 * 1024.0));
}

pub(super) fn key_time(count: &str, done: Done) {
    match number("keytime", count) {
        Some(count) => key(count, 0, Vec::new(), done),
        None => done(),
    }
}

pub(super) fn switch_time(spec: &str, done: Done) {
    let (what, count) = spec.split_once('.').unwrap_or((spec, "8"));
    let Some(count) = number("switchtime", count) else {
        return done();
    };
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

/// Each sample is the held and the late milliseconds.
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

/// Times only the app's part, which runs where AppKit cannot make a window key, as for an app behind another.
fn key(left: u32, at: usize, mut samples: Vec<(f64, f64)>, done: impl FnOnce() + Send + 'static) {
    let Some(window) = super::basic::front("keytime") else {
        return done();
    };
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
    let Some(window) = super::basic::front("selecttab") else {
        return;
    };
    let tab = window
        .selected_workspace()
        .and_then(|workspace| workspace.tabs().get(index).map(|tab| tab.id));
    match tab {
        Some(tab) => window.select(tab),
        None => crate::selftest::fail(format!("selecttab {index}: no such tab")),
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
    say!(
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
    say!(
        "switchtime renderer: {} pictures drawn, {} atlases made ({} alive), {} pipelines compiled; GPU {:.1} MB before, {:.1} MB after",
        now.rasterized - before.rasterized,
        now.atlases.0 - before.atlases.0,
        now.atlases.1,
        now.pipelines - before.pipelines,
        mb(before.gpu_bytes),
        mb(now.gpu_bytes),
    );
}
