//! The native windows of a window's tabs and their tab groups (E20, F39): each built once its tab first shows, kept
//! off screen while another workspace's group shows and let go of after long away.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ide_ui_common::workspace_host::{TabId, TabKind, WindowId, WorkspaceId};
use ide_ui_workspaces::swap;
use ide_workspaces::frames::{Book, OfTab};
use ide_workspaces::groups::{self, Join};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSWindow, NSWindowOrderingMode};
use objc2_foundation::NSRect;

use super::frame::{Look, TabWindow};
use crate::tab::{Tab, TabContent};

pub(super) struct RestoredFrame {
    pub(super) workspace: WorkspaceId,
    pub(super) frame: Option<NSRect>,
    pub(super) look: Look,
}

impl RestoredFrame {
    fn of(frame: &TabWindow) -> RestoredFrame {
        RestoredFrame {
            workspace: frame.workspace,
            frame: Some(frame.ns().frame()),
            look: frame.look(),
        }
    }
}

/// The tabs' numbers, as the rules shared with Dango take them.
pub(super) fn numbers(tabs: &[TabId]) -> Vec<u64> {
    tabs.iter().map(|tab| tab.get()).collect()
}

impl OfTab for TabWindow {
    fn tab(&self) -> u64 {
        self.tab.get()
    }
}

pub(super) struct Frames {
    window: WindowId,
    mtm: MainThreadMarker,
    book: RefCell<Book<Rc<TabWindow>, RestoredFrame>>,
    /// Set while a tab group swaps or comes back, so that its windows taking the keyboard in passing pick nothing.
    arranging: Cell<bool>,
}

impl Frames {
    pub(super) fn new(mtm: MainThreadMarker, window: WindowId) -> Frames {
        Frames {
            window,
            mtm,
            book: RefCell::new(Book::new()),
            arranging: Cell::new(false),
        }
    }

    pub(super) fn of(&self, tab: TabId) -> Option<Rc<TabWindow>> {
        self.book.borrow().of(tab.get())
    }

    pub(super) fn all(&self) -> Vec<Rc<TabWindow>> {
        self.book.borrow().built().to_vec()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.book.borrow().is_empty()
    }

    pub(super) fn owns(&self, ns_window: &NSWindow) -> bool {
        self.book
            .borrow()
            .built()
            .iter()
            .any(|frame| std::ptr::eq(&*frame.ns(), ns_window))
    }

    pub(super) fn attach(
        &self,
        tab: &Tab,
        workspace: WorkspaceId,
        anchor: Option<TabId>,
        frame: Option<NSRect>,
        look: Option<Look>,
        front: Option<TabId>,
    ) -> Rc<TabWindow> {
        let anchor = anchor.and_then(|id| self.of(id));
        let near = anchor.clone().or_else(|| self.of(front?));
        let frame = frame.or_else(|| near.as_ref().map(|near| near.ns().frame()));
        let look = look
            .or_else(|| near.as_ref().map(|near| near.look()))
            .unwrap_or_else(|| super::last::look(&crate::state::app().config()));
        let own = TabWindow::new(self.mtm, self.window, (tab.id, workspace), &tab.view(), frame, look);
        // A terminal's text starts right below the tab bar; the other kinds bring a heading with its own line.
        if tab.terminal().is_some() {
            own.soften_edge();
        }
        // Its tab shows its title as it comes forward, which the refresh would write only after.
        let entry = tab.entry();
        own.update_tab_title(tab, &entry, &ide_core::home());
        own.show_mark(entry.mark());
        if tab.as_hosted().is_some_and(|hosted| hosted.is_dirty()) {
            own.ns().setDocumentEdited(true);
        }
        // A window built again for a tab that ran on keeps the keyboard where it was.
        if let Some(view) = tab.focused_view() {
            own.ns().setInitialFirstResponder(Some(&view));
        } else if tab.as_hosted().is_some_and(|hosted| hosted.kind() == TabKind::File)
            && let Some(editor) =
                ide_ui_editor::editor_of_tab(&ide_ui_common::workspace_host::Workspace::new(workspace), tab.id)
        {
            own.ns().setInitialFirstResponder(Some(&editor));
        }
        own.ns().setExcludedFromWindowsMenu(true);
        self.book.borrow_mut().add(own.clone());
        if let Some(anchor) = anchor.filter(|anchor| anchor.is_shown()) {
            anchor
                .ns()
                .addTabbedWindow_ordered(&own.ns(), NSWindowOrderingMode::Above);
            own.ns().setExcludedFromWindowsMenu(false);
        }
        own
    }

    pub(super) fn build_waiting(&self, tab: &Tab, front: Option<TabId>) {
        let waiting = self.book.borrow_mut().take(tab.id.get());
        if let Some(RestoredFrame { workspace, frame, look }) = waiting {
            self.attach(tab, workspace, None, frame, Some(look), front);
        }
    }

    pub(super) fn keep_waiting(&self, tab: TabId, recipe: RestoredFrame) {
        self.book.borrow_mut().keep(tab.get(), recipe);
    }

    #[cfg(feature = "selftest")]
    pub(super) fn waits(&self, tab: TabId) -> bool {
        self.book.borrow().waits(tab.get())
    }

    pub(super) fn forget(&self, tab: TabId, close: bool) {
        if close && let Some(frame) = self.of(tab) {
            self.loosen(frame.workspace);
        }
        let frame = self.book.borrow_mut().forget(tab.get());
        if let Some(frame) = frame
            && close
        {
            frame.ns().close();
        }
    }

    pub(super) fn release(&self, frame: &TabWindow) {
        self.loosen(frame.workspace);
        let recipe = RestoredFrame::of(frame);
        self.book.borrow_mut().release(frame.tab.get(), recipe);
        frame.release();
    }

    pub(super) fn close_all(&self) {
        let mut away: Vec<WorkspaceId> = self
            .all()
            .iter()
            .filter(|frame| !frame.is_shown())
            .map(|frame| frame.workspace)
            .collect();
        away.dedup();
        for workspace in away {
            self.loosen(workspace);
        }
        let frames = self.book.borrow_mut().take_all();
        for frame in frames {
            frame.ns().close();
        }
    }

    pub(super) fn last_key(&self) -> Option<Rc<TabWindow>> {
        self.of(self.last_key_tab()?)
    }

    pub(super) fn last_key_tab(&self) -> Option<TabId> {
        self.book.borrow().last_key().map(TabId::new)
    }

    pub(super) fn took_key(&self, tab: TabId) -> Option<Rc<TabWindow>> {
        let before = self.book.borrow_mut().took_key(tab.get())?;
        self.of(TabId::new(before))
    }

    pub(super) fn is_arranging(&self) -> bool {
        self.arranging.get()
    }

    pub(super) fn arranging<T>(&self, arrange: impl FnOnce() -> T) -> T {
        let _arranging = ide_ui_common::util::FlagGuard::raise(&self.arranging);
        arrange()
    }

    /// The group builds up out of sight behind `replacing` and comes forward whole.
    pub(super) fn bring_back(
        &self,
        tabs: &[Rc<Tab>],
        front: Option<TabId>,
        replacing: Option<&TabWindow>,
        selected: Option<TabId>,
    ) {
        for tab in tabs {
            self.build_waiting(tab, selected);
        }
        let hidden: Vec<Rc<TabWindow>> = tabs
            .iter()
            .filter_map(|tab| self.of(tab.id))
            .filter(|frame| !frame.is_shown())
            .collect();
        let place = replacing.map(|replacing| (replacing.ns().frame(), replacing.look()));
        let windows: Vec<Retained<NSWindow>> = hidden.iter().map(|frame| frame.ns()).collect();
        swap::place(&windows, place.map(|(rect, _)| rect));
        if let Some((_, look)) = place {
            for frame in &hidden {
                frame.apply(look);
            }
        }
        let Some((shown, before, after)) = groups::around(&hidden, |frame| Some(frame.tab) == front) else {
            return;
        };
        let windows =
            |frames: &[Rc<TabWindow>]| -> Vec<Retained<NSWindow>> { frames.iter().map(|frame| frame.ns()).collect() };
        let below = replacing.map(TabWindow::ns);
        swap::regroup(&shown.ns(), &windows(before), &windows(after), below.as_deref(), || {
            shown.show_tab_bar()
        });
    }

    pub(super) fn take_away(&self, frame: &TabWindow) -> Vec<WorkspaceId> {
        let frames = self.all();
        let mut gone = Vec::new();
        let mut windows = frame.group();
        let workspaces = |windows: &[Retained<NSWindow>], gone: &mut Vec<WorkspaceId>| {
            for window in windows {
                if let Some(own) = frames.iter().find(|own| std::ptr::eq(&*own.ns(), &**window))
                    && !gone.contains(&own.workspace)
                {
                    gone.push(own.workspace);
                }
            }
        };
        // Kept whole, the group comes back without being built anew tab by tab.
        // Asking a window without a group for its group makes one, which lays the whole window out anew.
        let selected = match frame.ns().tabbedWindows() {
            Some(_) => frame.ns().tabGroup().and_then(|group| group.selectedWindow()),
            None => Some(frame.ns()),
        };
        let kept = selected.is_some_and(|selected| swap::set_aside(&selected))
            && windows
                .iter()
                .filter(|window| window.isVisible())
                .all(|window| swap::set_aside(window));
        if kept {
            for window in &windows {
                window.setExcludedFromWindowsMenu(true);
            }
            workspaces(&windows, &mut gone);
            return gone;
        }
        // Taking the selected tab out of its group has AppKit move the tab bar to the next one and order it in.
        let selected = (windows.len() > 1)
            .then(|| frame.ns().tabGroup().and_then(|group| group.selectedWindow()))
            .flatten();
        if let Some(at) = selected.and_then(|front| windows.iter().position(|window| std::ptr::eq(&**window, &*front)))
        {
            let front = windows.remove(at);
            windows.push(front);
        }
        for window in windows {
            if let Some(own) = frames.iter().find(|own| std::ptr::eq(&*own.ns(), &*window)) {
                own.hide();
                if !gone.contains(&own.workspace) {
                    gone.push(own.workspace);
                }
            }
        }
        gone
    }

    /// Breaks up the tab group `workspace` kept whole off screen, before one of its windows closes or moves, as AppKit
    /// would show a group whose member closes.
    pub(super) fn loosen(&self, workspace: WorkspaceId) {
        let away: Vec<Rc<TabWindow>> = self.away_of(workspace);
        let Some(tabbed) = away.iter().find_map(|frame| {
            let tabbed = frame.ns().tabbedWindows()?;
            (tabbed.len() > 1).then_some(tabbed)
        }) else {
            return;
        };
        let Some(selected) = tabbed
            .firstObject()
            .and_then(|member| member.tabGroup()?.selectedWindow())
        else {
            return;
        };
        swap::still(|| {
            for member in tabbed.iter().filter(|member| !std::ptr::eq(&**member, &*selected)) {
                swap::hide(&member);
            }
        });
    }

    pub(super) fn merge(&self, target: &TabWindow, frames: &[Rc<TabWindow>]) {
        let in_group: Vec<bool> = frames.iter().map(|frame| target.groups_with(&frame.ns())).collect();
        let look = target.look();
        for (frame, _) in frames.iter().zip(&in_group).filter(|(_, member)| !**member) {
            frame.apply(look);
            frame.ns().setExcludedFromWindowsMenu(false);
        }
        for join in groups::merge(&in_group) {
            match join {
                Join::Before { window, member } => {
                    frames[member]
                        .ns()
                        .addTabbedWindow_ordered(&frames[window].ns(), NSWindowOrderingMode::Below);
                }
                Join::After { window, previous } => {
                    frames[previous]
                        .ns()
                        .addTabbedWindow_ordered(&frames[window].ns(), NSWindowOrderingMode::Above);
                }
            }
        }
    }

    pub(super) fn group_tabs(&self, frame: &TabWindow) -> Vec<TabId> {
        let frames = self.all();
        frame
            .group()
            .iter()
            .filter_map(|window| frames.iter().find(|own| std::ptr::eq(&*own.ns(), &**window)))
            .map(|own| own.tab)
            .collect()
    }

    /// Read from the tab bars, as the user may have dragged tabs around.
    pub(super) fn orders(&self) -> Vec<(WorkspaceId, Vec<TabId>)> {
        let frames = self.all();
        let tabs: Vec<u64> = frames.iter().map(|frame| frame.tab.get()).collect();
        let of = |tab: TabId| frames.iter().find(|frame| frame.tab == tab);
        groups::orders(&tabs, |tab| {
            of(TabId::new(tab))
                .map(|frame| numbers(&self.group_tabs(frame)))
                .unwrap_or_default()
        })
        .into_iter()
        .filter_map(|(tab, ids)| {
            Some((
                of(TabId::new(tab))?.workspace,
                ids.into_iter().map(TabId::new).collect(),
            ))
        })
        .collect()
    }

    pub(super) fn sync_group(&self, tab: TabId) {
        let Some(own) = self.of(tab) else { return };
        let rect = own.ns().frame();
        for other in self.group_others(&own) {
            if other.ns().frame() != rect {
                other.ns().setFrame_display(rect, false);
            }
        }
        self.sync_look(tab);
    }

    /// New windows take its size and sidebar width too.
    pub(super) fn sync_look(&self, tab: TabId) {
        let Some(own) = self.of(tab) else { return };
        let look = own.look();
        for other in self.group_others(&own) {
            other.apply(look);
        }
        super::last::remember(&own, look);
    }

    fn group_others(&self, own: &TabWindow) -> Vec<Rc<TabWindow>> {
        let frames = self.all();
        own.group()
            .iter()
            .filter(|window| !std::ptr::eq(&***window, &*own.ns()))
            .filter_map(|window| {
                frames
                    .iter()
                    .find(|frame| std::ptr::eq(&*frame.ns(), &**window))
                    .cloned()
            })
            .collect()
    }

    pub(super) fn flip_sidebar(&self, front: &TabWindow) -> bool {
        let collapsed = !front.look().collapsed;
        front.slide_sidebar(collapsed);
        let width = front.look().width;
        for frame in self.all() {
            if frame.tab != front.tab && front.groups_with(&frame.ns()) {
                frame.apply(Look { collapsed, width });
            }
        }
        super::last::remember(front, Look { collapsed, width });
        collapsed
    }

    pub(super) fn shown_of(&self, workspace: WorkspaceId) -> Option<Rc<TabWindow>> {
        let shown: Vec<_> = self
            .all()
            .into_iter()
            .filter(|frame| frame.workspace == workspace && frame.is_shown())
            .collect();
        shown
            .iter()
            .find(|frame| frame.ns().isKeyWindow())
            .or(shown.first())
            .cloned()
    }

    pub(super) fn away_of(&self, workspace: WorkspaceId) -> Vec<Rc<TabWindow>> {
        self.all()
            .into_iter()
            .filter(|frame| frame.workspace == workspace && !frame.is_shown())
            .collect()
    }

    pub(super) fn panel_frame(&self, front: Option<TabId>) -> Option<Rc<TabWindow>> {
        self.last_key()
            .filter(|frame| frame.ns().isVisible())
            .or_else(|| self.of(front?).filter(|frame| frame.ns().isVisible()))
    }

    pub(super) fn follow_config(&self, click_renames: bool) {
        for frame in self.all() {
            frame.invalidate_tab_title();
            frame.sidebar.set_click_renames(click_renames);
        }
    }
}
