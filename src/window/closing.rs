//! Closing panes, tabs, workspaces and the window, asking first while programs run in them (F213); only the user
//! removes a workspace, never the Terminal.

use std::rc::Rc;

use ide_ui_common::workspace_host::{TabId, TabKind, WorkspaceId};
use objc2::MainThreadMarker;
use splat_i18n::{t, tf};

use super::Window;
use super::flags::{Forgets, Stage};
use super::frame::TabWindow;
use crate::state::app;
use crate::tab::{Tab, TabContent};
use ide_workspaces::closing::{self as rules, Active};

impl Window {
    pub(crate) fn close_active(self: &Rc<Self>) {
        let Some(tab) = self.workspaces.selected_tab() else {
            return;
        };
        let panes = tab.terminal().map_or(1, |terminal| terminal.panes.len());
        match rules::active(panes, tab.focused()) {
            Active::Pane(view) => self.close_view(view),
            Active::Tab => self.close_tab(tab.id),
        }
    }

    pub(crate) fn close_pane(self: &Rc<Self>) {
        if let Some(view) = self.workspaces.selected_tab().and_then(|tab| tab.focused()) {
            self.close_view(view);
        }
    }

    pub(crate) fn close_view(self: &Rc<Self>, view: u64) {
        let Some(tab) = self.workspaces.tab_of_view(view) else {
            return;
        };
        if confirm(self.mtm, &crate::tab::running([view])) {
            self.close_session(&tab, view);
        }
    }

    pub(crate) fn close_tab(self: &Rc<Self>, id: TabId) {
        let Some(tab) = self.workspaces.tab(id) else {
            return;
        };
        if !self.editors_may_close(std::slice::from_ref(&tab), Retry::Tab(id)) {
            return;
        }
        if confirm(self.mtm, &tab.busy()) {
            self.remove_tab(&tab, true);
        }
    }

    pub(crate) fn close_workspace(self: &Rc<Self>, id: WorkspaceId) {
        let Some(workspace) = self.workspaces.get(id).filter(|workspace| !workspace.scratch) else {
            return;
        };
        if !self.editors_may_close(&workspace.tabs(), Retry::Workspace(id)) {
            return;
        }
        if !confirm(self.mtm, &workspace.busy()) {
            return;
        }
        let shown = self.frames.shown_of(id);
        self.workspaces.remove(id);
        self.show_in_place(shown, self.workspaces.selected_id());
        for tab in workspace.tabs() {
            end(id, &tab);
            self.frames.forget(tab.id, true);
        }
        crate::panels::workspace_closed(&workspace.handle());
        if let Some(remote) = workspace.remote_machine() {
            remote.forget();
        }
        self.refresh();
        crate::restore::save();
        ide_core::memory::give_back_soon();
    }

    /// Closing the app's last window quits it, keeping everything for the next start; another window closes after one
    /// question.
    pub(crate) fn close_window(self: &Rc<Self>) {
        let others = app()
            .windows()
            .iter()
            .any(|window| window.id() != self.id() && !window.is_quick() && !window.is_asleep());
        match rules::window(&crate::workspace::POLICY, true, self.is_quick(), others) {
            rules::Window::Quick => {
                if self.may_close_window() {
                    self.close_all();
                }
            }
            rules::Window::Quit => {
                #[cfg(feature = "selftest")]
                if ide_ui_common::unattended::is() {
                    crate::quit::may_quit(self.mtm);
                    return crate::selftest::menus::quits();
                }
                objc2_app_kit::NSApplication::sharedApplication(self.mtm).terminate(None);
            }
            rules::Window::Close => {
                if self.editors_may_close(&self.workspaces.tabs(), Retry::Window) && self.may_close_window() {
                    self.close_all();
                    crate::restore::save();
                }
            }
        }
    }

    pub(super) fn may_close_tab(self: &Rc<Self>, id: TabId) -> bool {
        self.workspaces.tab(id).is_none_or(|tab| {
            self.editors_may_close(std::slice::from_ref(&tab), Retry::Tab(id)) && confirm(self.mtm, &tab.busy())
        })
    }

    /// While a save the user asked for runs they stay, and `retry` closes again once it wrote the file.
    fn editors_may_close(self: &Rc<Self>, tabs: &[Rc<Tab>], retry: Retry) -> bool {
        for tab in tabs {
            if !tab.as_hosted().is_some_and(|hosted| hosted.kind() == TabKind::File) {
                continue;
            }
            let Some(workspace) = self.workspaces.of_tab(tab.id) else {
                continue;
            };
            let window = self.id();
            let again: ide_ui_editor::Again = Rc::new(move |saved| {
                if saved {
                    ide_core::main_soon(move || {
                        if let Some(window) = crate::window::by_id(window) {
                            retry.close_again(&window);
                        }
                    });
                }
            });
            let handle = workspace.handle();
            match ide_ui_editor::may_close(&handle, tab.id, &again) {
                ide_ui_editor::Answer::Yes => {}
                ide_ui_editor::Answer::No | ide_ui_editor::Answer::Later => return false,
            }
        }
        true
    }

    pub(super) fn may_close_window(&self) -> bool {
        confirm(self.mtm, &self.busy())
    }

    pub(super) fn close_session(self: &Rc<Self>, tab: &Rc<Tab>, view: u64) {
        let Some(terminal) = tab.terminal() else {
            return self.remove_tab(tab, true);
        };
        let empty = terminal.panes.remove(view);
        terminal.forget_session(view);
        drop(crate::restore::take_rows(view));
        if let Some(view) = ide_ui_terminal::find(view) {
            view.with_session(ide_terminal::Session::close);
        }
        if empty {
            self.remove_tab(tab, true);
        } else {
            self.focus_active();
            self.refresh();
            self.tabs_changed();
        }
    }

    pub(super) fn remove_tab(self: &Rc<Self>, tab: &Rc<Tab>, close: bool) {
        let Some(workspace) = self.workspaces.of_tab(tab.id) else {
            return;
        };
        if self.is_quick() {
            return self.close_all();
        }
        let in_place = self.frames.of(tab.id).filter(|frame| frame.is_shown());
        end(workspace.id, tab);
        workspace.tabs.borrow_mut().remove(tab.id);
        if workspace.tabs.borrow().is_empty()
            && rules::last_tab(&crate::workspace::POLICY, true, false) == rules::LastTabClosed::GiveWay
        {
            self.show_in_place(in_place, self.workspaces.next_with_tabs());
        }
        self.frames.forget(tab.id, close);
        self.refresh();
        self.tabs_changed();
        ide_core::memory::give_back_soon();
    }

    fn show_in_place(self: &Rc<Self>, replaced: Option<Rc<TabWindow>>, next: Option<WorkspaceId>) {
        if let (Some(replaced), Some(next)) = (replaced, next) {
            self.show_workspace(next, Some(replaced));
        }
    }

    fn close_all(&self) {
        self.stage.set(Stage::Closing);
        let _forget = Forgets(self.id());
        for workspace in self.workspaces.all() {
            for tab in workspace.tabs() {
                end(workspace.id, &tab);
            }
            crate::panels::workspace_closed(&workspace.handle());
        }
        self.frames.close_all();
        if let Some(quick) = self.quick.get() {
            quick.close();
        }
        self.workspaces.clear();
    }

    pub(crate) fn closed(&self) {
        if !self.is_closing() {
            self.close_all();
        }
    }

    pub(super) fn tab_window_closed(self: &Rc<Self>, id: TabId) {
        if self.is_closing() || self.frames.of(id).is_none() {
            return;
        }
        if let Some(tab) = self.workspaces.tab(id) {
            self.remove_tab(&tab, false);
        } else {
            self.frames.forget(id, false);
        }
    }

    pub(crate) fn busy(&self) -> Vec<String> {
        self.workspaces.busy()
    }
}

/// Closes any tab of `window` without asking, as what runs in it or the iPhone, which asked there, wants.
pub(crate) fn end_tab(window: &Rc<Window>, tab: &Rc<Tab>) {
    window.remove_tab(tab, true);
}

#[derive(Debug, Clone, Copy)]
enum Retry {
    Tab(TabId),
    Workspace(WorkspaceId),
    Window,
}

impl Retry {
    fn close_again(self, window: &Rc<Window>) {
        match self {
            Retry::Tab(id) => window.close_tab(id),
            Retry::Workspace(id) => window.close_workspace(id),
            Retry::Window => window.close_window(),
        }
    }
}

fn confirm(mtm: MainThreadMarker, busy: &[String]) -> bool {
    let Some(app) = crate::state::try_app() else {
        return true;
    };
    if !rules::asks(busy, app.config().window.confirm_close) {
        return true;
    }
    if ide_ui_common::unattended::is() {
        #[cfg(feature = "selftest")]
        crate::selftest::menus::asked(busy);
        return true;
    }
    let message = t("Laufende Programme beenden?");
    let detail = tf(
        "Diese Programme laufen noch und werden beendet: {}",
        &[&busy.join(", ")],
    );
    crate::quit::ask(mtm, message, &detail, t("Beenden"))
}

fn end(workspace: WorkspaceId, tab: &Tab) {
    if tab.as_hosted().is_some_and(|hosted| hosted.kind() == TabKind::File) {
        let handle = ide_ui_common::workspace_host::Workspace::new(workspace);
        ide_ui_editor::closing(&handle, tab.id);
    }
    tab.close();
}
