//! The panels of the workspaces (E22): a row's switch or a command shows the file list or the Git panel of a
//! workspace in the sidebar in place of the workspaces, its way back shows the list again, and the panel's view moves
//! into the sidebar of the tab window the user works in.

use std::rc::Rc;

use ide_ui_workspaces::{Panel, PanelView};

use super::Window;
use crate::workspace::Workspace;
use ide_workspaces::panels;

impl Window {
    /// Shows `panel` of workspace `id` in place of the list, selecting the workspace, or the list again.
    pub(crate) fn toggle_panel(self: &Rc<Self>, id: u64, panel: Panel) {
        let open = self
            .workspaces
            .get(id)
            .is_some_and(|workspace| workspace.panels.borrow().is_open(panel));
        self.set_panel_open(id, panel, !open);
    }

    /// Shows or hides `panel` of the selected workspace, as its command does.
    pub(crate) fn toggle_selected_panel(self: &Rc<Self>, panel: Panel) {
        if self.is_quick() {
            return objc2_app_kit::NSBeep();
        }
        if let Some(id) = self.workspaces.selected_id() {
            self.toggle_panel(id, panel);
        }
    }

    /// Shows `panel` of workspace `id` in place of the list, which selects the workspace, or the list again and lets
    /// go of what the panel holds.
    pub(crate) fn set_panel_open(self: &Rc<Self>, id: u64, panel: Panel, open: bool) {
        let Some(workspace) = self.workspaces.get(id) else {
            return;
        };
        if workspace.panels.borrow().is_open(panel) == open {
            return;
        }
        let before = workspace.panels.borrow().shown();
        workspace.panels.borrow_mut().set_open(panel, open);
        let selected = self.workspaces.selected_id() == Some(id);
        let switch = panels::switch(panel, open, before, self.sidebar_shown(), selected);
        if switch.show_sidebar {
            self.toggle_sidebar();
        }
        if switch.bring_forward {
            self.show_workspace(id, self.front_frame());
        }
        self.refresh();
        if let Some(gone) = switch.let_go {
            crate::panels::closed(&workspace.handle(), gone);
        }
    }

    /// Shows `count` changed files on the Git symbol of workspace `id`'s row.
    pub(crate) fn set_change_count(&self, id: u64, count: usize) {
        if self
            .workspaces
            .get(id)
            .is_some_and(|workspace| workspace.set_changes(count))
        {
            self.refresh_soon();
        }
    }

    /// Shows the selected workspace's panel in the sidebar of the tab window the user works in, and the list in the
    /// sidebars of the workspaces without one.
    pub(super) fn show_panels(&self) {
        let target = self.frames.panel_frame(self.selected_tab_id());
        for frame in self.frames.all() {
            let is_target = target.as_ref().is_some_and(|target| target.tab == frame.tab);
            let view = self
                .workspaces
                .get(frame.workspace)
                .and_then(|workspace| panel_view(&workspace, is_target));
            frame.sidebar.set_panel(view);
        }
    }
}

/// The panel of `workspace` that shows, with its title; its view and buttons only `with_content`.
fn panel_view(workspace: &Workspace, with_content: bool) -> Option<PanelView> {
    let panel = workspace.panels.borrow().shown()?;
    let handle = workspace.handle();
    let content = if with_content {
        Some(crate::panels::view(&handle, panel)?)
    } else {
        None
    };
    Some(PanelView {
        workspace: workspace.id,
        panel,
        title: crate::panels::title(panel, &workspace.name()),
        content,
        accessory: with_content.then(|| crate::panels::accessory(&handle, panel)).flatten(),
    })
}
