use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem};
use term_config::Action;

use crate::state::app;

use super::support::{config_text, folder, window};
use super::{Test, settle, test};

pub(super) fn tests() -> Vec<Test> {
    vec![
        test!(the_menu_bar_holds_an_item_for_each_action_with_its_shortcut),
        test!(menu_items_are_enabled_as_the_window_in_front_allows),
        test!(without_a_window_only_what_opens_one_can_run),
        test!(a_shortcut_unbound_in_the_settings_leaves_the_menu),
        test!(choosing_an_item_runs_its_action_on_the_window_in_front),
    ]
}

fn all_items(menu: &NSMenu) -> Vec<Retained<NSMenuItem>> {
    let mut found = Vec::new();
    for item in menu.itemArray().iter() {
        if let Some(inner) = item.submenu() {
            found.extend(all_items(&inner));
        }
        found.push(item);
    }
    found
}

pub(super) fn item(mtm: MainThreadMarker, action: Action) -> Retained<NSMenuItem> {
    let tag = Action::ALL
        .iter()
        .position(|each| *each == action)
        .expect("a known action");
    let menu = NSApplication::sharedApplication(mtm).mainMenu().expect("the main menu");
    all_items(&menu)
        .into_iter()
        .find(|item| item.action() == Some(sel!(termAction:)) && item.tag() == isize::try_from(tag).unwrap_or(-1))
        .unwrap_or_else(|| panic!("no menu item for {action:?}"))
}

fn the_menu_bar_holds_an_item_for_each_action_with_its_shortcut(mtm: MainThreadMarker) {
    let menu = NSApplication::sharedApplication(mtm).mainMenu().expect("the main menu");
    let titles: Vec<String> = menu.itemArray().iter().map(|item| item.title().to_string()).collect();
    assert!(titles.len() >= 6, "{titles:?}");
    for action in [
        Action::NewTab,
        Action::NewWindow,
        Action::NewWorkspace,
        Action::SplitRight,
        Action::CloseTab,
        Action::Settings,
        Action::CommandPalette,
        Action::Find,
    ] {
        let item = item(mtm, action);
        assert_eq!(item.title().to_string(), crate::menu::title(action));
    }
    let new_tab = item(mtm, Action::NewTab);
    assert_eq!(new_tab.keyEquivalent().to_string(), "t");
    assert!(
        new_tab
            .keyEquivalentModifierMask()
            .contains(NSEventModifierFlags::Command)
    );
    assert!(NSApplication::sharedApplication(mtm).windowsMenu().is_some());
    assert!(NSApplication::sharedApplication(mtm).helpMenu().is_some());
}

fn menu_items_are_enabled_as_the_window_in_front_allows(mtm: MainThreadMarker) {
    let window = window();
    let valid = |action| crate::menu::validate(&item(mtm, action));
    for action in [
        Action::NewTab,
        Action::NewWindow,
        Action::SplitRight,
        Action::CloseTab,
        Action::ToggleSidebar,
        Action::FontBigger,
        Action::Find,
        Action::Settings,
    ] {
        assert!(valid(action), "{action:?} can run with a window in front");
    }
    assert!(!valid(Action::RenameWorkspace), "the Terminal is not renamed");
    assert!(!valid(Action::CloseWorkspace), "nor closed");
    assert!(!valid(Action::SaveAll), "nothing is unsaved");
    window.open_workspace(folder("menus"));
    settle();
    assert!(valid(Action::RenameWorkspace));
    assert!(valid(Action::CloseWorkspace));
    let sidebar = item(mtm, Action::ToggleSidebar);
    sidebar.setTitle(&ide_ui_common::util::ns("stale"));
    crate::menu::validate(&sidebar);
    assert_eq!(sidebar.title().to_string(), crate::menu::title(Action::ToggleSidebar));
}

fn without_a_window_only_what_opens_one_can_run(mtm: MainThreadMarker) {
    assert!(app().front().is_none(), "every window sleeps between tests");
    let valid = |action| crate::menu::validate(&item(mtm, action));
    assert!(valid(Action::NewWindow));
    assert!(valid(Action::NewTab));
    assert!(valid(Action::Settings));
    assert!(!valid(Action::CloseTab));
    assert!(!valid(Action::SplitRight));
    assert!(!valid(Action::Find));
    crate::menu::perform(Action::NewTab);
    settle();
    assert!(app().front().is_some(), "a new tab without a window opens one");
}

fn a_shortcut_unbound_in_the_settings_leaves_the_menu(mtm: MainThreadMarker) {
    let before = config_text();
    let shortcut = |item: &NSMenuItem| (item.keyEquivalent().to_string(), item.keyEquivalentModifierMask());
    let bound = shortcut(&item(mtm, Action::SplitRight));
    assert_eq!(bound.0, "t");
    let unbound = "[keys]\n\"ctrl+alt+cmd+space\" = \"\"\n\"ctrl+cmd+t\" = \"\"\n";
    std::fs::write(&app().config_path, unbound).expect("the settings file");
    crate::state::reload();
    let (key, modifiers) = shortcut(&item(mtm, Action::SplitRight));
    assert_eq!(key, "d", "the next chord bound to it shows");
    assert!(!modifiers.contains(NSEventModifierFlags::Control));
    std::fs::write(&app().config_path, before).expect("the settings file");
    crate::state::reload();
    assert_eq!(shortcut(&item(mtm, Action::SplitRight)), bound);
}

fn choosing_an_item_runs_its_action_on_the_window_in_front(mtm: MainThreadMarker) {
    let window = window();
    let item = item(mtm, Action::NewTab);
    let target = item.target().expect("the app delegate is the items' target");
    let sender: &AnyObject = &item;
    // SAFETY: `termAction:` takes its sender, a menu item, which is what is sent.
    let sent = unsafe {
        NSApplication::sharedApplication(mtm).sendAction_to_from(sel!(termAction:), Some(&target), Some(sender))
    };
    assert!(sent);
    settle();
    assert_eq!(window.tabs().len(), 2);
}
