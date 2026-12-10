//! The tabs whose views UI crates hand over through the workspace host (E21). Each view stays in its tab's window
//! until the tab closes, as an agent's view that leaves its window for good ends its session.

use ide_ui_common::workspace_host::{AgentStatus, TabId, TabKind};
use std::rc::Rc;

use objc2::rc::Retained;
use objc2_app_kit::{NSColor, NSView};

use super::Window;
use crate::hosted::Hosted;
use crate::state::app;
use crate::tab::Tab;
use ide_ui_workspaces::reports;

pub(crate) struct HostedTab<'a> {
    window: &'a Rc<Window>,
    tab: Rc<Tab>,
}

impl Window {
    pub(crate) fn add_hosted(
        self: &Rc<Self>,
        workspace: u64,
        kind: TabKind,
        key: Option<String>,
        title: &str,
        view: Retained<NSView>,
    ) -> Option<u64> {
        let workspace = self.workspaces.get(workspace)?;
        let hosted = Hosted::new(kind, key, title, view, workspace.base.clone());
        let tab = Rc::new(Tab::hosted(app().next_id(), hosted));
        let anchor = workspace.tabs.borrow().selected_id().map(TabId::get);
        if let Some(anchor) = anchor.and_then(|id| self.frames.of(id)) {
            self.sync_group_order(&anchor);
        }
        workspace.tabs.borrow_mut().insert_after_selected(tab.clone());
        self.attach(&tab, workspace.id, anchor, None, None);
        let in_front = self.selected_workspace().is_some_and(|front| front.id == workspace.id);
        if !in_front {
            // A workspace off screen takes the tab into its tab group only when it comes back.
            workspace.select_tab(TabId::new(tab.id));
        } else if !self.restoring.get() {
            self.select(tab.id);
        }
        self.tabs_changed();
        Some(tab.id)
    }

    pub(crate) fn hosted(self: &Rc<Self>, workspace: u64, tab: u64) -> Option<HostedTab<'_>> {
        let tab = self.workspaces.hosted(workspace, tab)?;
        Some(HostedTab { window: self, tab })
    }

    pub(crate) fn hosted_with_key(&self, workspace: u64, key: &str) -> Option<Rc<Tab>> {
        self.workspaces.hosted_with_key(workspace, key)
    }

    /// VoiceOver reads the subtitle.
    pub(crate) fn show_notice(&self, text: &str) {
        let Some(ns_window) = self.front_ns_window() else {
            return;
        };
        ns_window.setSubtitle(&ide_ui_common::util::ns(text));
        super::title::notice(&ns_window, text);
        ide_ui_common::panel::announce(self.mtm, text);
        let id = self.id();
        ide_core::main_after(NOTICE_SHOWS, move || {
            if let Some(window) = crate::window::by_id(id) {
                window.refresh();
            }
        });
    }
}

impl HostedTab<'_> {
    fn hosted(&self) -> Option<&Hosted> {
        self.tab.as_hosted()
    }

    pub(crate) fn set_title(&self, title: &str) {
        if self.hosted().is_some_and(|hosted| hosted.set_title(title)) {
            self.window.refresh();
        }
    }

    pub(crate) fn set_colours(&self, tint: Option<&NSColor>, four: Option<[Retained<NSColor>; 4]>) {
        let Some(hosted) = self.hosted() else { return };
        if let Some(tint) = tint {
            hosted.set_tint(tint);
        }
        if let Some(four) = four {
            hosted.set_four_colours(four);
        }
        if let Some(frame) = self.window.frames.of(self.tab.id) {
            frame.invalidate_tab_title();
        }
        self.window.refresh();
    }

    pub(crate) fn set_status(&self, status: AgentStatus) {
        let window = self.window;
        let in_front = window.selected_tab_id() == Some(self.tab.id)
            && window
                .front_ns_window()
                .is_some_and(|ns_window| ns_window.isKeyWindow());
        let status = reports::hosted_status(status, in_front);
        if self.hosted().is_some_and(|hosted| hosted.set_status(status)) {
            window.refresh();
        }
    }

    pub(crate) fn set_dirty(&self, dirty: bool) {
        if self.hosted().is_some_and(|hosted| hosted.set_dirty(dirty))
            && let Some(frame) = self.window.frames.of(self.tab.id)
        {
            frame.ns().setDocumentEdited(dirty);
        }
    }

    pub(crate) fn rekey(&self, key: Option<String>) {
        if let Some(hosted) = self.hosted() {
            hosted.set_key(key);
            self.window.tabs_changed();
        }
    }

    /// Without asking, as what runs in it asked for that.
    pub(crate) fn close(&self) {
        self.window.remove_tab(&self.tab, true);
    }
}

const NOTICE_SHOWS: std::time::Duration = std::time::Duration::from_secs(4);
