//! ssh's questions while a remote workspace connects (E25): a password from the keychain the first time, else a sheet
//! at the workspace's window; an unknown host key is shown and only taken on the user's word, never silently. The
//! keychain is read and written on its lane, as it may ask the user first; a refusal stays for the session.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ide_ui_common::alert::{Alert, Role};
use ide_ui_common::util::ns;
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{NSButton, NSSecureTextField, NSTextField, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use splat_i18n::{t, tf};
use term_base::LockIgnoringPoison;
use term_remote::askpass::{Kind, Question};
use term_seal::secrets::{Read, SecretError, SecretStore};

use super::{Remote, account, by_token, keep_password, ns_window_of, secrets};

const FIELD_WIDTH: f64 = 300.0;
const FIELD_HEIGHT: f64 = 24.0;
/// How long the kept password may take before the user is asked instead, as while the keychain asks for access.
const KEPT_WAIT: Duration = Duration::from_secs(5);
/// How long keeping a password holds up the main thread before the keychain's lane goes on with it alone.
pub(super) const KEEP_WAIT: Duration = Duration::from_millis(500);

/// A sheet that asks and its field, if it has one.
type Asking = (Retained<objc2_app_kit::NSAlert>, Option<Retained<NSTextField>>);

thread_local! {
    /// The sheet that asks now and its field, for the self-test.
    static ASKING: RefCell<Option<Asking>> = const { RefCell::new(None) };
    /// The accounts whose kept password the keychain refused, which it is not asked for again this session.
    static REFUSED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

/// Answers `question`: the kept password once per opening, else whatever the user says.
pub(super) fn answer(question: Question) {
    let Some(remote) = by_token(&question.token) else {
        question.answer(None);
        return;
    };
    let kind = term_remote::askpass::kind(&question.prompt);
    if kind == Kind::Secret && !remote.tried_password.replace(true) {
        let account = account(&remote.target());
        if !REFUSED.with(|refused| refused.borrow().contains(&account)) {
            let reading = account.clone();
            first_of(
                move || secrets().get(&reading),
                KEPT_WAIT,
                move |read| {
                    term_base::main_soon(move || kept(question, &account, read));
                },
            );
            return;
        }
    }
    ask_user(&remote, kind, question);
}

/// Hands what `read` gives on the keychain's lane to `then`, or `None` once `limit` passed without it, whichever comes
/// first, on the lane's thread or the timer's.
fn first_of(
    read: impl FnOnce() -> Read + Send + 'static,
    limit: Duration,
    then: impl FnOnce(Option<Read>) + Send + 'static,
) {
    let then = Arc::new(Mutex::new(Some(then)));
    let late = Arc::clone(&then);
    let queued = term_seal::on_keychain_lane(move || {
        let read = read();
        if let Some(then) = then.lock_ignoring_poison().take() {
            then(Some(read));
        }
    });
    let delay = if queued { limit } else { Duration::ZERO };
    term_base::timer::after(delay, move || {
        if let Some(then) = late.lock_ignoring_poison().take() {
            then(None);
        }
    });
}

/// Answers `question` with the password the keychain gave for `account`, or has the user answer it.
fn kept(question: Question, account: &str, read: Option<Read>) {
    if let Some(password) = REFUSED.with(|refused| password(read, account, &mut refused.borrow_mut())) {
        question.answer(Some(password));
        return;
    }
    let Some(remote) = by_token(&question.token) else {
        question.answer(None);
        return;
    };
    ask_user(&remote, Kind::Secret, question);
}

/// Keeps `password` for `account` in `store` on the keychain's lane, or forgets the one kept for an empty one, waiting
/// at most `limit`; a refusal, a later one too, is reported. A refusal kept for the account goes, as the user gave one.
pub(super) fn keep(
    store: &'static dyn SecretStore,
    account: String,
    password: &str,
    limit: Duration,
) -> Option<Result<(), SecretError>> {
    REFUSED.with(|refused| refused.borrow_mut().remove(&account));
    let password = password.to_string();
    let write = move || {
        if password.is_empty() {
            store.delete(&account)
        } else {
            store.set(&account, &password)
        }
    };
    let report = |written: &Result<(), SecretError>| {
        if let Err(error) = written {
            term_base::diag::report("keeping an ssh password", format!("{error:?}"));
        }
    };
    let written = term_seal::on_keychain_lane_within(limit, write, move |late| report(&late));
    if let Some(written) = &written {
        report(written);
    }
    written
}

/// The password `read` gave for `account`, a refusal noted in `refused`; `None` leaves the question to the user.
fn password(read: Option<Read>, account: &str, refused: &mut HashSet<String>) -> Option<String> {
    match read {
        Some(Ok(password)) => password,
        Some(Err(error)) => {
            term_base::diag::report(
                "reading an ssh password",
                format!("{error}; not asked again until the app starts anew"),
            );
            refused.insert(account.to_string());
            None
        }
        None => {
            term_base::diag::report(
                "reading an ssh password",
                format!("the keychain did not answer within {KEPT_WAIT:?}; the user is asked"),
            );
            None
        }
    }
}

fn ask_user(remote: &Rc<Remote>, kind: Kind, question: Question) {
    let Some(window) = ns_window_of(remote) else {
        question.answer(None);
        return;
    };
    let mtm = window.mtm();
    let target = remote.target();
    let place = target.account();
    let (message, field, keep) = match kind {
        Kind::Secret => {
            let field: Retained<NSTextField> =
                NSSecureTextField::initWithFrame(NSSecureTextField::alloc(mtm), frame()).into_super();
            // SAFETY: Without a target and an action the checkbox only keeps its state, which the answer reads.
            let keep = unsafe {
                NSButton::checkboxWithTitle_target_action(&ns(t("Im Schlüsselbund sichern")), None, None, mtm)
            };
            (tf("Passwort für {}", &[&place]), Some(field), Some(keep))
        }
        Kind::HostKey => (tf("Unbekannter Host-Schlüssel bei {}", &[&place]), None, None),
        Kind::Text => (
            tf("Frage von {}", &[&place]),
            Some(NSTextField::initWithFrame(NSTextField::alloc(mtm), frame())),
            None,
        ),
    };
    let mut alert = Alert::new(mtm, &message)
        .informative(question.prompt.trim())
        .button(t("Verbinden"), Role::Plain)
        .button(t("Abbrechen"), Role::CancelOnEscape);
    if kind == Kind::HostKey {
        alert = alert.warning();
    }
    if let Some(field) = &field {
        let height = FIELD_HEIGHT + if keep.is_some() { FIELD_HEIGHT + 6.0 } else { 0.0 };
        let stack = NSView::initWithFrame(
            NSView::alloc(mtm),
            NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(FIELD_WIDTH, height)),
        );
        field.setFrameOrigin(NSPoint::new(0.0, height - FIELD_HEIGHT));
        stack.addSubview(field);
        if let Some(keep) = &keep {
            keep.setFrame(NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(FIELD_WIDTH, FIELD_HEIGHT),
            ));
            stack.addSubview(keep);
        }
        alert = alert.accessory(&stack);
        alert.ns().layout();
        alert = alert.focus(field);
    }
    ASKING.with(|asking| *asking.borrow_mut() = Some((objc2::Message::retain(alert.ns()), field.clone())));
    alert.sheet(&window, move |response| {
        ASKING.with(|asking| asking.borrow_mut().take());
        if !ide_ui_common::alert::first(response) {
            question.answer((kind == Kind::HostKey).then(|| "no".to_string()));
            return;
        }
        let answer = match &field {
            Some(field) => field.stringValue().to_string(),
            None => "yes".to_string(),
        };
        if keep.is_some_and(|keep| keep.state() == objc2_app_kit::NSControlStateValueOn) {
            keep_password(&target, &answer);
        }
        question.answer(Some(answer));
    });
}

fn frame() -> NSRect {
    NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(FIELD_WIDTH, FIELD_HEIGHT))
}

/// Answers the question a sheet asks now with `text`, as typing it and the first button would, or cancels with
/// `None`; its heading, if one asked.
#[cfg(feature = "selftest")]
pub(crate) fn answer_shown(text: Option<&str>) -> Option<String> {
    let (alert, field) = ASKING.with(|asking| asking.borrow().clone())?;
    let heading = alert.messageText().to_string();
    if let (Some(field), Some(text)) = (&field, text) {
        field.setStringValue(&ns(text));
    }
    let buttons = alert.buttons();
    let index = if text.is_some() { 0 } else { 1 };
    if index < buttons.count() {
        // SAFETY: A click without a sender, which ends the sheet as the mouse would.
        unsafe { buttons.objectAtIndex(index).performClick(None) };
    }
    Some(heading)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Instant;

    use super::*;

    /// A keychain that asks the user first leaves ssh's question to the user after `limit`, not to the main thread's
    /// wait; a password it gives in time answers.
    #[test]
    fn a_kept_password_the_keychain_holds_back_is_waited_for_only_so_long() {
        let (came, heard) = channel();
        let started = Instant::now();
        let slow = || {
            std::thread::sleep(Duration::from_secs(3));
            Ok(Some("late".to_string()))
        };
        first_of(slow, Duration::from_millis(50), move |read| came.send(read).unwrap());
        assert_eq!(heard.recv_timeout(Duration::from_secs(10)).unwrap(), None);
        assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
        let (came, heard) = channel();
        first_of(
            || Ok(Some("pw".to_string())),
            Duration::from_secs(10),
            move |read| came.send(read).unwrap(),
        );
        assert_eq!(
            heard.recv_timeout(Duration::from_secs(10)).unwrap(),
            Some(Ok(Some("pw".to_string())))
        );
    }

    /// A password saved from a sheet holds up the main thread no longer than `limit`, while the keychain asks the user
    /// whether the app may change its item.
    #[test]
    fn keeping_a_password_waits_for_the_keychain_only_so_long() {
        struct Asking;
        impl SecretStore for Asking {
            fn get(&self, _: &str) -> Read {
                Ok(None)
            }
            fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
                std::thread::sleep(Duration::from_secs(3));
                Ok(())
            }
            fn delete(&self, _: &str) -> Result<(), SecretError> {
                Ok(())
            }
        }
        static ASKING: Asking = Asking;
        REFUSED.with(|refused| refused.borrow_mut().insert("ssh:me@host".to_string()));
        let started = Instant::now();
        assert_eq!(
            keep(&ASKING, "ssh:me@host".into(), "pw", Duration::from_millis(50)),
            None
        );
        assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
        assert!(!REFUSED.with(|refused| refused.borrow().contains("ssh:me@host")));
        assert_eq!(
            keep(&ASKING, "ssh:me@host".into(), "", Duration::from_secs(10)),
            Some(Ok(()))
        );
    }

    #[test]
    fn a_refusal_is_noted_and_a_missing_password_leaves_the_question_to_the_user() {
        let mut refused = HashSet::new();
        let denied = Err(term_seal::secrets::SecretError("SecItemCopyMatching", -128));
        assert_eq!(password(Some(denied), "ssh:me@host", &mut refused), None);
        assert!(refused.contains("ssh:me@host"));
        assert_eq!(password(Some(Ok(None)), "ssh:you@host", &mut refused), None);
        assert_eq!(password(None, "ssh:you@host", &mut refused), None);
        assert_eq!(refused.len(), 1);
        assert_eq!(
            password(Some(Ok(Some("pw".into()))), "ssh:you@host", &mut refused).as_deref(),
            Some("pw")
        );
    }
}
