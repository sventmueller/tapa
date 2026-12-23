//! The iPhone companion: Dango's shared `ide-ui-companion` writes this Mac's workspaces, terminals and agent threads
//! to iCloud and carries out the iPhone's commands; the app answers what only it knows here.

use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ide_companion::{GitSummary, Status};
use ide_ui_common::workspace_host::{TabId, Workspace as Handle, WorkspaceId};
use ide_ui_companion::{Remote, Terminal, shown};
use ide_ui_terminal::TerminalView;
use ide_ui_workspaces::Status as Shown;
use objc2::MainThreadMarker;
use objc2::rc::Retained;

use crate::state::{app, try_app};
use crate::tab::Tab;
use crate::window::Window;
use crate::workspace::Workspace;

pub(crate) struct CompanionHost;

static HOST: CompanionHost = CompanionHost;

thread_local! {
    static STATE: OnceCell<Rc<ide_ui_companion::State>> = const { OnceCell::new() };
}

/// Once, as the app launched, before anything asks the link.
pub(crate) fn install() {
    ide_ui_companion::install(&HOST);
}

/// Once, shortly after the launch: starts the link if the settings turned it on.
pub(crate) fn launched(mtm: MainThreadMarker) {
    ide_ui_companion::launched(app().config().iphone.enabled, mtm);
}

/// The settings changed; turning the link on starts it, turning it off takes this Mac off the iPhone.
pub(crate) fn config_changed() {
    if let Some(app) = try_app() {
        ide_ui_companion::set_enabled(app.config().iphone.enabled);
    }
}

/// Whether this build carries the iCloud entitlements the link needs.
pub(crate) fn available() -> bool {
    ide_ui_companion::entitled()
}

/// What this Mac would publish to the iPhone now, for the self-test.
#[cfg(feature = "selftest")]
pub(crate) fn snapshot() -> ide_companion::Snapshot {
    use ide_ui_companion::StateHost as _;
    ide_ui_companion::snapshot(&HOST.state(), "Mac", "selftest")
}

/// Carries out `action` as if the iPhone had sent it to this Mac, for the self-test; gives the answers.
#[cfg(feature = "selftest")]
pub(crate) fn carry_out(action: &ide_companion::Action) -> Vec<String> {
    ide_ui_companion::carry_out_here("selftest", action)
}

fn find(workspace: Handle) -> Option<(Rc<Window>, Rc<Workspace>)> {
    crate::window::with_workspace(workspace.id())
}

fn tab_of(workspace: Handle, tab: TabId) -> Option<Rc<Tab>> {
    let (_, workspace) = find(workspace)?;
    workspace.tabs.borrow().get(tab)
}

/// Opens a terminal tab in `folder` of workspace `workspace` of `window`, which comes to the front, as the iPhone asks.
fn new_tab_at(window: &Rc<Window>, workspace: WorkspaceId, folder: PathBuf) -> Option<Rc<Tab>> {
    if window.is_quick() {
        return None;
    }
    if window
        .selected_workspace()
        .is_none_or(|selected| selected.id != workspace)
    {
        window.select_workspace(workspace);
    }
    window.new_tab_in(Some(folder));
    let selected = window
        .selected_workspace()
        .filter(|selected| selected.id == workspace)?;
    selected.selected_tab().filter(|tab| tab.terminal().is_some())
}

/// What a terminal session's state is, as the iPhone shows it.
fn status_of(status: Shown) -> Status {
    match status {
        Shown::Running => Status::Running,
        Shown::Waiting | Shown::Attention => Status::Waiting,
        Shown::Failed => Status::Failed,
        Shown::Idle | Shown::Succeeded | Shown::Ended => Status::Idle,
    }
}

impl ide_ui_companion::StateHost for CompanionHost {
    fn state(&self) -> Rc<ide_ui_companion::State> {
        STATE.with(|state| state.get_or_init(Rc::default).clone())
    }
    fn container(&self) -> &str {
        term_product::ICLOUD_CONTAINER
    }
}

impl ide_ui_companion::SidebarHost for CompanionHost {
    fn workspaces(&self) -> Vec<Handle> {
        let Some(app) = try_app() else {
            return Vec::new();
        };
        app.windows()
            .iter()
            .filter(|window| !window.is_quick())
            .flat_map(|window| window.workspaces())
            .map(|workspace| workspace.handle())
            .collect()
    }
    fn title(&self, workspace: Handle) -> String {
        find(workspace).map(|(_, w)| w.name()).unwrap_or_default()
    }
}

impl ide_ui_companion::PlacesHost for CompanionHost {
    fn remote(&self, workspace: Handle) -> Option<Remote> {
        let (_, workspace) = find(workspace)?;
        let machine = workspace.remote_machine()?;
        let target = machine.target();
        Some(Remote {
            base: machine.base.clone(),
            host: target.host,
            folder: target.folder,
        })
    }
}

impl ide_ui_companion::TerminalsHost for CompanionHost {
    fn terminals(&self, workspace: Handle) -> Vec<Terminal> {
        let Some((_, workspace)) = find(workspace) else {
            return Vec::new();
        };
        workspace
            .tabs()
            .into_iter()
            .filter_map(|tab| {
                let session = tab.terminal()?.session(tab.focused()?)?;
                let (status, detail) = match &session.running {
                    Some((command, _)) => (Status::Running, command.clone()),
                    None => (
                        status_of(session.status),
                        session.place().unwrap_or_else(|| shown(&session.folder)),
                    ),
                };
                Some(Terminal {
                    tab: tab.id,
                    title: tab.title(),
                    status,
                    detail,
                })
            })
            .collect()
    }
    fn terminal_view(&self, workspace: Handle, tab: TabId) -> Option<Retained<TerminalView>> {
        let (window, workspace) = find(workspace)?;
        let tab = workspace.tabs.borrow().get(tab)?;
        crate::window::wake(&window, &tab);
        tab.focused_view()
    }
    fn running(&self, workspace: Handle, tab: TabId) -> Option<String> {
        let tab = tab_of(workspace, tab)?;
        let session = tab.terminal()?.session(tab.focused()?)?;
        session.running.map(|(command, _)| command)
    }
    fn open_terminal(&self, workspace: Handle, cwd: &Path, command: Option<String>) -> Option<TabId> {
        let (window, _) = find(workspace)?;
        let tab = new_tab_at(&window, workspace.id(), cwd.to_path_buf())?;
        if let Some(command) = command
            && let Some(view) = tab.focused_view()
        {
            view.with_session(|session| session.type_bytes(format!("{command}\r").into_bytes()));
        }
        Some(tab.id)
    }
}

impl ide_ui_companion::SummariesHost for CompanionHost {
    fn git(&self, workspace: Handle) -> Option<GitSummary> {
        let git = ide_ui_git::summary(&crate::panels::git_state(), &workspace)?;
        let (ahead, behind) = git.ahead_behind.unwrap_or((0, 0));
        Some(GitSummary {
            branch: git.branch,
            changes: clamped(git.changed),
            ahead,
            behind,
            lines: git.lines.map(|(added, removed)| (clamped(added), clamped(removed))),
        })
    }
    fn unsaved_below(&self, root: &Path) -> Vec<PathBuf> {
        ide_ui_editor::unsaved_below(root)
    }
}

impl ide_ui_companion::TrustPolicyHost for CompanionHost {
    fn runs_untrusted(&self) -> bool {
        // Trust here only decides whether an agent loads the project's hooks, MCP servers and settings (E21).
        true
    }
}

impl ide_ui_companion::AccountsHost for CompanionHost {
    fn accounts(&self) -> Vec<ide_ui_companion::KeptAccounts> {
        if !crate::agent::accounts::enabled() {
            return Vec::new();
        }
        crate::window::toolbar::kept_accounts()
    }
    fn use_account(&self, harness: ide_session::accounts::Harness, id: &str) {
        crate::agent::accounts::activate(harness, id);
        crate::window::toolbar::refresh_accounts();
    }
    fn read_usage(&self, account: &ide_session::accounts::Account) {
        crate::window::toolbar::read_account_usage(&ide_ui_agent::state(), account);
    }
}

impl ide_ui_companion::ExtrasHost for CompanionHost {}

fn clamped(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terminal_waits_on_the_iphone_whenever_it_wants_the_user() {
        assert_eq!(status_of(Shown::Running), Status::Running);
        assert_eq!(status_of(Shown::Waiting), Status::Waiting);
        assert_eq!(status_of(Shown::Attention), Status::Waiting);
        assert_eq!(status_of(Shown::Failed), Status::Failed);
        for done in [Shown::Idle, Shown::Succeeded, Shown::Ended] {
            assert_eq!(status_of(done), Status::Idle);
        }
        assert_eq!(clamped(usize::MAX), u32::MAX);
    }
}
