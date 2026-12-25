//! The file list and the Git panel of a workspace (E22), at most one shown in the sidebar in place of the workspaces.
//! A view lives in one window only, so a panel's view moves to the sidebar of the tab window that takes the keyboard.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use ide_ui_common::workspace_host::{TabKind, Workspace as Handle, WorkspaceId};
use ide_ui_workspaces::Panel;
use splat_i18n::tf;

use crate::state::try_app;

/// The panel a workspace shows, if any.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Panels(Option<Panel>);

impl From<ide_restore::SavedPanels> for Panels {
    /// The file list where an older restore left both open.
    fn from(saved: ide_restore::SavedPanels) -> Panels {
        Panels(if saved.files.open {
            Some(Panel::Files)
        } else {
            saved.git.open.then_some(Panel::Git)
        })
    }
}

impl From<Panels> for ide_restore::SavedPanels {
    fn from(panels: Panels) -> ide_restore::SavedPanels {
        let saved = |panel| ide_restore::SavedPanel {
            open: panels.is_open(panel),
        };
        ide_restore::SavedPanels {
            files: saved(Panel::Files),
            git: saved(Panel::Git),
        }
    }
}

impl Panels {
    pub(crate) fn shown(self) -> Option<Panel> {
        self.0
    }

    pub(crate) fn open(self) -> Vec<Panel> {
        self.0.into_iter().collect()
    }

    pub(crate) fn is_open(self, panel: Panel) -> bool {
        self.0 == Some(panel)
    }

    pub(crate) fn set_open(&mut self, panel: Panel, open: bool) {
        if open {
            self.0 = Some(panel);
        } else if self.is_open(panel) {
            self.0 = None;
        }
    }
}

/// As Dango names its panels.
pub(crate) fn title(panel: Panel, name: &str) -> String {
    match panel {
        Panel::Files => tf("Dateien: {}", &[name]),
        Panel::Git => "Git".to_string(),
    }
}

pub(crate) fn accessory(workspace: &Handle, panel: Panel) -> Option<objc2::rc::Retained<objc2_app_kit::NSView>> {
    match panel {
        Panel::Files => ide_ui_files::panel_accessory(&crate::files::state(), workspace),
        Panel::Git => ide_ui_git::panel_accessory(workspace),
    }
}

/// Built the first time; the file list's starts its watcher.
pub(crate) fn view(workspace: &Handle, panel: Panel) -> Option<objc2::rc::Retained<objc2_app_kit::NSView>> {
    match panel {
        Panel::Files => ide_ui_files::panel_view(&crate::files::state(), workspace),
        Panel::Git => ide_ui_git::panel_view(workspace),
    }
}

/// The Git panel stays while the workspace is open, as the toolbar's branch and the count on its symbol read it.
pub(crate) fn closed(workspace: &Handle, panel: Panel) {
    if panel == Panel::Files {
        ide_ui_files::detach(&crate::files::state(), workspace);
    }
}

/// The Git panels' state, from which the iPhone companion reads a workspace's branch and changes.
pub(crate) fn git_state() -> Rc<ide_ui_git::State> {
    GIT_STATE.with(Rc::clone)
}

pub(crate) fn workspace_closed(workspace: &Handle) {
    ide_ui_files::detach(&crate::files::state(), workspace);
    GIT_STATE.with(|state| ide_ui_git::detach(state, workspace));
}

struct GitHost;

static GIT: GitHost = GitHost;

thread_local! {
    static GIT_STATE: Rc<ide_ui_git::State> = Rc::new(ide_ui_git::State::default());
}

const GIT_VIEWS_KEPT: Duration = Duration::from_secs(120);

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

    fn resolve_conflicts(&self, workspace: WorkspaceId, path: &Path) {
        crate::editor_tab::open_in(workspace, path, false);
        ide_ui_editor::with_opened(&Handle::new(workspace), path, ide_ui_editor::resolve_git_conflicts);
    }

    fn askpass_program(&self) -> Option<PathBuf> {
        std::env::current_exe().ok()
    }

    fn kept_password(&self, account: &str, then: Box<dyn FnOnce(Option<String>) + Send>) {
        crate::git_passwords::read(account, then);
    }

    fn keep_password(&self, account: &str, password: Option<String>) {
        crate::git_passwords::write(account, password);
    }

    fn web_link(&self, url: &str, commit: &str, lines: Option<(&str, usize, usize)>) -> Option<String> {
        let repo = ide_git::permalink::WebRepo::of(url, &[])?;
        Some(match lines {
            Some((path, first, last)) => repo.lines(commit, path, first, last),
            None => repo.commit(commit),
        })
    }

    fn show_panel(&self, workspace: WorkspaceId) {
        if let Some(window) = window_of(workspace) {
            window.set_panel_open(workspace, Panel::Git, true);
        }
    }

    fn set_change_count(&self, workspace: WorkspaceId, count: usize) {
        if let Some(window) = window_of(workspace) {
            window.set_change_count(workspace, count);
            // The iPhone shows the branch, changes and ahead/behind of the last read, which only this call reports.
            ide_ui_companion::changed();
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

/// Once, before the first window opens.
pub(crate) fn install() {
    ide_ui_git::install(&GIT);
}

fn window_of(workspace: WorkspaceId) -> Option<Rc<crate::window::Window>> {
    crate::window::with_workspace(workspace).map(|(window, _)| window)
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
        panels.set_open(Panel::Git, false);
        assert_eq!(panels.shown(), Some(Panel::Files), "the other one was not open");
        panels.set_open(Panel::Files, false);
        assert_eq!(panels.shown(), None);
    }

    #[test]
    fn the_panel_shown_comes_back_from_what_was_stored() {
        use ide_restore::{SavedPanel, SavedPanels};
        for shown in [None, Some(Panel::Files), Some(Panel::Git)] {
            assert_eq!(Panels::from(SavedPanels::from(Panels(shown))).shown(), shown);
        }
        let both = SavedPanels {
            files: SavedPanel { open: true },
            git: SavedPanel { open: true },
        };
        assert_eq!(Panels::from(both).shown(), Some(Panel::Files));
    }

    #[test]
    fn links_lead_to_the_remotes_pages_and_none_to_an_unknown_host() {
        use ide_ui_git::Host as _;
        assert_eq!(
            GIT.web_link("git@github.com:acme/widget.git", "abc123", Some(("src/a b.rs", 3, 5))),
            Some("https://github.com/acme/widget/blob/abc123/src/a%20b.rs#L3-L5".into())
        );
        assert_eq!(
            GIT.web_link("https://gitlab.example.com/team/app.git", "abc123", None),
            Some("https://gitlab.example.com/team/app/-/commit/abc123".into())
        );
        assert_eq!(GIT.web_link("ssh://git@example.invalid/repo.git", "abc123", None), None);
    }
}
