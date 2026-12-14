//! `memoryrounds:<n>` (after Dango's `memory-rounds`, E315): a workspace with a terminal that printed a long list and an
//! editor is opened, hidden behind the Terminal workspace, every other round relieved as memory pressure does, shown
//! again and closed, n times. After the warm-up rounds the app's own account of what stays held once the workspace
//! closed must settle, and its footprint grow by no more than the allocator's slack: the footprint moves with whole
//! pages, so a few hundred KiB more each round say nothing, while a leaked workspace would be some 17 MiB a round.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ide_core::memory::held::{Round, verdict};
use ide_ui_workspaces::RowAction;

use super::basic::{folder, front, number};
use super::registry::Done;
use crate::selftest::fail;

/// The rounds that fill the caches that stay for the app's life: fonts, glyph atlases, highlight tables.
const WARM_UP: usize = 2;
/// What the footprint may grow by over the rounds after warm-up: room for the allocator's own bookkeeping, not for a
/// workspace's worth of leaked tabs.
const FOOTPRINT_SLACK: u64 = 24 << 20;
/// What the app's account may grow by over the same rounds: next to nothing, as everything it counts goes with the
/// closed workspace.
const ACCOUNT_SLACK: u64 = 256 << 10;
/// Long enough for a shell to start and print, for a switch to settle, and for freed pages to go back.
const PAUSE: Duration = Duration::from_millis(1500);

struct Rounds {
    base: PathBuf,
    left: usize,
    done_rounds: usize,
    rounds: Vec<Round>,
    account: Vec<Round>,
    peak: u64,
    done: Option<Done>,
}

type Shared = Rc<RefCell<Rounds>>;

pub(super) fn memory_rounds(count: &str, done: Done) {
    let Some(count) = number::<usize>("memoryrounds", count) else {
        return done();
    };
    if count < WARM_UP + 2 {
        fail(format!("memoryrounds needs at least {} rounds", WARM_UP + 2));
        return done();
    }
    let base = folder().join("memory-rounds");
    if let Err(error) = std::fs::create_dir_all(&base).and_then(|()| std::fs::write(base.join("main.rs"), SOURCE)) {
        fail(format!("memoryrounds: the folder: {error}"));
        return done();
    }
    let base = base.canonicalize().unwrap_or(base);
    let rounds = Rc::new(RefCell::new(Rounds {
        base,
        left: count,
        done_rounds: 0,
        rounds: Vec::new(),
        account: Vec::new(),
        peak: 0,
        done: Some(done),
    }));
    round(rounds);
}

const SOURCE: &str = "fn main() {\n    println!(\"memory rounds\");\n}\n";

fn footprint() -> u64 {
    ide_core::system::physical_footprint(std::process::id()).unwrap_or_default()
}

fn note_peak(rounds: &Shared) {
    let now = footprint();
    let mut rounds = rounds.borrow_mut();
    rounds.peak = rounds.peak.max(now);
}

fn later(rounds: Shared, next: fn(Shared)) {
    let Some(mtm) = objc2::MainThreadMarker::new() else {
        return finish(&rounds);
    };
    let rounds = dispatch2::MainThreadBound::new(rounds, mtm);
    ide_core::main_after(PAUSE, move || {
        if let Some(mtm) = objc2::MainThreadMarker::new() {
            next(rounds.into_inner(mtm));
        }
    });
}

fn finish(rounds: &Shared) {
    let done = rounds.borrow_mut().done.take();
    if let Some(done) = done {
        done();
    }
}

/// Opens the round's workspace with its terminal printing and an editor beside it.
fn round(rounds: Shared) {
    let Some(window) = front("memoryrounds") else {
        return finish(&rounds);
    };
    rounds.borrow_mut().peak = 0;
    window.open_workspace(rounds.borrow().base.clone());
    if let Some(view) = window.focused_view() {
        view.with_session(|session| session.write(b"seq 1 20000\n".to_vec()));
    }
    super::files::open(&window, "main.rs");
    later(rounds, hide);
}

/// Shows the Terminal workspace in its place, and every other round relieves the hidden one at once.
fn hide(rounds: Shared) {
    note_peak(&rounds);
    let Some(window) = front("memoryrounds") else {
        return finish(&rounds);
    };
    if let Some(terminal) = window.workspaces().first() {
        window.select_workspace(terminal.id);
    }
    if rounds.borrow().done_rounds % 2 == 1 {
        crate::window::memory_short();
        crate::memory::relieve(Duration::ZERO);
    }
    later(rounds, back);
}

fn back(rounds: Shared) {
    let Some(window) = front("memoryrounds") else {
        return finish(&rounds);
    };
    let base = rounds.borrow().base.clone();
    let shown = Instant::now();
    window.open_workspace(base);
    let usable = shown.elapsed();
    note_peak(&rounds);
    rounds.borrow_mut().rounds.push(Round {
        held: 0,
        peak: 0,
        usable,
    });
    later(rounds, close);
}

fn close(rounds: Shared) {
    note_peak(&rounds);
    let Some(window) = front("memoryrounds") else {
        return finish(&rounds);
    };
    let base = rounds.borrow().base.clone();
    if let Some(workspace) = window.workspaces().into_iter().find(|workspace| workspace.base == base) {
        window.row_action(workspace.id, RowAction::Close);
    }
    later(rounds, closed);
}

/// Notes what the app holds once the workspace closed, and starts the next round or judges them all.
fn closed(rounds: Shared) {
    let held = footprint();
    let account = crate::memory::held_now().total();
    {
        let mut state = rounds.borrow_mut();
        let peak = state.peak;
        let mut usable = Duration::ZERO;
        if let Some(last) = state.rounds.last_mut() {
            last.held = held;
            last.peak = peak;
            usable = last.usable;
        }
        state.account.push(Round {
            held: account,
            peak: account,
            usable,
        });
        state.done_rounds += 1;
        state.left -= 1;
    }
    if rounds.borrow().left > 0 {
        return round(rounds);
    }
    let mib = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
    let state = rounds.borrow();
    let held: Vec<String> = state
        .rounds
        .iter()
        .map(|round| format!("{:.1}", mib(round.held)))
        .collect();
    let by_footprint = verdict(&state.rounds, WARM_UP, FOOTPRINT_SLACK);
    let by_account = verdict(&state.account, WARM_UP, ACCOUNT_SLACK);
    match (by_footprint, by_account) {
        (Some(footprint), Some(account)) => say!(
            "memoryrounds: settled {}, footprint growth {:.1} MiB after warm-up, account growth {:.0} KiB, peak {:.1} MiB, back within {} ms, held {}",
            footprint.growth <= FOOTPRINT_SLACK.cast_signed() && account.settled,
            mib_signed(footprint.growth),
            account.growth as f64 / 1024.0,
            mib(footprint.peak),
            footprint.usable.as_millis(),
            held.join(" ")
        ),
        _ => fail("memoryrounds: too few rounds after warm-up".to_string()),
    }
    drop(state);
    finish(&rounds);
}

fn mib_signed(bytes: i64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}
