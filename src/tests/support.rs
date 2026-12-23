//! What the AppKit tests share.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ide_ui_common::workspace_host::WindowId;
use objc2_core_foundation::{CFRunLoop, kCFRunLoopDefaultMode};

use crate::state::app;
use crate::window::Window;

use super::settle;

const PATIENCE: Duration = Duration::from_secs(20);

pub(crate) fn window() -> Rc<Window> {
    let window = Window::open(None, None);
    settle();
    let front = app().front().map(|front| front.id());
    let all: Vec<(WindowId, bool)> = app().windows().iter().map(|w| (w.id(), w.is_asleep())).collect();
    assert_eq!(front, Some(window.id()), "the new window is in front: {all:?}");
    window
}

/// Fails the test with `what` after a while.
pub(crate) fn until(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    // SAFETY: CoreFoundation sets its exported mode names when it loads and never changes them.
    let mode = unsafe { kCFRunLoopDefaultMode };
    while !done() {
        assert!(Instant::now() < deadline, "waited in vain for {what}");
        CFRunLoop::run_in_mode(mode, 0.02, true);
    }
}

pub(crate) fn folder(name: &str) -> PathBuf {
    let folder = ide_core::home().join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder in the tests' home");
    folder.canonicalize().unwrap_or(folder)
}

pub(crate) fn clean() {
    for window in app().windows() {
        if window.is_quick() {
            window.close_window();
            continue;
        }
        for workspace in window.workspaces() {
            if !workspace.scratch {
                window.close_workspace(workspace.id);
            }
        }
        for workspace in window.workspaces() {
            for tab in workspace.tabs() {
                window.close_tab(tab.id);
            }
        }
    }
    settle();
    let awake: Vec<WindowId> = app()
        .windows()
        .iter()
        .filter(|window| !window.is_asleep())
        .map(|window| window.id())
        .collect();
    assert!(awake.is_empty(), "windows still open after the test: {awake:?}");
}

pub(crate) fn config_text() -> String {
    std::fs::read_to_string(&app().config_path).unwrap_or_default()
}
