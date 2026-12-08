//! The native tab groups of a window's workspaces (E20, F39); the order of a tab bar is the order of the workspace's
//! tabs.

use ide_ui_common::workspace_host::{TabId, TabKind};
use std::rc::Rc;

use objc2_foundation::NSRect;

use super::frame::{Look, TabWindow};
use super::{Window, exchange};
use crate::tab::{Tab, TabContent};
use ide_workspaces::order as rules;

impl Window {
    pub(super) fn attach(
        &self,
        tab: &Tab,
        workspace: u64,
        anchor: Option<u64>,
        frame: Option<NSRect>,
        look: Option<Look>,
    ) -> Rc<TabWindow> {
        self.frames
            .attach(tab, workspace, anchor, frame, look, self.selected_tab_id())
    }

    pub(super) fn show_workspace(self: &Rc<Self>, id: u64, replacing: Option<Rc<TabWindow>>) {
        let Some(workspace) = self.workspaces.get(id) else {
            return;
        };
        let replacing = replacing.filter(|frame| frame.workspace != id && frame.is_shown());
        if replacing.as_deref().is_some_and(|frame| {
            exchange::in_full_screen(frame) && self.frames.shown_of(id).is_none() && exchange::blocked(frame)
        }) {
            objc2_app_kit::NSBeep();
            return;
        }
        let empty = workspace.tabs.borrow().is_empty();
        let started = empty.then(|| {
            let tab = self.make_tab(workspace.base.clone(), None);
            workspace.tabs.borrow_mut().push(tab.clone());
            let (frame, look) = replacing.as_ref().map(|r| (r.ns().frame(), r.look())).unzip();
            self.attach(&tab, id, None, frame, look);
            tab
        });
        let Some(front) = rules::front(&workspace.tabs.borrow()) else {
            return;
        };
        workspace.select_tab(TabId::new(front.id));
        self.workspaces.select(id);
        self.frames.build_waiting(&front, self.selected_tab_id());
        let Some(front_frame) = self.frames.of(front.id) else {
            return;
        };
        let swapping = !front_frame.is_shown();
        self.frames.arranging(|| {
            if let Some(replacing) = replacing
                .as_deref()
                .filter(|frame| swapping && exchange::in_full_screen(frame))
            {
                self.exchange(&workspace.tabs(), replacing, &front_frame);
                return;
            }
            if swapping {
                super::frame::building(|| {
                    self.frames.bring_back(
                        &workspace.tabs(),
                        Some(front.id),
                        replacing.as_deref(),
                        self.selected_tab_id(),
                    );
                });
            }
            front_frame.ns().makeKeyAndOrderFront(None);
            if let Some(replacing) = replacing.filter(|_| swapping) {
                self.sync_group_order(&replacing);
                for gone in self.frames.take_away(&replacing) {
                    self.went_away(gone);
                }
            }
        });
        self.tab_became_key(front.id);
        if let Some(tab) = started {
            self.start_sessions(&tab);
            self.tabs_changed();
        }
    }

    pub(crate) fn merge_all(&self, tab: u64) {
        let Some(target) = self.frames.of(tab) else { return };
        self.sync_order();
        let Some(workspace) = self.workspaces.get(target.workspace) else {
            return;
        };
        for tab in workspace.tabs() {
            self.frames.build_waiting(&tab, self.selected_tab_id());
        }
        let frames: Vec<Rc<TabWindow>> = workspace
            .tabs()
            .iter()
            .filter_map(|tab| self.frames.of(tab.id))
            .collect();
        self.frames.merge(&target, &frames);
        target.ns().makeKeyAndOrderFront(None);
        self.sync_group_order(&target);
        self.refresh();
        self.tabs_changed();
    }

    pub(super) fn tab_became_key(&self, tab: u64) {
        if self.frames.is_arranging() {
            return;
        }
        let Some(workspace) = self.workspaces.of_tab(tab) else {
            return;
        };
        if let Some(frame) = self.frames.of(tab) {
            frame.show_tab_bar();
            self.sync_group_order(&frame);
        }
        self.workspaces.select(workspace.id);
        workspace.select_tab(TabId::new(tab));
        self.away.borrow_mut().came_back(workspace.id);
        if let (Some(before), Some(own)) = (self.frames.took_key(tab), self.frames.of(tab))
            && own.groups_with(&before.ns())
        {
            own.apply(before.look());
        }
        let id = tab;
        let tab = workspace.tabs.borrow().get(TabId::new(tab));
        if let Some(tab) = tab {
            self.start_restored_shells(&tab);
            tab.seen();
            if tab.as_hosted().is_some_and(|hosted| hosted.kind() == TabKind::Agent) {
                crate::agent::shown(workspace.id);
            }
        }
        self.show_front(id);
        ide_ui_git::shown(&workspace.handle());
    }

    /// The user may have dragged tabs around.
    pub(super) fn sync_order(&self) {
        for (workspace, ids) in self.frames.orders() {
            self.record_order(workspace, &ids);
        }
    }

    pub(super) fn sync_group_order(&self, frame: &TabWindow) {
        let ids = self.frames.group_tabs(frame);
        if ids.len() > 1 {
            self.record_order(frame.workspace, &ids);
        }
    }

    fn record_order(&self, workspace: u64, ids: &[u64]) {
        if self.workspaces.arrange(workspace, ids) {
            self.tabs_changed();
        }
    }
}
