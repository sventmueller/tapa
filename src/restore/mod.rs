//! Restoring the windows after quitting and starting again (F71): their frames, workspaces (E20), tabs and panes, the
//! windows dragged out of a workspace's tab group and the sidebar, each
//! session's folder and title and, where the settings say so, the last lines of its history. Only shells start again, in the stored
//! folders, agent tabs, which resume their sessions (E21), and browser tabs at their pages (E22); the programs that ran in the shells do not (R7, F149 is
//! after version 1). The state is sealed on disk (E17) in
//! the data folder of the product's identity and read once at start. Neither the launch nor a quit waits for the
//! keychain longer than a few seconds.

mod arrival;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use term_base::{IgnoringPoison, LockIgnoringPoison};
pub(crate) use term_restore::{
    Saved, SavedAgent, SavedBrowser, SavedFile, SavedGroup, SavedSession, SavedWindow, SavedWorkspace,
};
use term_restore::{VERSION, read};

use self::arrival::{Arrival, NotNow, Stored, Waited};
use crate::state::{app, try_app};
use crate::window::Window;

/// The most bytes of history kept per session, however short its lines.
const MAX_SESSION_BYTES: usize = 512 * 1024;
/// The most bytes of history kept for all sessions together.
const MAX_TOTAL_BYTES: usize = 16 * 1024 * 1024;
const FILE: &str = "restore.sealed";
/// How many states that could not be read stay beside the file, the newest ones.
const UNREADABLE_KEPT: usize = 3;
/// How long after the last change of tabs or panes the windows are stored, at most what a crash loses of them.
const SETTLE: Duration = Duration::from_secs(30);
/// How long the launch waits for the stored windows before it opens a new one; they open when they come.
const LAUNCH_WAIT: Duration = Duration::from_secs(2);
/// How long a quit waits for the windows to be stored.
const QUIT_WAIT: Duration = Duration::from_secs(2);

/// The stored windows on their way to the launch.
static ARRIVAL: Arrival = Arrival::new();
/// Set while the stored windows are not back, so that nothing is stored over them.
static HELD: AtomicBool = AtomicBool::new(false);

/// How many bytes of history the sessions still stored may take.
pub(crate) struct Budget(usize);

impl Budget {
    pub(crate) fn new() -> Budget {
        Budget(MAX_TOTAL_BYTES)
    }

    /// The remaining allowance for one session.
    pub(crate) fn available(&self) -> usize {
        self.0.min(MAX_SESSION_BYTES)
    }

    /// Accounts for the bounded tail copied for one session.
    pub(crate) fn spent(&mut self, rows: &[String]) {
        self.0 -= rows.iter().map(|row| row.len() + 1).sum::<usize>();
    }
}

thread_local! {
    /// The stored rows of restored sessions until their shells start, by session view.
    static ROWS: RefCell<HashMap<u64, Vec<String>>> = RefCell::new(HashMap::new());
    /// When tabs or panes last changed since the windows were last stored.
    static CHANGED: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Keeps `rows` for the session view `view` until its shell starts.
pub(crate) fn put_rows(view: u64, rows: Vec<String>) {
    if !rows.is_empty() {
        ROWS.with(|cell| cell.borrow_mut().insert(view, rows));
    }
}

/// The stored rows of session view `view`, once; none for a new session.
pub(crate) fn take_rows(view: u64) -> Vec<String> {
    ROWS.with(|cell| cell.borrow_mut().remove(&view)).unwrap_or_default()
}

/// The tail of a deferred session's history, for a save before its shell starts.
pub(crate) fn pending_rows(view: u64, lines: usize, mut bytes: usize) -> Vec<String> {
    ROWS.with(|cell| {
        let rows = cell.borrow();
        let Some(rows) = rows.get(&view) else { return Vec::new() };
        let count = rows
            .iter()
            .rev()
            .take(lines)
            .take_while(|row| {
                let Some(left) = bytes.checked_sub(row.len() + 1) else {
                    return false;
                };
                bytes = left;
                true
            })
            .count();
        rows[rows.len() - count..].to_vec()
    })
}

/// Where the state is kept: `TAPA_RESTORE_DIR` if set, the self-test's folder in a self-test, else the data folder.
pub(crate) fn folder() -> PathBuf {
    if let Some(dir) = std::env::var_os("TAPA_RESTORE_DIR") {
        return PathBuf::from(dir);
    }
    #[cfg(feature = "selftest")]
    if std::env::var_os("TAPA_SELFTEST").is_some()
        && let Some(dir) = std::env::var_os("TAPA_SELFTEST_DIR")
    {
        return PathBuf::from(dir);
    }
    term_base::data_dir()
}

/// Whether this is a self-test, which keeps its key beside the state, so it never asks for the keychain.
fn own_key() -> bool {
    cfg!(feature = "selftest") && std::env::var_os("TAPA_SELFTEST").is_some()
}

/// The key, waiting at most `limit` for the keychain, without a limit for `None`, which the main thread never asks.
fn key(folder: &Path, limit: Option<Duration>) -> Result<[u8; term_seal::KEY_LEN], term_seal::SealError> {
    if own_key() {
        let path = folder.join("restore.key");
        if let Some(key) = std::fs::read(&path).ok().and_then(|bytes| bytes.try_into().ok()) {
            return Ok(key);
        }
        let key = term_seal::new_key()?;
        let _ = term_base::atomic_write::write(&path, &key);
        return Ok(key);
    }
    match limit {
        Some(limit) => term_seal::key_within(limit),
        None => term_seal::key(),
    }
}

/// The key that seals what the app keeps on disk (E17), the restore's and the editors' copies of unsaved text alike,
/// without waiting: `SealError::Waiting` while the keychain has not answered.
pub(crate) fn seal_key() -> Result<[u8; term_seal::KEY_LEN], term_seal::SealError> {
    key(&folder(), Some(Duration::ZERO))
}

/// Runs `then` once the keychain answered for the key, on whichever thread heard the answer.
pub(crate) fn when_key(then: impl FnOnce() + Send + 'static) {
    if own_key() {
        then();
    } else {
        term_seal::when_key(move |_| then());
    }
}

/// Has the windows stored `SETTLE` after the last change of tabs or panes, which the next change puts off, so that a
/// crash does not lose what changed since a workspace last did.
pub(crate) fn changed() {
    if CHANGED.with(|changed| changed.replace(Some(Instant::now()))).is_none() {
        settle(SETTLE);
    }
}

fn settle(delay: Duration) {
    term_base::main_after(delay, || match due(CHANGED.with(Cell::get), Instant::now()) {
        Due::Nothing => {}
        Due::In(left) => settle(left),
        Due::Now => save(),
    });
}

/// What a waiting save does.
#[derive(Debug, PartialEq, Eq)]
enum Due {
    /// Nothing changed since the windows were stored.
    Nothing,
    /// It waits this much longer.
    In(Duration),
    /// It stores them.
    Now,
}

/// What a waiting save does at `now` after the last change at `changed`.
fn due(changed: Option<Instant>, now: Instant) -> Due {
    let Some(at) = changed else { return Due::Nothing };
    match SETTLE.checked_sub(now.saturating_duration_since(at)) {
        Some(left) if !left.is_zero() => Due::In(left),
        _ => Due::Now,
    }
}

/// Stores every window but the quick terminal's, as the app quits, a workspace changes or tabs and panes settled;
/// removes what was stored when the settings turn restoring off. The size new windows take is kept either way.
pub(crate) fn save() {
    CHANGED.with(|changed| changed.set(None));
    if crate::quit::left() {
        return;
    }
    let Some(app) = try_app() else { return };
    crate::window::store_last_window();
    if HELD.load(Ordering::Relaxed) {
        return;
    }
    let config = app.config();
    let folder = folder();
    if !config.restore.enabled {
        queue_save(Save { folder, saved: None });
        return;
    }
    let lines = config.restore.lines();
    let mut budget = Budget::new();
    let windows: Vec<SavedWindow> = app
        .windows
        .borrow()
        .iter()
        .filter(|window| !window.is_quick())
        .filter_map(|window| window.snapshot(lines, &mut budget))
        .collect();
    let saved = Saved {
        version: VERSION,
        windows,
    };
    queue_save(Save {
        folder,
        saved: Some(saved),
    });
}

/// The final snapshot supersedes queued ones and must reach disk before the app can exit, unless the keychain keeps the
/// writer waiting for the key; the windows stored before then stay.
pub(crate) fn save_at_quit() {
    save();
    if !written(&SAVE, QUIT_WAIT) {
        term_base::diag::report(
            "storing the windows",
            format!("not done {QUIT_WAIT:?} into the quit; the windows stored before stay"),
        );
    }
}

/// Waits at most `limit` for the writer of `saves` to finish; whether it did.
fn written(saves: &(Mutex<Saves>, Condvar), limit: Duration) -> bool {
    let state = saves.0.lock_ignoring_poison();
    let (state, _) = saves
        .1
        .wait_timeout_while(state, limit, |state| state.running)
        .ignoring_poison();
    !state.running
}

struct Save {
    folder: PathBuf,
    saved: Option<Saved>,
}

struct Saves {
    pending: Option<Save>,
    running: bool,
}

static SAVE: (Mutex<Saves>, Condvar) = (
    Mutex::new(Saves {
        pending: None,
        running: false,
    }),
    Condvar::new(),
);

fn queue_save(save: Save) {
    let start = {
        let mut state = SAVE.0.lock_ignoring_poison();
        state.pending = Some(save);
        !std::mem::replace(&mut state.running, true)
    };
    if start
        && let Err(unstarted) = term_base::thread::detach("tapa-restore", || {
            term_base::priority::utility();
            save_pending();
        })
    {
        term_base::diag::report("starting the restore writer", &unstarted.error);
        save_pending();
    }
}

fn save_pending() {
    loop {
        let job = {
            let mut state = SAVE.0.lock_ignoring_poison();
            let Some(job) = state.pending.take() else {
                state.running = false;
                SAVE.1.notify_all();
                return;
            };
            job
        };
        let path = job.folder.join(FILE);
        if let Some(saved) = job.saved {
            if let Err(error) = write(&job.folder, &path, &saved) {
                term_base::diag::report("storing the windows", &error);
            }
        } else {
            let _ = std::fs::remove_file(&path);
        }
    }
}

fn write(folder: &Path, path: &Path, saved: &Saved) -> Result<(), String> {
    let plain = serde_json::to_vec(saved).map_err(|error| error.to_string())?;
    let key = key(folder, None).map_err(|error| error.to_string())?;
    let sealed = term_seal::seal(&key, &plain).map_err(|error| error.to_string())?;
    term_base::atomic_write::write(path, &sealed).map_err(|error| error.to_string())
}

/// Starts reading the last layout before AppKit launches the first window, and asks the keychain for the key the
/// editors' copies of unsaved text are sealed with too.
pub(crate) fn prepare() {
    let folder = folder();
    let _ = key(&folder, Some(Duration::ZERO));
    if !app().config().restore.enabled {
        return;
    }
    ARRIVAL.start();
    let started = term_base::thread::detach("reading saved windows", move || {
        term_base::priority::user_initiated();
        if let Some(late) = ARRIVAL.deliver(load_from(&folder, || key(&folder, None))) {
            term_base::main_soon(move || reopen_late(late));
        }
    });
    if let Err(unstarted) = started {
        term_base::diag::report("reading the stored windows", &unstarted.error);
        ARRIVAL.unstarted();
    }
}

/// Opens the windows stored when the app last quit; whether one opened. Windows the keychain keeps back longer than
/// the launch waits open once it answers.
pub(crate) fn reopen() -> bool {
    if !app().config().restore.enabled {
        return false;
    }
    let stored = match ARRIVAL.wait(LAUNCH_WAIT) {
        Waited::Read(stored) => stored,
        Waited::Unstarted => {
            let folder = folder();
            load_from(&folder, || key(&folder, Some(LAUNCH_WAIT)))
        }
        Waited::Late => {
            HELD.store(true, Ordering::Relaxed);
            term_base::diag::report(
                "restoring the windows",
                format!("not read within {LAUNCH_WAIT:?}; they open once the keychain answers"),
            );
            return false;
        }
    };
    open(stored)
}

/// The stored windows the keychain held back past the launch, now that it answered.
fn reopen_late(stored: Stored) {
    if crate::quit::left() || try_app().is_none() {
        return;
    }
    term_base::guarded((), || {
        open(stored);
    });
}

/// Opens the windows of `stored`; whether one opened. Until they could be read nothing is stored over them.
fn open(stored: Stored) -> bool {
    let saved = match stored {
        Ok(saved) => {
            HELD.store(false, Ordering::Relaxed);
            saved
        }
        Err(NotNow) => {
            HELD.store(true, Ordering::Relaxed);
            term_base::diag::report(
                "restoring the windows",
                "the keychain did not answer; they stay stored for the next start",
            );
            None
        }
    };
    let Some(saved) = saved else { return false };
    for window in &saved.windows {
        Window::reopen(window);
    }
    !saved.windows.is_empty()
}

/// The state stored in `folder`, opened with `key`; one that does not open is set aside, as the next save would write
/// over it and the key it needs, gone after a keychain reset, may come back. One whose key the keychain has not given
/// yet stays.
fn load_from(folder: &Path, key: impl FnOnce() -> Result<[u8; term_seal::KEY_LEN], term_seal::SealError>) -> Stored {
    let path = folder.join(FILE);
    let saved = match std::fs::read(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => Err(error.to_string()),
        Ok(sealed) => match key() {
            Err(term_seal::SealError::Waiting) => return Err(NotNow),
            key => key
                .map_err(|error| error.to_string())
                .and_then(|key| term_seal::open(&key, &sealed).map_err(|error| error.to_string()))
                .and_then(|plain| read(&plain)),
        },
    };
    let error = match saved {
        Ok(saved) => return Ok(Some(saved)),
        Err(error) => error,
    };
    let kept = match set_aside(folder) {
        Ok(kept) => format!("kept as {}", kept.display()),
        Err(why) => format!("it could not be set aside: {why}"),
    };
    term_base::diag::report("restoring the windows", format!("{error}; {kept}"));
    Ok(None)
}

/// Renames the stored state to the next `restore.sealed.unreadable-<n>`, keeping only the newest few of those.
fn set_aside(folder: &Path) -> std::io::Result<PathBuf> {
    let prefix = format!("{FILE}.unreadable-");
    let mut kept: Vec<u32> = std::fs::read_dir(folder)?
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.strip_prefix(&prefix)?.parse().ok())
        .collect();
    kept.sort_unstable();
    let next = kept.last().map_or(1, |last| last + 1);
    let target = folder.join(format!("{prefix}{next}"));
    std::fs::rename(folder.join(FILE), &target)?;
    kept.push(next);
    let surplus = kept.len().saturating_sub(UNREADABLE_KEPT);
    for old in &kept[..surplus] {
        let _ = std::fs::remove_file(folder.join(format!("{prefix}{old}")));
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_before_shell_start_keeps_the_budgeted_history_for_next_time() {
        put_rows(42, vec!["old".into(), "newer".into(), "latest".into()]);
        assert_eq!(pending_rows(42, 3, 13), ["newer", "latest"]);
        assert_eq!(pending_rows(42, 1, 100), ["latest"]);
        assert!(pending_rows(42, 3, 6).is_empty());
        assert_eq!(take_rows(42), ["old", "newer", "latest"]);
        assert!(pending_rows(42, 3, 100).is_empty());
    }

    #[test]
    fn a_state_that_no_longer_opens_is_set_aside_before_anything_writes_over_it() {
        let dir = term_base::testing::scratch("restore-unreadable");
        let old_key = [1u8; term_seal::KEY_LEN];
        let new_key = || Ok([2u8; term_seal::KEY_LEN]);
        let saved = Saved {
            version: VERSION,
            windows: Vec::new(),
        };
        let sealed = term_seal::seal(&old_key, &serde_json::to_vec(&saved).unwrap()).unwrap();
        let unreadable = |n: u32| dir.join(format!("{FILE}.unreadable-{n}"));

        assert_eq!(load_from(&dir, new_key), Ok(None), "nothing stored yet");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        std::fs::write(dir.join(FILE), &sealed).unwrap();
        assert_eq!(load_from(&dir, || Ok(old_key)), Ok(Some(saved)));
        assert!(dir.join(FILE).exists(), "a state that opens stays");
        assert_eq!(load_from(&dir, || Err(term_seal::SealError::Waiting)), Err(NotNow));
        assert!(
            dir.join(FILE).exists(),
            "a keychain that has not answered yet leaves it"
        );

        for _ in 0..UNREADABLE_KEPT + 1 {
            std::fs::write(dir.join(FILE), &sealed).unwrap();
            assert_eq!(load_from(&dir, new_key), Ok(None));
            assert!(!dir.join(FILE).exists(), "the next save finds no file to write over");
        }
        assert_eq!(std::fs::read(unreadable(4)).unwrap(), sealed);
        assert!(unreadable(2).exists() && unreadable(3).exists());
        assert!(!unreadable(1).exists(), "only the newest few are kept");
        std::fs::write(dir.join(FILE), &sealed).unwrap();
        assert_eq!(
            load_from(&dir, || Err(term_seal::SealError::System(
                "SecItemCopyMatching",
                -25308
            ))),
            Ok(None)
        );
        assert_eq!(
            std::fs::read(unreadable(5)).unwrap(),
            sealed,
            "a keychain that refuses sets it aside too"
        );
    }

    /// A quit waits for the writer only so long, as the keychain may keep it waiting for the key.
    #[test]
    fn a_quit_waits_for_the_writer_only_so_long() {
        let saves = std::sync::Arc::new((
            Mutex::new(Saves {
                pending: None,
                running: true,
            }),
            Condvar::new(),
        ));
        let writer = std::sync::Arc::clone(&saves);
        let finished = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(3));
            writer.0.lock_ignoring_poison().running = false;
            writer.1.notify_all();
        });
        let started = Instant::now();
        assert!(!written(&saves, Duration::from_millis(50)));
        assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
        assert!(written(&saves, Duration::from_secs(10)));
        finished.join().unwrap();
    }

    #[test]
    fn a_save_waits_until_tabs_and_panes_settle() {
        let start = Instant::now();
        let seconds = Duration::from_secs;
        assert_eq!(
            due(None, start + SETTLE),
            Due::Nothing,
            "a save stored the change already"
        );
        assert_eq!(due(Some(start), start + seconds(10)), Due::In(SETTLE - seconds(10)));
        assert_eq!(due(Some(start), start + SETTLE), Due::Now);
        assert_eq!(due(Some(start), start + SETTLE + seconds(5)), Due::Now);
        assert_eq!(
            due(Some(start + seconds(25)), start + SETTLE),
            Due::In(seconds(25)),
            "a later change puts it off"
        );
    }

    #[test]
    fn the_total_budget_runs_out_and_each_session_is_capped() {
        assert_eq!(Budget::new().available(), MAX_SESSION_BYTES);
        let mut budget = Budget(10);
        budget.spent(&["67890".to_string(), "abc".to_string()]);
        assert_eq!(budget.available(), 0);
    }
}
