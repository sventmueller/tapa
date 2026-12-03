//! What the self-test reads of a window and sets on it as the user would: its native tab groups, toolbar, sidebar and
//! the menu of the tab bar's `+`.

use objc2::rc::Retained;
use objc2_app_kit::NSWindow;

use super::Window;
use super::frame::Look;
use super::{full_screen, plus_menu, title, toolbar};
use ide_workspaces::tabs;

/// A window as the self-test sees it.
pub(crate) struct Probe<'a> {
    window: &'a Window,
}

impl Window {
    /// The window as the self-test sees it.
    pub(crate) fn probe(&self) -> Probe<'_> {
        Probe { window: self }
    }
}

impl Probe<'_> {
    /// Whether the tab bar of the window in front shows, and the titles of its tabs, the one in front marked `*`.
    pub(crate) fn tab_bar_state(&self) -> String {
        let Some(front) = self.window.front_frame() else {
            return "no window".into();
        };
        let shown = front.ns.tabGroup().is_some_and(|group| group.isTabBarVisible());
        format!(
            "{} {:?}",
            if shown { "shown" } else { "hidden" },
            self.titles(&self.window.frames.group_tabs(&front))
        )
    }

    /// Every tab group of the window, on screen or off it: its workspace, frame, sidebar and tabs; and the tabs of each
    /// workspace whose windows are not built, as they went off screen long ago or have not shown since the start.
    pub(crate) fn groups_state(&self) -> Vec<String> {
        let window = self.window;
        let mut seen: Vec<u64> = Vec::new();
        let mut lines = Vec::new();
        for workspace in window.workspaces.all() {
            let unbuilt: Vec<u64> = workspace
                .tabs()
                .iter()
                .filter(|tab| window.frames.waits(tab.id))
                .map(|tab| tab.id)
                .collect();
            if !unbuilt.is_empty() {
                lines.push(format!(
                    "{} without windows: {:?}",
                    workspace.name(),
                    self.titles(&unbuilt)
                ));
            }
            for tab in workspace.tabs() {
                let Some(frame) = window.frames.of(tab.id).filter(|_| !seen.contains(&tab.id)) else {
                    continue;
                };
                let ids = if frame.is_shown() {
                    window.frames.group_tabs(&frame)
                } else {
                    vec![tab.id]
                };
                seen.extend(&ids);
                let rect = frame.ns.frame();
                let Look { collapsed, .. } = frame.look();
                let width = ids
                    .iter()
                    .filter_map(|id| window.frames.of(*id))
                    .map(|own| format!("{:.0}", own.look().width))
                    .collect::<Vec<_>>()
                    .join("/");
                let shown_rows = frame
                    .sidebar
                    .selected()
                    .and_then(|id| window.workspaces.get(id))
                    .map(|selected| selected.name());
                lines.push(format!(
                    "{} {} at {:.0},{:.0} {:.0}x{:.0} sidebar {} {} selects {:?}: {:?}",
                    workspace.name(),
                    if frame.is_shown() { "on screen" } else { "off screen" },
                    rect.origin.x,
                    rect.origin.y,
                    rect.size.width,
                    rect.size.height,
                    if collapsed { "hidden" } else { "shown" },
                    width,
                    shown_rows,
                    self.titles(&ids)
                ));
            }
        }
        lines
    }

    /// The tabs of the front window's tab group in the order of its tab bar.
    pub(crate) fn front_group_tabs(&self) -> Vec<u64> {
        self.window
            .front_frame()
            .map(|front| self.window.frames.group_tabs(&front))
            .unwrap_or_default()
    }

    /// How the sidebar of the window in front sits below its toolbar in full screen.
    pub(crate) fn full_screen_state(&self) -> String {
        self.window.front_frame().map_or_else(
            || "no window".into(),
            |front| full_screen::state(&front.ns, &front.sidebar_view),
        )
    }

    /// Slides the toolbar of the window in front down by `by` points, as the menu bar does in full screen.
    pub(crate) fn slide_toolbar(&self, by: f64) {
        if let Some(front) = self.window.front_frame() {
            full_screen::slide_toolbar(&front.ns, by);
        }
    }

    /// Drags the sidebar of the window in front to `width`, as the user does at its edge.
    pub(crate) fn set_sidebar_width(&self, width: f64) {
        if let Some(front) = self.window.front_frame() {
            front.apply(Look {
                collapsed: false,
                width,
            });
            self.window.frames.sync_look(front.tab);
        }
    }

    /// Resizes the window in front to `width` by `height` points, keeping its top left, as the user does at its edge.
    pub(crate) fn set_size(&self, width: f64, height: f64) {
        let Some(front) = self.window.front_frame() else { return };
        let mut frame = front.ns.frame();
        frame.origin.y += frame.size.height - height;
        frame.size = objc2_foundation::NSSize::new(width, height);
        front.ns.setFrame_display(frame, true);
        self.window.frames.sync_group(front.tab);
    }

    /// Moves tab `id` to `index` in its window's tab bar, as the user drags it there.
    pub(crate) fn move_tab(&self, id: u64, index: usize) {
        let Some(frame) = self.window.frames.of(id) else { return };
        let Some(group) = frame.ns.tabGroup() else { return };
        let Some(index) = tabs::drop_place(group.windows().len(), index) else {
            return;
        };
        let selected = group.selectedWindow();
        group.removeWindow(&frame.ns);
        group.insertWindow_atIndex(&frame.ns, isize::try_from(index).unwrap_or(0));
        if let Some(selected) = selected {
            group.setSelectedWindow(Some(&selected));
        }
        self.window.sync_group_order(&frame);
        self.window.refresh();
    }

    /// Does what tab `tab`'s window taking the keyboard does, without AppKit's part.
    pub(crate) fn take_key(&self, tab: u64) {
        self.window.tab_became_key(tab);
        if let Some(frame) = self.window.frames.of(tab) {
            toolbar::follow_agents(&frame.ns);
        }
    }

    /// Drags the row at `from` in the sidebar in front to place `to`, as the mouse does.
    pub(crate) fn drag_row(&self, from: usize, to: usize) {
        let Some(id) = self.window.workspaces.all().get(from).map(|workspace| workspace.id) else {
            return;
        };
        if let Some(frame) = self.window.front_frame() {
            frame.sidebar.drop_row(id, if to > from { to + 1 } else { to });
        }
    }

    /// The sidebar in front and its window, for the mouse.
    pub(crate) fn front_sidebar(&self) -> Option<(Retained<ide_ui_workspaces::Sidebar>, Retained<NSWindow>)> {
        let frame = self.window.front_frame()?;
        Some((frame.sidebar.clone(), frame.ns.clone()))
    }

    /// Goes back from the panel to the workspaces in the sidebar of the window in front, as its button does.
    pub(crate) fn panel_back(&self) {
        if let Some(frame) = self.window.front_frame() {
            frame.sidebar.go_back();
        }
    }

    /// Clicks the settings button of the sidebar of the window in front; its tooltip while it shows.
    pub(crate) fn press_settings(&self) -> Option<String> {
        self.window.front_frame()?.sidebar.press_settings()
    }

    /// What the sidebar of the window in front shows: the list, or a panel's title.
    pub(crate) fn sidebar_state(&self) -> String {
        let Some(frame) = self.window.front_frame() else {
            return "no window".into();
        };
        frame
            .sidebar
            .shown_panel()
            .map_or_else(|| "list".into(), |(_, panel, title)| format!("{panel:?} \"{title}\""))
    }

    /// What the toolbar's input field switch shows.
    pub(crate) fn field_switch(&self) -> String {
        self.window
            .front_ns_window()
            .map_or_else(|| "no window".into(), |window| toolbar::field_state(&window))
    }

    /// The toolbar's items and branch.
    pub(crate) fn toolbar_state(&self) -> String {
        self.window
            .front_ns_window()
            .map_or_else(|| "no window".into(), |window| toolbar::state(&window))
    }

    /// The heading at the toolbar's leading edge and the window's title.
    pub(crate) fn heading(&self) -> String {
        self.window.front_ns_window().map_or_else(
            || "no window".into(),
            |window| format!("{} | {}", title::heading(&window), window.title()),
        )
    }

    /// The entries of the menu of the `+` in the tab bar of the window in front.
    pub(crate) fn plus_menu_entries(&self) -> Vec<String> {
        self.window
            .selected_tab_id()
            .map_or_else(Vec::new, |tab| plus_menu::entries(self.window.id(), tab))
    }

    /// Chooses the entry titled `title` of the menu of the `+` in the tab bar of the window in front.
    pub(crate) fn choose_plus_entry(&self, title: &str) -> bool {
        self.window
            .selected_tab_id()
            .is_some_and(|tab| plus_menu::choose(self.window.id(), tab, title))
    }

    fn titles(&self, ids: &[u64]) -> Vec<String> {
        let window = self.window;
        let front = window.selected_tab_id();
        ids.iter()
            .filter_map(|id| window.workspaces.tab(*id))
            .map(|tab| {
                let mark = if front == Some(tab.id) { "*" } else { "" };
                let dot = window
                    .frames
                    .of(tab.id)
                    .and_then(|frame| frame.ns.tab().accessoryView(window.mtm))
                    .map(|view| {
                        let words = objc2_app_kit::NSAccessibility::accessibilityLabel(&*view);
                        format!(" ●{}", words.map(|words| words.to_string()).unwrap_or_default())
                    })
                    .unwrap_or_default();
                format!("{}{mark}{dot}", tab.title())
            })
            .collect()
    }
}
