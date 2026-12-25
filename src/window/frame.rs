//! The window of one tab (E20, F39): a native window in its workspace's tab group with its own toolbar and sidebar.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ide_core::guarded;
use ide_ui_common::ground::{self, Part};
use ide_ui_common::util::ns;
use ide_ui_common::workspace_host::{TabId, WindowId, WorkspaceId};
use ide_ui_workspaces::{Mark, Sidebar};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSAnimatablePropertyContainer, NSBackingStoreType, NSImageView, NSSplitViewController,
    NSSplitViewItem, NSView, NSViewController, NSWindow, NSWindowButton, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect};

use super::delegate::Delegate;
use super::toolbar::Toolbar;
use super::{Window, geometry};
use crate::state::app;

pub(super) mod shell;

pub(crate) struct Ivars {
    window: WindowId,
    /// Changes as tabs trade windows in full screen.
    tab: Cell<TabId>,
    stale_loop: Cell<bool>,
}

define_class!(
    // SAFETY: NSWindow has no subclassing requirements and `TabNsWindow` does not implement Drop.
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "TermTabWindow"]
    #[ivars = Ivars]
    pub(crate) struct TabNsWindow;

    impl TabNsWindow {
        /// AppKit sends this for the tab bar's `+` (E20).
        #[unsafe(method(newWindowForTab:))]
        fn new_window_for_tab(&self, _sender: Option<&AnyObject>) {
            guarded((), || {
                super::plus_menu::open(self, self.ivars().window, self.ivars().tab.get());
            });
        }

        /// The close button, so the whole window closes rather than AppKit closing the tab's window alone.
        #[unsafe(method(closeGroup:))]
        fn close_group(&self, _sender: Option<&AnyObject>) {
            guarded((), || self.on_window(|window, _| window.close_window()));
        }

        /// AppKit lays out the window's whole view tree for the loop, on every switch of tabs, as the tab bar moves
        /// into the window that comes; only keyboard navigation between controls needs the loop.
        #[unsafe(method(recalculateKeyViewLoop))]
        fn recalculate_key_view_loop(&self) {
            self.ivars().stale_loop.set(true);
        }

        #[unsafe(method(selectNextKeyView:))]
        fn select_next_key_view(&self, sender: Option<&AnyObject>) {
            self.fresh_loop();
            // SAFETY: The overridden method, which takes the sender and returns nothing.
            let () = unsafe { msg_send![super(self), selectNextKeyView: sender] };
        }

        #[unsafe(method(selectPreviousKeyView:))]
        fn select_previous_key_view(&self, sender: Option<&AnyObject>) {
            self.fresh_loop();
            // SAFETY: As above.
            let () = unsafe { msg_send![super(self), selectPreviousKeyView: sender] };
        }

        #[unsafe(method(selectKeyViewFollowingView:))]
        fn select_key_view_following(&self, view: Option<&NSView>) {
            self.fresh_loop();
            // SAFETY: The overridden method, which takes a view and returns nothing.
            let () = unsafe { msg_send![super(self), selectKeyViewFollowingView: view] };
        }

        #[unsafe(method(selectKeyViewPrecedingView:))]
        fn select_key_view_preceding(&self, view: Option<&NSView>) {
            self.fresh_loop();
            // SAFETY: As above.
            let () = unsafe { msg_send![super(self), selectKeyViewPrecedingView: view] };
        }

        /// Only the windows of this tab's workspace share its tab group.
        #[unsafe(method(mergeAllWindows:))]
        fn merge_all_windows(&self, _sender: Option<&AnyObject>) {
            guarded((), || self.on_window(|window, tab| window.merge_all(tab)));
        }
    }
);

impl TabNsWindow {
    fn fresh_loop(&self) {
        if self.ivars().stale_loop.replace(false) {
            // SAFETY: NSWindow's method, which takes and returns nothing.
            let () = unsafe { msg_send![super(self), recalculateKeyViewLoop] };
        }
    }

    fn on_window(&self, act: impl FnOnce(&Rc<Window>, TabId)) {
        if let Some(window) = crate::window::by_id(self.ivars().window) {
            act(&window, self.ivars().tab.get());
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    pub(crate) collapsed: bool,
    pub(crate) width: f64,
}

pub(crate) struct TabWindow {
    pub(crate) tab: TabId,
    pub(crate) workspace: WorkspaceId,
    /// Exchanged for another tab's in a switch in full screen.
    shell: RefCell<Retained<NSWindow>>,
    delegate: Retained<Delegate>,
    /// The Tapa window the tab belongs to.
    window: WindowId,
    /// The toolbar of the tab's window, which stays with the window when tabs trade windows in full screen.
    toolbar: RefCell<Retained<Toolbar>>,
    pub(crate) sidebar: Retained<Sidebar>,
    pub(crate) sidebar_view: Retained<NSView>,
    /// Stays with the tab when the window goes.
    content: Retained<NSView>,
    pub(in crate::window) body: Retained<NSView>,
    sidebar_item: Retained<NSSplitViewItem>,
    split: Retained<NSSplitViewController>,
    width: Cell<f64>,
    _divider: ide_ui_common::util::Observation,
    status: Retained<NSImageView>,
    tab_title: RefCell<Option<String>>,
    /// Set once AppKit made the toolbar's items.
    heading: RefCell<Option<[Retained<objc2_app_kit::NSTextField>; 2]>>,
    /// The folder and branch the heading shows, for the toolbar of the next window.
    heading_text: RefCell<Option<(String, String)>>,
    /// A window behind others of its group still shows its rows in the system's overview of the tabs.
    pub(super) filled: Cell<bool>,
    tab_mark: Cell<Option<Mark>>,
    full_screen: RefCell<Vec<ide_ui_common::util::Observation>>,
}

impl TabWindow {
    pub(crate) fn new(
        mtm: MainThreadMarker,
        window: WindowId,
        (tab, workspace): (TabId, WorkspaceId),
        content: &NSView,
        frame: Option<NSRect>,
        look: Look,
    ) -> Rc<TabWindow> {
        let ns_window = make_ns_window(mtm, window, tab, frame);
        ns_window.setTabbingIdentifier(&tabbing_identifier(workspace));
        let toolbar = Toolbar::attach(mtm, &ns_window, window, (tab, workspace));
        let delegate = Delegate::new(mtm, window, Some(tab));
        ns_window.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        let (sidebar, sidebar_view) = make_sidebar(mtm, window, tab);
        let sidebar_controller = NSViewController::new(mtm);
        sidebar_controller.setView(&sidebar_view);
        let sidebar_item = NSSplitViewItem::sidebarWithViewController(&sidebar_controller);
        sidebar_item.setMinimumThickness(geometry::SIDEBAR_MIN);
        sidebar_item.setMaximumThickness(geometry::SIDEBAR_MAX);
        // Above the content's, so resizing the window resizes the content and the sidebar keeps its width.
        sidebar_item.setHoldingPriority(260.0);
        sidebar_item.setCanCollapse(true);
        let body = NSView::new(mtm);
        super::fill(&body, content);
        ground::lay_above(&body, content, Part::Documents);
        ground::lay(&sidebar_view, Part::Sidebar);
        let content_controller = NSViewController::new(mtm);
        content_controller.setView(&body);
        let content_item = NSSplitViewItem::splitViewItemWithViewController(&content_controller);
        content_item.setMinimumThickness(320.0);
        let split = NSSplitViewController::new(mtm);
        split.addSplitViewItem(&sidebar_item);
        split.addSplitViewItem(&content_item);
        let initial = ns_window.frame();
        if let Some(view) = ns_window.contentView() {
            // The window takes the size of its content view controller's view, which is then laid out only once.
            split.view().setFrameSize(view.frame().size);
        }
        ns_window.setContentViewController(Some(&split));
        geometry::set_min_content(&ns_window);
        match frame {
            Some(frame) if ns_window.frame() == frame => {}
            Some(frame) => ns_window.setFrame_display(frame, false),
            None => place_new(&ns_window, initial),
        }
        let divider = watch_divider(mtm, &split, window, tab);
        let full_screen = super::full_screen::follow(&ns_window, &sidebar_view, &body);
        let this = Rc::new(TabWindow {
            tab,
            workspace,
            shell: RefCell::new(ns_window),
            delegate,
            window,
            toolbar: RefCell::new(toolbar),
            sidebar,
            sidebar_view,
            content: content.retain(),
            body,
            sidebar_item,
            split,
            width: Cell::new(look.width),
            _divider: divider,
            status: status_dot(mtm),
            tab_title: RefCell::new(None),
            heading: RefCell::new(None),
            heading_text: RefCell::new(None),
            filled: Cell::new(false),
            tab_mark: Cell::new(None),
            full_screen: RefCell::new(full_screen),
        });
        this.apply(look);
        this
    }

    pub(crate) fn ns(&self) -> Retained<NSWindow> {
        self.shell.borrow().clone()
    }

    /// Must run before the shell starts.
    pub(super) fn fit_rows(&self, view: &ide_ui_terminal::TerminalView, config: &term_config::Config) {
        self.ns().layoutIfNeeded();
        if let Some((_, lines)) = view.grid() {
            geometry::fit_rows(&self.ns(), config, lines);
        }
    }

    pub(super) fn update_tab_title(
        &self,
        tab: &crate::tab::Tab,
        entry: &ide_ui_workspaces::model::Entry,
        home: &std::path::Path,
    ) {
        let title = entry.heading(home);
        if self.tab_title.borrow().as_ref() != Some(&title) {
            *self.tab_title.borrow_mut() = Some(title.clone());
            let text = ns(&title);
            self.ns().setTitle(&text);
            self.ns().tab().setTitle(Some(&text));
            self.ns()
                .tab()
                .setAttributedTitle(Some(&super::tabs::tab_title(tab, &title)));
        }
        let subtitle = ns(&tab.subtitle(entry, home));
        if self.ns().subtitle() != subtitle {
            self.ns().setSubtitle(&subtitle);
        }
    }

    pub(super) fn invalidate_tab_title(&self) {
        self.tab_title.borrow_mut().take();
    }

    pub(super) fn show_heading(&self, folder: &str, branch: &str) {
        *self.heading_text.borrow_mut() = Some((folder.to_owned(), branch.to_owned()));
        if self.heading.borrow().is_none() {
            *self.heading.borrow_mut() = super::title::fields(&self.ns());
        }
        if let Some(fields) = self.heading.borrow().as_ref() {
            super::title::show(fields, folder, branch);
        }
    }

    pub(crate) fn show_mark(&self, mark: Option<Mark>) {
        if self.tab_mark.replace(mark) == mark {
            return;
        }
        let tab = self.ns().tab();
        if let Some(mark) = mark {
            self.status
                .setContentTintColor(Some(&ide_ui_workspaces::mark_color(mark)));
            self.status.setAccessibilityLabel(Some(&ns(mark.spoken())));
        }
        let current = tab.accessoryView(self.ns().mtm());
        if mark.is_some() && current.is_none() {
            tab.setAccessoryView(Some(&self.status));
        } else if mark.is_none() && current.is_some() {
            tab.setAccessoryView(None);
        }
    }

    /// Has macOS end the bars over the content with the soft edge of scrolling content, not a line, as a terminal's
    /// text starts right below.
    pub(crate) fn soften_edge(&self) {
        let mtm = self.ns().mtm();
        let Some(body) = self
            .split
            .splitViewItems()
            .iter()
            .nth(1)
            .map(|item| item.viewController(mtm).view())
        else {
            return;
        };
        // macOS 26 picks the edge by whether a scroll view lies under the bars; this one is empty and draws nothing.
        let scroll = objc2_app_kit::NSScrollView::new(mtm);
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(false);
        scroll.setHasHorizontalScroller(false);
        scroll.setDocumentView(Some(&NSView::new(mtm)));
        scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
        body.addSubview_positioned_relativeTo(&scroll, objc2_app_kit::NSWindowOrderingMode::Below, None);
        ide_ui_common::util::pin_edges(&scroll, &body);
    }

    pub(crate) fn look(&self) -> Look {
        let collapsed = self.sidebar_item.isCollapsed();
        if !collapsed {
            let width = self.sidebar_view.frame().size.width;
            if width >= geometry::SIDEBAR_MIN {
                self.width.set(width);
            }
        }
        Look {
            collapsed,
            width: self.width.get(),
        }
    }

    pub(crate) fn sidebar_collapsed(&self) -> bool {
        self.sidebar_item.isCollapsed()
    }

    pub(crate) fn apply(&self, look: Look) {
        self.width.set(look.width);
        if self.sidebar_item.isCollapsed() != look.collapsed {
            self.sidebar_item.setCollapsed(look.collapsed);
        }
        super::toolbar::follow_sidebar(&self.ns(), look.collapsed);
        if !look.collapsed && (self.sidebar_view.frame().size.width - look.width).abs() >= 1.0 {
            self.split.splitView().setPosition_ofDividerAtIndex(look.width, 0);
        }
    }

    pub(crate) fn slide_sidebar(&self, collapsed: bool) {
        self.look();
        super::toolbar::follow_sidebar(&self.ns(), collapsed);
        self.sidebar_item.animator().setCollapsed(collapsed);
    }

    pub(crate) fn group(&self) -> Vec<Retained<NSWindow>> {
        let windows = self.ns().tabbedWindows().map(|windows| windows.to_vec());
        windows
            .filter(|windows| windows.iter().any(|window| std::ptr::eq(&**window, &*self.ns())))
            .unwrap_or_else(|| vec![self.ns()])
    }

    /// Keeps the native tab and its new-tab button available in a group with one window.
    pub(super) fn show_tab_bar(&self) {
        if self.ns().tabGroup().is_some_and(|group| !group.isTabBarVisible()) {
            self.ns().toggleTabBar(None);
        }
    }

    pub(crate) fn is_shown(&self) -> bool {
        self.group().iter().any(|window| window.isVisible())
    }

    pub(crate) fn groups_with(&self, other: &NSWindow) -> bool {
        self.group().iter().any(|window| std::ptr::eq(&**window, other))
    }

    /// The tab's view stays with the tab; closing the window closes nothing of it.
    pub(crate) fn release(&self) {
        self.ns().setDelegate(None);
        if let Some(toolbar) = self.ns().toolbar() {
            toolbar.setDelegate(None);
        }
        self.sidebar.set_panel(None);
        self.content.removeFromSuperview();
        self.ns().close();
    }

    pub(crate) fn hide(&self) {
        ide_ui_workspaces::swap::hide(&self.ns());
    }
}

fn status_dot(mtm: MainThreadMarker) -> Retained<NSImageView> {
    let status = NSImageView::new(mtm);
    status.setImage(ide_ui_common::util::symbol_at("circle.fill", "", 7.0).as_deref());
    status
}

fn tabbing_identifier(workspace: WorkspaceId) -> Retained<objc2_foundation::NSString> {
    ns(&format!("term.workspace.{}", workspace.get()))
}

fn make_ns_window(mtm: MainThreadMarker, window: WindowId, tab: TabId, frame: Option<NSRect>) -> Retained<NSWindow> {
    // The sidebar runs up under the traffic lights, as in Finder and Mail.
    let style = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Miniaturizable
        | NSWindowStyleMask::Resizable
        | NSWindowStyleMask::FullSizeContentView;
    let config = app().config();
    let frame = frame.map_or_else(
        || geometry::content_rect(&config, true),
        |frame| NSWindow::contentRectForFrameRect_styleMask(frame, style, mtm),
    );
    let this = TabNsWindow::alloc(mtm).set_ivars(Ivars {
        window,
        tab: Cell::new(tab),
        stale_loop: Cell::new(true),
    });
    // SAFETY: NSWindow's designated initializer, called once on the newly allocated window of the main thread.
    let this: Retained<TabNsWindow> = unsafe {
        msg_send![
            super(this),
            initWithContentRect: frame,
            styleMask: style,
            backing: NSBackingStoreType::Buffered,
            defer: false
        ]
    };
    if let Some(button) = this.standardWindowButton(NSWindowButton::CloseButton) {
        // SAFETY: The button's target is the window that owns it, so it outlives the button's weak reference.
        unsafe {
            button.setTarget(Some(&this));
            button.setAction(Some(objc2::sel!(closeGroup:)));
        }
    }
    // SAFETY: The app keeps its own reference, so closing must not release the window under it.
    unsafe { this.setReleasedWhenClosed(false) };
    // Otherwise a table links the key view loop of each row it adds, which lays the row out at once.
    this.setAutorecalculatesKeyViewLoop(true);
    ground::prepare(&this);
    Retained::into_super(this)
}

/// Has the group's other windows take over the sidebar as its divider is dragged or collapsed, so the next tab does
/// not change as it comes to the front.
fn watch_divider(
    mtm: MainThreadMarker,
    split: &NSSplitViewController,
    window: WindowId,
    tab: TabId,
) -> ide_ui_common::util::Observation {
    // SAFETY: AppKit sets its exported notification names when it loads and never changes them.
    let name = unsafe { objc2_app_kit::NSSplitViewDidResizeSubviewsNotification };
    let split_view = split.splitView();
    let object: &AnyObject = &split_view;
    ide_ui_common::util::observe(mtm, name, Some(object), move |_| {
        let Some(window) = crate::window::by_id(window) else {
            return;
        };
        if window.frames.of(tab).is_some_and(|frame| frame.ns().isKeyWindow()) {
            window.frames.sync_look(tab);
        }
    })
}

fn place_new(ns_window: &NSWindow, initial: NSRect) {
    let config = app().config();
    let last = super::last::frame(&config);
    match last {
        Some(last) => ns_window.setFrame_display(NSRect::new(initial.origin, last.size), false),
        None => {
            ns_window.setFrame_display(initial, false);
            geometry::fit_toolbar(ns_window, geometry::content_rect(&config, true).size);
        }
    }
    if let Some(front) = app().front().and_then(|front| front.front_ns_window()) {
        let at = front.frame();
        ns_window.setFrameTopLeftPoint(NSPoint::new(at.origin.x + 24.0, at.origin.y + at.size.height - 24.0));
    } else if let Some(last) = last.filter(|last| geometry::on_a_screen(objc2::MainThreadOnly::mtm(ns_window), *last)) {
        ns_window.setFrameOrigin(last.origin);
    } else {
        ns_window.center();
    }
    geometry::fit_screen(ns_window);
}

fn make_sidebar(mtm: MainThreadMarker, window: WindowId, tab: TabId) -> (Retained<Sidebar>, Retained<NSView>) {
    let (sidebar, view) = Sidebar::new(mtm, move |workspace| {
        // Later, as the window of this sidebar leaves the screen with the workspace it showed.
        ide_core::main_soon(move || {
            if let Some(window) = crate::window::by_id(window) {
                window.show_workspace(WorkspaceId::new(workspace), window.frames.of(tab));
            }
        });
    });
    sidebar.on_action(move |workspace, action| {
        // Later, as the sidebar's menu is still busy with the click.
        ide_core::main_soon(move || {
            if let Some(window) = crate::window::by_id(window) {
                window.row_action(WorkspaceId::new(workspace), action);
            }
        });
    });
    sidebar.on_rename(move |workspace, name| {
        // Later, as the field still ends its editing.
        ide_core::main_soon(move || {
            if let Some(window) = crate::window::by_id(window) {
                window.set_workspace_name(WorkspaceId::new(workspace), &name);
            }
        });
    });
    sidebar.on_move(move |workspace, index| {
        // Later, as the table still ends the drag.
        ide_core::main_soon(move || {
            if let Some(window) = crate::window::by_id(window) {
                window.move_workspace(WorkspaceId::new(workspace), index);
            }
        });
    });
    sidebar.on_settings(|| ide_core::main_soon(crate::settings::show));
    sidebar.set_click_renames(app().config().window.rename_on_click);
    sidebar.on_panel_toggle(move |workspace, panel| {
        // Later, as the table reloads the row whose switch was clicked.
        ide_core::main_soon(move || {
            if let Some(window) = crate::window::by_id(window) {
                window.toggle_panel(WorkspaceId::new(workspace), panel);
            }
        });
    });
    (sidebar, view)
}
