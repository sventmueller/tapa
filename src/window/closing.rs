//! Closing panes, tabs, workspaces and the window, asking first while programs run in them (F213): the last pane
//! takes its tab and its tab's window; a workspace stays without tabs, and a workspace with tabs takes its place on
//! screen, the Terminal first; with the last tab of all no window shows, and the window sleeps with its workspaces
//! until the app is asked for one again. Only the user removes a workspace, never the Terminal.

use ide_ui_common::workspace_host::{TabId, TabKind};
use std::rc::Rc;

use objc2::MainThreadMarker;
use splat_i18n::{t, tf};

use super::Window;
use super::frame::TabWindow;
use crate::state::app;
use crate::tab::{Tab, TabContent};
use ide_workspaces::closing::{self as rules, Active};

impl Window {
    /// What ⌘W does: closes the active pane, the tab with its last pane, and with the last tab what holds it.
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

    /// Closes the active pane, asking first when a program runs in it.
    pub(crate) fn close_pane(self: &Rc<Self>) {
        if let Some(view) = self.workspaces.selected_tab().and_then(|tab| tab.focused()) {
            self.close_view(view);
        }
    }

    /// Closes the pane of session view `view`, asking first when a program runs in it; with the last pane its tab.
    pub(crate) fn close_view(self: &Rc<Self>, view: u64) {
        let Some(tab) = self.workspaces.tab_of_view(view) else {
            return;
        };
        if confirm(self.mtm, &crate::tab::running([view])) {
            self.close_session(&tab, view);
        }
    }

    /// Closes tab `id` with all its panes, asking first when programs run in them.
    pub(crate) fn close_tab(self: &Rc<Self>, id: u64) {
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

    /// Removes workspace `id` with its tabs, asking first when programs run in them; the next workspace takes its
    /// place on screen. The Terminal stays.
    pub(crate) fn close_workspace(self: &Rc<Self>, id: u64) {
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

    /// The close button and Close Window: closing the app's last window quits it, which keeps every workspace, tab
    /// and session for the next start and asks once while programs run; another window closes with all it shows
    /// after one question.
    pub(crate) fn close_window(self: &Rc<Self>) {
        let others = app()
            .windows
            .borrow()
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
                if ide_core::unattended::is() {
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

    /// Whether tab `id`'s window may close: its file is saved and no program runs in it, or the user agreed.
    pub(crate) fn may_close_tab(self: &Rc<Self>, id: u64) -> bool {
        self.workspaces.tab(id).is_none_or(|tab| {
            self.editors_may_close(std::slice::from_ref(&tab), Retry::Tab(id)) && confirm(self.mtm, &tab.busy())
        })
    }

    /// Whether the editors among `tabs` may close: saved, or the user gave up their changes. While a save the user
    /// asked for runs they stay, and `retry` closes again once it wrote the file.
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
                        if let Some(window) = crate::state::try_app().and_then(|app| app.window(window)) {
                            retry.close_again(&window);
                        }
                    });
                }
            });
            let handle = workspace.handle();
            match ide_ui_editor::may_close(&handle, TabId::new(tab.id), &again) {
                ide_ui_editor::Answer::Yes => {}
                ide_ui_editor::Answer::No | ide_ui_editor::Answer::Later => return false,
            }
        }
        true
    }

    /// Whether the window may close: no program runs, or the user agreed.
    pub(crate) fn may_close_window(&self) -> bool {
        confirm(self.mtm, &self.busy())
    }

    pub(super) fn close_session(self: &Rc<Self>, tab: &Rc<Tab>, view: u64) {
        let Some(terminal) = tab.terminal() else {
            return self.remove_tab(tab, true);
        };
        let empty = terminal.panes.remove(view);
        terminal.sessions.borrow_mut().remove(&view);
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

    /// Takes `tab` out of its workspace and closes its window (E20), unless `close` is false as the window closes
    /// already; a workspace left without tabs gives way to the first with tabs where its window showed.
    pub(super) fn remove_tab(self: &Rc<Self>, tab: &Rc<Tab>, close: bool) {
        let Some(workspace) = self.workspaces.of_tab(tab.id) else {
            return;
        };
        if self.is_quick() {
            return self.close_all();
        }
        let in_place = self.frames.of(tab.id).filter(|frame| frame.is_shown());
        end(workspace.id, tab);
        workspace.tabs.borrow_mut().remove(TabId::new(tab.id));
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

    /// Workspace `next` comes to the front at `replaced`'s place, as the workspace `replaced` showed went or has no
    /// tab left; where nothing showed, nothing comes.
    fn show_in_place(self: &Rc<Self>, replaced: Option<Rc<TabWindow>>, next: Option<u64>) {
        if let (Some(replaced), Some(next)) = (replaced, next) {
            self.show_workspace(next, Some(replaced));
        }
    }

    /// Closes everything the window shows and forgets it.
    fn close_all(&self) {
        self.closing.set(true);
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
        app().forget_window(self.id());
        ide_core::memory::give_back_soon();
    }

    /// The user closed the quick terminal's panel, which `windowShouldClose:` agreed to.
    pub(crate) fn closed(&self) {
        if !self.closing.get() {
            self.close_all();
        }
    }

    /// Tab `id`'s window closes, as the user closed its tab or its tab group, which `windowShouldClose:` agreed to.
    pub(crate) fn tab_window_closed(self: &Rc<Self>, id: u64) {
        if self.closing.get() || self.frames.of(id).is_none() {
            return;
        }
        if let Some(tab) = self.workspaces.tab(id) {
            self.remove_tab(&tab, false);
        } else {
            self.frames.forget(id, false);
        }
    }

    /// Every program that runs in the window, for quitting the app.
    pub(crate) fn busy(&self) -> Vec<String> {
        self.workspaces.busy()
    }
}

/// What closes again once the saves a closing waited for are over.
#[derive(Debug, Clone, Copy)]
enum Retry {
    Tab(u64),
    Workspace(u64),
    /// The whole window.
    Window,
}

impl Retry {
    /// Closes again in `window` what waited for a save the user asked for.
    fn close_again(self, window: &Rc<Window>) {
        match self {
            Retry::Tab(id) => window.close_tab(id),
            Retry::Workspace(id) => window.close_workspace(id),
            Retry::Window => window.close_window(),
        }
    }
}

/// Whether the user agrees to end `busy`, the programs that run; at once when none does or the settings do not ask.
fn confirm(mtm: MainThreadMarker, busy: &[String]) -> bool {
    if !rules::asks(busy, app().config().window.confirm_close) {
        return true;
    }
    if ide_core::unattended::is() {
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

/// Ends `tab` of workspace `workspace` as it closes; an editor first lets go of its document.
fn end(workspace: u64, tab: &Tab) {
    if tab.as_hosted().is_some_and(|hosted| hosted.kind() == TabKind::File) {
        let handle =
            ide_ui_common::workspace_host::Workspace::new(ide_ui_common::workspace_host::WorkspaceId::new(workspace));
        ide_ui_editor::closing(&handle, TabId::new(tab.id));
    }
    tab.close();
}
