//! A window stored as the app quits and opened again at the next start (F71), with its workspaces, their tabs as
//! windows of each workspace's tab group, the windows dragged out of a group, and the sidebar.

use ide_ui_common::workspace_host::TabId;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use ide_core::panes::layout::{Layout, Node, WindowTab};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use term_ui_panes::Panes;

use super::frame::Look;
use super::frames::{Frames, RestoredFrame};
use super::{Window, geometry, session};
use crate::restore::{Budget, SavedGroup, SavedSession, SavedWindow, SavedWorkspace, put_rows};
use crate::state::{app, try_app};
use crate::tab::Tab;
use crate::workspace::Workspace;
use ide_restore::plan::{self as rules, Hosted, Keep, Plan, Shells};

thread_local! {
    static RESTORED_SHELLS: RefCell<Shells> = RefCell::default();
}

/// Leave time for input and drawing between shell starts.
const SHELL_START_GAP: Duration = Duration::from_millis(4);

fn start_next_shell_tab() {
    if crate::quit::left() {
        return;
    }
    let next = RESTORED_SHELLS.with(|shells| shells.borrow_mut().next_due());
    if let Some((window, tab)) = next {
        if let Some(window) = try_app().and_then(|app| app.window(window))
            && let Some(tab) = window.tab(tab)
        {
            window.frames.build_waiting(&tab, window.selected_tab_id());
            window.start_sessions(&tab);
        }
        ide_core::main_after(SHELL_START_GAP, start_next_shell_tab);
    }
}

impl Window {
    /// The window as it is now, with up to `lines` rows of history per session, without its Terminal; none for a
    /// window that neither shows nor holds a workspace the user keeps.
    pub(crate) fn snapshot(&self, lines: usize, budget: &mut Budget) -> Option<SavedWindow> {
        self.sync_order();
        let budget = RefCell::new(budget);
        let mut workspaces = Vec::new();
        let mut selected = None;
        for workspace in self.workspaces.all() {
            let Some((mut stored, kept)) = snapshot_workspace(&workspace, lines, &budget) else {
                continue;
            };
            stored.separate = separate_groups(&self.frames, &workspace, &kept);
            if self.workspaces.selected_id() == Some(workspace.id) {
                selected = Some(workspaces.len());
            }
            workspaces.push(stored);
        }
        let front = self.front_frame();
        if workspaces.is_empty() && front.is_none() {
            return None;
        }
        let look = front.as_ref().map(|front| front.look());
        Some(SavedWindow {
            frame: front.map(|front| rect(front.ns.frame())),
            workspaces,
            selected,
            sidebar_hidden: look.is_some_and(|look| look.collapsed),
            sidebar_width: look.map(|look| look.width),
            without_scratch: true,
            grouped: false,
        })
    }

    /// Opens `saved` again: a new Terminal, then its workspaces, tabs and panes with shells in their folders, each tab
    /// in its window, at its frame while that is on a screen.
    pub(crate) fn reopen(saved: &SavedWindow) -> Rc<Window> {
        let window = Window::empty();
        window.restoring.set(true);
        let scratch = window.workspaces.add_scratch();
        let look = Look {
            collapsed: saved.sidebar_hidden,
            width: saved
                .sidebar_width
                .unwrap_or(geometry::SIDEBAR_WIDTH)
                .clamp(geometry::SIDEBAR_MIN, geometry::SIDEBAR_MAX),
        };
        let frame = saved
            .frame
            .map(ns_rect)
            .filter(|frame| geometry::on_a_screen(window.mtm, *frame));
        let reopen = Reopen {
            window: &window,
            look,
            place: Cell::new(frame),
        };
        let mut selected = scratch.id;
        let mut with_agents = Vec::new();
        let mut later = VecDeque::new();
        for (index, stored) in saved.workspaces.iter().enumerate() {
            let Some(Plan { hosted, eager }) = rules::plan(saved, index, &scratch.base) else {
                continue;
            };
            let workspace = reopen.workspace(stored, eager);
            if hosted && eager {
                with_agents.push((workspace.clone(), stored));
            } else if hosted {
                later.push_back((workspace.clone(), stored.clone()));
            }
            if saved.selected == Some(index) {
                selected = workspace.id;
            }
        }
        let hosted = |id: u64| with_agents.iter().any(|(workspace, _)| workspace.id == id);
        if let Some(front) = window.workspaces.get(selected)
            && front.tabs.borrow().is_empty()
            && !hosted(front.id)
        {
            reopen.terminal_in_front(&front);
        }
        for (workspace, stored) in &with_agents {
            reopen.hosted(workspace, stored);
        }
        for workspace in window
            .workspaces
            .all()
            .into_iter()
            .filter(|workspace| !workspace.scratch)
        {
            if let Some(stored) = saved.workspaces.iter().find(|stored| stored.base == workspace.base) {
                reopen.separate(&workspace, &stored.separate);
            }
        }
        window.restoring.set(false);
        reopen.queue_shells();
        window.workspaces.select(selected);
        window.show_workspace(selected, None);
        window.focus_active();
        if !later.is_empty() {
            window.hosting_later.set(true);
            let next = Rc::clone(&window);
            ide_core::main_thread::after_frame(move || host_later(next, later, look));
        }
        window
    }

    /// Whether the hosted tabs of workspaces off screen are still to come back, before which nothing is stored.
    pub(crate) fn hosting_later(&self) -> bool {
        self.hosting_later.get()
    }

    /// A restored tab taking the keyboard starts before the next key can arrive.
    pub(super) fn start_restored_shells(&self, tab: &Tab) {
        let waiting = RESTORED_SHELLS.with(|shells| shells.borrow_mut().take((self.id(), tab.id)));
        if waiting {
            self.start_sessions(tab);
        }
    }
}

/// A window opening again from what was stored, with the sidebar its tabs' windows show and where they go.
struct Reopen<'a> {
    window: &'a Rc<Window>,
    look: Look,
    /// The stored frame while it is on a screen, else where the first window built went.
    place: Cell<Option<NSRect>>,
}

impl Reopen<'_> {
    /// Adds the workspace and its tabs at the place, building their windows now for groups needed at launch.
    fn workspace(&self, stored: &SavedWorkspace, eager: bool) -> Rc<Workspace> {
        let window = self.window;
        let workspace = match &stored.remote {
            Some(target) => {
                let remote = app().remotes.at(target.clone(), stored.base.clone());
                remote.connect();
                let workspace = Rc::new(Workspace::remote(app().next_id(), remote, stored.name.clone()));
                window.workspaces.insert(workspace.clone());
                workspace
            }
            None => window.workspaces.add(stored.base.clone(), stored.name.clone()),
        };
        workspace.set_trusted(stored.trusted);
        *workspace.panels.borrow_mut() = stored.panels.into();
        window.workspaces.select(workspace.id);
        for (at, tab) in stored.layout.tabs.iter().enumerate() {
            let Some(tab) = self.tab(&tab.root) else {
                continue;
            };
            {
                let mut tabs = workspace.tabs.borrow_mut();
                tabs.push(tab.clone());
                if stored.layout.selected == Some(at) || tabs.selected_id().is_none() {
                    tabs.select(TabId::new(tab.id));
                }
            }
            if eager {
                let frame = window.attach(&tab, workspace.id, None, self.place.get(), Some(self.look));
                if self.place.get().is_none() {
                    self.place.set(Some(frame.ns.frame()));
                }
            } else {
                let recipe = RestoredFrame {
                    workspace: workspace.id,
                    frame: self.place.get(),
                    look: self.look,
                };
                window.frames.keep_waiting(tab.id, recipe);
            }
        }
        workspace
    }

    /// Gives `front`, the workspace in front without a tab, a terminal, so that its window opens where it was.
    fn terminal_in_front(&self, front: &Workspace) {
        let window = self.window;
        let tab = window.make_tab(front.base.clone(), None);
        front.tabs.borrow_mut().push(tab.clone());
        front.tabs.borrow_mut().select(TabId::new(tab.id));
        window.attach(&tab, front.id, None, self.place.get(), Some(self.look));
    }

    /// Opens the agent, browser and editor tabs of `workspace` again at their places, resuming the agents' sessions,
    /// loading each page once its tab first shows and reading the files; a workspace left without a tab, as nothing
    /// came back, gets a terminal.
    fn hosted(&self, workspace: &Rc<Workspace>, stored: &SavedWorkspace) {
        let window = self.window;
        let mut selected = workspace.tabs.borrow().selected_id().map(TabId::get);
        for (at, was_selected, hosted) in rules::hosted_tabs(stored) {
            window.workspaces.select(workspace.id);
            let reopened = match hosted {
                Hosted::Agent(session) => crate::agent::reopen(workspace.id, session),
                Hosted::Browser(url) => crate::browser::reopen(workspace.id, url),
                Hosted::File(path) => crate::editor_tab::reopen(window, workspace.id, path),
            };
            let Some(id) = reopened else {
                continue;
            };
            workspace.tabs.borrow_mut().move_to(TabId::new(id), at);
            if was_selected || selected.is_none() {
                selected = Some(id);
            }
        }
        if workspace.tabs.borrow().is_empty() {
            let tab = window.make_tab(workspace.base.clone(), None);
            workspace.tabs.borrow_mut().push(tab.clone());
            selected = Some(tab.id);
            window.attach(&tab, workspace.id, None, None, None);
        }
        if let Some(id) = selected {
            workspace.select_tab(TabId::new(id));
        }
    }

    /// Shows the windows dragged out of `workspace`'s tab group again, each group at its frame.
    fn separate(&self, workspace: &Workspace, groups: &[SavedGroup]) {
        let window = self.window;
        let tabs = workspace.tabs();
        for group in groups {
            let members: Vec<Rc<Tab>> = group.tabs.iter().filter_map(|at| tabs.get(*at).cloned()).collect();
            let frame = ns_rect(group.frame);
            if members.is_empty() || !geometry::on_a_screen(window.mtm, frame) {
                continue;
            }
            for tab in &members {
                if let Some(own) = window.frames.of(tab.id) {
                    own.ns.setFrame_display(frame, false);
                }
            }
            window.frames.bring_back(&members, None, None, window.selected_tab_id());
        }
    }

    /// A terminal tab with the panes of `root`, each session's view in its stored folder with its history.
    fn tab(&self, root: &Node<SavedSession>) -> Option<Rc<Tab>> {
        let window = self.window;
        let mut opened: Vec<(u64, &SavedSession)> = Vec::new();
        let panes = Panes::from_layout(window.mtm, root, |saved| {
            let folder = if saved.folder.is_dir() {
                saved.folder.clone()
            } else {
                let config = app().config();
                session::start_folder(&config, None, false)
            };
            let (view, view_root) = session::make(window.mtm, window.id(), folder, None);
            put_rows(view.id(), saved.rows.clone());
            if let Some(on) = saved.field {
                view.set_field_enabled(on);
            }
            opened.push((view.id(), saved));
            (view.id(), view_root)
        })?;
        let tab = Rc::new(Tab::with_panes(app().next_id(), panes));
        for (view, saved) in opened {
            let folder = ide_ui_terminal::find(view).map_or_else(|| saved.folder.clone(), |view| view.cwd());
            tab.add_session(view, folder);
            let Some(terminal) = tab.terminal() else { continue };
            if let Some(session) = terminal.sessions.borrow_mut().get_mut(&view) {
                session.title.clone_from(&saved.title);
            }
            if saved.focused {
                terminal.panes.focus(view);
            }
        }
        Some(tab)
    }

    /// Has the shells of the terminal tabs start one after another, those of windows on screen first.
    fn queue_shells(&self) {
        let window = self.window;
        let mut tabs = window.workspaces.tabs();
        tabs.retain(|tab| tab.terminal().is_some());
        // Detached windows already on screen should fill before the tabs behind them.
        tabs.sort_by_cached_key(|tab| !window.frames.of(tab.id).is_some_and(|frame| frame.ns.isVisible()));
        let schedule =
            RESTORED_SHELLS.with(|shells| shells.borrow_mut().queue(tabs.iter().map(|tab| (window.id(), tab.id))));
        if schedule {
            ide_core::main_thread::after_frame(|| ide_core::main_after(SHELL_START_GAP, start_next_shell_tab));
        }
    }
}

/// Opens the agent, browser and editor tabs of the workspaces off screen in `later` again, one workspace after each
/// frame; nothing is stored until all are back, so that a quit before keeps them.
fn host_later(window: Rc<Window>, mut later: VecDeque<(Rc<Workspace>, SavedWorkspace)>, look: Look) {
    if crate::quit::left() {
        return;
    }
    let next = later.pop_front().filter(|_| !window.closing.get());
    let Some((workspace, stored)) = next else {
        window.hosting_later.set(false);
        crate::restore::changed();
        return;
    };
    if window.workspaces.get(workspace.id).is_some() {
        let shown = window.workspaces.selected_id();
        let front = workspace.tabs.borrow().selected_id();
        // A workspace that shows by now takes its tabs into its group on screen, the others keep them off screen.
        let on_screen = shown == Some(workspace.id);
        window.restoring.set(!on_screen);
        let reopen = Reopen {
            window: &window,
            look,
            place: Cell::new(None),
        };
        reopen.hosted(&workspace, &stored);
        window.restoring.set(false);
        if let Some(shown) = shown {
            window.workspaces.select(shown);
        }
        if on_screen && let Some(front) = front {
            window.select(front.get());
        }
    }
    ide_core::main_thread::after_frame(move || host_later(window, later, look));
    // The next frame comes only with the run loop's next turn, which this empty job brings about.
    ide_core::main_soon(|| {});
}

/// The tab groups on screen of `workspace` but the one with its tab in front, by the places of their tabs among
/// `kept`, the ids of the tabs stored in their order.
fn separate_groups(frames: &Frames, workspace: &Workspace, kept: &[u64]) -> Vec<SavedGroup> {
    let tabs: Vec<u64> = workspace.tabs().iter().map(|tab| tab.id).collect();
    let front = workspace.tabs.borrow().selected_id().map(TabId::get);
    rules::separate(&tabs, front, kept, |tab| {
        let frame = frames.of(tab).filter(|frame| frame.is_shown())?;
        Some((frames.group_tabs(&frame), rect(frame.ns.frame())))
    })
}

/// What is stored of `workspace`, also without tabs: its tabs with their panes, sessions and history; and the ids of
/// the tabs stored, in their order. Nothing of the Terminal.
fn snapshot_workspace(
    workspace: &Workspace,
    lines: usize,
    budget: &RefCell<&mut Budget>,
) -> Option<(SavedWorkspace, Vec<u64>)> {
    if workspace.scratch {
        return None;
    }
    let front = workspace.tabs.borrow().selected_id().map(TabId::get);
    let tabs = workspace.tabs();
    let kept = rules::keep(
        tabs.iter().map(|tab| (tab.id, keep(workspace.id, tab, lines, budget))),
        front,
    );
    let stored = SavedWorkspace {
        base: workspace.base.clone(),
        name: workspace.custom_name(),
        layout: Layout {
            tabs: kept.terminals.into_iter().map(|root| WindowTab { root }).collect(),
            selected: kept.selected,
        },
        trusted: crate::workspace::POLICY.stores_trust() && workspace.is_trusted(),
        agents: kept.agents,
        browsers: kept.browsers,
        files: kept.files,
        panels: (*workspace.panels.borrow()).into(),
        separate: Vec::new(),
        remote: workspace.remote_machine().map(|remote| remote.target()),
        documents: Vec::new(),
        document: None,
    };
    Some((stored, kept.ids))
}

/// What `tab` of workspace `workspace` keeps: an agent's session, an editor's file or a browser's page, else a
/// terminal's panes with up to `lines` rows of history per session.
fn keep(workspace: u64, tab: &Tab, lines: usize, budget: &RefCell<&mut Budget>) -> Option<Keep<Node<SavedSession>>> {
    if let Some(session) = tab.as_hosted().and_then(|hosted| crate::agent::kept(&hosted.key()?)) {
        return Some(Keep::Agent(session));
    }
    if let Some(path) = crate::editor_tab::kept(workspace, tab) {
        return Some(Keep::File(path));
    }
    if let Some(url) = crate::browser::kept(workspace, tab) {
        return Some(Keep::Browser(url));
    }
    snapshot_tab(tab, lines, budget).map(Keep::Terminal)
}

fn snapshot_tab(tab: &Tab, lines: usize, budget: &RefCell<&mut Budget>) -> Option<Node<SavedSession>> {
    let focused = tab.focused();
    let terminal = tab.terminal()?;
    let sessions = terminal.sessions.borrow();
    terminal.panes.to_layout(&|view| {
        let known = sessions.get(&view);
        let found = ide_ui_terminal::find(view);
        let folder = known
            .map(|session| session.folder.clone())
            .or_else(|| found.as_ref().map(|view| view.cwd()))?;
        let rows = if lines > 0 {
            let mut budget = budget.borrow_mut();
            let bytes = budget.available();
            let mut rows = found
                .as_ref()
                .and_then(|found| found.with_session(|session| session.restore_rows(lines, bytes)))
                .unwrap_or_else(|| crate::restore::pending_rows(view, lines, bytes));
            budget.spent(&rows);
            ide_core::redact::redact_lines(&mut rows);
            rows
        } else {
            Vec::new()
        };
        Some(SavedSession {
            folder,
            title: known.and_then(|session| {
                session
                    .title
                    .as_deref()
                    .map(|title| ide_core::redact::redact(title).into_owned())
            }),
            focused: focused == Some(view),
            rows,
            field: found.as_ref().map(|view| view.field_enabled()),
        })
    })
}

fn rect(frame: NSRect) -> [f64; 4] {
    [frame.origin.x, frame.origin.y, frame.size.width, frame.size.height]
}

fn ns_rect([x, y, width, height]: [f64; 4]) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}
