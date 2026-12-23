//! A window's workspaces (E20) as the user deals with them.

use std::path::PathBuf;
use std::rc::Rc;

use block2::RcBlock;
use ide_core::guarded;
use ide_ui_common::alert::{Alert, Role};
use ide_ui_common::util::ns;
use ide_ui_common::workspace_host::{TabKind, WorkspaceId};
use ide_ui_workspaces::RowAction;
use objc2::rc::Retained;
use objc2_app_kit::{NSModalResponse, NSModalResponseOK, NSOpenPanel, NSWindow};
use objc2_foundation::NSURL;
use splat_i18n::t;

use super::{Window, session};
use crate::state::app;
use crate::workspace::Workspace;

impl Window {
    pub(super) fn add_scratch(&self) -> Rc<Workspace> {
        let app = app();
        let base = session::start_folder(&app.config(), None, false);
        self.workspaces.add_scratch(WorkspaceId::new(app.next_id()), base)
    }

    pub(super) fn add_workspace(&self, base: PathBuf, name: Option<String>) -> Rc<Workspace> {
        self.workspaces.add(WorkspaceId::new(app().next_id()), base, name)
    }

    /// Asks where a new workspace works: a folder on this Mac or another machine (E25).
    pub(crate) fn new_workspace(&self) {
        if self.is_quick() {
            objc2_app_kit::NSBeep();
            return;
        }
        let Some(ns_window) = self.front_ns_window() else {
            return;
        };
        let id = self.id();
        Alert::new(self.mtm, t("Wo arbeitet der neue Arbeitsbereich?"))
            .button(t("Ordner auf diesem Mac …"), Role::Plain)
            .button(t("Entfernter Rechner …"), Role::Plain)
            .button(t("Abbrechen"), Role::CancelOnEscape)
            .sheet(&ns_window, move |response| {
                // The next sheet waits until this one has gone.
                ide_core::main_soon(move || {
                    let Some(window) = crate::window::by_id(id) else {
                        return;
                    };
                    if response == objc2_app_kit::NSAlertFirstButtonReturn {
                        window.new_local_workspace();
                    } else if response == objc2_app_kit::NSAlertSecondButtonReturn {
                        window.new_remote_workspace();
                    }
                });
            });
    }

    pub(crate) fn new_remote_workspace(&self) {
        let Some(ns_window) = self.front_ns_window() else {
            return;
        };
        let id = self.id();
        app().remotes.ask(&ns_window, None, move |target, password| {
            if let Some(window) = crate::window::by_id(id) {
                if !password.is_empty() {
                    app().remotes.keep_password(&target, &password);
                }
                window.open_remote_workspace(target);
            }
        });
    }

    pub(super) fn open_remote_workspace(self: &Rc<Self>, target: ide_remote::Target) {
        if let Some(workspace) = self.workspaces.on_machine(&target) {
            return self.select_workspace(workspace.id);
        }
        let app = app();
        let remote = app.remotes.create(target);
        remote.connect();
        let workspace = Rc::new(Workspace::remote(WorkspaceId::new(app.next_id()), remote, None));
        self.workspaces.insert(workspace.clone());
        self.select_workspace(workspace.id);
        crate::restore::save();
    }

    pub(super) fn new_local_workspace(&self) {
        let Some(ns_window) = self.front_ns_window() else {
            return;
        };
        let panel = NSOpenPanel::openPanel(self.mtm);
        panel.setCanChooseDirectories(true);
        panel.setCanChooseFiles(false);
        panel.setAllowsMultipleSelection(false);
        panel.setCanCreateDirectories(true);
        panel.setMessage(Some(&ns(t(
            "Der Ordner des Arbeitsbereichs, in dem seine Tabs starten.",
        ))));
        let start = self
            .selected_workspace()
            .map_or_else(default_base, |workspace| workspace.base.clone());
        panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&ns(&start.to_string_lossy()))));
        let chosen = panel.clone();
        let id = self.id();
        let handler = RcBlock::new(move |response: NSModalResponse| {
            guarded((), || {
                if response != NSModalResponseOK {
                    return;
                }
                let Some(path) = chosen.URL().and_then(|url| url.path()) else {
                    return;
                };
                if let Some(window) = crate::window::by_id(id) {
                    window.open_workspace(PathBuf::from(path.to_string()));
                }
            });
        });
        panel.beginSheetModalForWindow_completionHandler(&ns_window, &handler);
    }

    pub(crate) fn open_workspace(self: &Rc<Self>, base: PathBuf) {
        crate::recent::used(&base);
        if let Some(workspace) = self.workspaces.in_folder(&base) {
            return self.select_workspace(workspace.id);
        }
        let workspace = self.add_workspace(base, None);
        self.select_workspace(workspace.id);
        crate::restore::save();
    }

    pub(crate) fn select_workspace(self: &Rc<Self>, id: WorkspaceId) {
        let replacing = self.frames.last_key();
        self.show_workspace(id, replacing.or_else(|| self.front_frame()));
        self.focus_active();
    }

    pub(crate) fn step_workspace(self: &Rc<Self>, step: isize) {
        if let Some(id) = self.workspaces.step(step) {
            self.select_workspace(id);
        }
    }

    pub(crate) fn rename_workspace(&self, id: Option<WorkspaceId>) {
        let Some(id) = id.or_else(|| self.workspaces.selected_id()) else {
            return;
        };
        if let Some(frame) = self.front_frame() {
            frame.sidebar.begin_rename(id.get());
        }
    }

    /// An empty name gives it its folder's again.
    pub(crate) fn set_workspace_name(&self, id: WorkspaceId, name: &str) {
        if let Some(workspace) = self.workspaces.get(id) {
            workspace.rename(name);
        }
        self.refresh();
        crate::restore::save();
    }

    pub(super) fn move_workspace(&self, id: WorkspaceId, index: usize) {
        if self.workspaces.move_row(id, index) {
            self.refresh();
            crate::restore::save();
        }
    }

    pub(crate) fn row_action(self: &Rc<Self>, id: WorkspaceId, action: RowAction) {
        match action {
            RowAction::NewTab => {
                self.select_workspace(id);
                self.new_tab();
            }
            RowAction::Rename => self.rename_workspace(Some(id)),
            RowAction::Close => self.close_workspace(id),
            RowAction::ToggleTrust => {
                if let Some(workspace) = self.workspaces.get(id) {
                    workspace.set_trusted(!workspace.is_trusted());
                }
                self.refresh();
            }
            RowAction::Reconnect => {
                if let Some(remote) = self.workspaces.remote_of(id) {
                    remote.connect();
                }
            }
            RowAction::Disconnect => {
                if let Some(remote) = self.workspaces.remote_of(id) {
                    remote.disconnect();
                }
            }
            RowAction::EditConnection => {
                if let (Some(remote), Some(ns_window)) = (self.workspaces.remote_of(id), self.front_ns_window()) {
                    edit_connection(&remote, &ns_window);
                }
            }
        }
    }

    /// Trusts the selected workspace, or takes the trust back (E21).
    pub(crate) fn toggle_trust(self: &Rc<Self>) {
        if let Some(workspace) = self.selected_workspace() {
            self.row_action(workspace.id, RowAction::ToggleTrust);
        }
    }
}

pub(super) fn front_editor(workspaces: &super::Workspaces) -> Option<Retained<objc2_app_kit::NSTextView>> {
    let workspace = workspaces.selected()?;
    let tab = workspace.selected_tab()?;
    tab.as_hosted().filter(|hosted| hosted.kind() == TabKind::File)?;
    ide_ui_editor::editor_of_tab(&workspace.handle(), tab.id).map(Retained::into_super)
}

fn edit_connection(remote: &Rc<ide_ui_remote::Remote>, ns_window: &NSWindow) {
    let weak = Rc::downgrade(remote);
    app()
        .remotes
        .ask(ns_window, Some(&remote.target()), move |target, password| {
            if !password.is_empty() {
                app().remotes.keep_password(&target, &password);
            }
            if let Some(remote) = weak.upgrade() {
                remote.retarget(target);
            }
            crate::restore::save();
        });
}

fn default_base() -> PathBuf {
    let config = app().config();
    session::start_folder(&config, None, false)
}
