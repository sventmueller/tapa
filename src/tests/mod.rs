//! The runner of the AppKit tests: each runs on the main thread in turn, every window kept off the screen.

mod accounts;
mod companion;
mod editor;
mod host_parts;
mod menus;
pub(crate) mod offscreen;
mod overlays;
mod pull_downs;
mod restore;
mod settings;
pub(crate) mod support;
mod tabs;
mod window;
mod workspaces;

use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::time::Instant;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_core_foundation::{CFRunLoop, CFRunLoopRunResult, kCFRunLoopDefaultMode};

pub(crate) struct Test {
    pub(crate) name: &'static str,
    pub(crate) run: fn(MainThreadMarker),
}

macro_rules! test {
    ($run:path) => {
        $crate::tests::Test {
            name: stringify!($run),
            run: $run,
        }
    };
}
pub(crate) use test;

fn all() -> Vec<Test> {
    [
        window::tests(),
        tabs::tests(),
        workspaces::tests(),
        menus::tests(),
        settings::tests(),
        restore::tests(),
        overlays::tests(),
        pull_downs::tests(),
        editor::tests(),
        companion::tests(),
        accounts::tests(),
        host_parts::tests(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Runs the tests on the main thread and gives the exit status: 101 when one failed, as libtest has it.
pub fn run() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let filter = args
        .iter()
        .find(|arg| !arg.starts_with('-'))
        .cloned()
        .unwrap_or_default();
    let tests: Vec<Test> = all().into_iter().filter(|test| test.name.contains(&filter)).collect();
    if args.iter().any(|arg| arg == "--list") {
        for test in &tests {
            println!("{}: test", test.name);
        }
        return 0;
    }
    let mtm = MainThreadMarker::new().expect("a test without libtest's harness runs on the main thread");
    let home = start(mtm);
    println!("\nrunning {} tests", tests.len());
    let started = Instant::now();
    let mut failed = Vec::new();
    for test in &tests {
        let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
            (test.run)(mtm);
            settle();
            support::clean();
        }));
        println!(
            "test {} ... {}",
            test.name,
            if outcome.is_ok() { "ok" } else { "FAILED" }
        );
        if outcome.is_err() {
            failed.push(test.name);
        }
    }
    if let Err(problem) = offscreen::check(mtm) {
        println!("test offscreen ... FAILED: {problem}");
        failed.push("offscreen");
    }
    let _ = std::fs::remove_dir_all(&home);
    forget_defaults();
    if !failed.is_empty() {
        println!("\nfailures:");
        for name in &failed {
            println!("    {name}");
        }
    }
    println!(
        "\ntest result: {}. {} passed; {} failed; finished in {:.2}s\n",
        if failed.is_empty() { "ok" } else { "FAILED" },
        tests.len() + 1 - failed.len(),
        failed.len(),
        started.elapsed().as_secs_f64()
    );
    if failed.is_empty() { 0 } else { 101 }
}

fn start(mtm: MainThreadMarker) -> PathBuf {
    let home = std::env::temp_dir().join(format!("appkit-tests-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("a home for the tests");
    let home = home.canonicalize().unwrap_or(home);
    ide_core::set_home(home.clone());
    ide_core::set_identity(ide_core::Identity {
        name: "AppKit Tests".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        bundle_id: "local.appkit-tests".into(),
        project_dir: ".appkit-tests".into(),
        previous_project_dirs: Vec::new(),
        command: "appkit-tests".into(),
        url_scheme: "appkit-tests".into(),
    });
    ide_ui_common::unattended::set();
    std::fs::create_dir_all(ide_core::data_dir()).expect("a data folder for the tests");
    // The quick terminal's chord is a global hotkey, which would take the key from the owner's own apps.
    std::fs::write(term_config::default_path(), "[keys]\n\"ctrl+alt+cmd+space\" = \"\"\n")
        .expect("the tests' settings file");
    splat_i18n::install("");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    offscreen::install();
    ide_ui_terminal::install(&crate::host::AppHost);
    crate::state::start(mtm);
    crate::remote::start();
    crate::agent::install();
    crate::restore::install();
    crate::companion::install();
    crate::browser::install();
    crate::editor_tab::install();
    crate::files::install();
    crate::panels::install();
    crate::preview_tab::start(mtm);
    crate::dictation::install();
    crate::settings::install();
    crate::menu::install(&app, &crate::app::AppDelegate::new(mtm), mtm);
    home
}

fn forget_defaults() {
    let name = objc2_foundation::NSProcessInfo::processInfo().processName();
    objc2_foundation::NSUserDefaults::standardUserDefaults().removePersistentDomainForName(&name);
}

pub(crate) fn settle() {
    // SAFETY: CoreFoundation sets its exported mode names when it loads and never changes them.
    let mode = unsafe { kCFRunLoopDefaultMode };
    for _ in 0..50 {
        if CFRunLoop::run_in_mode(mode, 0.0, true) != CFRunLoopRunResult::HandledSource {
            return;
        }
    }
}
