//! The self-test's steps for modal alerts and save panels, which no other step can answer, and for actions sent along
//! the responder chain.

use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSApplication, NSButton, NSModalResponseCancel, NSModalResponseOK, NSSavePanel, NSTextField, NSView, NSWindow,
};

const TIME: Duration = Duration::from_millis(3500);

const SHOWN: Duration = Duration::from_millis(1500);

pub(super) fn attended(on: &str) {
    match on {
        "on" => ide_ui_common::unattended::unset(),
        "off" => ide_ui_common::unattended::set(),
        other => return crate::selftest::fail(format!("attended:{other} is not on or off")),
    }
    say!("attended {on}");
}

pub(super) fn save_as_name(path: &str) {
    ide_ui_editor::probe::offer_next(path.into());
}

pub(super) fn run(rest: &str, done: super::registry::Done) {
    let Some((answer, inner)) = rest.split_once('=') else {
        crate::selftest::fail(format!("modal needs <answer>=<step>, not {rest}"));
        return done();
    };
    let (answer, inner) = (answer.to_string(), inner.to_string());
    let shown = inner.clone();
    ide_core::main_after(SHOWN, move || respond(&shown, &answer));
    ide_core::main_thread::main_on_run_loop(move || {
        if !super::registry::run_now(&inner) {
            crate::selftest::fail(format!("{inner} is no step that modal can run"));
        }
        say!("modal {inner}: step over");
    });
    super::basic::after(TIME, done);
}

/// Actions sent along the responder chain need a key window.
pub(super) fn activate(_: &str) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    #[expect(
        deprecated,
        reason = "the self-test must take the keyboard even while another app is in front"
    )]
    NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
    let window = crate::state::app().front().and_then(|window| window.front_ns_window());
    if let Some(window) = &window {
        window.makeKeyAndOrderFront(None);
    }
    say!("activate: key {}", window.is_some_and(|window| window.isKeyWindow()));
}

/// A menu item sends it only while the window is key, which it is not while another app is in front.
pub(super) fn send(selector: &str) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let window = crate::state::app().front().and_then(|window| window.front_ns_window());
    let Some(responder) = window.and_then(|window| window.firstResponder()) else {
        return crate::selftest::fail(format!("send {selector}: no first responder"));
    };
    let Ok(name) = std::ffi::CString::new(selector) else {
        return crate::selftest::fail(format!("{selector:?} is no selector"));
    };
    let target: &objc2::runtime::AnyObject = &responder;
    // SAFETY: The self-test sends only actions, which take the sender, here none.
    let sent = unsafe {
        NSApplication::sharedApplication(mtm).sendAction_to_from(
            objc2::runtime::Sel::register(&name),
            Some(target),
            None,
        )
    };
    say!("send {selector}: {sent}");
}

fn respond(step: &str, answer: &str) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(mtm);
    let Some(window) = app.modalWindow() else {
        return crate::selftest::fail(format!("modal {step}: nothing asks"));
    };
    if let Some(panel) = window.downcast_ref::<NSSavePanel>() {
        return save_panel(step, panel, answer);
    }
    let mut texts = Vec::new();
    if let Some(view) = window.contentView() {
        collect(&view, &mut texts);
    }
    say!("modal {step}: asks {texts:?}");
    let dir = std::env::var_os("TAPA_SELFTEST_DIR").map_or_else(|| "target/selftest".into(), std::path::PathBuf::from);
    super::menus::picture(&window, &dir.join("modal.png"));
    match button(&window, answer) {
        Some(button) => {
            say!("modal {step}: answers {answer}");
            // SAFETY: A click without a sender, on the main thread, sends the button's action as a real click does.
            unsafe { button.performClick(None) };
        }
        None => {
            crate::selftest::fail(format!("modal {step}: no button {answer}, cancelled"));
            app.abortModal();
        }
    }
}

fn save_panel(step: &str, panel: &NSSavePanel, answer: &str) {
    let folder = panel
        .directoryURL()
        .and_then(|url| url.path())
        .map(|path| path.to_string());
    say!(
        "modal {step}: save panel offers {:?} in {folder:?}, answers {answer}",
        panel.nameFieldStringValue().to_string()
    );
    // The panel's window is another process's, whose buttons `ok:` and `cancel:` do not reach.
    let code = if answer == "ok" {
        NSModalResponseOK
    } else {
        NSModalResponseCancel
    };
    NSApplication::sharedApplication(objc2::MainThreadOnly::mtm(panel)).stopModalWithCode(code);
}

fn button(window: &NSWindow, title: &str) -> Option<objc2::rc::Retained<NSButton>> {
    fn find(view: &NSView, title: &str) -> Option<objc2::rc::Retained<NSButton>> {
        if let Some(button) = view.downcast_ref::<NSButton>()
            && button.title().to_string() == title
        {
            return Some(objc2::Message::retain(button));
        }
        view.subviews().iter().find_map(|child| find(&child, title))
    }
    find(&*window.contentView()?, title)
}

fn collect(view: &NSView, out: &mut Vec<String>) {
    if let Some(button) = view.downcast_ref::<NSButton>() {
        out.push(button.title().to_string());
    } else if let Some(field) = view.downcast_ref::<NSTextField>() {
        out.push(field.stringValue().to_string());
    }
    for child in view.subviews().iter() {
        collect(&child, out);
    }
}
