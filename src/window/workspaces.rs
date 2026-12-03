//! The workspaces of a window (E20): the list in the sidebar's order with the Terminal first and one selected, where
//! each tab is; a new one for a folder the user picks, choosing and stepping through them, which swaps the tab group on
//! screen, renaming and the menus of the sidebar's rows.

use ide_ui_common::workspace_host::{TabId, TabKind, WorkspaceId};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use block2::RcBlock;
use ide_core::guarded;
use ide_ui_common::alert::{Alert, Role};
use ide_ui_common::util::ns;
use ide_ui_workspaces::RowAction;
use objc2::rc::Retained;
use objc2_app_kit::{NSModalResponse, NSModalResponseOK, NSOpenPanel, NSWindow};
use objc2_foundation::NSURL;
use splat_i18n::t;

use super::{Window, session};
use crate::state::{app, try_app};
use crate::tab::Tab;
use crate::workspace::Workspace;
use ide_workspaces::Ordered;
use ide_workspaces::order::{self as rules, Pinned};

impl Pinned for Workspace {
    fn pinned(&self) -> bool {
        crate::workspace::POLICY.pinned_first && self.scratch
    }
}

/// The workspaces of a window in the sidebar's order, the Terminal first, one of them selected.
pub(super) struct Workspaces {
    list: RefCell<Ordered<Workspace>>,
}

impl Workspaces {
    pub(super) fn new() -> Workspaces {
        Workspaces {
            list: RefCell::new(Ordered::new()),
        }
    }

    /// The workspaces in their order.
    pub(super) fn all(&self) -> Vec<Rc<Workspace>> {
        self.list.borrow().items().to_vec()
    }

    /// Workspace `id`.
    pub(super) fn get(&self, id: u64) -> Option<Rc<Workspace>> {
        self.list.borrow().get(WorkspaceId::new(id))
    }

    /// The selected workspace, whose tab group shows in front.
    pub(super) fn selected(&self) -> Option<Rc<Workspace>> {
        self.list.borrow().selected()
    }

    /// The id of the selected workspace.
    pub(super) fn selected_id(&self) -> Option<u64> {
        self.list.borrow().selected_id().map(WorkspaceId::get)
    }

    /// Selects workspace `id`.
    pub(super) fn select(&self, id: u64) {
        self.list.borrow_mut().select(WorkspaceId::new(id));
    }

    /// The tab in front of the selected workspace.
    pub(super) fn selected_tab(&self) -> Option<Rc<Tab>> {
        self.selected()?.selected_tab()
    }

    /// The tabs of every workspace, workspace by workspace.
    pub(super) fn tabs(&self) -> Vec<Rc<Tab>> {
        self.all().iter().flat_map(|workspace| workspace.tabs()).collect()
    }

    /// Tab `id`, in whichever workspace.
    pub(super) fn tab(&self, id: u64) -> Option<Rc<Tab>> {
        self.of_tab(id)?.tabs.borrow().get(TabId::new(id))
    }

    /// The workspace that holds tab `id`.
    pub(super) fn of_tab(&self, id: u64) -> Option<Rc<Workspace>> {
        self.all()
            .into_iter()
            .find(|workspace| workspace.tabs.borrow().get(TabId::new(id)).is_some())
    }

    /// The terminal tab whose panes hold session view `view`.
    pub(super) fn tab_of_view(&self, view: u64) -> Option<Rc<Tab>> {
        self.all().iter().find_map(|workspace| workspace.tab_of_view(view))
    }

    /// The window's Terminal.
    pub(super) fn scratch(&self) -> Option<Rc<Workspace>> {
        self.all().into_iter().find(|workspace| workspace.scratch)
    }

    /// Adds the window's Terminal, in the folder the settings give new sessions; first, as the window has no other
    /// workspace yet.
    pub(super) fn add_scratch(&self) -> Rc<Workspace> {
        let base = session::start_folder(&app().config(), None, false);
        let workspace = Rc::new(Workspace::scratch(app().next_id(), base));
        self.list.borrow_mut().push(workspace.clone());
        workspace
    }

    /// Adds a workspace without tabs in `base` after the selected one, which stays selected.
    pub(super) fn add(&self, base: PathBuf, name: Option<String>) -> Rc<Workspace> {
        let workspace = Rc::new(Workspace::new(app().next_id(), base, name));
        self.insert(workspace.clone());
        workspace
    }

    /// Adds `workspace` after the selected one, which stays selected.
    pub(super) fn insert(&self, workspace: Rc<Workspace>) {
        self.list.borrow_mut().insert_after_selected(workspace);
    }

    /// Takes workspace `id` out; when it was selected, the one that took its place is.
    pub(super) fn remove(&self, id: u64) {
        self.list.borrow_mut().remove(WorkspaceId::new(id));
    }

    /// Forgets every workspace, as the window closes.
    pub(super) fn clear(&self) {
        *self.list.borrow_mut() = Ordered::new();
    }

    /// Moves workspace `id` to place `index`, never above the Terminal nor the Terminal itself; whether it moved.
    pub(super) fn move_row(&self, id: u64, index: usize) -> bool {
        rules::move_row(&mut self.list.borrow_mut(), WorkspaceId::new(id), index)
    }

    /// The workspace `step` places from the selected one, going round.
    pub(super) fn step(&self, step: isize) -> Option<u64> {
        self.list.borrow().step(step).map(WorkspaceId::get)
    }

    /// The workspace in folder `base`, never the Terminal.
    pub(super) fn in_folder(&self, base: &Path) -> Option<Rc<Workspace>> {
        rules::known(&self.list.borrow(), |workspace| workspace.base == base)
    }

    /// The remote workspace on `target`'s machine (E25).
    pub(super) fn on_machine(&self, target: &ide_remote::Target) -> Option<Rc<Workspace>> {
        rules::known(&self.list.borrow(), |workspace| {
            workspace
                .remote_machine()
                .is_some_and(|remote| remote.target() == *target)
        })
    }

    /// The machine of remote workspace `id`.
    pub(super) fn remote_of(&self, id: u64) -> Option<Rc<ide_ui_remote::Remote>> {
        self.get(id).and_then(|workspace| workspace.remote_machine())
    }

    /// The hosted tab `tab` of workspace `workspace`.
    pub(super) fn hosted(&self, workspace: u64, tab: u64) -> Option<Rc<Tab>> {
        let tab = self.get(workspace)?.tabs.borrow().get(TabId::new(tab))?;
        tab.as_hosted().is_some().then_some(tab)
    }

    /// The hosted tab of workspace `workspace` known by `key`.
    pub(super) fn hosted_with_key(&self, workspace: u64, key: &str) -> Option<Rc<Tab>> {
        self.get(workspace)?.tabs().into_iter().find(|tab| {
            tab.as_hosted()
                .is_some_and(|hosted| hosted.key().as_deref() == Some(key))
        })
    }

    /// Takes the order of a tab bar, the tabs `ids`, into workspace `workspace`'s tabs; whether that changed it.
    pub(super) fn arrange(&self, workspace: u64, ids: &[u64]) -> bool {
        let ids: Vec<TabId> = ids.iter().copied().map(TabId::new).collect();
        self.get(workspace)
            .is_some_and(|workspace| workspace.tabs.borrow_mut().arrange(&ids))
    }

    /// The rows of the sidebars, one per workspace; every sidebar shows the same.
    pub(super) fn rows(&self) -> Rc<[ide_ui_workspaces::Workspace]> {
        self.all().iter().map(|workspace| workspace.entry()).collect()
    }

    /// Every program that runs in the workspaces' tabs.
    pub(super) fn busy(&self) -> Vec<String> {
        self.all().iter().flat_map(|workspace| workspace.busy()).collect()
    }

    /// The workspace that comes to the front in place of one left without tabs.
    pub(super) fn next_with_tabs(&self) -> Option<u64> {
        let workspaces = self.all();
        ide_workspaces::closing::next_with_tabs(
            workspaces
                .iter()
                .map(|workspace| (workspace.id, workspace.tabs.borrow().items().len())),
        )
    }

    /// The text view of the editor in front, if the selected workspace shows one.
    pub(super) fn front_editor(&self) -> Option<Retained<objc2_app_kit::NSTextView>> {
        let workspace = self.selected()?;
        let tab = workspace.selected_tab()?;
        tab.as_hosted().filter(|hosted| hosted.kind() == TabKind::File)?;
        ide_ui_editor::editor_of_tab(&workspace.handle(), TabId::new(tab.id)).map(Retained::into_super)
    }
}

impl Window {
    /// Asks where a new workspace works, a folder on this Mac or another machine (E25), and opens it there.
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
                    let Some(window) = try_app().and_then(|app| app.window(id)) else {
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

    /// Asks for the machine of a new remote workspace in a sheet and opens it (E25).
    pub(crate) fn new_remote_workspace(&self) {
        let Some(ns_window) = self.front_ns_window() else {
            return;
        };
        let id = self.id();
        app().remotes.ask(&ns_window, None, move |target, password| {
            if let Some(window) = try_app().and_then(|app| app.window(id)) {
                if !password.is_empty() {
                    app().remotes.keep_password(&target, &password);
                }
                window.open_remote_workspace(target);
            }
        });
    }

    /// Brings the remote workspace on `target` forward, or opens one with a tab and connects it (E25).
    pub(crate) fn open_remote_workspace(self: &Rc<Self>, target: ide_remote::Target) {
        if let Some(workspace) = self.workspaces.on_machine(&target) {
            return self.select_workspace(workspace.id);
        }
        let remote = app().remotes.create(target);
        remote.connect();
        let workspace = Rc::new(Workspace::remote(app().next_id(), remote, None));
        self.workspaces.insert(workspace.clone());
        self.select_workspace(workspace.id);
        crate::restore::save();
    }

    /// Asks for the folder of a new workspace in a sheet, starting at the selected workspace's, and opens it.
    pub(crate) fn new_local_workspace(&self) {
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
                if let Some(window) = try_app().and_then(|app| app.window(id)) {
                    window.open_workspace(PathBuf::from(path.to_string()));
                }
            });
        });
        panel.beginSheetModalForWindow_completionHandler(&ns_window, &handler);
    }

    /// Brings the workspace in `base` forward, or opens one there with a tab after the selected one; either takes the
    /// place of the tab group in front.
    pub(crate) fn open_workspace(self: &Rc<Self>, base: PathBuf) {
        crate::recent::used(&base);
        if let Some(workspace) = self.workspaces.in_folder(&base) {
            return self.select_workspace(workspace.id);
        }
        let workspace = self.workspaces.add(base, None);
        self.select_workspace(workspace.id);
        crate::restore::save();
    }

    /// Brings workspace `id` forward with its tab in front, in place of the tab group in front.
    pub(crate) fn select_workspace(self: &Rc<Self>, id: u64) {
        let replacing = self.frames.last_key();
        self.show_workspace(id, replacing.or_else(|| self.front_frame()));
        self.focus_active();
    }

    /// Selects the workspace `step` places from the selected one, wrapping around.
    pub(crate) fn step_workspace(self: &Rc<Self>, step: isize) {
        if let Some(id) = self.workspaces.step(step) {
            self.select_workspace(id);
        }
    }

    /// Turns the name of workspace `id`, or of the selected one, into a field in its row of the sidebar in front.
    pub(crate) fn rename_workspace(&self, id: Option<u64>) {
        let Some(id) = id.or_else(|| self.workspaces.selected_id()) else {
            return;
        };
        if let Some(frame) = self.front_frame() {
            frame.sidebar.begin_rename(id);
        }
    }

    /// Names workspace `id` `name`; an empty name gives it its folder's again.
    pub(crate) fn set_workspace_name(&self, id: u64, name: &str) {
        if let Some(workspace) = self.workspaces.get(id) {
            workspace.rename(name);
        }
        self.refresh();
        crate::restore::save();
    }

    /// Moves workspace `id` to place `index` in the sidebar, as the user dragged its row; never above the Terminal.
    pub(crate) fn move_workspace(&self, id: u64, index: usize) {
        if self.workspaces.move_row(id, index) {
            self.refresh();
            crate::restore::save();
        }
    }

    /// Does what the user chose in the context menu of workspace `id`'s row.
    pub(crate) fn row_action(self: &Rc<Self>, id: u64, action: RowAction) {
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

/// Changes where `remote`'s workspace connects to, in a sheet on `ns_window` filled with its machine now.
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

/// The folder a new workspace's panel starts in without a workspace: the default profile's, else the home folder.
fn default_base() -> PathBuf {
    let config = app().config();
    session::start_folder(&config, None, false)
}
