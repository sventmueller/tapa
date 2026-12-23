//! The panels of the workspaces (E22), whose view moves into the sidebar of the tab window the user works in.

use std::rc::Rc;

use ide_ui_common::workspace_host::WorkspaceId;
use ide_ui_workspaces::{Panel, PanelView};

use super::Window;
use crate::workspace::Workspace;
use ide_workspaces::panels;

impl Window {
    pub(super) fn toggle_panel(self: &Rc<Self>, id: WorkspaceId, panel: Panel) {
        let open = self
            .workspaces
            .get(id)
            .is_some_and(|workspace| workspace.panels.borrow().is_open(panel));
        self.set_panel_open(id, panel, !open);
    }

    pub(crate) fn toggle_selected_panel(self: &Rc<Self>, panel: Panel) {
        if self.is_quick() {
            return objc2_app_kit::NSBeep();
        }
        if let Some(id) = self.workspaces.selected_id() {
            self.toggle_panel(id, panel);
        }
    }

    pub(crate) fn set_panel_open(self: &Rc<Self>, id: WorkspaceId, panel: Panel, open: bool) {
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

    pub(crate) fn set_change_count(&self, id: WorkspaceId, count: usize) {
        if self
            .workspaces
            .get(id)
            .is_some_and(|workspace| workspace.set_changes(count))
        {
            self.refresh_soon();
        }
    }

    pub(crate) fn show_panels(&self) {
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

fn panel_view(workspace: &Workspace, with_content: bool) -> Option<PanelView> {
    let panel = workspace.panels.borrow().shown()?;
    let handle = workspace.handle();
    let content = if with_content {
        Some(crate::panels::view(&handle, panel)?)
    } else {
        None
    };
    Some(PanelView {
        workspace: workspace.id.get(),
        panel,
        title: crate::panels::title(panel, &workspace.name()),
        content,
        accessory: with_content.then(|| crate::panels::accessory(&handle, panel)).flatten(),
    })
}
