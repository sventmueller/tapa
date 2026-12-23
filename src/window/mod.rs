//! A window of the app (E20, E12): each tab of a workspace is a window of the workspace's native tab group.

mod closing;
mod delegate;
mod exchange;
#[cfg(feature = "appkit-tests")]
pub(crate) use exchange::exchange_to;
mod flags;
mod frame;
mod frames;
mod full_screen;
mod geometry;
mod group;
mod hosted;
mod last;
mod model;
mod panels;
mod plus_menu;
#[cfg(feature = "selftest")]
mod probe;
mod quick;
mod release;
mod restore;
pub(crate) mod session;
pub(crate) mod spoken_tab;
pub(crate) mod stale_press;
pub(crate) use stale_press::install as watch_presses;
mod tabs;
pub(crate) use tabs::run_in_new_tab;
mod title;
pub(crate) mod toolbar;
mod workspaces;

pub(crate) use closing::end_tab;
pub(crate) use last::store as store_last_window;
pub(crate) use release::memory_short;
pub(crate) use restore::wake;
pub(crate) use session::{start_folder, toggle_field};
#[cfg(feature = "selftest")]
pub(crate) use stale_press::press_behind_front;

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ide_terminal::Program;
use ide_ui_common::workspace_host::{TabId, WindowId, WorkspaceId};
use ide_ui_terminal::Change;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSLayoutConstraint, NSView, NSWindow};
use objc2_foundation::NSArray;

use crate::state::app;
use crate::tab::{Effect, Tab, TabContent};
use crate::workspace::Workspace;
use frame::TabWindow;
use frames::Frames;
use ide_ui_workspaces::reports;
use ide_workspaces::departures::Departures;
use model::report::Route;
use model::workspaces::Workspaces;
use quick::Quick;

pub(crate) struct Window {
    id: WindowId,
    mtm: MainThreadMarker,
    workspaces: Workspaces,
    /// Kept off screen while another workspace shows.
    frames: Frames,
    quick: OnceCell<Quick>,
    /// Set while the window closes, so that tabs closing with it do not close it again.
    closing: Cell<bool>,
    /// Set while the window opens again from what was stored, so that tabs coming back stay off screen until all are.
    restoring: Cell<bool>,
    hosting_later: Cell<bool>,
    /// So that reading the settings again changes the sidebar only when this setting changed.
    sidebar_setting: Cell<bool>,
    /// Session events may arrive in bursts, each asking for the same window and sidebar update.
    refresh_queued: Cell<bool>,
    away: RefCell<Departures>,
}

impl Window {
    /// Reuses the window whose tabs were all closed, with its workspaces, else opens a new one.
    pub(crate) fn open(folder: Option<PathBuf>, program: Option<Program>) -> Rc<Window> {
        let app = app();
        let config = app.config();
        let asleep = app.windows().into_iter().find(|window| window.is_asleep());
        let window = asleep.clone().unwrap_or_else(|| {
            let window = Window::empty();
            window.add_scratch();
            window
        });
        let Some(scratch) = window.workspaces.scratch() else {
            return window;
        };
        let folder =
            folder.unwrap_or_else(|| session::start_folder(&config, None, config.window.inherit_directory.window));
        let tab = window.make_tab(folder, program);
        scratch.tabs.borrow_mut().push(tab.clone());
        scratch.tabs.borrow_mut().select(tab.id);
        window.workspaces.select(scratch.id);
        window.attach(&tab, scratch.id, None, None, Some(last::look(&config)));
        window.show_workspace(scratch.id, None);
        if asleep.is_none()
            && last::frame(&config).is_none()
            && let (Some(frame), Some(view)) = (window.frames.of(tab.id), tab.focused_view())
        {
            frame.fit_rows(&view, &config);
        }
        window.start_sessions(&tab);
        window.refresh_soon();
        window.tabs_changed();
        window
    }

    /// All its tabs were closed, while it keeps its workspaces.
    pub(crate) fn is_asleep(&self) -> bool {
        !self.is_quick() && self.frames.is_empty() && !self.closing.get()
    }

    fn empty() -> Rc<Window> {
        let app = app();
        let id = WindowId::new(app.next_id());
        let window = Rc::new(Window {
            id,
            mtm: app.mtm,
            workspaces: Workspaces::new(),
            frames: Frames::new(app.mtm, id),
            quick: OnceCell::new(),
            closing: Cell::new(false),
            restoring: Cell::new(false),
            hosting_later: Cell::new(false),
            refresh_queued: Cell::new(false),
            away: RefCell::new(Departures::default()),
            sidebar_setting: Cell::new(app.config().window.sidebar),
        });
        app.add_window(window.clone());
        window
    }

    pub(crate) fn id(&self) -> WindowId {
        self.id
    }

    pub(crate) fn owns(&self, ns_window: &NSWindow) -> bool {
        self.quick.get().is_some_and(|quick| quick.owns(ns_window)) || self.frames.owns(ns_window)
    }

    pub(crate) fn tab_of_view(&self, view: u64) -> Option<Rc<Tab>> {
        self.workspaces.tab_of_view(view)
    }

    pub(crate) fn front_ns_window(&self) -> Option<Retained<NSWindow>> {
        if let Some(quick) = self.quick.get() {
            return Some(quick.panel());
        }
        Some(self.front_frame()?.ns())
    }

    pub(crate) fn workspace_ns_windows(&self, workspace: WorkspaceId) -> Vec<Retained<NSWindow>> {
        self.frames
            .all()
            .into_iter()
            .filter(|frame| frame.workspace == workspace)
            .map(|frame| frame.ns())
            .collect()
    }

    fn tab_ns_window(&self, tab: TabId) -> Option<Retained<NSWindow>> {
        Some(self.frames.of(tab)?.ns())
    }

    pub(super) fn front_frame(&self) -> Option<Rc<TabWindow>> {
        self.frames.of(self.selected_tab_id()?)
    }

    pub(crate) fn selected_tab_id(&self) -> Option<TabId> {
        self.workspaces.selected_tab().map(|tab| tab.id)
    }

    pub(crate) fn workspaces(&self) -> Vec<Rc<Workspace>> {
        self.workspaces.all()
    }

    pub(crate) fn selected_workspace(&self) -> Option<Rc<Workspace>> {
        self.workspaces.selected()
    }

    pub(crate) fn tabs(&self) -> Vec<Rc<Tab>> {
        self.workspaces.tabs()
    }

    fn front_seen(&self) {
        if let Some(tab) = self.workspaces.selected_tab() {
            tab.seen();
            self.refresh();
        }
    }

    pub(crate) fn tab(&self, id: TabId) -> Option<Rc<Tab>> {
        self.workspaces.tab(id)
    }

    pub(crate) fn focused_view(&self) -> Option<Retained<ide_ui_terminal::TerminalView>> {
        self.workspaces.selected_tab()?.focused_view()
    }

    pub(crate) fn context(&self, view: u64) -> Option<ide_suggest::Context> {
        self.workspaces.tab_of_view(view)?.context(view)
    }

    pub(crate) fn sidebar_holds(&self, view: &NSView) -> bool {
        self.front_frame()
            .is_some_and(|frame| view.isDescendantOf(&frame.sidebar_view))
    }

    fn tabs_changed(&self) {
        if !self.restoring.get() && !self.is_quick() {
            crate::restore::changed();
        }
    }

    fn make_tab(&self, folder: PathBuf, program: Option<Program>) -> Rc<Tab> {
        let (view, root) = session::make(self.mtm, self.id(), folder.clone(), program);
        Rc::new(Tab::new(TabId::new(app().next_id()), &view, root, folder))
    }

    /// Shells start only once their views have their size in the tab's window.
    fn start_sessions(&self, tab: &Tab) {
        let own = self.tab_ns_window(tab.id);
        if let Some(window) = own.or_else(|| self.front_ns_window()) {
            window.layoutIfNeeded();
        }
        let sessions = tab.terminal().map(|terminal| terminal.panes.sessions());
        for view in sessions
            .unwrap_or_default()
            .into_iter()
            .filter_map(ide_ui_terminal::find)
        {
            if view.with_session(|_| ()).is_none() {
                session::spawn(&view);
            }
        }
        if self.selected_tab_id() == Some(tab.id) {
            self.focus_active();
        }
    }

    fn focus_active(&self) {
        if let (Some(window), Some(editor)) = (self.front_ns_window(), workspaces::front_editor(&self.workspaces)) {
            window.makeFirstResponder(Some(&editor));
            return;
        }
        let (Some(window), Some(view)) = (self.front_ns_window(), self.focused_view()) else {
            return;
        };
        window.makeFirstResponder(Some(&view));
        self.show_field_state();
    }

    fn show_field_state(&self) {
        let Some(window) = self.front_ns_window() else {
            return;
        };
        toolbar::show_field(&window, self.focused_view().map(|view| view.field_look()));
    }

    pub(crate) fn config_changed(self: &Rc<Self>, config: &term_config::Config) {
        if let Some(quick) = self.quick.get() {
            return quick.follow_config(self.mtm);
        }
        let wanted = config.window.sidebar;
        let before = self.sidebar_setting.replace(wanted);
        if ide_workspaces::sidebar::follows(before, wanted, self.sidebar_shown()) {
            self.flip_sidebar();
        }
        self.frames.follow_config(config.window.rename_on_click);
        self.refresh();
    }

    /// New windows follow the choice, which the settings take over.
    pub(crate) fn toggle_sidebar(&self) {
        let Some(collapsed) = self.flip_sidebar() else {
            return;
        };
        let shown = !collapsed;
        let app = app();
        for window in app.windows() {
            window.sidebar_setting.set(shown);
        }
        if app.config().window.sidebar != shown {
            let written = crate::settings::apply(|doc| {
                doc.set(term_config::key::WINDOW_SIDEBAR, shown);
                Ok(true)
            });
            if let Err(error) = written {
                ide_core::diag::report("the sidebar setting", error);
            }
        }
    }

    fn flip_sidebar(&self) -> Option<bool> {
        let front = self.front_frame()?;
        let collapsed = self.frames.flip_sidebar(&front);
        if !collapsed {
            // A panel whose views went while the sidebar was hidden is built again for it.
            self.show_panels();
        }
        Some(collapsed)
    }

    pub(crate) fn sidebar_shown(&self) -> bool {
        self.front_frame().is_some_and(|frame| !frame.look().collapsed)
    }

    pub(crate) fn session_changed(self: &Rc<Self>, view: u64, change: Change) {
        let Some(tab) = self.workspaces.tab_of_view(view) else {
            return;
        };
        let shell_done = || ide_ui_terminal::find(view).is_some_and(|view| !view.runs_command());
        let (sync_remote, reread_git, notification) = match model::report::route(&change, shell_done) {
            Route::Field => {
                if self.focused_view().is_some_and(|front| front.id() == view) {
                    self.show_field_state();
                }
                return;
            }
            Route::Focused => {
                if let Some(terminal) = tab.terminal() {
                    terminal.panes.focus(view);
                }
                return self.refresh_soon();
            }
            Route::CloseSession => return self.close_session(&tab, view),
            Route::CloseNotification(id) => return crate::notify::close(view, &id),
            Route::Alive(id) => return crate::notify::alive(view, &id),
            Route::Take {
                sync_remote,
                reread_git,
                notification,
            } => (sync_remote, reread_git, notification),
        };
        if let Some(workspace) = self.workspaces.of_tab(tab.id) {
            if sync_remote {
                crate::remote::sync(workspace.remote_machine(), ide_ui_remote::Trigger::CommandEnd);
            }
            if reread_git {
                workspace.refresh_branch();
                // A command may have changed the repository, which no watcher sees while the file list is closed.
                ide_ui_git::changed(&workspace.base);
            }
        }
        let in_front = match &change {
            Change::Notification(notice) if notification => {
                reports::notice_unwanted(notice.occasion, &seen(self, tab.id, view))
            }
            _ => {
                self.selected_tab_id() == Some(tab.id)
                    && self.front_ns_window().is_some_and(|window| window.isKeyWindow())
            }
        };
        let taken = tab.changed(view, &change, in_front);
        match taken.effect {
            Some(Effect::Notify { notification, heading }) => crate::notify::post(view, &notification, &heading),
            Some(Effect::Record(entry)) => app().history.borrow_mut().record(entry),
            None => {}
        }
        if taken.shows {
            self.refresh_soon();
        }
    }

    pub(crate) fn refresh_soon(&self) {
        if self.refresh_queued.replace(true) {
            return;
        }
        let id = self.id();
        ide_core::main_soon(move || refresh_queued(id));
    }

    pub(crate) fn refresh(&self) {
        self.refresh_queued.set(false);
        ide_ui_companion::changed();
        if let Some(quick) = self.quick.get() {
            if let Some(tab) = self.workspaces.selected_tab() {
                quick.show_title(&tab.title());
            }
            return;
        }
        let rows = self.workspaces.rows();
        let entries: HashMap<_, _> = rows
            .iter()
            .flat_map(|row| row.tabs.iter().map(move |entry| (entry.id, (row, entry))))
            .collect();
        let selected = self.selected_tab_id();
        let home = ide_core::home();
        for frame in self.frames.all() {
            let Some(&(row, entry)) = entries.get(&frame.tab.get()) else {
                continue;
            };
            let Some(tab) = self.workspaces.tab(frame.tab) else {
                continue;
            };
            frame.update_tab_title(&tab, entry, &home);
            frame.show_mark(entry.mark());
            show_heading(&frame, row, entry, &home);
            if ide_ui_common::util::window_in_front(&frame.ns()) || selected == Some(frame.tab) || !frame.filled.get() {
                show_sidebar(&frame, &rows, &tab);
            }
        }
        self.show_panels();
    }

    /// Only what must be right before the window draws as it comes to the front; titles and the other windows follow
    /// with the refresh after it drew.
    fn show_front(&self, id: TabId) {
        if let (Some(frame), Some(tab)) = (self.frames.of(id), self.workspaces.tab(id)) {
            let rows = self.workspaces.rows();
            let front = rows
                .iter()
                .find_map(|row| Some((row, row.tabs.iter().find(|entry| entry.id == id.get())?)));
            if let Some((row, entry)) = front {
                show_heading(&frame, row, entry, &ide_core::home());
            }
            show_sidebar(&frame, &rows, &tab);
            self.show_panels();
        }
        if !self.refresh_queued.replace(true) {
            let window = self.id();
            ide_core::main_thread::after_frame(move || refresh_queued(window));
        }
    }
}

fn seen(window: &Window, tab: TabId, view: u64) -> reports::Seen {
    let front = window.front_ns_window();
    let ns_app = NSApplication::sharedApplication(window.mtm);
    reports::Seen {
        selected: window.selected_tab_id() == Some(tab),
        key: front.as_ref().is_some_and(|window| window.isKeyWindow()),
        app_active: ns_app.isActive(),
        app_hidden: ns_app.isHidden(),
        on_screen: front.is_some_and(|window| window.isVisible() && !window.isMiniaturized()),
        focused: window.focused_view().is_none_or(|focused| focused.id() == view),
    }
}

pub(crate) fn by_id(id: WindowId) -> Option<Rc<Window>> {
    crate::state::try_app().and_then(|app| app.window(id))
}

pub(crate) fn with_workspace(workspace: WorkspaceId) -> Option<(Rc<Window>, Rc<Workspace>)> {
    crate::state::try_app()?.windows().into_iter().find_map(|window| {
        let found = window.workspaces.get(workspace)?;
        Some((window, found))
    })
}

fn refresh_queued(id: WindowId) {
    if let Some(window) = crate::window::by_id(id)
        && window.refresh_queued.get()
    {
        window.refresh();
    }
}

fn show_heading(frame: &TabWindow, row: &ide_ui_workspaces::Workspace, entry: &ide_ui_workspaces::Entry, home: &Path) {
    let branch =
        ide_workspaces::sidebar::branch(entry.branch.as_deref(), &entry.folder, &row.base, row.branch.as_deref());
    frame.show_heading(&entry.shown_folder(home), branch);
}

fn show_sidebar(frame: &TabWindow, rows: &Rc<[ide_ui_workspaces::Workspace]>, tab: &Tab) {
    frame.filled.set(true);
    frame.sidebar.show(rows.clone(), Some(frame.workspace.get()));
    toolbar::show_field(&frame.ns(), tab.focused_view().map(|view| view.field_look()));
    // AppKit makes the toolbar's items only once the window shows, after the sidebar's look was applied.
    toolbar::follow_sidebar(&frame.ns(), frame.sidebar_collapsed());
}

pub(super) fn fill(body: &NSView, view: &NSView) {
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    body.addSubview(view);
    let guide = body.safeAreaLayoutGuide();
    NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(&[
        view.leadingAnchor().constraintEqualToAnchor(&body.leadingAnchor()),
        view.trailingAnchor().constraintEqualToAnchor(&body.trailingAnchor()),
        view.bottomAnchor().constraintEqualToAnchor(&body.bottomAnchor()),
        view.topAnchor().constraintEqualToAnchor(&guide.topAnchor()),
    ]));
}

pub(crate) fn follow_agent_buttons() {
    let Some(mtm) = MainThreadMarker::new() else { return };
    ide_ui_agent::agents_changed();
    for ns_window in objc2_app_kit::NSApplication::sharedApplication(mtm).windows().iter() {
        toolbar::follow_agents(&ns_window);
    }
}

/// Files and repositories may have changed while no watcher ran.
pub(crate) fn app_activated() {
    ide_ui_editor::check_disk();
    let Some(app) = crate::state::try_app() else { return };
    for window in app.windows() {
        for workspace in window.workspaces() {
            ide_ui_git::changed(&workspace.base);
        }
    }
}

/// The tab whose window `ns_window` is.
#[cfg(feature = "appkit-tests")]
pub(crate) fn tab_of_ns_window(window: &Window, ns_window: &NSWindow) -> Option<TabId> {
    let frames = window.frames.all();
    let own = frames.iter().find(|frame| std::ptr::eq(&*frame.ns(), ns_window))?;
    Some(own.tab)
}

/// The entries of the `+` menu beside the tab in front, those that cannot be chosen in parentheses.
#[cfg(feature = "appkit-tests")]
pub(crate) fn plus_entries(window: &Window) -> Vec<String> {
    window
        .selected_tab_id()
        .map_or_else(Vec::new, |tab| plus_menu::entries(window.id(), tab))
}

#[cfg(feature = "appkit-tests")]
pub(crate) fn choose_plus_entry(window: &Window, title: &str) -> bool {
    window
        .selected_tab_id()
        .is_some_and(|tab| plus_menu::choose(window.id(), tab, title))
}
