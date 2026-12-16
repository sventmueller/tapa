//! Remote workspaces (E25) as the app shows them, and the app as `ide_ui_remote`'s host.

use std::path::Path;
use std::rc::Rc;

use ide_core::explain::Explained;
use ide_core::lane::Lane;
use ide_remote::State;
use ide_terminal::Program;
use ide_ui_common::workspace_host::WorkspaceId;
use ide_ui_remote::{Host, Passwords, Read, Remote};
use objc2::rc::Retained;
use objc2_app_kit::NSWindow;
use term_seal::secrets::{SecretError, SecretStore};

use crate::state::try_app;

struct AppHost;

impl Host for AppHost {
    fn by_token(&self, token: &str) -> Option<Rc<Remote>> {
        try_app()?.remotes.by_token(token)
    }

    fn of_folder(&self, folder: &Path) -> Option<Rc<Remote>> {
        of_folder(folder)
    }

    fn window_of(&self, base: &Path) -> Option<Retained<NSWindow>> {
        let app = try_app()?;
        let windows = app.windows();
        let owner = windows.iter().find(|window| {
            window
                .workspaces()
                .iter()
                .any(|workspace| workspace.remote_machine().is_some_and(|remote| remote.base == base))
        });
        owner.cloned().or_else(|| app.front())?.front_ns_window()
    }

    fn front_window(&self) -> Option<Retained<NSWindow>> {
        try_app()?.front()?.front_ns_window()
    }

    fn changed(&self) {
        crate::window::follow_agent_buttons();
        if let Some(app) = try_app() {
            let windows = app.windows();
            for window in windows {
                window.refresh();
            }
        }
    }

    fn resume(&self, remote: &Rc<Remote>) {
        let Some(app) = try_app() else { return };
        let windows = app.windows();
        for window in windows {
            for workspace in window.workspaces() {
                if !workspace.remote_machine().is_some_and(|own| Rc::ptr_eq(&own, remote)) {
                    continue;
                }
                for tab in workspace.tabs() {
                    let Some(terminal) = tab.terminal() else { continue };
                    for id in terminal.panes.sessions() {
                        if let Some(view) = ide_ui_terminal::find(id).filter(|view| view.has_exited()) {
                            crate::window::session::restart(&view);
                        }
                    }
                }
            }
        }
        ide_ui_agent::resume_in(&remote.base);
    }

    fn runs_there_changed(&self, remote: &Rc<Remote>) {
        ide_ui_git::trust_changed_in(&remote.base);
        ide_ui_editor::git_changed(&remote.base);
    }

    fn passwords(&self) -> &'static dyn Passwords {
        &Kept
    }

    fn keychain_lane(&self) -> &'static Lane {
        term_seal::keychain_lane()
    }

    fn ssh_hosts(&self) -> Vec<String> {
        ide_suggest::ssh_hosts(&ide_core::home())
    }

    fn ssh_options(&self) -> Vec<String> {
        #[cfg(feature = "selftest")]
        if let Some(options) = std::env::var_os("TAPA_REMOTE_SSH_OPTIONS") {
            return options
                .to_string_lossy()
                .split_whitespace()
                .map(str::to_string)
                .collect();
        }
        Vec::new()
    }
}

struct Kept;

impl Passwords for Kept {
    fn get(&self, account: &str) -> Read {
        secrets().get(account).map_err(explained)
    }

    fn set(&self, account: &str, password: &str) -> Result<(), Explained> {
        secrets().set(account, password).map_err(explained)
    }

    fn delete(&self, account: &str) -> Result<(), Explained> {
        secrets().delete(account).map_err(explained)
    }
}

fn explained(error: SecretError) -> Explained {
    Explained(error.to_string())
}

pub(crate) fn secrets() -> &'static dyn SecretStore {
    #[cfg(feature = "selftest")]
    {
        static MEMORY: std::sync::OnceLock<term_seal::secrets::Memory> = std::sync::OnceLock::new();
        MEMORY.get_or_init(term_seal::secrets::Memory::default)
    }
    #[cfg(not(feature = "selftest"))]
    {
        &term_seal::secrets::Keychain
    }
}

/// Once, at the start.
pub(crate) fn start() {
    ide_ui_remote::install(&AppHost);
    if let Some(app) = try_app() {
        app.remotes.start();
    }
}

fn of_folder(folder: &Path) -> Option<Rc<Remote>> {
    try_app()?.remotes.of_folder(folder)
}

pub(crate) fn terminal_program_for(folder: &Path) -> Option<Program> {
    let remote = of_folder(folder)?;
    let shell = ide_terminal::integration::remote_shell(&remote.target().folder);
    let (program, args) = remote.terminal_program(&shell);
    Some(Program::Command { program, args })
}

/// A path outside the folder there opens nothing, as no file of this Mac stands for it (E209, E210, E214).
pub(crate) fn open_in_copy(remote: &Remote, workspace: WorkspaceId, path: &Path) {
    let opened = remote.open_in_copy(path, move |here| crate::editor_tab::open_in(workspace, &here, false));
    if !opened {
        objc2_app_kit::NSBeep();
    }
}

/// The files there may have changed (E210).
pub(crate) fn sync(remote: Option<Rc<Remote>>, trigger: ide_ui_remote::Trigger) {
    if let Some(remote) = remote {
        remote.sync(trigger);
    }
}

/// Where `folder` is a remote workspace's copy: on its machine, in the folder it `reported` last (OSC 7) or else the
/// workspace's own.
pub(crate) fn place_of(folder: &Path, reported: Option<&Path>) -> Option<String> {
    of_folder(folder).map(|remote| remote.place(reported))
}

pub(crate) fn sidebar(remote: &Remote) -> ide_ui_workspaces::Remote {
    let target = remote.target();
    ide_ui_workspaces::Remote {
        account: target.account(),
        folder: target.folder.clone(),
        connection: match remote.state() {
            State::Connecting => ide_ui_workspaces::Connection::Connecting,
            State::Connected => ide_ui_workspaces::Connection::Connected,
            State::Closed | State::Disconnected(_) => ide_ui_workspaces::Connection::Disconnected,
            State::Failed(_) => ide_ui_workspaces::Connection::Failed,
        },
    }
}
