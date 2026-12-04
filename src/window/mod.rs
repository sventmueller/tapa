//! A window of the app (E20): its workspaces in the sidebar and each tab of a workspace as a window of the
//! workspace's native tab group, as in Finder, every one with its own sidebar of the same workspaces. Picking another
//! workspace swaps the tab group in place; the panes of a tab fill its window (E12).

mod closing;
mod delegate;
mod frame;
mod frames;
mod full_screen;
mod geometry;
mod group;
mod hosted;
mod last;
mod panels;
mod plus_menu;
#[cfg(feature = "selftest")]
mod probe;
mod quick;
mod release;
mod restore;
pub(crate) mod session;
pub(crate) mod spoken_tab;
mod tabs;
mod title;
pub(crate) mod toolbar;
mod workspaces;

pub(crate) use last::store as store_last_window;
pub(crate) use session::{start_folder, toggle_field};

use ide_ui_common::workspace_host::TabId;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ide_terminal::Program;
use ide_ui_common::workspace_host::WindowId;
use ide_ui_terminal::Change;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSLayoutConstraint, NSView, NSWindow};
use objc2_foundation::NSArray;

use crate::state::app;
use crate::tab::{Tab, TabContent};
use crate::workspace::Workspace;
use frame::TabWindow;
use frames::Frames;
use ide_ui_workspaces::reports;
use ide_workspaces::away::Departures;
use quick::Quick;
use workspaces::Workspaces;

/// A window with its workspaces, shown as the tab windows of the one in front.
pub(crate) struct Window {
    id: WindowId,
    mtm: MainThreadMarker,
    workspaces: Workspaces,
    /// The window of every tab of every workspace, on screen or kept off it while another workspace shows.
    frames: Frames,
    quick: OnceCell<Quick>,
    /// Set while the window closes, so that tabs closing with it do not close it again.
    closing: Cell<bool>,
    /// Set while the window opens again from what was stored, so that tabs coming back stay off screen until all are.
    restoring: Cell<bool>,
    /// Set until the hosted tabs of the workspaces off screen came back after the window showed.
    hosting_later: Cell<bool>,
    /// The sidebar setting the window last followed, so that reading the settings again changes the sidebar only
    /// when that setting changed.
    sidebar_setting: Cell<bool>,
    /// Session events may arrive in bursts, each asking for the same window and sidebar update.
    refresh_queued: Cell<bool>,
    /// The workspaces whose windows left the screen, which go once they stayed away for a while.
    away: RefCell<Departures>,
}

impl Window {
    /// Shows a window with a tab in its Terminal in `folder`, running `program` or the profile's shell: the window
    /// whose tabs were all closed, with the workspaces it keeps, else a new one.
    pub(crate) fn open(folder: Option<PathBuf>, program: Option<Program>) -> Rc<Window> {
        let config = app().config();
        let asleep = app().windows.borrow().iter().find(|window| window.is_asleep()).cloned();
        let window = asleep.clone().unwrap_or_else(|| {
            let window = Window::empty();
            window.workspaces.add_scratch();
            window
        });
        let Some(scratch) = window.workspaces.scratch() else {
            return window;
        };
        let folder =
            folder.unwrap_or_else(|| session::start_folder(&config, None, config.window.inherit_directory.window));
        let tab = window.make_tab(folder, program);
        scratch.tabs.borrow_mut().push(tab.clone());
        scratch.tabs.borrow_mut().select(TabId::new(tab.id));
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

    /// Whether all its tabs were closed, so that no window of it shows, while it keeps its workspaces.
    pub(crate) fn is_asleep(&self) -> bool {
        !self.is_quick() && self.frames.is_empty() && !self.closing.get()
    }

    /// A window without workspaces or `NSWindow` yet, which the app knows.
    fn empty() -> Rc<Window> {
        let app = app();
        let id = app.next_id();
        let window = Rc::new(Window {
            id: WindowId::new(id),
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
        app.windows.borrow_mut().push(window.clone());
        window
    }

    /// The window's id.
    pub(crate) fn id(&self) -> u64 {
        self.id.get()
    }

    /// Whether `ns_window` is this window's: one of its tabs' windows or the quick terminal's panel.
    pub(crate) fn owns(&self, ns_window: &NSWindow) -> bool {
        self.quick.get().is_some_and(|quick| quick.owns(ns_window)) || self.frames.owns(ns_window)
    }

    /// Whether the session view `view` is in one of the window's tabs.
    pub(crate) fn holds_view(&self, view: u64) -> bool {
        self.workspaces.tab_of_view(view).is_some()
    }

    /// The `NSWindow` in front: that of the selected workspace's tab in front, or the quick terminal's panel.
    pub(crate) fn front_ns_window(&self) -> Option<Retained<NSWindow>> {
        if let Some(quick) = self.quick.get() {
            return Some(quick.panel());
        }
        Some(self.front_frame()?.ns.clone())
    }

    /// The `NSWindow`s of the tabs of the workspace `workspace`, on screen or off it.
    pub(crate) fn workspace_ns_windows(&self, workspace: u64) -> Vec<Retained<NSWindow>> {
        self.frames
            .all()
            .into_iter()
            .filter(|frame| frame.workspace == workspace)
            .map(|frame| frame.ns.clone())
            .collect()
    }

    /// The window of the tab in front.
    pub(super) fn front_frame(&self) -> Option<Rc<TabWindow>> {
        self.frames.of(self.selected_tab_id()?)
    }

    /// The id of the tab in front.
    pub(crate) fn selected_tab_id(&self) -> Option<u64> {
        self.workspaces.selected_tab().map(|tab| tab.id)
    }

    /// The window's workspaces in their order.
    pub(crate) fn workspaces(&self) -> Vec<Rc<Workspace>> {
        self.workspaces.all()
    }

    /// The workspace of the tab window in front.
    pub(crate) fn selected_workspace(&self) -> Option<Rc<Workspace>> {
        self.workspaces.selected()
    }

    /// The tabs of every workspace, workspace by workspace.
    pub(crate) fn tabs(&self) -> Vec<Rc<Tab>> {
        self.workspaces.tabs()
    }

    /// The quick terminal's panel came to the front: what its tab needed attention for has had it.
    pub(crate) fn front_seen(&self) {
        if let Some(tab) = self.workspaces.selected_tab() {
            tab.seen();
            self.refresh();
        }
    }

    /// The tab `id`, in whichever workspace.
    pub(crate) fn tab(&self, id: u64) -> Option<Rc<Tab>> {
        self.workspaces.tab(id)
    }

    /// The session view of the active pane of the tab in front.
    pub(crate) fn focused_view(&self) -> Option<Retained<ide_ui_terminal::TerminalView>> {
        self.workspaces.selected_tab()?.focused_view()
    }

    /// Where the user types in session `view`.
    pub(crate) fn context(&self, view: u64) -> Option<ide_suggest::Context> {
        self.workspaces.tab_of_view(view)?.context(view)
    }

    /// Whether `view` is in the sidebar of the tab in front, with its panels.
    pub(crate) fn sidebar_holds(&self, view: &NSView) -> bool {
        self.front_frame()
            .is_some_and(|frame| view.isDescendantOf(&frame.sidebar_view))
    }

    /// A tab or a pane came, went or moved: the windows are stored soon, unless this one comes back from what was
    /// stored or is the quick terminal's, which is not stored.
    fn tabs_changed(&self) {
        if !self.restoring.get() && !self.is_quick() {
            crate::restore::changed();
        }
    }

    fn make_tab(&self, folder: PathBuf, program: Option<Program>) -> Rc<Tab> {
        let (view, root) = session::make(self.mtm, self.id(), folder.clone(), program);
        Rc::new(Tab::new(app().next_id(), &view, root, folder))
    }

    /// Starts the shells of `tab` that have not started, once their views have their size in the tab's window.
    fn start_sessions(&self, tab: &Tab) {
        let own = self.frames.of(tab.id).map(|frame| frame.ns.clone());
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

    /// Gives the keyboard to the active pane of the tab in front, in its window.
    fn focus_active(&self) {
        if let (Some(window), Some(editor)) = (self.front_ns_window(), self.workspaces.front_editor()) {
            window.makeFirstResponder(Some(&editor));
            return;
        }
        let (Some(window), Some(view)) = (self.front_ns_window(), self.focused_view()) else {
            return;
        };
        window.makeFirstResponder(Some(&view));
        self.show_field_state();
    }

    /// Shows the input field's state of the active pane on the toolbar's switch.
    pub(crate) fn show_field_state(&self) {
        let Some(window) = self.front_ns_window() else {
            return;
        };
        toolbar::show_field(&window, self.focused_view().map(|view| view.field_look()));
    }

    /// Follows the settings: the sidebars show or hide where their setting changed and rename on a click or not, and
    /// the tab titles take the interface size.
    pub(crate) fn config_changed(self: &Rc<Self>) {
        if let Some(quick) = self.quick.get() {
            return quick.follow_config(self.mtm);
        }
        let wanted = app().config().window.sidebar;
        let before = self.sidebar_setting.replace(wanted);
        if ide_workspaces::sidebar::follows(before, wanted, self.sidebar_shown()) {
            self.flip_sidebar();
        }
        self.frames.follow_config(app().config().window.rename_on_click);
        self.refresh();
    }

    /// Shows or hides the sidebar of the window in front and of the other tabs of its group, as its toolbar button
    /// does; new windows follow that choice, which the settings take over.
    pub(crate) fn toggle_sidebar(&self) {
        let Some(collapsed) = self.flip_sidebar() else {
            return;
        };
        let shown = !collapsed;
        for window in app().windows.borrow().iter() {
            window.sidebar_setting.set(shown);
        }
        if app().config().window.sidebar != shown {
            let written = crate::settings::apply(|doc| {
                doc.set(&["window", "sidebar"], shown);
                Ok(true)
            });
            if let Err(error) = written {
                ide_core::diag::report("the sidebar setting", error);
            }
        }
    }

    /// Shows or hides the sidebar of the window in front and of the other tabs of its group; whether it is now hidden.
    fn flip_sidebar(&self) -> Option<bool> {
        let front = self.front_frame()?;
        let collapsed = self.frames.flip_sidebar(&front);
        if !collapsed {
            // A panel whose views went while the sidebar was hidden is built again for it.
            self.show_panels();
        }
        Some(collapsed)
    }

    /// Whether the window in front shows its sidebar.
    pub(crate) fn sidebar_shown(&self) -> bool {
        self.front_frame().is_some_and(|frame| !frame.look().collapsed)
    }

    // MARK: reports

    /// Takes up what session `view` reported.
    pub(crate) fn session_changed(self: &Rc<Self>, view: u64, change: Change) {
        let Some(tab) = self.workspaces.tab_of_view(view) else {
            return;
        };
        if change == Change::Field {
            if self.focused_view().is_some_and(|front| front.id() == view) {
                self.show_field_state();
            }
            return;
        }
        if change == Change::Focused {
            if let Some(terminal) = tab.terminal() {
                terminal.panes.focus(view);
            }
            self.refresh_soon();
            return;
        }
        let shell_done = matches!(change, Change::Exited(ide_core::Ending::Code(0)))
            && ide_ui_terminal::find(view).is_some_and(|view| !view.runs_command());
        if shell_done {
            self.close_session(&tab, view);
            return;
        }
        if matches!(change, Change::CommandFinished(_))
            && let Some(workspace) = self.workspaces.of_tab(tab.id)
        {
            crate::remote::sync(workspace.remote_machine(), ide_ui_remote::Trigger::CommandEnd);
        }
        if matches!(change, Change::Prompt | Change::Directory(_))
            && let Some(workspace) = self.workspaces.of_tab(tab.id)
        {
            workspace.refresh_branch();
            // A command may have changed the repository, which no watcher sees while the file list is closed.
            ide_ui_git::changed(&workspace.base);
        }
        match &change {
            Change::NotificationClose(id) => return crate::notify::close(view, id),
            Change::NotificationsAlive(id) => return crate::notify::alive(view, id),
            _ => {}
        }
        let selected = self.selected_tab_id() == Some(tab.id);
        let front = self.front_ns_window();
        let key = front.as_ref().is_some_and(|window| window.isKeyWindow());
        let mut in_front = selected && key;
        if let Change::Notification(notification) = &change {
            let ns_app = NSApplication::sharedApplication(self.mtm);
            let seen = reports::Seen {
                selected,
                key,
                app_active: ns_app.isActive(),
                app_hidden: ns_app.isHidden(),
                on_screen: front.is_some_and(|window| window.isVisible() && !window.isMiniaturized()),
                focused: self.focused_view().is_none_or(|focused| focused.id() == view),
            };
            in_front = reports::notice_unwanted(notification.occasion, &seen);
        }
        if tab.changed(view, &change, in_front) {
            self.refresh_soon();
        }
    }

    /// Refreshes once the main thread is through with what it does now, however often it is asked for until then.
    pub(crate) fn refresh_soon(&self) {
        if self.refresh_queued.replace(true) {
            return;
        }
        let id = self.id();
        ide_core::main_soon(move || refresh_queued(id));
    }

    /// Shows the workspaces' rows in every sidebar on screen, each tab's title on its window and tab, and the toolbars
    /// as they are now; what shows already stays as it is.
    pub(crate) fn refresh(&self) {
        self.refresh_queued.set(false);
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
            let Some(&(row, entry)) = entries.get(&frame.tab) else {
                continue;
            };
            let Some(tab) = self.workspaces.tab(frame.tab) else {
                continue;
            };
            frame.update_tab_title(&tab, entry, &home);
            frame.show_mark(entry.mark());
            show_heading(&frame, row, entry, &home);
            if ide_ui_common::util::window_in_front(&frame.ns) || selected == Some(frame.tab) || !frame.filled.get() {
                show_sidebar(&frame, &rows, &tab);
            }
        }
        self.show_panels();
    }

    /// What the window of tab `id` needs before it draws as it comes to the front: its heading, the rows of its
    /// sidebar and the panel of its workspace there; titles and the other windows follow with the refresh after it
    /// drew.
    fn show_front(&self, id: u64) {
        if let (Some(frame), Some(tab)) = (self.frames.of(id), self.workspaces.tab(id)) {
            let rows = self.workspaces.rows();
            let front = rows
                .iter()
                .find_map(|row| Some((row, row.tabs.iter().find(|entry| entry.id == id)?)));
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

/// Refreshes window `id` if its refresh is still to come.
fn refresh_queued(id: u64) {
    if let Some(window) = crate::state::try_app().and_then(|app| app.window(id))
        && window.refresh_queued.get()
    {
        window.refresh();
    }
}

/// Shows in `frame`'s heading the folder of `entry`, a tab of workspace `row`, and its branch.
fn show_heading(frame: &TabWindow, row: &ide_ui_workspaces::Workspace, entry: &ide_ui_workspaces::Entry, home: &Path) {
    let branch =
        ide_workspaces::sidebar::branch(entry.branch.as_deref(), &entry.folder, &row.base, row.branch.as_deref());
    frame.show_heading(&entry.shown_folder(home), branch);
}

/// Brings the sidebar of `frame`, `tab`'s window, in line with `rows`, and the switches of its toolbar.
fn show_sidebar(frame: &TabWindow, rows: &Rc<[ide_ui_workspaces::Workspace]>, tab: &Tab) {
    frame.filled.set(true);
    frame.sidebar.show(rows.clone(), Some(frame.workspace));
    toolbar::show_field(&frame.ns, tab.focused_view().map(|view| view.field_look()));
    // AppKit makes the toolbar's items only once the window shows, after the sidebar's look was applied.
    toolbar::follow_sidebar(&frame.ns, frame.sidebar_collapsed());
}

/// Puts `view` into `body`, filling it below the toolbar and the tab bar.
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

/// Has the agent button of every toolbar follow the agents installed now, which decide whether a click opens one
/// directly; they are looked for again first.
pub(crate) fn follow_agent_buttons() {
    let Some(mtm) = MainThreadMarker::new() else { return };
    ide_ui_agent::agents_changed();
    for ns_window in objc2_app_kit::NSApplication::sharedApplication(mtm).windows().iter() {
        toolbar::follow_agents(&ns_window);
    }
}

/// The app came to the front: the editors look at their files, which may have changed while no watcher ran, and the
/// Git panels read their repositories again.
pub(crate) fn app_activated() {
    ide_ui_editor::check_disk();
    let Some(app) = crate::state::try_app() else { return };
    for window in app.windows.borrow().iter() {
        for workspace in window.workspaces() {
            ide_ui_git::changed(&workspace.base);
        }
    }
}
