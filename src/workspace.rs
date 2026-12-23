//! A workspace (E20): a base folder with its tabs.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use ide_ui_common::workspace_host::{TabId, WorkspaceId};
use ide_workspaces::{Keyed, LastTab, Ordered, Policy, Trust};

use crate::tab::{Tab, TabContent};

/// How the app's windows and workspaces behave where the apps differ (E20, E21).
pub(crate) const POLICY: Policy = Policy {
    pinned_first: true,
    last_tab: LastTab::GivesWay,
    last_window_quits: true,
    switchable: false,
    trust: Trust::PerWorkspace,
};

pub(crate) struct Workspace {
    pub(crate) id: WorkspaceId,
    pub(crate) base: PathBuf,
    /// The window's Terminal: always first, never stored and never removed.
    pub(crate) scratch: bool,
    name: RefCell<Option<String>>,
    branch: RefCell<Option<String>>,
    /// Its agents then load the project's hooks, MCP servers and settings (E21).
    trusted: Cell<bool>,
    pub(crate) tabs: RefCell<Ordered<Tab>>,
    /// The file list and the Git panel (E22).
    pub(crate) panels: RefCell<crate::panels::Panels>,
    changes: Cell<usize>,
    /// The machine of a remote workspace, whose base is the read-only copy of its files on this Mac (E25, E207).
    remote: Option<Rc<ide_ui_remote::Remote>>,
}

impl Keyed for Workspace {
    type Id = WorkspaceId;

    fn key(&self) -> Self::Id {
        self.id
    }
}

impl Keyed for Tab {
    type Id = TabId;

    fn key(&self) -> Self::Id {
        self.id
    }
}

impl Workspace {
    pub(crate) fn new(id: WorkspaceId, base: PathBuf, name: Option<String>) -> Workspace {
        Workspace {
            id,
            scratch: false,
            base,
            name: RefCell::new(name.filter(|name| !name.trim().is_empty())),
            branch: RefCell::new(None),
            trusted: Cell::new(false),
            tabs: RefCell::new(Ordered::new()),
            panels: RefCell::new(crate::panels::Panels::default()),
            changes: Cell::new(0),
            remote: None,
        }
    }

    pub(crate) fn remote(id: WorkspaceId, remote: Rc<ide_ui_remote::Remote>, name: Option<String>) -> Workspace {
        Workspace {
            remote: Some(remote.clone()),
            ..Workspace::new(id, remote.base.clone(), name)
        }
    }

    pub(crate) fn remote_machine(&self) -> Option<Rc<ide_ui_remote::Remote>> {
        self.remote.clone()
    }

    pub(crate) fn scratch(id: WorkspaceId, base: PathBuf) -> Workspace {
        Workspace {
            scratch: true,
            ..Workspace::new(id, base, None)
        }
    }

    pub(crate) fn name(&self) -> String {
        if self.scratch {
            return splat_i18n::t("Terminal").to_string();
        }
        self.custom_name().unwrap_or_else(|| match &self.remote {
            Some(remote) => remote.target().folder_name(),
            None => ide_ui_workspaces::model::folder_name(&self.base, &ide_core::home()),
        })
    }

    pub(crate) fn custom_name(&self) -> Option<String> {
        self.name.borrow().clone()
    }

    /// An empty name gives it its folder's again.
    pub(crate) fn rename(&self, name: &str) {
        if self.scratch {
            return;
        }
        *self.name.borrow_mut() = ide_workspaces::windows::clean_name(name);
    }

    pub(crate) fn is_trusted(&self) -> bool {
        self.trusted.get()
    }

    /// Its Git panel and its agents start again under the new trust (E16, E21).
    pub(crate) fn set_trusted(&self, trusted: bool) {
        if self.trusted.replace(trusted) != trusted {
            ide_ui_git::trust_changed(&self.handle());
            ide_ui_agent::trust_changed(&self.handle());
        }
    }

    pub(crate) fn handle(&self) -> ide_ui_common::workspace_host::Workspace {
        ide_ui_common::workspace_host::Workspace::new(self.id)
    }

    pub(crate) fn set_changes(&self, count: usize) -> bool {
        self.changes.replace(count) != count
    }

    /// Has the branch read again, which then shows by itself.
    pub(crate) fn refresh_branch(&self) {
        // A remote workspace's repository is on its server; a look here could only find one above its copy (E212).
        if self.remote.is_none() {
            crate::branches::follow_workspace(self.id, self.base.clone());
        }
    }

    pub(crate) fn set_branch(&self, branch: Option<String>) -> bool {
        self.branch.replace(branch.clone()) != branch
    }

    pub(crate) fn tabs(&self) -> Vec<Rc<Tab>> {
        self.tabs.borrow().items().to_vec()
    }

    pub(crate) fn select_tab(&self, id: TabId) {
        self.tabs.borrow_mut().select(id);
    }

    pub(crate) fn selected_tab(&self) -> Option<Rc<Tab>> {
        self.tabs.borrow().selected()
    }

    pub(crate) fn tab_of_view(&self, view: u64) -> Option<Rc<Tab>> {
        self.tabs.borrow().items().iter().find(|tab| tab.holds(view)).cloned()
    }

    pub(crate) fn busy(&self) -> Vec<String> {
        self.tabs().iter().flat_map(|tab| tab.busy()).collect()
    }

    pub(crate) fn entry(&self) -> ide_ui_workspaces::Workspace {
        ide_ui_workspaces::Workspace {
            id: self.id.get(),
            name: self.name(),
            base: self.base.clone(),
            branch: self.branch.borrow().clone(),
            tabs: self.tabs().iter().map(|tab| tab.entry()).collect(),
            trusted: self.is_trusted(),
            fixed: self.scratch,
            panels: self.panels.borrow().open(),
            changes: self.changes.get(),
            remote: self.remote.as_ref().map(|remote| crate::remote::sidebar(remote)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workspace_is_named_by_the_user_or_after_its_folder_and_the_terminal_keeps_its_name() {
        let workspace = Workspace::new(WorkspaceId::new(2), PathBuf::from("/nowhere/tapa"), Some("  ".into()));
        assert_eq!(workspace.custom_name(), None, "a blank name is none");
        assert_eq!(workspace.name(), "tapa");
        workspace.rename("Terminal app");
        assert_eq!(workspace.name(), "Terminal app");
        workspace.rename("");
        assert_eq!(
            workspace.custom_name(),
            None,
            "an empty name gives it its folder's again"
        );
        let scratch = Workspace::scratch(WorkspaceId::new(1), PathBuf::from("/nowhere/home"));
        scratch.rename("Mine");
        assert_eq!(scratch.custom_name(), None);
        assert!(scratch.scratch && !workspace.scratch);
    }

    #[test]
    fn its_row_shows_name_changes_and_that_it_is_the_terminal() {
        let workspace = Workspace::scratch(WorkspaceId::new(1), PathBuf::from("/nowhere/home"));
        assert!(workspace.set_changes(3));
        assert!(!workspace.set_changes(3), "the same count changes nothing");
        workspace.refresh_branch();
        let row = workspace.entry();
        assert_eq!((row.id, row.changes, row.fixed, row.trusted), (1, 3, true, false));
        assert!(row.tabs.is_empty() && row.remote.is_none() && row.branch.is_none());
        assert!(workspace.tabs().is_empty() && workspace.busy().is_empty());
        assert!(workspace.selected_tab().is_none() && workspace.tab_of_view(5).is_none());
        assert_eq!(workspace.handle().id().get(), 1);
    }
}
