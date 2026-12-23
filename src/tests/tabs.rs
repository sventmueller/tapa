use ide_ui_common::workspace_host::TabId;
use objc2::MainThreadMarker;
use term_config::Action;

use crate::menu::perform;

use crate::state::app;

use super::support::{config_text, window};
use super::{Test, settle, test};

pub(super) fn tests() -> Vec<Test> {
    vec![
        test!(a_new_tab_opens_after_the_one_in_front_and_takes_the_front),
        test!(the_tab_actions_step_through_the_tabs_and_wrap_around),
        test!(splits_add_panes_that_zoom_move_and_close),
        test!(closing_the_last_pane_closes_its_tab),
        test!(the_input_field_switch_is_written_into_the_settings),
        test!(the_session_actions_run_on_the_pane_in_front),
    ]
}

fn panes(window: &crate::window::Window) -> usize {
    let id = window.selected_tab_id().expect("a tab in front");
    window
        .tab(id)
        .and_then(|tab| tab.terminal().map(|terminal| terminal.panes.len()))
        .expect("a terminal tab")
}

fn a_new_tab_opens_after_the_one_in_front_and_takes_the_front(_mtm: MainThreadMarker) {
    let window = window();
    let first = window.selected_tab_id().expect("a tab");
    perform(Action::NewTab);
    settle();
    let tabs: Vec<TabId> = window.tabs().iter().map(|tab| tab.id).collect();
    assert_eq!(tabs.len(), 2);
    assert_eq!(tabs[0], first);
    assert_eq!(window.selected_tab_id(), Some(tabs[1]));
    window.select(first);
    perform(Action::NewTab);
    settle();
    let tabs: Vec<TabId> = window.tabs().iter().map(|tab| tab.id).collect();
    assert_eq!(tabs.len(), 3);
    assert_eq!(
        window.selected_tab_id(),
        Some(tabs[1]),
        "the new tab sits right after the one in front"
    );
    let workspace = window.selected_workspace().expect("a workspace");
    assert_eq!(
        window.workspace_ns_windows(workspace.id).len(),
        3,
        "each tab has its window"
    );
}

fn the_tab_actions_step_through_the_tabs_and_wrap_around(_mtm: MainThreadMarker) {
    let window = window();
    perform(Action::NewTab);
    perform(Action::NewTab);
    settle();
    let tabs: Vec<TabId> = window.tabs().iter().map(|tab| tab.id).collect();
    assert_eq!(tabs.len(), 3);
    perform(Action::Tab1);
    assert_eq!(window.selected_tab_id(), Some(tabs[0]));
    perform(Action::PreviousTab);
    assert_eq!(
        window.selected_tab_id(),
        Some(tabs[2]),
        "stepping back from the first wraps to the last"
    );
    perform(Action::NextTab);
    assert_eq!(window.selected_tab_id(), Some(tabs[0]));
    perform(Action::Tab2);
    assert_eq!(window.selected_tab_id(), Some(tabs[1]));
    perform(Action::LastTab);
    assert_eq!(window.selected_tab_id(), Some(tabs[2]));
    perform(Action::Tab8);
    assert_eq!(
        window.selected_tab_id(),
        Some(tabs[2]),
        "a tab number past the last changes nothing"
    );
}

fn splits_add_panes_that_zoom_move_and_close(_mtm: MainThreadMarker) {
    let window = window();
    let first = window.focused_view().expect("a session").id();
    perform(Action::SplitRight);
    settle();
    assert_eq!(panes(&window), 2);
    let second = window.focused_view().expect("a session").id();
    assert_ne!(second, first, "the new pane takes the keyboard");
    perform(Action::SplitDown);
    settle();
    assert_eq!(panes(&window), 3);
    let tab = window.tab(window.selected_tab_id().expect("a tab")).expect("the tab");
    let terminal = tab.terminal().expect("a terminal");
    perform(Action::ZoomPane);
    assert!(terminal.panes.is_zoomed());
    perform(Action::ZoomPane);
    assert!(!terminal.panes.is_zoomed());
    perform(Action::EqualizePanes);
    perform(Action::ResizeLeft);
    perform(Action::ResizeUp);
    perform(Action::ResizeRight);
    perform(Action::ResizeDown);
    let before = terminal.panes.focused();
    perform(Action::NextPane);
    assert_ne!(terminal.panes.focused(), before);
    perform(Action::PreviousPane);
    assert_eq!(terminal.panes.focused(), before);
    perform(Action::ClosePane);
    settle();
    assert_eq!(panes(&window), 2);
    perform(Action::Close);
    settle();
    assert_eq!(panes(&window), 1, "⌘W closes the active pane first");
    assert_eq!(window.tabs().len(), 1);
}

fn closing_the_last_pane_closes_its_tab(_mtm: MainThreadMarker) {
    let window = window();
    perform(Action::NewTab);
    settle();
    assert_eq!(window.tabs().len(), 2);
    perform(Action::Close);
    settle();
    assert_eq!(window.tabs().len(), 1);
    perform(Action::CloseTab);
    settle();
    assert!(window.is_asleep(), "with its last tab the window goes");
}

fn the_input_field_switch_is_written_into_the_settings(_mtm: MainThreadMarker) {
    let window = window();
    let view = window.focused_view().expect("a session");
    let on = view.field_enabled();
    perform(Action::ToggleInputField);
    settle();
    assert_eq!(view.field_enabled(), !on);
    assert_eq!(app().config().input.field, !on, "new sessions follow the switch");
    assert!(config_text().contains("field"), "{}", config_text());
    perform(Action::ToggleInputField);
    settle();
    assert_eq!(view.field_enabled(), on);
    assert_eq!(app().config().input.field, on);
}

fn the_session_actions_run_on_the_pane_in_front(_mtm: MainThreadMarker) {
    let window = window();
    let view = window.focused_view().expect("a session");
    for action in [
        Action::ScrollTop,
        Action::PageUp,
        Action::PageDown,
        Action::ScrollBottom,
        Action::PreviousPrompt,
        Action::NextPrompt,
        Action::SelectBlock,
        Action::ToggleBlock,
        Action::ToggleBookmark,
        Action::NextBookmark,
        Action::PreviousBookmark,
        Action::FindNext,
        Action::FindPrevious,
        Action::Clear,
    ] {
        perform(action);
        settle();
    }
    perform(Action::CopyMode);
    settle();
    perform(Action::CopyMode);
    settle();
    perform(Action::Find);
    settle();
    assert_eq!(window.focused_view().map(|focused| focused.id()), Some(view.id()));
    assert_eq!(window.tabs().len(), 1, "no session action opens or closes a tab");
}
