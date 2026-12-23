//! The app's answer to the system's memory pressure (after Dango's E315): the windows of workspaces off screen go at
//! once (E20), and tabs out of view for long give up the data they build again, those out of view longest first; each
//! builds what is in view first once it shows again, and history, scrollback, selection and unsaved text are never
//! touched. Every `READ_EVERY` looks the account of what terminals, agent timelines and editors hold is read off the
//! main thread, so that `app.log` can say what the app held when the pressure came.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use ide_core::memory::held::{Ledger, Part, Reading};
use ide_core::memory::pressure::{self, Level, Unseen};
use ide_ui_agent::AgentKey;
use ide_ui_common::text_view::EditorSerial;

/// How often the tabs out of view are looked at.
const LOOK_EVERY: Duration = Duration::from_secs(60);
/// Every how many looks the account is read, which measures every timeline entry on a worker.
const READ_EVERY: u32 = 5;

#[derive(Default)]
struct Memory {
    ledger: Cell<Ledger>,
    editors: RefCell<Unseen<EditorSerial>>,
    agents: RefCell<Unseen<AgentKey>>,
    watch: RefCell<Option<pressure::Watch>>,
}

thread_local! {
    static MEMORY: Memory = Memory::default();
}

/// Follows the system's memory pressure and looks at the tabs out of view, from launch on.
pub(crate) fn start() {
    let watch = ide_core::memory::pressure::watch(|level| ide_core::guarded((), || pressed(level)));
    MEMORY.with(|memory| memory.watch.replace(Some(watch)));
    tick(1);
}

fn tick(n: u32) {
    ide_core::main_after(LOOK_EVERY, move || {
        ide_core::guarded((), || {
            look();
            if n.is_multiple_of(READ_EVERY) {
                read(|_| {});
            }
        });
        tick(n.wrapping_add(1));
    });
}

/// Under pressure the windows of workspaces off screen go, and the tabs out of view long enough for `level` give up
/// what they rebuild; `app.log` notes what the app held at the last reading and after the relief.
fn pressed(level: Level) {
    let Some(after) = level.relieve_after() else {
        return;
    };
    crate::window::memory_short();
    let ledger = MEMORY.with(|memory| memory.ledger.get());
    relieve(after);
    read(move |now| {
        let detail = format!(
            "{level:?}; held {} at the last reading, {now} after relief, peak {:.1} MiB",
            ledger.last(),
            ledger.peak_total() as f64 / (1024.0 * 1024.0)
        );
        let _ = ide_core::lane::DISK.try_run(move || ide_health::app_log::append("memory pressure", &detail));
    });
}

/// Notes which editors and agent tabs are out of view, and forgets those that closed.
fn look() {
    let now = Instant::now();
    let editors = ide_ui_editor::memory::editors(&crate::editor_tab::state());
    let agents = ide_ui_agent::memory::seen(&crate::agent::state());
    MEMORY.with(|memory| {
        let mut unseen = memory.editors.borrow_mut();
        unseen.retain(|serial| editors.iter().any(|view| view.serial() == *serial));
        for view in &editors {
            unseen.observe(view.serial(), ide_ui_editor::memory::seen(view), now);
        }
        let mut unseen = memory.agents.borrow_mut();
        unseen.retain(|key| agents.iter().any(|(open, _)| open == key));
        for (key, seen) in agents {
            unseen.observe(key, seen, now);
        }
    });
}

/// Has every tab out of view for at least `after` give up the data it builds again once it shows: browser tabs their
/// web views, agent tabs their cards, editors their layout records; terminals park their surfaces on their own within
/// half a minute. The freed pages go back to the system shortly after.
pub(crate) fn relieve(after: Duration) {
    look();
    let now = Instant::now();
    let (editors_due, agents_due) = MEMORY.with(|memory| {
        (
            memory.editors.borrow().due(after, now),
            memory.agents.borrow().due(after, now),
        )
    });
    if !editors_due.is_empty() {
        for view in ide_ui_editor::memory::editors(&crate::editor_tab::state()) {
            if editors_due.contains(&view.serial()) {
                ide_ui_editor::memory::relieve(&view);
                MEMORY.with(|memory| memory.editors.borrow_mut().relieved(view.serial(), now));
            }
        }
    }
    let agents = crate::agent::state();
    for key in agents_due {
        ide_ui_agent::memory::relieve(&agents, key);
        MEMORY.with(|memory| memory.agents.borrow_mut().relieved(key, now));
    }
    ide_ui_browser::relieve(&crate::browser::state(), after);
    ide_core::memory::give_back_soon();
}

/// What every open object holds now, gathered on the main thread and summed off it; `then` gets the reading on the
/// main thread once the ledger noted it. With the work lane full, nothing is read until the next look.
fn read(then: impl FnOnce(Reading) + 'static) {
    let Some(mtm) = objc2::MainThreadMarker::new() else {
        return;
    };
    let parts = parts();
    let then = dispatch2::MainThreadBound::new(then, mtm);
    let _ = ide_core::lane::WORK.ask(
        move || Reading::of(parts),
        move |reading| {
            let Some(reading) = reading else { return };
            ide_core::main_soon(move || {
                ide_core::guarded((), || {
                    MEMORY.with(|memory| {
                        let mut ledger = memory.ledger.get();
                        ledger.record(reading);
                        memory.ledger.set(ledger);
                    });
                    if let Some(mtm) = objc2::MainThreadMarker::new() {
                        (then.into_inner(mtm))(reading);
                    }
                });
            });
        },
    );
}

/// What terminals, agent timelines and editors hold, gathered on the main thread.
fn parts() -> Vec<Part> {
    let mut parts: Vec<Part> = crate::state::try_app().map_or_else(Vec::new, |app| app.views.held());
    parts.extend(ide_ui_agent::memory::held(&crate::agent::state()));
    parts.extend(ide_ui_editor::memory::held(&crate::editor_tab::state()));
    parts
}

/// The account of what the app holds now, summed on the main thread.
#[cfg(feature = "selftest")]
pub(crate) fn held_now() -> Reading {
    Reading::of(parts())
}
