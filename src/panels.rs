//! The file list and the Git panel of a workspace (E22): which of them shows in the sidebar in place of the
//! workspaces while the workspace is selected, kept per workspace and restored with it; and the app as the Git panels'
//! host.
//!
//! Each workspace has one view per panel, built by its crate; it shows in the sidebar of the window the user works in
//! and moves to the next one's as another tab window takes the keyboard, since a view lives in one window only.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use ide_ui_common::workspace_host::{TabKind, Workspace as Handle, WorkspaceId};
use ide_ui_workspaces::Panel;
use splat_i18n::tf;

use crate::state::try_app;

/// One panel of a workspace: whether it shows.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct State {
    pub(crate) open: bool,
}

/// The two panels of a workspace, of which at most one shows.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Panels {
    pub(crate) files: State,
    pub(crate) git: State,
}

impl From<ide_restore::SavedPanels> for Panels {
    fn from(saved: ide_restore::SavedPanels) -> Panels {
        Panels {
            files: State { open: saved.files.open },
            git: State { open: saved.git.open },
        }
    }
}

impl From<Panels> for ide_restore::SavedPanels {
    fn from(panels: Panels) -> ide_restore::SavedPanels {
        ide_restore::SavedPanels {
            files: ide_restore::SavedPanel {
                open: panels.files.open,
            },
            git: ide_restore::SavedPanel { open: panels.git.open },
        }
    }
}

impl Panels {
    fn state(&mut self, panel: Panel) -> &mut State {
        match panel {
            Panel::Files => &mut self.files,
            Panel::Git => &mut self.git,
        }
    }

    fn get(&self, panel: Panel) -> State {
        match panel {
            Panel::Files => self.files,
            Panel::Git => self.git,
        }
    }

    /// The panel that shows; the file list where an older restore left both open.
    pub(crate) fn shown(&self) -> Option<Panel> {
        Panel::ALL.into_iter().find(|panel| self.get(*panel).open)
    }

    /// The panel that shows, as a list.
    pub(crate) fn open(&self) -> Vec<Panel> {
        self.shown().into_iter().collect()
    }

    pub(crate) fn is_open(&self, panel: Panel) -> bool {
        self.shown() == Some(panel)
    }

    /// Shows `panel` in place of the other, or neither.
    pub(crate) fn set_open(&mut self, panel: Panel, open: bool) {
        if open {
            for other in Panel::ALL {
                self.state(other).open = false;
            }
        }
        self.state(panel).open = open;
    }
}

/// The title of `panel` of the workspace named `name`, as Dango names its panels.
pub(crate) fn title(panel: Panel, name: &str) -> String {
    match panel {
        Panel::Files => tf("Dateien: {}", &[name]),
        Panel::Git => "Git".to_string(),
    }
}

/// The buttons at the end of the title row of `panel` of `workspace`, once its view is built.
pub(crate) fn accessory(workspace: &Handle, panel: Panel) -> Option<objc2::rc::Retained<objc2_app_kit::NSView>> {
    match panel {
        Panel::Files => ide_ui_files::panel_accessory(&crate::files::state(), workspace),
        Panel::Git => ide_ui_git::panel_accessory(workspace),
    }
}

/// The view of `panel` of `workspace`, built the first time; the file list's start its watcher.
pub(crate) fn view(workspace: &Handle, panel: Panel) -> Option<objc2::rc::Retained<objc2_app_kit::NSView>> {
    match panel {
        Panel::Files => ide_ui_files::panel_view(&crate::files::state(), workspace),
        Panel::Git => ide_ui_git::panel_view(workspace),
    }
}

/// Lets go of the view of `panel` of `workspace` as it closes: the file list with its watcher. The Git panel stays
/// while the workspace is open, as the toolbar's branch and the count on its symbol read it; it watches nothing.
pub(crate) fn closed(workspace: &Handle, panel: Panel) {
    if panel == Panel::Files {
        ide_ui_files::detach(&crate::files::state(), workspace);
    }
}

/// Lets go of both panels of `workspace`, which closed.
pub(crate) fn workspace_closed(workspace: &Handle) {
    ide_ui_files::detach(&crate::files::state(), workspace);
    GIT_STATE.with(|state| ide_ui_git::detach(state, workspace));
}

/// The app as the Git panels' host.
struct GitHost;

static GIT: GitHost = GitHost;

thread_local! {
    static GIT_STATE: Rc<ide_ui_git::State> = Rc::new(ide_ui_git::State::default());
}

/// How long a Git panel's views stay built while it is out of view.
const GIT_VIEWS_KEPT: Duration = Duration::from_secs(120);

/// `GIT_VIEWS_KEPT`, which the self-test shortens with `TAPA_SELFTEST_AWAY_MS`.
fn git_views_kept() -> Duration {
    #[cfg(feature = "selftest")]
    if let Some(ms) = std::env::var("TAPA_SELFTEST_AWAY_MS")
        .ok()
        .and_then(|ms| ms.parse().ok())
    {
        return Duration::from_millis(ms);
    }
    GIT_VIEWS_KEPT
}

impl ide_ui_git::Host for GitHost {
    fn state(&self) -> Rc<ide_ui_git::State> {
        GIT_STATE.with(Rc::clone)
    }

    fn style(&self) -> ide_ui_git::Style {
        ide_ui_git::Style {
            toolbar_id: crate::window::toolbar::BRANCH,
            runs_untrusted: true,
            on_demand: true,
            keeps_views: Some(git_views_kept()),
            untracked: ide_git::Untracked::Folders,
            header_always: true,
            stacked_commit_row: true,
            explanation_width: 180.0,
            diff_tab: TabKind::File,
            new_worktrees: true,
        }
    }

    fn diff_font_size(&self) -> f64 {
        ide_ui_common::ui_size::scaled(ide_ui_common::style::CODE)
    }

    fn unsaved_below(&self, root: &Path) -> Vec<PathBuf> {
        ide_ui_editor::unsaved_below(root)
    }

    fn save_below(&self, root: &Path, then: Box<dyn FnOnce(bool)>) {
        ide_ui_editor::save_below(root, then);
    }

    fn check_disk_below(&self, root: &Path) {
        ide_ui_editor::check_disk_below(root);
    }

    fn place(&self, root: &Path) -> ide_git::Where {
        ide_ui_remote::git_place(root)
    }

    fn ask_run_there(&self, root: &Path) {
        ide_ui_remote::ask_run_there(root);
    }

    fn head_moved(&self, root: &Path) {
        ide_ui_editor::git_changed(root);
    }

    fn show_panel(&self, workspace: WorkspaceId) {
        if let Some(window) = window_of(workspace) {
            window.set_panel_open(workspace.get(), Panel::Git, true);
        }
    }

    fn set_change_count(&self, workspace: WorkspaceId, count: usize) {
        if let Some(window) = window_of(workspace) {
            window.set_change_count(workspace.get(), count);
        }
    }

    fn open_workspace(&self, path: &Path) {
        let Some(app) = try_app() else { return };
        match app.front() {
            Some(window) => window.open_workspace(path.to_path_buf()),
            None => crate::window::Window::open(None, None).open_workspace(path.to_path_buf()),
        }
    }
}

/// Hands the Git panels their host; once, before the first window opens.
pub(crate) fn install() {
    ide_ui_git::install(&GIT);
}

/// The window that holds workspace `workspace`.
fn window_of(workspace: WorkspaceId) -> Option<Rc<crate::window::Window>> {
    let app = try_app()?;
    let windows = app.windows.borrow();
    windows
        .iter()
        .find(|window| window.workspaces().iter().any(|own| own.id == workspace.get()))
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_panel_shows_at_a_time() {
        let mut panels = Panels::default();
        assert_eq!(panels.shown(), None);
        panels.set_open(Panel::Git, true);
        assert_eq!(panels.open(), [Panel::Git]);
        panels.set_open(Panel::Files, true);
        assert_eq!(
            panels.shown(),
            Some(Panel::Files),
            "the file list takes the Git panel's place"
        );
        assert!(!panels.is_open(Panel::Git));
        panels.set_open(Panel::Files, false);
        assert_eq!(panels.shown(), None);
    }
}
