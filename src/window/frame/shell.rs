//! The window a tab shows in, which a switch in full screen exchanges (E20): the windows in a full-screen Space stay,
//! and the tabs of the workspace that comes take them over with their live views, toolbar and delegate.

use ide_ui_common::workspace_host::{TabId, WindowId};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::{NSResponder, NSView, NSWindow, NSWindowStyleMask, NSWindowTitleVisibility, NSWindowToolbarStyle};
use objc2_foundation::{NSAttributedString, NSRect, NSString};

use super::{TabNsWindow, TabWindow, make_ns_window, tabbing_identifier};

/// What a tab's window shows of it besides its views, which goes along into the next window.
struct Carried {
    responder: Option<Retained<NSResponder>>,
    title: Retained<NSString>,
    subtitle: Retained<NSString>,
    tab_title: Retained<NSString>,
    attributed: Option<Retained<NSAttributedString>>,
    edited: bool,
}

/// An empty window for a tab of window `window`, at `frame`.
pub(in crate::window) fn empty(mtm: MainThreadMarker, window: WindowId, frame: NSRect) -> Retained<NSWindow> {
    make_ns_window(mtm, window, TabId::new(0), Some(frame))
}

/// `a` and `b` trade windows, each taking its live views along and the toolbar of its new window over.
pub(in crate::window) fn trade(a: &TabWindow, b: &TabWindow) {
    let (window_a, window_b) = (a.ns(), b.ns());
    // The inset under the toolbar belongs to the window, so each sidebar starts with the one its new window had.
    let (inset_a, inset_b) = (
        a.sidebar_view.additionalSafeAreaInsets(),
        b.sidebar_view.additionalSafeAreaInsets(),
    );
    a.sidebar_view.setAdditionalSafeAreaInsets(inset_b);
    b.sidebar_view.setAdditionalSafeAreaInsets(inset_a);
    // A toolbar made anew lays out all its items again, which is most of what a switch costs.
    let (toolbar_a, toolbar_b) = (a.toolbar.borrow().clone(), b.toolbar.borrow().clone());
    let carried_a = a.leave(true);
    let carried_b = b.leave(true);
    a.enter(&window_b, carried_a, Some(toolbar_b));
    b.enter(&window_a, carried_b, Some(toolbar_a));
}

/// Closes `window`, emptied by a tab that moved out, without telling a delegate.
pub(in crate::window) fn discard(window: &NSWindow) {
    window.setDelegate(None);
    let full_screen_group = window.tabbedWindows().filter(|tabbed| {
        tabbed.len() > 1
            && tabbed
                .iter()
                .any(|member| member.styleMask().contains(NSWindowStyleMask::FullScreen))
    });
    let Some(tabbed) = full_screen_group else {
        // A window closed within a tab group can stay in it as the selected tab, empty and taking no input.
        ide_ui_workspaces::swap::hide(window);
        window.close();
        return;
    };
    // Taken out of a full-screen tab group, a window gets a full-screen Space of its own from macOS, whose tile stays in
    // front of the Space as a still picture; closed as a tab other than the selected one, it just leaves the tab bar.
    if let Some(group) = window.tabGroup()
        && group
            .selectedWindow()
            .is_some_and(|selected| std::ptr::eq(&*selected, window))
        && let Some(other) = tabbed.iter().find(|member| !std::ptr::eq(&**member, window))
    {
        group.setSelectedWindow(Some(&other));
    }
    window.close();
}

impl TabWindow {
    /// Clears the toolbar above the sidebar and keeps the sidebar below it, as full screen has it.
    pub(in crate::window) fn fit_full_screen(&self) {
        super::super::full_screen::fit(&self.ns(), &self.sidebar_view, &self.body);
    }

    /// Moves the tab with its live views out of its window into the empty `window`, leaving its own empty.
    pub(in crate::window) fn move_to(&self, window: &NSWindow) {
        let carried = self.leave(false);
        self.enter(window, carried, None);
    }

    /// Leaves the window's toolbar in place when `keep_toolbar`.
    fn leave(&self, keep_toolbar: bool) -> Carried {
        let window = self.ns();
        let tab = window.tab();
        let carried = Carried {
            responder: window.firstResponder(),
            title: window.title(),
            subtitle: window.subtitle(),
            tab_title: tab.title(),
            attributed: tab.attributedTitle(),
            edited: window.isDocumentEdited(),
        };
        window.makeFirstResponder(None);
        if !keep_toolbar {
            window.setToolbar(None);
        }
        window.setContentViewController(None);
        tab.setAccessoryView(None);
        window.setDelegate(None);
        self.full_screen.borrow_mut().clear();
        carried
    }

    /// Shows the tab in `window`, with its `toolbar` when it keeps it, else with one made anew.
    fn enter(&self, window: &NSWindow, carried: Carried, toolbar: Option<Retained<super::super::toolbar::Toolbar>>) {
        if let Some(own) = window.downcast_ref::<TabNsWindow>() {
            own.ivars().tab.set(self.tab);
        }
        let size = window.contentRectForFrameRect(window.frame()).size;
        self.split.view().setFrameSize(size);
        window.setContentViewController(Some(&self.split));
        super::geometry::set_min_content(window);
        window.setToolbarStyle(NSWindowToolbarStyle::Unified);
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        *self.shell.borrow_mut() = window.retain();
        *self.toolbar.borrow_mut() = match toolbar {
            Some(toolbar) => {
                toolbar.retarget(window, (self.tab, self.workspace), &self.split.splitView());
                toolbar
            }
            None => {
                super::super::toolbar::Toolbar::attach(window.mtm(), window, self.window, (self.tab, self.workspace))
            }
        };
        self.heading.borrow_mut().take();
        let heading = self.heading_text.borrow().clone();
        if let Some((folder, branch)) = heading {
            self.show_heading(&folder, &branch);
        }
        window.setDelegate(Some(ProtocolObject::from_ref(&*self.delegate)));
        window.setTabbingIdentifier(&tabbing_identifier(self.workspace));
        window.setTitle(&carried.title);
        window.setSubtitle(&carried.subtitle);
        window.tab().setTitle(Some(&carried.tab_title));
        window.tab().setAttributedTitle(carried.attributed.as_deref());
        window.setDocumentEdited(carried.edited);
        *self.full_screen.borrow_mut() = super::super::full_screen::follow(window, &self.sidebar_view, &self.body);
        // The sidebar's inset under the toolbar would otherwise follow only after the window showed it without.
        self.fit_full_screen();
        if let Some(mark) = self.tab_mark.take() {
            self.show_mark(Some(mark));
        }
        super::super::toolbar::follow_sidebar(window, self.sidebar_collapsed());
        let responder = carried.responder.filter(|responder| {
            responder
                .downcast_ref::<NSView>()
                .and_then(|view| view.window())
                .is_some_and(|own| std::ptr::eq(&*own, window))
        });
        if let Some(responder) = responder {
            window.makeFirstResponder(Some(&responder));
        }
    }
}

#[cfg(feature = "selftest")]
impl TabWindow {
    /// Whether the tab's window shows the tab's own views, with a toolbar whose sidebar separator follows them.
    pub(in crate::window) fn shows_own_views(&self) -> bool {
        let own: &objc2_app_kit::NSViewController = &self.split;
        let window = self.ns();
        let separator_follows = window.toolbar().is_some_and(|toolbar| {
            toolbar.items().iter().any(|item| {
                item.downcast::<objc2_app_kit::NSTrackingSeparatorToolbarItem>()
                    .is_ok_and(|separator| {
                        // SAFETY: `splitView` is a weak property that is nil once its split view is gone, which the
                        // generated getter would panic on.
                        let followed: Option<Retained<objc2_app_kit::NSSplitView>> =
                            unsafe { objc2::msg_send![&*separator, splitView] };
                        followed.is_some_and(|followed| followed == self.split.splitView())
                    })
            })
        });
        separator_follows
            && window
                .contentViewController()
                .is_some_and(|shown| std::ptr::eq(&*shown, own))
    }
}
