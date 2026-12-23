//! Reads the branches of sessions and workspaces off the main thread, as `.git` may lie on a slow or evicted volume.

use std::path::PathBuf;

use ide_core::lane::Lane;
use ide_ui_common::workspace_host::WorkspaceId;

/// One worker, so the answers come in the order they were asked for and the latest one stays; room for every tab and
/// workspace of a restored session at once.
static LANE: Lane = Lane::with_start("branches", 1, 4096, ide_core::priority::utility);

/// Has the session of `view`, whose shell is in `folder`, show its branch once it is read.
pub(crate) fn follow_session(view: u64, folder: PathBuf) {
    read(folder, move |folder, branch| {
        let Some(window) = crate::state::try_app().and_then(|app| app.window_of_view(view)) else {
            return;
        };
        let tab = window.tab_of_view(view);
        if tab
            .as_deref()
            .and_then(crate::tab::Tab::terminal)
            .is_some_and(|terminal| terminal.set_branch(view, &folder, branch))
        {
            window.refresh_soon();
        }
    });
}

/// Has the workspace show the branch of its base folder once it is read.
pub(crate) fn follow_workspace(workspace: WorkspaceId, base: PathBuf) {
    read(base, move |_, branch| {
        if let Some((window, workspace)) = crate::window::with_workspace(workspace)
            && workspace.set_branch(branch)
        {
            window.refresh_soon();
        }
    });
}

fn read(folder: PathBuf, then: impl FnOnce(PathBuf, Option<String>) + Send + 'static) {
    let asked = LANE.try_run(move || {
        let branch = ide_ui_workspaces::git::branch(&folder);
        ide_core::main_soon(move || then(folder, branch));
    });
    if let Err(refused) = asked {
        ide_core::diag::report("reading a branch", format!("{refused:?}"));
    }
}
