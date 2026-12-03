//! A workspace (E20): a base folder with its tabs, one of them in front, in the ordered list of `ide_workspaces` that
//! holds both a window's workspaces and a workspace's tabs.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use ide_ui_common::workspace_host::{TabId, WorkspaceId};
use ide_workspaces::{Keyed, LastTab, Ordered, Policy, Trust};

use crate::tab::{Tab, TabContent};

/// How the app's windows and workspaces behave where the apps differ: the Terminal is each window's pinned first
/// workspace, a workspace without tabs gives way, the last window quits the app, workspaces are always on, and trust
/// is kept per workspace (E20, E21).
pub(crate) const POLICY: Policy = Policy {
    pinned_first: true,
    last_tab: LastTab::GivesWay,
    last_window_quits: true,
    switchable: false,
    trust: Trust::PerWorkspace,
};

/// A base folder with its tabs.
pub(crate) struct Workspace {
    pub(crate) id: u64,
    pub(crate) base: PathBuf,
    /// Whether it is the window's Terminal: always first, started anew with an empty terminal in the settings'
    /// folder, never stored and never removed; the others stay until the user removes them.
    pub(crate) scratch: bool,
    /// The name the user gave it; without one, the base folder's.
    name: RefCell<Option<String>>,
    branch: RefCell<Option<String>>,
    /// Whether the user trusts it, so that its agents load the project's hooks, MCP servers and settings (E21).
    trusted: Cell<bool>,
    pub(crate) tabs: RefCell<Ordered<Tab>>,
    /// The file list and the Git panel in its sidebar entry (E22).
    pub(crate) panels: RefCell<crate::panels::Panels>,
    /// How many files of its repository have changes, as its Git panel counted them last.
    changes: Cell<usize>,
    /// The machine of a remote workspace, whose base is the read-only copy of its files on this Mac (E25, E207).
    remote: Option<Rc<ide_ui_remote::Remote>>,
}

impl Keyed for Workspace {
    type Id = WorkspaceId;

    fn key(&self) -> Self::Id {
        WorkspaceId::new(self.id)
    }
}

impl Keyed for Tab {
    type Id = TabId;

    fn key(&self) -> Self::Id {
        TabId::new(self.id)
    }
}

impl Workspace {
    /// A workspace without tabs in `base`, named `name` or after its folder.
    pub(crate) fn new(id: u64, base: PathBuf, name: Option<String>) -> Workspace {
        let branch = ide_ui_workspaces::git::branch(&base);
        Workspace {
            id,
            scratch: false,
            base,
            name: RefCell::new(name.filter(|name| !name.trim().is_empty())),
            branch: RefCell::new(branch),
            trusted: Cell::new(false),
            tabs: RefCell::new(Ordered::new()),
            panels: RefCell::new(crate::panels::Panels::default()),
            changes: Cell::new(0),
            remote: None,
        }
    }

    /// A remote workspace without tabs on `remote`'s machine, named `name` or after the folder there (E25).
    pub(crate) fn remote(id: u64, remote: Rc<ide_ui_remote::Remote>, name: Option<String>) -> Workspace {
        Workspace {
            branch: RefCell::new(None),
            remote: Some(remote.clone()),
            ..Workspace::new(id, remote.base.clone(), name)
        }
    }

    /// The machine of a remote workspace.
    pub(crate) fn remote_machine(&self) -> Option<Rc<ide_ui_remote::Remote>> {
        self.remote.clone()
    }

    /// The window's Terminal in `base`.
    pub(crate) fn scratch(id: u64, base: PathBuf) -> Workspace {
        Workspace {
            scratch: true,
            ..Workspace::new(id, base, None)
        }
    }

    /// The name the sidebar shows.
    pub(crate) fn name(&self) -> String {
        if self.scratch {
            return splat_i18n::t("Terminal").to_string();
        }
        self.custom_name().unwrap_or_else(|| match &self.remote {
            Some(remote) => remote.target().folder_name(),
            None => ide_ui_workspaces::model::folder_name(&self.base, &ide_core::home()),
        })
    }

    /// The name the user gave it, if any.
    pub(crate) fn custom_name(&self) -> Option<String> {
        self.name.borrow().clone()
    }

    /// Names it `name`; an empty name gives it its folder's again.
    pub(crate) fn rename(&self, name: &str) {
        if self.scratch {
            return;
        }
        *self.name.borrow_mut() = ide_workspaces::windows::clean_name(name);
    }

    pub(crate) fn is_trusted(&self) -> bool {
        self.trusted.get()
    }

    /// Trusts it or takes the trust back; its Git panel finds the repository again and its agents start again under the
    /// new policy (E16, E21).
    pub(crate) fn set_trusted(&self, trusted: bool) {
        if self.trusted.replace(trusted) != trusted {
            ide_ui_git::trust_changed(&self.handle());
            ide_ui_agent::trust_changed(&self.handle());
        }
    }

    /// The handle the UI crates know it by.
    pub(crate) fn handle(&self) -> ide_ui_common::workspace_host::Workspace {
        ide_ui_common::workspace_host::Workspace::new(ide_ui_common::workspace_host::WorkspaceId::new(self.id))
    }

    /// Shows `count` changed files on the Git symbol of its row; whether that changed the number.
    pub(crate) fn set_changes(&self, count: usize) -> bool {
        self.changes.replace(count) != count
    }

    /// Reads the base folder's branch again, as a command may have switched it.
    pub(crate) fn refresh_branch(&self) {
        // A remote workspace's repository is on its server; a look here could only find one above its copy (E212).
        if self.remote.is_none() {
            *self.branch.borrow_mut() = ide_ui_workspaces::git::branch(&self.base);
        }
    }

    /// Its tabs in their order.
    pub(crate) fn tabs(&self) -> Vec<Rc<Tab>> {
        self.tabs.borrow().items().to_vec()
    }

    /// The tab in front.
    pub(crate) fn select_tab(&self, id: TabId) {
        self.tabs.borrow_mut().select(id);
    }

    /// The selected tab.
    pub(crate) fn selected_tab(&self) -> Option<Rc<Tab>> {
        self.tabs.borrow().selected()
    }

    /// The terminal tab whose panes hold session view `view`.
    pub(crate) fn tab_of_view(&self, view: u64) -> Option<Rc<Tab>> {
        self.tabs.borrow().items().iter().find(|tab| tab.holds(view)).cloned()
    }

    /// The programs that run in its tabs, which closing it would end.
    pub(crate) fn busy(&self) -> Vec<String> {
        self.tabs().iter().flat_map(|tab| tab.busy()).collect()
    }

    /// Its row in the sidebar.
    pub(crate) fn entry(&self) -> ide_ui_workspaces::Workspace {
        ide_ui_workspaces::Workspace {
            id: self.id,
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
