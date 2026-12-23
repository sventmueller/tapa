//! The sessions of the stored agent tabs, looked up on the thread that reads the stored windows, so that the main thread
//! finds them in memory (E513 in Dango's docs/phase-34.md).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use ide_core::LockIgnoringPoison;
use ide_ui_agent::PastSession;

static FOUND: Mutex<Vec<(PathBuf, PastSession)>> = Mutex::new(Vec::new());

pub(super) fn look_up(saved: &ide_restore::Saved) {
    let workspaces = saved.windows.iter().flat_map(|window| &window.workspaces);
    let found = workspaces
        .flat_map(|workspace| workspace.agents.iter().map(|agent| (&workspace.base, &agent.session)))
        .filter_map(|(base, session)| Some((base.clone(), ide_ui_agent::past_session(base, session)?)))
        .collect();
    *FOUND.lock_ignoring_poison() = found;
}

/// The session `session` of the workspace at `base`, once if it was looked up, else as the disk says in time.
pub(crate) fn take(base: &Path, session: &str) -> Option<PastSession> {
    let known = {
        let mut found = FOUND.lock_ignoring_poison();
        let at = (found.iter()).position(|(folder, (_, resume))| folder == base && resume.session == session);
        at.map(|at| found.swap_remove(at).1)
    };
    known.or_else(|| ide_ui_agent::past_session_in_time(base, session))
}
