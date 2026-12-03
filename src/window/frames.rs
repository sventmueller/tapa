//! The native windows of a window's tabs (E20, F39): each built once its tab first shows, kept off screen while another
//! workspace's group shows and let go of after long away, to be built again at the same place; and their tab groups,
//! which come back whole in place of the group on screen, gather on Merge All Windows, share their frame and sidebar,
//! and keep the order of their workspace's tabs.

use ide_ui_common::workspace_host::{TabId, TabKind, WorkspaceId};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ide_ui_workspaces::swap;
use ide_workspaces::frames::{Book, OfTab};
use ide_workspaces::groups::{self, Join};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSWindow, NSWindowOrderingMode};
use objc2_foundation::NSRect;

use super::frame::{Look, TabWindow};
use crate::tab::{Tab, TabContent};

/// What a tab's window is made of again once it is needed: its workspace, frame and sidebar.
pub(super) struct RestoredFrame {
    pub(super) workspace: u64,
    pub(super) frame: Option<NSRect>,
    pub(super) look: Look,
}

impl RestoredFrame {
    /// What `frame`, a tab's window that goes, is made of again.
    fn of(frame: &TabWindow) -> RestoredFrame {
        RestoredFrame {
            workspace: frame.workspace,
            frame: Some(frame.ns.frame()),
            look: frame.look(),
        }
    }
}

impl OfTab for TabWindow {
    fn tab(&self) -> u64 {
        self.tab
    }
}

/// The windows of the tabs of window `window`, built or waiting to be.
pub(super) struct Frames {
    window: u64,
    mtm: MainThreadMarker,
    book: RefCell<Book<Rc<TabWindow>, RestoredFrame>>,
    /// Set while a tab group swaps or comes back, so that its windows taking the keyboard in passing pick nothing.
    arranging: Cell<bool>,
}

impl Frames {
    pub(super) fn new(mtm: MainThreadMarker, window: u64) -> Frames {
        Frames {
            window,
            mtm,
            book: RefCell::new(Book::new()),
            arranging: Cell::new(false),
        }
    }

    /// The window of tab `tab`, once built.
    pub(super) fn of(&self, tab: u64) -> Option<Rc<TabWindow>> {
        self.book.borrow().of(tab)
    }

    /// The windows built, on screen or off it.
    pub(super) fn all(&self) -> Vec<Rc<TabWindow>> {
        self.book.borrow().built().to_vec()
    }

    /// Whether no window is built, as once all tabs closed.
    pub(super) fn is_empty(&self) -> bool {
        self.book.borrow().is_empty()
    }

    /// Whether `ns_window` is the window of one of the tabs.
    pub(super) fn owns(&self, ns_window: &NSWindow) -> bool {
        self.book
            .borrow()
            .built()
            .iter()
            .any(|frame| std::ptr::eq(&*frame.ns, ns_window))
    }

    /// Makes the window of `tab`, of workspace `workspace`: in the tab group of tab `anchor`'s window right after it
    /// when that is on screen, else off screen at `frame`, the anchor's or tab `front`'s window's place; its sidebar as
    /// `look`, the anchor's or the front window's, else a new window's.
    pub(super) fn attach(
        &self,
        tab: &Tab,
        workspace: u64,
        anchor: Option<u64>,
        frame: Option<NSRect>,
        look: Option<Look>,
        front: Option<u64>,
    ) -> Rc<TabWindow> {
        let anchor = anchor.and_then(|id| self.of(id));
        let near = anchor.clone().or_else(|| self.of(front?));
        let frame = frame.or_else(|| near.as_ref().map(|near| near.ns.frame()));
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
        if tab.as_hosted().is_some_and(crate::hosted::Hosted::is_dirty) {
            own.ns.setDocumentEdited(true);
        }
        // A window built again for a tab that ran on keeps the keyboard where it was.
        if let Some(view) = tab.focused_view() {
            own.ns.setInitialFirstResponder(Some(&view));
        } else if tab.as_hosted().is_some_and(|hosted| hosted.kind() == TabKind::File)
            && let Some(editor) = ide_ui_editor::editor_of_tab(
                &ide_ui_common::workspace_host::Workspace::new(WorkspaceId::new(workspace)),
                TabId::new(tab.id),
            )
        {
            own.ns.setInitialFirstResponder(Some(&editor));
        }
        own.ns.setExcludedFromWindowsMenu(true);
        self.book.borrow_mut().add(own.clone());
        if let Some(anchor) = anchor.filter(|anchor| anchor.is_shown()) {
            anchor.ns.addTabbedWindow_ordered(&own.ns, NSWindowOrderingMode::Above);
            own.ns.setExcludedFromWindowsMenu(false);
        }
        own
    }

    /// Builds the window of `tab` if it waits to be built, at its kept place, else at tab `front`'s window's.
    pub(super) fn build_waiting(&self, tab: &Tab, front: Option<u64>) {
        let waiting = self.book.borrow_mut().take(tab.id);
        if let Some(RestoredFrame { workspace, frame, look }) = waiting {
            self.attach(tab, workspace, None, frame, Some(look), front);
        }
    }

    /// Keeps what builds tab `tab`'s window once it is needed.
    pub(super) fn keep_waiting(&self, tab: u64, recipe: RestoredFrame) {
        self.book.borrow_mut().keep(tab, recipe);
    }

    /// Whether tab `tab`'s window waits to be built.
    #[cfg(feature = "selftest")]
    pub(super) fn waits(&self, tab: u64) -> bool {
        self.book.borrow().waits(tab)
    }

    /// Forgets the window of tab `tab`, closing it unless it closes already.
    pub(super) fn forget(&self, tab: u64, close: bool) {
        let frame = self.book.borrow_mut().forget(tab);
        if let Some(frame) = frame
            && close
        {
            frame.ns.close();
        }
    }

    /// Lets go of `frame`, a window off screen, keeping what builds it again.
    pub(super) fn release(&self, frame: &TabWindow) {
        let recipe = RestoredFrame::of(frame);
        self.book.borrow_mut().release(frame.tab, recipe);
        frame.release();
    }

    /// Closes every window, as the window closes.
    pub(super) fn close_all(&self) {
        let frames = self.book.borrow_mut().take_all();
        for frame in frames {
            frame.ns.close();
        }
    }

    /// The window that had the keyboard last.
    pub(super) fn last_key(&self) -> Option<Rc<TabWindow>> {
        self.of(self.book.borrow().last_key()?)
    }

    /// The tab whose window had the keyboard last.
    pub(super) fn last_key_tab(&self) -> Option<u64> {
        self.book.borrow().last_key()
    }

    /// Tab `tab`'s window took the keyboard; the window of the tab that had it before, if another.
    pub(super) fn took_key(&self, tab: u64) -> Option<Rc<TabWindow>> {
        let before = self.book.borrow_mut().took_key(tab)?;
        self.of(before)
    }

    /// Whether a tab group swaps or comes back now.
    pub(super) fn is_arranging(&self) -> bool {
        self.arranging.get()
    }

    /// Runs `arrange`, in which a tab group swaps or comes back.
    pub(super) fn arranging<T>(&self, arrange: impl FnOnce() -> T) -> T {
        let _arranging = ide_ui_common::util::FlagGuard::raise(&self.arranging);
        arrange()
    }

    /// Shows the windows of `tabs` that are off screen as one tab group in their order, at the place of `replacing`
    /// and behind it, with its sidebar and tab `front`'s window, else the first, selected: the group builds up out of
    /// sight around that window and comes forward whole. Windows waiting to be built are built first, at tab
    /// `selected`'s window's place where none was kept.
    pub(super) fn bring_back(
        &self,
        tabs: &[Rc<Tab>],
        front: Option<u64>,
        replacing: Option<&TabWindow>,
        selected: Option<u64>,
    ) {
        for tab in tabs {
            self.build_waiting(tab, selected);
        }
        let hidden: Vec<Rc<TabWindow>> = tabs
            .iter()
            .filter_map(|tab| self.of(tab.id))
            .filter(|frame| !frame.is_shown())
            .collect();
        let place = replacing.map(|replacing| (replacing.ns.frame(), replacing.look()));
        let windows: Vec<Retained<NSWindow>> = hidden.iter().map(|frame| frame.ns.clone()).collect();
        swap::place(&windows, place.map(|(rect, _)| rect));
        if let Some((_, look)) = place {
            for frame in &hidden {
                frame.apply(look);
            }
        }
        let Some((shown, before, after)) = groups::around(&hidden, |frame| Some(frame.tab) == front) else {
            return;
        };
        let windows = |frames: &[Rc<TabWindow>]| -> Vec<Retained<NSWindow>> {
            frames.iter().map(|frame| frame.ns.clone()).collect()
        };
        swap::regroup(
            &shown.ns,
            &windows(before),
            &windows(after),
            replacing.map(|replacing| &*replacing.ns),
            || shown.show_tab_bar(),
        );
    }

    /// Takes `frame`'s tab group off the screen, keeping its windows for when their workspace shows again; the
    /// workspaces whose windows left.
    pub(super) fn take_away(&self, frame: &TabWindow) -> Vec<u64> {
        let frames = self.all();
        let mut gone = Vec::new();
        for window in frame.group() {
            if let Some(own) = frames.iter().find(|own| std::ptr::eq(&*own.ns, &*window)) {
                own.hide();
                if !gone.contains(&own.workspace) {
                    gone.push(own.workspace);
                }
            }
        }
        gone
    }

    /// Gathers `frames`, the windows of `target`'s workspace in its order, as tabs of `target`'s group, each with its
    /// sidebar, as Merge All Windows does.
    pub(super) fn merge(&self, target: &TabWindow, frames: &[Rc<TabWindow>]) {
        let in_group: Vec<bool> = frames.iter().map(|frame| target.groups_with(&frame.ns)).collect();
        let look = target.look();
        for (frame, _) in frames.iter().zip(&in_group).filter(|(_, member)| !**member) {
            frame.apply(look);
            frame.ns.setExcludedFromWindowsMenu(false);
        }
        for join in groups::merge(&in_group) {
            match join {
                Join::Before { window, member } => {
                    frames[member]
                        .ns
                        .addTabbedWindow_ordered(&frames[window].ns, NSWindowOrderingMode::Below);
                }
                Join::After { window, previous } => {
                    frames[previous]
                        .ns
                        .addTabbedWindow_ordered(&frames[window].ns, NSWindowOrderingMode::Above);
                }
            }
        }
    }

    /// The tabs of `frame`'s tab group in the order of its tab bar.
    pub(super) fn group_tabs(&self, frame: &TabWindow) -> Vec<u64> {
        let frames = self.all();
        frame
            .group()
            .iter()
            .filter_map(|window| frames.iter().find(|own| std::ptr::eq(&*own.ns, &**window)))
            .map(|own| own.tab)
            .collect()
    }

    /// The order of every tab bar of more than one tab, each once with the workspace of the first window found in it,
    /// as the user may have dragged tabs around.
    pub(super) fn orders(&self) -> Vec<(u64, Vec<u64>)> {
        let frames = self.all();
        let tabs: Vec<u64> = frames.iter().map(|frame| frame.tab).collect();
        let of = |tab: u64| frames.iter().find(|frame| frame.tab == tab);
        groups::orders(&tabs, |tab| {
            of(tab).map(|frame| self.group_tabs(frame)).unwrap_or_default()
        })
        .into_iter()
        .filter_map(|(tab, ids)| Some((of(tab)?.workspace, ids)))
        .collect()
    }

    /// Gives the other windows of tab `tab`'s group its frame and sidebar, as the user resized it.
    pub(super) fn sync_group(&self, tab: u64) {
        let Some(own) = self.of(tab) else { return };
        let rect = own.ns.frame();
        for other in self.group_others(&own) {
            if other.ns.frame() != rect {
                other.ns.setFrame_display(rect, false);
            }
        }
        self.sync_look(tab);
    }

    /// Gives the other windows of tab `tab`'s group its sidebar; new windows take its size and sidebar width.
    pub(super) fn sync_look(&self, tab: u64) {
        let Some(own) = self.of(tab) else { return };
        let look = own.look();
        for other in self.group_others(&own) {
            other.apply(look);
        }
        super::last::remember(&own, look);
    }

    /// The other windows in `own`'s tab group.
    fn group_others(&self, own: &TabWindow) -> Vec<Rc<TabWindow>> {
        let frames = self.all();
        own.group()
            .iter()
            .filter(|window| !std::ptr::eq(&***window, &*own.ns))
            .filter_map(|window| frames.iter().find(|frame| std::ptr::eq(&*frame.ns, &**window)).cloned())
            .collect()
    }

    /// Shows or hides the sidebar of `front` and of the other windows of its group, as its toolbar button does; whether
    /// it is now hidden.
    pub(super) fn flip_sidebar(&self, front: &TabWindow) -> bool {
        let collapsed = !front.look().collapsed;
        front.slide_sidebar(collapsed);
        let width = front.look().width;
        for frame in self.all() {
            if frame.tab != front.tab && front.groups_with(&frame.ns) {
                frame.apply(Look { collapsed, width });
            }
        }
        super::last::remember(front, Look { collapsed, width });
        collapsed
    }

    /// The window on screen that shows workspace `workspace`, the one with the keyboard first.
    pub(super) fn shown_of(&self, workspace: u64) -> Option<Rc<TabWindow>> {
        let shown: Vec<_> = self
            .all()
            .into_iter()
            .filter(|frame| frame.workspace == workspace && frame.is_shown())
            .collect();
        shown
            .iter()
            .find(|frame| frame.ns.isKeyWindow())
            .or(shown.first())
            .cloned()
    }

    /// The windows of workspace `workspace` off screen.
    pub(super) fn away_of(&self, workspace: u64) -> Vec<Rc<TabWindow>> {
        self.all()
            .into_iter()
            .filter(|frame| frame.workspace == workspace && !frame.is_shown())
            .collect()
    }

    /// The window whose sidebar shows the panel: the one that had the keyboard last while it is on screen, else tab
    /// `front`'s.
    pub(super) fn panel_frame(&self, front: Option<u64>) -> Option<Rc<TabWindow>> {
        self.last_key()
            .filter(|frame| frame.ns.isVisible())
            .or_else(|| self.of(front?).filter(|frame| frame.ns.isVisible()))
    }

    /// Has every window take up the settings: its tab's title at the interface size, and its sidebar renaming on a
    /// click or not.
    pub(super) fn follow_config(&self, click_renames: bool) {
        for frame in self.all() {
            frame.invalidate_tab_title();
            frame.sidebar.set_click_renames(click_renames);
        }
    }
}
