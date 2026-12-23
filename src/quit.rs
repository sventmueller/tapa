//! Asking before ending programs (F213), and quitting: every shell gets its hang-up and the time to end.

use std::time::Duration;

use ide_ui_common::util::ns;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSAlertStyle};
use splat_i18n::{t, tf};

use crate::state::try_app;

/// How long each shell gets at each step of ending: hang-up, SIGTERM, SIGKILL.
const GRACE: Duration = Duration::from_millis(500);

fn alert(mtm: MainThreadMarker, message: &str, detail: &str, confirm: &str) -> Retained<NSAlert> {
    let alert = NSAlert::new(mtm);
    alert.setAlertStyle(NSAlertStyle::Warning);
    alert.setMessageText(&ns(message));
    alert.setInformativeText(&ns(detail));
    alert.addButtonWithTitle(&ns(confirm)).setHasDestructiveAction(true);
    alert
        .addButtonWithTitle(&ns(t("Abbrechen")))
        .setKeyEquivalent(&ns("\u{1b}"));
    alert
}

pub(crate) fn confirm(mtm: MainThreadMarker, message: &str, detail: &str, confirm: &str) -> bool {
    alert(mtm, message, detail, confirm).runModal() == NSAlertFirstButtonReturn
}

/// The alert offers not to ask again, which turns off the setting that asks (F213).
pub(crate) fn ask(mtm: MainThreadMarker, message: &str, detail: &str, confirm: &str) -> bool {
    let alert = alert(mtm, message, detail, confirm);
    alert.setShowsSuppressionButton(true);
    if let Some(suppression) = alert.suppressionButton() {
        suppression.setTitle(&ns(t("Nicht mehr fragen")));
    }
    let agreed = alert.runModal() == NSAlertFirstButtonReturn;
    let suppressed = alert
        .suppressionButton()
        .is_some_and(|button| button.state() == objc2_app_kit::NSControlStateValueOn);
    if agreed && suppressed {
        let written = crate::settings::apply(|doc| {
            doc.set(term_config::key::WINDOW_CONFIRM_CLOSE, false);
            Ok(true)
        });
        if let Err(error) = written {
            ide_core::diag::report("confirm_close", error);
        }
    }
    agreed
}

pub(crate) fn may_quit(mtm: MainThreadMarker) -> bool {
    let Some(app) = try_app() else { return true };
    let busy: Vec<String> = app.windows().iter().flat_map(|window| window.busy()).collect();
    if busy.is_empty() || !app.config().window.confirm_close {
        return true;
    }
    if ide_ui_common::unattended::is() {
        #[cfg(feature = "selftest")]
        crate::selftest::menus::asked(&busy);
        return true;
    }
    ask(
        mtm,
        &tf("{} beenden?", &[term_product::NAME]),
        &tf(
            "Diese Programme laufen noch und werden beendet: {}",
            &[&busy.join(", ")],
        ),
        t("Beenden"),
    )
}

/// While saves the user asked for run, the answer comes once they are over.
pub(crate) fn should_terminate(mtm: MainThreadMarker) -> objc2_app_kit::NSApplicationTerminateReply {
    use objc2_app_kit::NSApplicationTerminateReply as Reply;
    if !may_quit(mtm) {
        return Reply::TerminateCancel;
    }
    let again: ide_ui_editor::Again = std::rc::Rc::new(move |saved| {
        ide_core::main_soon(move || {
            let Some(mtm) = MainThreadMarker::new() else { return };
            if saved {
                leave();
            }
            objc2_app_kit::NSApplication::sharedApplication(mtm).replyToApplicationShouldTerminate(saved);
        });
    });
    match ide_ui_editor::confirm_quit(mtm, &again) {
        ide_ui_editor::Answer::Yes => {
            leave();
            Reply::TerminateNow
        }
        ide_ui_editor::Answer::No => Reply::TerminateCancel,
        ide_ui_editor::Answer::Later => Reply::TerminateLater,
    }
}

fn leave() {
    crate::restore::save_at_quit();
    LEFT.store(true, std::sync::atomic::Ordering::Relaxed);
    ide_ui_editor::quit().finish(COPIES_LIMIT);
    end_all();
    if let Some(app) = crate::state::try_app()
        && !app.history.borrow().settle(HISTORY_LIMIT)
    {
        ide_core::diag::report("writing the command history", "not done when the app quit");
    }
    settle_settings(SETTINGS_LIMIT);
}

/// The shared crates' settings and state reach the disk on a lane after the change returned.
fn settle_settings(limit: Duration) {
    let until = std::time::Instant::now() + limit;
    while !ide_core::settings::all_written() {
        if std::time::Instant::now() >= until {
            ide_core::diag::report("writing the settings", "not done when the app quit");
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Set once the app stored its windows to quit, so that tabs closing as their shells end store nothing over them.
static LEFT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn left() -> bool {
    LEFT.load(std::sync::atomic::Ordering::Relaxed)
}

const COPIES_LIMIT: Duration = Duration::from_secs(2);

const HISTORY_LIMIT: Duration = Duration::from_secs(1);

const SETTINGS_LIMIT: Duration = Duration::from_secs(1);

pub(crate) fn end_all() {
    crate::agent::quit();
    ide_process::Supervisor::global().shutdown(GRACE);
}
