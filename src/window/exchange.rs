//! A switch of workspaces in full screen (E20): macOS lets no other window into a full-screen Space, so the windows in
//! the Space stay and the tabs of the workspace that comes move into them with their live views, while the tabs of the
//! one that goes move into windows off screen.

use std::rc::Rc;

use ide_ui_workspaces::swap::still;
use objc2::rc::Retained;
use objc2_app_kit::{NSWindow, NSWindowOrderingMode, NSWindowStyleMask};

use super::Window;
use super::frame::TabWindow;
use super::frame::shell::{discard, empty, trade};
use crate::tab::Tab;

/// Whether `frame` fills its screen in a Space of its own.
pub(super) fn in_full_screen(frame: &TabWindow) -> bool {
    frame.ns().styleMask().contains(NSWindowStyleMask::FullScreen)
}

/// Whether a sheet hangs on a window of `frame`'s group, which cannot go with its tab into another window.
pub(super) fn blocked(frame: &TabWindow) -> bool {
    frame.group().iter().any(|window| window.attachedSheet().is_some())
}

impl Window {
    /// Shows the frames of `tabs` in the windows of `replacing`'s group, `front` selected, and takes `replacing`'s
    /// workspace off screen.
    pub(super) fn exchange(&self, tabs: &[Rc<Tab>], replacing: &TabWindow, front: &TabWindow) {
        self.sync_group_order(replacing);
        if let Some(workspace) = tabs.first().and_then(|tab| self.workspaces.of_tab(tab.id)) {
            self.frames.loosen(workspace.id);
        }
        for tab in tabs {
            self.frames.build_waiting(tab, self.selected_tab_id());
        }
        let coming: Vec<Rc<TabWindow>> = tabs
            .iter()
            .filter_map(|tab| self.frames.of(tab.id))
            .filter(|frame| !frame.is_shown())
            .collect();
        let frames = self.frames.all();
        let leaving: Vec<(Retained<NSWindow>, Rc<TabWindow>)> = replacing
            .group()
            .into_iter()
            .filter_map(|shell| {
                let own = frames.iter().find(|own| std::ptr::eq(&*own.ns(), &*shell))?.clone();
                Some((shell, own))
            })
            .collect();
        let Some(first) = leaving.first().map(|(shell, _)| shell.clone()) else {
            return;
        };
        let look = replacing.look();
        still(|| {
            let mut last = first.clone();
            let mut emptied = Vec::new();
            for (index, (shell, own)) in leaving.iter().enumerate() {
                if let Some(coming) = coming.get(index) {
                    trade(own, coming);
                    last = shell.clone();
                } else {
                    own.move_to(&empty(self.mtm, self.id(), shell.frame()));
                    own.hide();
                    emptied.push(shell.clone());
                }
            }
            for frame in coming.iter().skip(leaving.len()) {
                let old = frame.ns();
                let fresh = empty(self.mtm, self.id(), first.frame());
                frame.move_to(&fresh);
                discard(&old);
                // A fresh window joins a full-screen tab group, one ordered out before does not.
                last.addTabbedWindow_ordered(&fresh, NSWindowOrderingMode::Above);
                last = fresh;
            }
            for frame in &coming {
                frame.apply(look);
                frame.ns().setExcludedFromWindowsMenu(false);
            }
            if let Some(group) = front.ns().tabGroup() {
                group.setSelectedWindow(Some(&front.ns()));
            }
            // Only once another tab is selected does an emptied window close as a tab, not as a Space of its own.
            for shell in &emptied {
                discard(shell);
            }
        });
        front.ns().makeKeyAndOrderFront(None);
        self.went_away(replacing.workspace);
        // The window stays key and in full screen, so no notification has the sidebar's column cleared again.
        let (id, tab) = (self.id(), front.tab);
        ide_core::main_soon(move || {
            if let Some(window) = super::by_id(id)
                && let Some(frame) = window.frames.of(tab)
            {
                frame.fit_full_screen();
            }
        });
    }
}

/// Switches `window` to `workspace` as a switch in full screen does, which the AppKit tests cannot enter.
#[cfg(test)]
#[allow(
    dead_code,
    reason = "only the AppKit tests call it, not the unit tests of the binary"
)]
pub(crate) fn exchange_to(window: &Window, workspace: u64) {
    use ide_ui_common::workspace_host::TabId;
    let replacing = window
        .selected_tab_id()
        .and_then(|tab| window.frames.of(tab))
        .expect("a tab in front");
    let coming = window.workspaces.get(workspace).expect("the workspace");
    let front = ide_workspaces::order::front(&coming.tabs.borrow()).expect("a tab of the workspace");
    coming.select_tab(TabId::new(front.id));
    window.workspaces.select(workspace);
    window.frames.build_waiting(&front, window.selected_tab_id());
    let front_frame = window.frames.of(front.id).expect("the front tab's window");
    window
        .frames
        .arranging(|| window.exchange(&coming.tabs(), &replacing, &front_frame));
    window.tab_became_key(front.id);
}
