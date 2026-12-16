//! The tests of the app's AppKit code: a second root over the app's modules whose `main` runs them on the process's
//! main thread, which libtest keeps for itself, so that they may build windows, views and menus.

#![allow(dead_code, reason = "the tests reach only part of the app that `main.rs` starts")]
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "the AppKit tests run without libtest's harness, whose failures are panics"
)]
#![allow(
    unused_imports,
    reason = "the unit tests' modules import what only their `#[test]` functions use, which a root without libtest drops"
)]

mod about;
mod agent;
mod app;
mod browser;
mod companion;
mod defer;
mod diag;
mod dictation;
mod editor_tab;
mod encodings;
mod feedback;
mod files;
mod git_passwords;
mod host;
mod hosted;
mod memory;
mod menu;
mod migrate;
mod notify;
mod open;
mod palette;
mod panels;
mod panics;
mod port_holder;
mod preview_tab;
mod program_status;
mod programs;
mod quick;
mod quit;
mod recent;
mod remote;
mod restore;
#[cfg(feature = "selftest")]
mod selftest;
mod settings;
mod settings_sync;
mod state;
mod switcher;
mod tab;
mod tests;
mod updates;
mod window;
mod workspace;

fn main() {
    std::process::exit(tests::run());
}
