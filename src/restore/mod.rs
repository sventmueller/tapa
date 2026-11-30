//! Restoring the windows after quitting and starting again (F71): their frames, workspaces (E20), tabs and panes, the
//! windows dragged out of a workspace's tab group and the sidebar, each
//! session's folder and title and, where the settings say so, the last lines of its history. Only shells start again, in the stored
//! folders, agent tabs, which resume their sessions (E21), and browser tabs at their pages (E22); the programs that ran in the shells do not (R7, F149 is
//! after version 1). The state is sealed on disk (E17) in
//! the data folder of the product's identity and read once at start.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use term_base::{IgnoringPoison, LockIgnoringPoison};
use term_panes::layout::Layout;

use crate::state::{app, try_app};
use crate::window::Window;

/// The layout of the stored file; the one before workspaces is taken over, another one is not read.
const VERSION: u32 = 2;
/// The most bytes of history kept per session, however short its lines.
const MAX_SESSION_BYTES: usize = 512 * 1024;
/// The most bytes of history kept for all sessions together.
const MAX_TOTAL_BYTES: usize = 16 * 1024 * 1024;
const FILE: &str = "restore.sealed";
/// How many states that could not be read stay beside the file, the newest ones.
const UNREADABLE_KEPT: usize = 3;
/// How long after the last change of tabs or panes the windows are stored, at most what a crash loses of them.
const SETTLE: Duration = Duration::from_secs(30);

/// What is stored of all windows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Saved {
    pub(crate) version: u32,
    pub(crate) windows: Vec<SavedWindow>,
}

/// One window: where it was and its workspaces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SavedWindow {
    /// Origin and size in screen points.
    pub(crate) frame: Option<[f64; 4]>,
    pub(crate) workspaces: Vec<SavedWorkspace>,
    /// The index of the workspace selected.
    #[serde(default)]
    pub(crate) selected: Option<usize>,
    /// Whether the user had hidden the sidebar.
    #[serde(default)]
    pub(crate) sidebar_hidden: bool,
    /// How wide the sidebar was, in points.
    #[serde(default)]
    pub(crate) sidebar_width: Option<f64>,
    /// Whether it was stored without its Terminal; before that, its first workspace in the settings' folder was what
    /// the Terminal now is.
    #[serde(default)]
    pub(crate) without_scratch: bool,
}

/// One workspace: its folder, the name the user gave it, and its tabs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SavedWorkspace {
    pub(crate) base: PathBuf,
    #[serde(default)]
    pub(crate) name: Option<String>,
    pub(crate) layout: Layout<SavedSession>,
    /// Whether the user trusted it (E21).
    #[serde(default)]
    pub(crate) trusted: bool,
    /// Its agent tabs, which resume their sessions (E21).
    #[serde(default)]
    pub(crate) agents: Vec<SavedAgent>,
    /// Its browser tabs, which load their pages again once they first show (E22).
    #[serde(default)]
    pub(crate) browsers: Vec<SavedBrowser>,
    /// Its editor tabs, which read their files again (E22).
    #[serde(default)]
    pub(crate) files: Vec<SavedFile>,
    /// The file list and the Git panel in its sidebar entry, open or not, with their heights (E22).
    #[serde(default)]
    pub(crate) panels: crate::panels::Panels,
    /// The windows the user dragged out of its tab group, which come back beside it.
    #[serde(default)]
    pub(crate) separate: Vec<SavedGroup>,
    /// The machine of a remote workspace, whose `base` is its placeholder folder on this Mac (E25).
    #[serde(default)]
    pub(crate) remote: Option<term_remote::Target>,
}

/// A tab group of a workspace's windows apart from its main one: the places of its tabs among the workspace's tabs
/// stored, terminals and agents together, and its frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SavedGroup {
    pub(crate) tabs: Vec<usize>,
    pub(crate) frame: [f64; 4],
}

/// An agent tab: where it stood among the workspace's tabs and the agent's id of its session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SavedAgent {
    pub(crate) at: usize,
    pub(crate) session: String,
    #[serde(default)]
    pub(crate) selected: bool,
}

/// A browser tab: where it stood among the workspace's tabs and the address of its page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SavedBrowser {
    pub(crate) at: usize,
    pub(crate) url: String,
    #[serde(default)]
    pub(crate) selected: bool,
}

/// An editor tab: where it stood among the workspace's tabs and its file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SavedFile {
    pub(crate) at: usize,
    pub(crate) path: PathBuf,
    #[serde(default)]
    pub(crate) selected: bool,
}

/// A window as the layout before workspaces stored it: its tabs only.
#[derive(Debug, Deserialize)]
struct SavedWindowV1 {
    frame: Option<[f64; 4]>,
    layout: Layout<SavedSession>,
}

impl SavedWindowV1 {
    /// The window with its tabs in one workspace, whose folder is that of the active pane of the first tab.
    fn migrated(self) -> SavedWindow {
        let base = self
            .layout
            .tabs
            .first()
            .and_then(|tab| {
                let sessions: Vec<&SavedSession> =
                    tab.root.panes().into_iter().flat_map(|pane| &pane.documents).collect();
                sessions
                    .iter()
                    .find(|session| session.focused)
                    .or(sessions.first())
                    .map(|session| session.folder.clone())
            })
            .unwrap_or_else(term_base::home);
        SavedWindow {
            frame: self.frame,
            workspaces: vec![SavedWorkspace {
                base,
                name: None,
                layout: self.layout,
                trusted: false,
                agents: Vec::new(),
                browsers: Vec::new(),
                files: Vec::new(),
                panels: crate::panels::Panels::default(),
                separate: Vec::new(),
                remote: None,
            }],
            selected: Some(0),
            sidebar_hidden: false,
            sidebar_width: None,
            without_scratch: false,
        }
    }
}

/// One session of a pane.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SavedSession {
    pub(crate) folder: PathBuf,
    #[serde(default)]
    pub(crate) title: Option<String>,
    /// Whether its pane was the active one of its tab.
    #[serde(default)]
    pub(crate) focused: bool,
    /// The last rows of its history and screen, oldest first.
    #[serde(default)]
    pub(crate) rows: Vec<String>,
    /// Whether its input field was on (F209); none from before that was stored, which follows the settings.
    #[serde(default)]
    pub(crate) field: Option<bool>,
}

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
    /// Reads and decrypts the saved layout while AppKit builds the menus and installs the app delegate.
    static LOADING: RefCell<Option<std::thread::JoinHandle<Option<Saved>>>> = const { RefCell::new(None) };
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

/// The key; a self-test keeps its own beside the state, so it never asks for the keychain.
fn key(folder: &Path) -> Result<[u8; term_seal::KEY_LEN], term_seal::SealError> {
    #[cfg(feature = "selftest")]
    if std::env::var_os("TAPA_SELFTEST").is_some() {
        let path = folder.join("restore.key");
        if let Some(key) = std::fs::read(&path).ok().and_then(|bytes| bytes.try_into().ok()) {
            return Ok(key);
        }
        let key = term_seal::new_key()?;
        let _ = term_base::atomic_write::write(&path, &key);
        return Ok(key);
    }
    let _ = folder;
    term_seal::key()
}

/// The key that seals what the app keeps on disk (E17), the restore's and the editors' copies of unsaved text alike.
pub(crate) fn seal_key() -> Result<[u8; term_seal::KEY_LEN], term_seal::SealError> {
    key(&folder())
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

/// The final snapshot supersedes queued ones and must reach disk before the app can exit.
pub(crate) fn save_at_quit() {
    save();
    let state = SAVE.0.lock_ignoring_poison();
    drop(SAVE.1.wait_while(state, |state| state.running).ignoring_poison());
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
    let key = key(folder).map_err(|error| error.to_string())?;
    let sealed = term_seal::seal(&key, &plain).map_err(|error| error.to_string())?;
    term_base::atomic_write::write(path, &sealed).map_err(|error| error.to_string())
}

/// Starts reading the last layout before AppKit launches the first window.
pub(crate) fn prepare() {
    if app().config().restore.enabled {
        let loading = std::thread::Builder::new()
            .name("reading saved windows".into())
            .spawn(|| {
                term_base::priority::user_initiated();
                load()
            })
            .ok();
        LOADING.with(|slot| slot.replace(loading));
    }
}

/// Opens the windows stored when the app last quit; whether one opened.
pub(crate) fn reopen() -> bool {
    if !app().config().restore.enabled {
        return false;
    }
    let saved = LOADING
        .with(|slot| slot.take())
        .and_then(|loading| loading.join().ok())
        .unwrap_or_else(load);
    let Some(saved) = saved else { return false };
    for window in &saved.windows {
        Window::reopen(window);
    }
    !saved.windows.is_empty()
}

fn load() -> Option<Saved> {
    let folder = folder();
    load_from(&folder, || key(&folder))
}

/// The state stored in `folder`, opened with `key`; one that does not open is set aside, as the next save would write
/// over it and the key it needs, gone after a keychain reset, may come back.
fn load_from(
    folder: &Path,
    key: impl FnOnce() -> Result<[u8; term_seal::KEY_LEN], term_seal::SealError>,
) -> Option<Saved> {
    let path = folder.join(FILE);
    let saved = match std::fs::read(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => Err(error.to_string()),
        Ok(sealed) => key()
            .map_err(|error| error.to_string())
            .and_then(|key| term_seal::open(&key, &sealed).map_err(|error| error.to_string()))
            .and_then(|plain| read(&plain)),
    };
    let error = match saved {
        Ok(saved) => return Some(saved),
        Err(error) => error,
    };
    let kept = match set_aside(folder) {
        Ok(kept) => format!("kept as {}", kept.display()),
        Err(why) => format!("it could not be set aside: {why}"),
    };
    term_base::diag::report("restoring the windows", format!("{error}; {kept}"));
    None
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

fn read(plain: &[u8]) -> Result<Saved, String> {
    #[derive(Deserialize)]
    struct Version {
        version: u32,
    }
    #[derive(Deserialize)]
    struct SavedV1 {
        windows: Vec<SavedWindowV1>,
    }
    let Version { version } = serde_json::from_slice(plain).map_err(|error| error.to_string())?;
    match version {
        VERSION => serde_json::from_slice(plain).map_err(|error| error.to_string()),
        1 => {
            let old: SavedV1 = serde_json::from_slice(plain).map_err(|error| error.to_string())?;
            Ok(Saved {
                version: VERSION,
                windows: old.windows.into_iter().map(SavedWindowV1::migrated).collect(),
            })
        }
        _ => Err(format!("stored by a layout {version} this build does not read")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use term_panes::layout::{Node, Pane, WindowTab};

    #[test]
    fn a_save_before_shell_start_keeps_the_budgeted_history_for_next_time() {
        put_rows(42, vec!["old".into(), "newer".into(), "latest".into()]);
        assert_eq!(pending_rows(42, 3, 13), ["newer", "latest"]);
        assert_eq!(pending_rows(42, 1, 100), ["latest"]);
        assert!(pending_rows(42, 3, 6).is_empty());
        assert_eq!(take_rows(42), ["old", "newer", "latest"]);
        assert!(pending_rows(42, 3, 100).is_empty());
    }

    fn session(folder: &str, rows: &[&str]) -> SavedSession {
        SavedSession {
            folder: folder.into(),
            title: Some("✳ agent".into()),
            focused: false,
            rows: rows.iter().map(|row| (*row).to_string()).collect(),
            field: Some(true),
        }
    }

    fn split_tab() -> WindowTab<SavedSession> {
        WindowTab {
            root: Node::Split {
                side_by_side: true,
                children: vec![
                    Node::Pane(Pane {
                        documents: vec![session("/tmp", &["$ ls", "a b"])],
                        selected: 0,
                    }),
                    Node::Pane(Pane {
                        documents: vec![SavedSession {
                            focused: true,
                            ..session("/", &[])
                        }],
                        selected: 0,
                    }),
                ],
                shares: vec![0.3, 0.7],
            },
        }
    }

    #[test]
    fn workspaces_with_their_tabs_survive_the_round_trip_through_the_seal() {
        let saved = Saved {
            version: VERSION,
            windows: vec![SavedWindow {
                frame: Some([10.0, 20.0, 800.0, 600.0]),
                workspaces: vec![
                    SavedWorkspace {
                        base: "/tmp".into(),
                        name: Some("Scratch".into()),
                        layout: Layout {
                            tabs: vec![split_tab(), split_tab()],
                            selected: Some(1),
                        },
                        trusted: true,
                        agents: vec![SavedAgent {
                            at: 1,
                            session: "4f1c".into(),
                            selected: false,
                        }],
                        browsers: vec![SavedBrowser {
                            at: 3,
                            url: "http://localhost:5173/".into(),
                            selected: false,
                        }],
                        files: vec![SavedFile {
                            at: 4,
                            path: "/tmp/notes.md".into(),
                            selected: true,
                        }],
                        panels: crate::panels::Panels {
                            files: crate::panels::State { open: true },
                            git: crate::panels::State::default(),
                        },
                        separate: vec![SavedGroup {
                            tabs: vec![2],
                            frame: [900.0, 20.0, 700.0, 500.0],
                        }],
                        remote: Some(term_remote::Target {
                            host: "box".into(),
                            port: Some(2222),
                            user: Some("sven".into()),
                            folder: "app".into(),
                        }),
                    },
                    SavedWorkspace {
                        base: "/".into(),
                        name: None,
                        layout: Layout {
                            tabs: vec![split_tab()],
                            selected: Some(0),
                        },
                        trusted: false,
                        agents: Vec::new(),
                        browsers: Vec::new(),
                        files: Vec::new(),
                        panels: crate::panels::Panels::default(),
                        separate: Vec::new(),
                        remote: None,
                    },
                ],
                selected: Some(1),
                sidebar_hidden: true,
                sidebar_width: Some(260.0),
                without_scratch: true,
            }],
        };
        let key = [9u8; term_seal::KEY_LEN];
        let plain = serde_json::to_vec(&saved).unwrap();
        let sealed = term_seal::seal(&key, &plain).unwrap();
        let back = read(&term_seal::open(&key, &sealed).unwrap()).unwrap();
        assert_eq!(back, saved);
    }

    #[test]
    fn a_window_stored_before_workspaces_comes_back_as_one_workspace() {
        let old = serde_json::json!({
            "version": 1,
            "windows": [{
                "frame": [10.0, 20.0, 800.0, 600.0],
                "layout": { "tabs": [split_tab(), split_tab()], "selected": 1 },
            }],
        });
        let back = read(&serde_json::to_vec(&old).unwrap()).unwrap();
        let [window] = &back.windows[..] else {
            panic!("{back:?}")
        };
        let [workspace] = &window.workspaces[..] else {
            panic!("{window:?}")
        };
        assert_eq!(workspace.base, PathBuf::from("/"), "the active pane's folder");
        assert_eq!(workspace.layout.tabs.len(), 2);
        assert_eq!(workspace.layout.selected, Some(1));
        assert_eq!(window.selected, Some(0));
        assert!(!workspace.trusted, "a workspace is not trusted until the user says so");
        assert!(workspace.agents.is_empty());
    }

    #[test]
    fn a_window_stored_before_native_tabs_still_opens() {
        let old = serde_json::json!({
            "version": 2,
            "windows": [{
                "frame": [10.0, 20.0, 800.0, 600.0],
                "workspaces": [{
                    "base": "/tmp",
                    "layout": { "tabs": [split_tab()], "selected": 0 },
                }],
                "selected": 0,
                "sidebar_hidden": true,
            }],
        });
        let back = read(&serde_json::to_vec(&old).unwrap()).unwrap();
        let [window] = &back.windows[..] else {
            panic!("{back:?}")
        };
        assert!(window.sidebar_hidden);
        assert_eq!(window.sidebar_width, None, "the sidebar opens as wide as a new one");
        assert!(
            window.workspaces[0].separate.is_empty(),
            "every tab back in its workspace's group"
        );
    }

    #[test]
    fn a_window_with_only_its_terminal_keeps_its_frame_and_sidebar() {
        let saved = Saved {
            version: VERSION,
            windows: vec![SavedWindow {
                frame: Some([40.0, 60.0, 1200.0, 800.0]),
                workspaces: Vec::new(),
                selected: None,
                sidebar_hidden: true,
                sidebar_width: Some(300.0),
                without_scratch: true,
            }],
        };
        let back = read(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert_eq!(back, saved);
    }

    #[test]
    fn a_session_stored_before_its_field_was_follows_the_settings() {
        let old = serde_json::json!({ "folder": "/tmp", "rows": ["$ ls"] });
        let session: SavedSession = serde_json::from_value(old).unwrap();
        assert_eq!(session.field, None);
        let off = SavedSession {
            field: Some(false),
            ..session
        };
        let back: SavedSession = serde_json::from_slice(&serde_json::to_vec(&off).unwrap()).unwrap();
        assert_eq!(back.field, Some(false));
    }

    #[test]
    fn another_layout_is_not_read() {
        let plain = br#"{"version":99,"windows":[]}"#;
        assert!(read(plain).is_err());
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

        assert_eq!(load_from(&dir, new_key), None, "nothing stored yet");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        std::fs::write(dir.join(FILE), &sealed).unwrap();
        assert_eq!(load_from(&dir, || Ok(old_key)), Some(saved));
        assert!(dir.join(FILE).exists(), "a state that opens stays");

        for _ in 0..UNREADABLE_KEPT + 1 {
            std::fs::write(dir.join(FILE), &sealed).unwrap();
            assert_eq!(load_from(&dir, new_key), None);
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
            None
        );
        assert_eq!(
            std::fs::read(unreadable(5)).unwrap(),
            sealed,
            "a keychain that refuses sets it aside too"
        );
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
