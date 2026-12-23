//! The tabs of the selected workspace and the panes of the tab in front.

use std::path::PathBuf;
use std::rc::Rc;

use ide_ui_common::workspace_host::{TabId, TabKind};
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSAttributedStringAttachmentConveniences, NSTextAttachment};
use objc2_foundation::{NSAttributedString, NSDictionary, NSMutableAttributedString, NSString};
use term_ui_panes::{Panes, Side};

use super::{Window, session};
use crate::state::app;
use crate::tab::Tab;
use ide_ui_common::ui_size;
use ide_workspaces::tabs::{self, Bring};

impl Window {
    /// Opens a tab after the one in front (E20).
    pub(crate) fn new_tab(self: &Rc<Self>) {
        let base = self.selected_workspace().map(|workspace| workspace.base.clone());
        self.new_tab_in(base);
    }

    /// So that what opens next opens beside it.
    pub(super) fn select_beside(&self, id: TabId) -> Option<Rc<crate::workspace::Workspace>> {
        let workspace = self.workspaces.of_tab(id)?;
        workspace.select_tab(id);
        self.workspaces.select(workspace.id);
        Some(workspace)
    }

    pub(crate) fn new_tab_in(self: &Rc<Self>, folder: Option<PathBuf>) {
        open_tab(self, folder, None);
    }

    pub(crate) fn select(self: &Rc<Self>, id: TabId) {
        let Some(workspace) = self.workspaces.of_tab(id) else {
            return;
        };
        let tab = workspace.tabs.borrow().get(id);
        if let Some(tab) = tab {
            self.frames.build_waiting(&tab, self.selected_tab_id());
        }
        let Some(frame) = self.frames.of(id) else {
            return;
        };
        workspace.select_tab(id);
        let last_key = || self.frames.last_key_tab().map(TabId::get);
        match tabs::bring(id.get(), frame.is_shown(), last_key()) {
            Bring::Front => {
                frame.ns().makeKeyAndOrderFront(None);
                if tabs::needs_key(id.get(), last_key(), self.selected_tab_id().map(TabId::get)) {
                    self.tab_became_key(id);
                }
            }
            Bring::Swap { replacing } => self.show_workspace(workspace.id, self.frames.of(TabId::new(replacing))),
        }
        self.focus_active();
    }

    pub(crate) fn select_relative(self: &Rc<Self>, step: isize) {
        let Some(front) = self.front_frame() else { return };
        let tabs = self.frames.group_tabs(&front);
        let Some(at) = tabs.iter().position(|&tab| tab == front.tab) else {
            return;
        };
        // AppKit's selectNextTab: and selectPreviousTab: do nothing unless their window is key, which it is not while
        // the settings window or another app is in front.
        if let Some(&tab) = tabs.get(relative(tabs.len(), at, step)) {
            self.select(tab);
        }
    }

    /// `None` means the last.
    pub(crate) fn select_index(self: &Rc<Self>, index: Option<usize>) {
        let Some(front) = self.front_frame() else { return };
        let tabs = self.frames.group_tabs(&front);
        if let Some(&tab) = tabs::pick(tabs.len(), index).and_then(|at| tabs.get(at)) {
            self.select(tab);
        }
    }

    pub(crate) fn split(&self, side: Side) {
        let Some(tab) = self.workspaces.selected_tab() else {
            return;
        };
        let Some(terminal) = tab.terminal() else {
            return objc2_app_kit::NSBeep();
        };
        let config = app().config();
        let current = tab.focused_view().map(|view| view.cwd());
        let folder = session::start_folder(&config, current, config.window.inherit_directory.split);
        let (view, root) = session::make(self.mtm, self.id(), folder.clone(), None);
        tab.add_session(view.id(), folder);
        terminal.panes.split(side, view.id(), root);
        self.start_sessions(&tab);
        self.refresh();
        self.tabs_changed();
    }

    pub(crate) fn change_panes(&self, change: impl FnOnce(&Panes)) {
        if let Some(terminal) = self.workspaces.selected_tab().as_deref().and_then(Tab::terminal) {
            change(&terminal.panes);
            self.focus_active();
        }
    }
}

/// Runs `line` in the login shell in a new tab of the selected workspace of `window`.
pub(crate) fn run_in_new_tab(window: &Rc<Window>, folder: PathBuf, line: &str) {
    let program = ide_terminal::Program::Command {
        program: ide_core::shell_env::user_shell(),
        args: vec!["-l".into(), "-c".into(), line.into()],
    };
    open_tab(window, Some(folder), Some(program));
}

fn open_tab(window: &Rc<Window>, folder: Option<PathBuf>, program: Option<ide_terminal::Program>) {
    if window.is_quick() {
        objc2_app_kit::NSBeep();
        return;
    }
    let Some(workspace) = window.selected_workspace() else {
        return;
    };
    let config = app().config();
    let folder = folder
        .filter(|folder| folder.is_dir())
        .unwrap_or_else(|| session::start_folder(&config, None, false));
    let tab = window.make_tab(folder, program);
    let anchor = workspace.tabs.borrow().selected_id();
    if let Some(anchor) = anchor.and_then(|id| window.frames.of(id)) {
        window.sync_group_order(&anchor);
    }
    workspace.tabs.borrow_mut().insert_after_selected(tab.clone());
    window.attach(&tab, workspace.id, anchor, None, None);
    window.select(tab.id);
    window.start_sessions(&tab);
    window.refresh();
    window.tabs_changed();
}

const ICON_HEIGHT: f64 = 14.0;
const ICON_POINTS: f64 = 11.0;

pub(super) fn tab_title(tab: &Tab, title: &str) -> Retained<NSAttributedString> {
    let text = NSMutableAttributedString::new();
    let font = ui_size::system(objc2_app_kit::NSFont::systemFontSize());
    if let Some(image) = tab_icon(tab, title) {
        let size = image.size();
        let height = ui_size::scaled(ICON_HEIGHT).min(size.height.max(1.0));
        let width = size.width * height / size.height.max(1.0);
        let attachment = NSTextAttachment::new();
        attachment.setImage(Some(&image));
        attachment.setBounds(objc2_foundation::NSRect::new(
            objc2_foundation::NSPoint::new(0.0, (font.capHeight() - height) / 2.0),
            objc2_foundation::NSSize::new(width, height),
        ));
        text.appendAttributedString(&NSAttributedString::attributedStringWithAttachment(&attachment));
        text.appendAttributedString(&attributed("\u{2002}", &font));
    }
    text.appendAttributedString(&attributed(title, &font));
    Retained::into_super(text)
}

fn attributed(text: &str, font: &objc2_app_kit::NSFont) -> Retained<NSAttributedString> {
    // SAFETY: NSFontAttributeName is a constant AppKit sets when it loads.
    let key = unsafe { objc2_app_kit::NSFontAttributeName };
    let attributes = NSDictionary::<NSString, AnyObject>::from_slices(&[key], &[font as &AnyObject]);
    // SAFETY: The attributes map an attribute name to a font, which the font attribute takes.
    unsafe {
        NSAttributedString::initWithString_attributes(
            AnyThread::alloc(),
            &ide_ui_common::util::ns(text),
            Some(&attributes),
        )
    }
}

fn tab_icon(tab: &Tab, title: &str) -> Option<Retained<objc2_app_kit::NSImage>> {
    use objc2_app_kit::{NSColor, NSImageSymbolConfiguration};
    let kind = tab.as_hosted().map_or(TabKind::Terminal, |hosted| hosted.kind());
    // A file's tab is named after the file from its start, before its path is known.
    if kind == TabKind::File
        && let Some(image) = ide_ui_icons::icon_image(&ide_ui_icons::icon_of(title), ui_size::scaled(1.0))
    {
        return Some(image);
    }
    let symbol = kind.symbol();
    let (tint, four) = tab.as_hosted().map(|hosted| hosted.colours()).unwrap_or_default();
    let color = match (tint, kind) {
        (Some(tint), _) => tint,
        (None, TabKind::Agent) => ide_ui_agent::AgentLook::colour(&ide_ui_agent::Agent::Claude),
        (None, _) => NSColor::secondaryLabelColor(),
    };
    // SAFETY: AppKit sets its exported font weight constants when it loads and never changes them.
    let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
    let tint = NSImageSymbolConfiguration::configurationWithHierarchicalColor(&color);
    let configuration =
        NSImageSymbolConfiguration::configurationWithPointSize_weight(ui_size::scaled(ICON_POINTS), weight)
            .configurationByApplyingConfiguration(&tint);
    let image = ide_ui_common::util::symbol(symbol, "")?.imageWithSymbolConfiguration(&configuration)?;
    Some(match four {
        Some(colors) => ide_ui_common::util::four_colours(&image, &colors),
        None => image,
    })
}

fn relative(count: usize, at: usize, step: isize) -> usize {
    let (Ok(count), Ok(at)) = (isize::try_from(count), isize::try_from(at)) else {
        return at;
    };
    if count == 0 {
        return 0;
    }
    usize::try_from((at + step).rem_euclid(count)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::relative;

    #[test]
    fn the_next_and_previous_tab_wrap_around() {
        assert_eq!(relative(3, 2, 1), 0);
        assert_eq!(relative(3, 0, -1), 2);
        assert_eq!(relative(3, 1, -1), 0);
        assert_eq!(relative(1, 0, 1), 0);
    }
}
