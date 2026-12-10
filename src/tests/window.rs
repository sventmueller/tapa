use objc2::MainThreadMarker;
use term_config::Action;

use crate::menu::perform;
use crate::state::app;

use super::support::{config_text, window};
use super::{Test, settle, test};

pub(super) fn tests() -> Vec<Test> {
    vec![
        test!(a_window_opens_with_one_tab_in_its_terminal),
        test!(a_window_whose_tabs_all_closed_sleeps_and_opens_again),
        test!(new_window_opens_a_second_window_that_closes_without_quitting),
        test!(the_sidebar_hides_and_shows_with_the_menu_title_following),
        test!(the_window_shows_its_tab_in_a_window_of_reasonable_size),
        test!(the_terminal_text_grows_shrinks_and_goes_back_to_the_setting),
        test!(the_accounts_setting_shows_and_hides_the_account_menu),
    ]
}

fn a_window_opens_with_one_tab_in_its_terminal(_mtm: MainThreadMarker) {
    let window = window();
    assert_eq!(window.tabs().len(), 1);
    assert!(window.selected_tab_id().is_some());
    assert!(app().windows().iter().any(|open| open.id() == window.id()));
    let workspace = window.selected_workspace().expect("the Terminal is selected");
    assert!(workspace.scratch);
    assert_eq!(window.workspaces().len(), 1);
    let before = super::offscreen::terminations();
    window.close_window();
    settle();
    assert_eq!(
        super::offscreen::terminations(),
        before + 1,
        "closing the last window quits the app"
    );
}

fn a_window_whose_tabs_all_closed_sleeps_and_opens_again(_mtm: MainThreadMarker) {
    let first = window();
    let tab = first.selected_tab_id().expect("a tab");
    first.close_tab(tab);
    settle();
    assert!(first.is_asleep());
    assert!(first.front_ns_window().is_none());
    let again = window();
    assert_eq!(again.id(), first.id(), "the sleeping window is the one that opens");
    assert!(!again.is_asleep());
    assert_eq!(again.tabs().len(), 1);
    assert_ne!(again.selected_tab_id(), Some(tab));
}

fn new_window_opens_a_second_window_that_closes_without_quitting(_mtm: MainThreadMarker) {
    let first = window();
    perform(Action::NewWindow);
    settle();
    let awake: Vec<_> = app().windows().into_iter().filter(|open| !open.is_asleep()).collect();
    assert_eq!(awake.len(), 2);
    let second = awake
        .into_iter()
        .find(|open| open.id() != first.id())
        .expect("a second window");
    let before = super::offscreen::terminations();
    second.close_window();
    settle();
    assert_eq!(super::offscreen::terminations(), before, "another window stays open");
    assert!(app().window(second.id()).is_none(), "the closed window is forgotten");
    assert!(app().window(first.id()).is_some());
}

fn the_sidebar_hides_and_shows_with_the_menu_title_following(_mtm: MainThreadMarker) {
    let window = window();
    let shown = window.sidebar_shown();
    let title = crate::menu::title(Action::ToggleSidebar);
    perform(Action::ToggleSidebar);
    settle();
    assert_eq!(window.sidebar_shown(), !shown);
    assert_ne!(crate::menu::title(Action::ToggleSidebar), title);
    perform(Action::ToggleSidebar);
    settle();
    assert_eq!(window.sidebar_shown(), shown);
    assert_eq!(crate::menu::title(Action::ToggleSidebar), title);
}

fn the_window_shows_its_tab_in_a_window_of_reasonable_size(_mtm: MainThreadMarker) {
    let window = window();
    let ns_window = window.front_ns_window().expect("the tab's window");
    let frame = ns_window.frame();
    let content = ns_window.contentRectForFrameRect(frame);
    assert!(
        content.size.width >= 320.0 && content.size.height >= 200.0,
        "{content:?} is smaller than a pane"
    );
    assert!(ns_window.isVisible());
    assert_eq!(ns_window.alphaValue(), 0.0, "the tests keep the window transparent");
    let workspace = window.selected_workspace().expect("a workspace");
    assert_eq!(window.workspace_ns_windows(workspace.id).len(), 1);
}

fn the_terminal_text_grows_shrinks_and_goes_back_to_the_setting(_mtm: MainThreadMarker) {
    let window = window();
    let view = window.focused_view().expect("the session's view");
    let setting = app().config().face().size;
    perform(Action::FontBigger);
    assert_eq!(view.font_size(), view_size_after(setting, 1.0));
    perform(Action::FontSmaller);
    perform(Action::FontSmaller);
    assert_eq!(view.font_size(), view_size_after(setting, -1.0));
    perform(Action::FontReset);
    assert_eq!(view.font_size(), setting);
}

fn view_size_after(setting: f64, change: f64) -> f64 {
    (setting + change).clamp(6.0, 72.0)
}

fn the_accounts_setting_shows_and_hides_the_account_menu(_mtm: MainThreadMarker) {
    let window = window();
    let ns_window = window.front_ns_window().expect("a window");
    let ids = || -> Vec<String> {
        ns_window
            .toolbar()
            .map(|toolbar| {
                toolbar
                    .items()
                    .iter()
                    .map(|item| item.itemIdentifier().to_string())
                    .collect()
            })
            .unwrap_or_default()
    };
    assert!(!ids().iter().any(|id| id == "term.accounts"), "off by default");
    let before = config_text();
    std::fs::write(&app().config_path, "[agent]\naccounts = true\n").expect("the settings file");
    crate::state::reload();
    let shown = ids();
    let at = shown
        .iter()
        .position(|id| id == "term.accounts")
        .expect("the account menu shows");
    assert_eq!(shown[at - 1], "term.activity", "it follows the activity");
    std::fs::write(&app().config_path, before).expect("the settings file");
    crate::state::reload();
    assert!(
        !ids().iter().any(|id| id == "term.accounts"),
        "it goes with the setting"
    );
}
