//! Copies of unsaved text against a crash (E24): written on a lane of their own once typing rests, and a few seconds into
//! steady typing at the latest, and removed once the text is saved or given up. They are sealed with the key the app
//! hands over (E17); without one no copy is written, and while the keychain has not answered the copies wait for it.

use std::cell::{Cell, OnceCell, RefCell};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use objc2::DefinedClass;
use term_base::lane::Lane;
use term_document::recovery::{Debounce, Recovery, RecoveryId};
use term_seal::SealError;

use super::view::EditorTextView;
use crate::util::main_after;

/// Writes the copies into the app's own data folder, apart from the disk lane, where a volume that stopped answering
/// may hold up every job behind it for minutes.
static COPIES: Lane = Lane::with_start("term-recovery", 1, 64, term_base::priority::background);

thread_local! {
    /// The copies' folder and key once the host gave a key, `None` once it had none to give.
    static SEALED: OnceCell<Option<Recovery>> = const { OnceCell::new() };
    /// Whether a copy waiting for the keychain was reported.
    static WAITING_TOLD: Cell<bool> = const { Cell::new(false) };
}

/// Why no copy can be written now.
#[derive(Debug, PartialEq, Eq)]
enum Unsealed {
    /// The keychain has not answered yet.
    Waiting,
    /// There is no key for the session.
    Never,
}

/// Where the copies go and the key they are sealed with; `None` while the keychain has not answered, and for the
/// session once it gave no key.
pub(crate) fn copies() -> Option<Recovery> {
    sealing().ok()
}

fn sealing() -> Result<Recovery, Unsealed> {
    SEALED.with(|sealed| {
        settle(sealed, || {
            let host = crate::host::installed().ok_or(SealError::Waiting)?;
            host.recovery_key().map(|key| Recovery::new(host.recovery_dir(), key))
        })
    })
}

/// What `sealed` knows, asking `ask` while it knows nothing; every answer but `Waiting` stays for the session, so a
/// keychain that refused is not asked on every save again.
fn settle(
    sealed: &OnceCell<Option<Recovery>>,
    ask: impl FnOnce() -> Result<Recovery, SealError>,
) -> Result<Recovery, Unsealed> {
    if let Some(known) = sealed.get() {
        return known.clone().ok_or(Unsealed::Never);
    }
    match ask() {
        Ok(found) => {
            let _ = sealed.set(Some(found.clone()));
            Ok(found)
        }
        Err(SealError::Waiting) => Err(Unsealed::Waiting),
        Err(error) => {
            term_base::diag::report(
                "the key of the editors' copies",
                format!("{error}; no copies this session"),
            );
            let _ = sealed.set(None);
            Err(Unsealed::Never)
        }
    }
}

/// How long typing rests before a copy is written.
const QUIET: Duration = Duration::from_secs(2);
/// How long steady typing goes on before a copy is written all the same.
const LONGEST: Duration = Duration::from_secs(10);

/// The copies of unsaved text that are due and when the timer that writes them fires.
pub(crate) struct RecoveryCopies {
    due: RefCell<Debounce>,
    /// When the timer that writes the copies due fires, if one is set.
    timer: Cell<Option<Instant>>,
}

impl Default for RecoveryCopies {
    fn default() -> Self {
        RecoveryCopies {
            due: RefCell::new(Debounce::new(QUIET, LONGEST)),
            timer: Cell::new(None),
        }
    }
}

fn with_due<R>(f: impl FnOnce(&RefCell<Debounce>) -> R) -> R {
    f(&crate::state().recovery_copies.due)
}

/// The view's text changed; its copy is written once the change is due.
pub(crate) fn changed(view: &EditorTextView) {
    let now = Instant::now();
    with_due(|due| due.borrow_mut().changed(&view.ivars().file.recovery, now));
    arm();
}

fn arm() {
    let Some(next) = with_due(|due| due.borrow().next_due()) else {
        return;
    };
    let state = crate::state();
    let timer = &state.recovery_copies.timer;
    if timer.get().is_some_and(|set| set <= next) {
        return;
    }
    timer.set(Some(next));
    main_after(next.saturating_duration_since(Instant::now()), fire);
}

fn fire() {
    crate::state().recovery_copies.timer.set(None);
    let due = with_due(|due| due.borrow_mut().due(Instant::now()));
    if !due.is_empty() {
        for view in super::open_editors() {
            if due.contains(&view.ivars().file.recovery) {
                store(&view);
            }
        }
    }
    arm();
}

/// Writes a copy of the view's text if it has unsaved changes, else drops the copy; the writing happens on the copies'
/// lane, in the order asked for.
pub(crate) fn store(view: &EditorTextView) {
    let id = view.ivars().file.recovery.clone();
    let document = view.document();
    if !document.is_dirty() {
        drop(document);
        drop_copy(id);
        return;
    }
    let copies = match sealing() {
        Ok(copies) => copies,
        Err(Unsealed::Waiting) => {
            drop(document);
            if !WAITING_TOLD.replace(true) {
                term_base::diag::report("recovery copy", "waiting for the keychain to give the key");
            }
            with_due(|due| due.borrow_mut().changed(&id, Instant::now()));
            arm();
            return;
        }
        Err(Unsealed::Never) => return,
    };
    let snapshot = document.snapshot();
    let title = document.path().map(|path| path.display().to_string());
    drop(document);
    let project = view.controller().and_then(|controller| controller.project());
    let job = {
        let id = id.clone();
        move || {
            let stored = copies.store(&id, &snapshot, title.as_deref(), project.as_deref());
            if let Err(error) = stored {
                term_base::diag::report("recovery copy", error);
            }
        }
    };
    if COPIES.try_run(job).is_err() {
        with_due(|due| due.borrow_mut().changed(&id, Instant::now()));
        arm();
    }
}

/// Drops the copy of a view that was saved or closed.
pub(crate) fn discard(view: &EditorTextView) {
    drop_copy(view.ivars().file.recovery.clone());
}

fn drop_copy(id: RecoveryId) {
    with_due(|due| due.borrow_mut().forget(&id));
    let Some(copies) = copies() else { return };
    let job = {
        let (id, copies) = (id.clone(), copies.clone());
        move || {
            if let Err(error) = copies.discard(&id) {
                term_base::diag::report("recovery copy", error);
            }
        }
    };
    if COPIES.try_run(job).is_err()
        && let Err(error) = copies.discard(&id)
    {
        term_base::diag::report("recovery copy", error);
    }
}

/// What a quit waits for of the copies: the copies' lane to have written and removed what it was asked to.
pub struct QuitCopies {
    ids: Vec<RecoveryId>,
    copies: Option<Recovery>,
    finished: Option<mpsc::Receiver<()>>,
}

/// At a quit the user agreed to: drops the copies of every open editor, whose text is saved or given up; what to wait
/// for before the app ends.
pub(crate) fn quit() -> QuitCopies {
    let ids: Vec<RecoveryId> = super::open_editors()
        .iter()
        .map(|view| view.ivars().file.recovery.clone())
        .collect();
    for id in &ids {
        drop_copy(id.clone());
    }
    let (done, finished) = mpsc::channel();
    let queued = COPIES.try_run(move || {
        let _ = done.send(());
    });
    QuitCopies {
        ids,
        copies: copies(),
        finished: queued.is_ok().then_some(finished),
    }
}

impl QuitCopies {
    /// Waits up to `limit` for the lane, on any thread; removals it has not reached by then are done here instead,
    /// since a copy left behind would come back at the next launch.
    pub fn finish(self, limit: Duration) {
        if self
            .finished
            .is_some_and(|finished| finished.recv_timeout(limit).is_ok())
        {
            return;
        }
        term_base::diag::report("recovery copy", "the lane did not finish before the quit");
        let Some(copies) = &self.copies else { return };
        for id in &self.ids {
            if let Err(error) = copies.discard(id) {
                term_base::diag::report("recovery copy", error);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recovery() -> Recovery {
        Recovery::new(
            std::env::temp_dir().join("term-ui-editor-sealing"),
            [4u8; term_seal::KEY_LEN],
        )
    }

    /// A keychain that refused the key, as when the user denied access, is asked once a session, not on every copy,
    /// save and close; one that has not answered yet is asked again.
    #[test]
    fn only_a_key_still_to_come_is_asked_for_again() {
        let asked = Cell::new(0);
        let sealed = OnceCell::new();
        let waiting = || {
            asked.set(asked.get() + 1);
            Err(SealError::Waiting)
        };
        assert_eq!(settle(&sealed, waiting).err(), Some(Unsealed::Waiting));
        assert_eq!(settle(&sealed, waiting).err(), Some(Unsealed::Waiting));
        assert_eq!(asked.get(), 2);
        let refused = || {
            asked.set(asked.get() + 1);
            Err(SealError::System("SecItemCopyMatching", -128))
        };
        for _ in 0..3 {
            assert_eq!(settle(&sealed, refused).err(), Some(Unsealed::Never));
        }
        assert_eq!(asked.get(), 3, "the refusal stays");
        let sealed = OnceCell::new();
        assert!(settle(&sealed, || Ok(recovery())).is_ok());
        assert!(
            settle(&sealed, || -> Result<Recovery, SealError> {
                unreachable!("asked again")
            })
            .is_ok()
        );
    }
}
