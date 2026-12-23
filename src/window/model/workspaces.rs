//! The workspaces of a window in the sidebar's order, the Terminal first and one selected.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ide_ui_common::workspace_host::{TabId, WorkspaceId};
use ide_workspaces::Ordered;
use ide_workspaces::order::{self as rules, Pinned};

use crate::tab::Tab;
use crate::workspace::Workspace;

impl Pinned for Workspace {
    fn pinned(&self) -> bool {
        crate::workspace::POLICY.pinned_first && self.scratch
    }
}

pub(in crate::window) struct Workspaces {
    list: RefCell<Ordered<Workspace>>,
}

impl Workspaces {
    pub(in crate::window) fn new() -> Workspaces {
        Workspaces {
            list: RefCell::new(Ordered::new()),
        }
    }

    pub(in crate::window) fn all(&self) -> Vec<Rc<Workspace>> {
        self.list.borrow().items().to_vec()
    }

    pub(in crate::window) fn get(&self, id: WorkspaceId) -> Option<Rc<Workspace>> {
        self.list.borrow().get(id)
    }

    pub(in crate::window) fn selected(&self) -> Option<Rc<Workspace>> {
        self.list.borrow().selected()
    }

    pub(in crate::window) fn selected_id(&self) -> Option<WorkspaceId> {
        self.list.borrow().selected_id()
    }

    pub(in crate::window) fn select(&self, id: WorkspaceId) {
        self.list.borrow_mut().select(id);
    }

    pub(in crate::window) fn selected_tab(&self) -> Option<Rc<Tab>> {
        self.selected()?.selected_tab()
    }

    pub(in crate::window) fn tabs(&self) -> Vec<Rc<Tab>> {
        self.all().iter().flat_map(|workspace| workspace.tabs()).collect()
    }

    pub(in crate::window) fn tab(&self, id: TabId) -> Option<Rc<Tab>> {
        self.of_tab(id)?.tabs.borrow().get(id)
    }

    pub(in crate::window) fn of_tab(&self, id: TabId) -> Option<Rc<Workspace>> {
        self.all()
            .into_iter()
            .find(|workspace| workspace.tabs.borrow().get(id).is_some())
    }

    pub(in crate::window) fn tab_of_view(&self, view: u64) -> Option<Rc<Tab>> {
        self.all().iter().find_map(|workspace| workspace.tab_of_view(view))
    }

    pub(in crate::window) fn scratch(&self) -> Option<Rc<Workspace>> {
        self.all().into_iter().find(|workspace| workspace.scratch)
    }

    /// Must come first, before any other workspace.
    pub(in crate::window) fn add_scratch(&self, id: WorkspaceId, base: PathBuf) -> Rc<Workspace> {
        let workspace = Rc::new(Workspace::scratch(id, base));
        self.list.borrow_mut().push(workspace.clone());
        workspace.refresh_branch();
        workspace
    }

    pub(in crate::window) fn add(&self, id: WorkspaceId, base: PathBuf, name: Option<String>) -> Rc<Workspace> {
        let workspace = Rc::new(Workspace::new(id, base, name));
        self.insert(workspace.clone());
        workspace.refresh_branch();
        workspace
    }

    pub(in crate::window) fn insert(&self, workspace: Rc<Workspace>) {
        self.list.borrow_mut().insert_after_selected(workspace);
    }

    pub(in crate::window) fn remove(&self, id: WorkspaceId) {
        self.list.borrow_mut().remove(id);
    }

    pub(in crate::window) fn clear(&self) {
        *self.list.borrow_mut() = Ordered::new();
    }

    pub(in crate::window) fn move_row(&self, id: WorkspaceId, index: usize) -> bool {
        rules::move_row(&mut self.list.borrow_mut(), id, index)
    }

    pub(in crate::window) fn step(&self, step: isize) -> Option<WorkspaceId> {
        self.list.borrow().step(step)
    }

    pub(in crate::window) fn in_folder(&self, base: &Path) -> Option<Rc<Workspace>> {
        rules::known(&self.list.borrow(), |workspace| workspace.base == base)
    }

    pub(in crate::window) fn on_machine(&self, target: &ide_remote::Target) -> Option<Rc<Workspace>> {
        rules::known(&self.list.borrow(), |workspace| {
            workspace
                .remote_machine()
                .is_some_and(|remote| remote.target() == *target)
        })
    }

    pub(in crate::window) fn remote_of(&self, id: WorkspaceId) -> Option<Rc<ide_ui_remote::Remote>> {
        self.get(id).and_then(|workspace| workspace.remote_machine())
    }

    pub(in crate::window) fn hosted(&self, workspace: WorkspaceId, tab: TabId) -> Option<Rc<Tab>> {
        let tab = self.get(workspace)?.tabs.borrow().get(tab)?;
        tab.as_hosted().is_some().then_some(tab)
    }

    pub(in crate::window) fn hosted_with_key(&self, workspace: WorkspaceId, key: &str) -> Option<Rc<Tab>> {
        self.get(workspace)?.tabs().into_iter().find(|tab| {
            tab.as_hosted()
                .is_some_and(|hosted| hosted.key().as_deref() == Some(key))
        })
    }

    pub(in crate::window) fn arrange(&self, workspace: WorkspaceId, ids: &[TabId]) -> bool {
        self.get(workspace)
            .is_some_and(|workspace| workspace.tabs.borrow_mut().arrange(ids))
    }

    pub(in crate::window) fn rows(&self) -> Rc<[ide_ui_workspaces::Workspace]> {
        self.all().iter().map(|workspace| workspace.entry()).collect()
    }

    pub(in crate::window) fn busy(&self) -> Vec<String> {
        self.all().iter().flat_map(|workspace| workspace.busy()).collect()
    }

    pub(in crate::window) fn next_with_tabs(&self) -> Option<WorkspaceId> {
        let workspaces = self.all();
        ide_workspaces::closing::next_with_tabs(
            workspaces
                .iter()
                .map(|workspace| (workspace.id.get(), workspace.tabs.borrow().items().len())),
        )
        .map(WorkspaceId::new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspaces() -> Workspaces {
        let workspaces = Workspaces::new();
        workspaces.add_scratch(WorkspaceId::new(1), PathBuf::from("/nowhere/home"));
        workspaces.select(WorkspaceId::new(1));
        workspaces
    }

    fn ids(workspaces: &Workspaces) -> Vec<u64> {
        workspaces.all().iter().map(|workspace| workspace.id.get()).collect()
    }

    #[test]
    fn a_new_workspace_comes_after_the_selected_one_which_stays_selected() {
        let workspaces = workspaces();
        workspaces.add(WorkspaceId::new(2), PathBuf::from("/nowhere/a"), None);
        workspaces.add(WorkspaceId::new(3), PathBuf::from("/nowhere/b"), Some("B".into()));
        assert_eq!(ids(&workspaces), [1, 3, 2]);
        assert_eq!(workspaces.selected_id(), Some(WorkspaceId::new(1)));
        workspaces.select(WorkspaceId::new(3));
        workspaces.add(WorkspaceId::new(4), PathBuf::from("/nowhere/c"), None);
        assert_eq!(ids(&workspaces), [1, 3, 4, 2]);
        assert_eq!(
            workspaces.scratch().map(|scratch| scratch.id),
            Some(WorkspaceId::new(1))
        );
        assert_eq!(
            workspaces
                .get(WorkspaceId::new(3))
                .and_then(|workspace| workspace.custom_name())
                .as_deref(),
            Some("B")
        );
    }

    #[test]
    fn a_folder_finds_its_workspace_but_never_the_terminal() {
        let workspaces = workspaces();
        workspaces.add(WorkspaceId::new(2), PathBuf::from("/nowhere/a"), None);
        assert_eq!(
            workspaces.in_folder(Path::new("/nowhere/a")).map(|found| found.id),
            Some(WorkspaceId::new(2))
        );
        assert!(workspaces.in_folder(Path::new("/nowhere/home")).is_none());
        assert!(workspaces.in_folder(Path::new("/elsewhere")).is_none());
    }

    #[test]
    fn rows_move_below_the_terminal_only_and_stepping_goes_round() {
        let workspaces = workspaces();
        workspaces.add(WorkspaceId::new(2), PathBuf::from("/nowhere/a"), None);
        workspaces.add(WorkspaceId::new(3), PathBuf::from("/nowhere/b"), None);
        assert!(workspaces.move_row(WorkspaceId::new(2), 0));
        assert_eq!(
            ids(&workspaces),
            [1, 2, 3],
            "a row dropped above the Terminal lands below it"
        );
        assert!(!workspaces.move_row(WorkspaceId::new(1), 2), "the Terminal stays first");
        assert!(!workspaces.move_row(WorkspaceId::new(9), 1));
        assert_eq!(workspaces.step(1), Some(WorkspaceId::new(2)));
        assert_eq!(workspaces.step(-1), Some(WorkspaceId::new(3)));
    }

    #[test]
    fn removing_the_selected_workspace_selects_the_one_in_its_place() {
        let workspaces = workspaces();
        workspaces.add(WorkspaceId::new(2), PathBuf::from("/nowhere/a"), None);
        workspaces.select(WorkspaceId::new(2));
        workspaces.remove(WorkspaceId::new(2));
        assert_eq!(ids(&workspaces), [1]);
        assert_eq!(workspaces.selected_id(), Some(WorkspaceId::new(1)));
        assert_eq!(workspaces.rows().len(), 1);
        assert!(workspaces.next_with_tabs().is_none(), "no workspace has a tab");
        assert!(workspaces.tabs().is_empty() && workspaces.busy().is_empty());
        assert!(workspaces.selected_tab().is_none() && workspaces.tab(TabId::new(5)).is_none());
        workspaces.clear();
        assert!(workspaces.all().is_empty());
    }
}
