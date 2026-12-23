//! The menus that buttons of the toolbar and the tab bar open, and the tabs whose views other crates hand over.

use ide_session::accounts::{Harness, Kind};
use ide_ui_common::workspace_host::{AgentStatus, TabKind};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{NSColor, NSControlStateValueOn, NSMenu, NSMenuDelegate, NSMenuItem, NSMenuToolbarItem, NSView};
use splat_i18n::t;

use crate::agent::accounts;
use crate::state::app;
use crate::window::{Window, choose_plus_entry, plus_entries};

use super::support::{config_text, folder, window};
use super::{Test, settle, test};

pub(super) fn tests() -> Vec<Test> {
    vec![
        test!(the_plus_menu_opens_what_was_chosen_beside_the_tab),
        test!(the_agent_menu_lists_every_agent_and_enables_the_installed_ones),
        test!(the_account_menu_names_the_usage_and_switches_the_account),
        test!(a_tab_of_another_crate_shows_the_title_status_and_edits_it_is_told),
    ]
}

/// The menu of a toolbar item, filled as AppKit has its delegate fill it before it opens.
fn opened(window: &Window, identifier: &str) -> Retained<NSMenu> {
    let toolbar = window
        .front_ns_window()
        .and_then(|ns_window| ns_window.toolbar())
        .expect("a toolbar");
    let item = toolbar
        .items()
        .iter()
        .find(|item| item.itemIdentifier().to_string() == identifier)
        .expect("the toolbar item");
    let menu = item
        .retain()
        .downcast::<NSMenuToolbarItem>()
        .expect("an item with a menu")
        .menu();
    menu.delegate().expect("who fills the menu").menuNeedsUpdate(&menu);
    menu
}

fn index(menu: &NSMenu, wanted: impl Fn(&NSMenuItem) -> bool) -> isize {
    let at = menu.itemArray().iter().position(|item| wanted(&item));
    isize::try_from(at.expect("the menu item")).expect("a short menu")
}

fn the_plus_menu_opens_what_was_chosen_beside_the_tab(_mtm: MainThreadMarker) {
    let window = window();
    window.open_workspace(folder("plus"));
    settle();
    let entries = plus_entries(&window);
    assert_eq!(entries[..4], [t("Neue Datei"), t("Terminal"), t("Browser"), "---"]);
    let first = window.selected_tab_id();
    assert!(choose_plus_entry(&window, t("Terminal")));
    settle();
    let workspace = window.selected_workspace().expect("the workspace");
    assert_eq!(workspace.tabs().len(), 2);
    assert_ne!(window.selected_tab_id(), first, "the new terminal is in front");
    assert!(choose_plus_entry(&window, t("Neue Datei")));
    settle();
    assert_eq!(workspace.tabs().len(), 3);
    let front = workspace.selected_tab().expect("the new file in front");
    assert_eq!(front.as_hosted().map(|hosted| hosted.kind()), Some(TabKind::File));
    assert!(!choose_plus_entry(&window, "no such entry"));
    assert_eq!(workspace.tabs().len(), 3);
}

fn the_agent_menu_lists_every_agent_and_enables_the_installed_ones(_mtm: MainThreadMarker) {
    let window = window();
    let base = window.selected_workspace().expect("the Terminal").base.clone();
    let menu = opened(&window, "term.new-agent");
    let listed = |menu: &NSMenu| -> Vec<(String, bool)> {
        menu.itemArray()
            .iter()
            .skip(1)
            .map(|item| (item.title().to_string(), item.isEnabled()))
            .collect()
    };
    let offered: Vec<(String, bool)> = crate::agent::offered(&base)
        .into_iter()
        .map(|(agent, installed)| (agent.name().to_string(), installed))
        .collect();
    assert!(!offered.is_empty());
    assert_eq!(listed(&menu), offered);
    let before = menu.itemAtIndex(1).expect("an agent");
    let again = opened(&window, "term.new-agent");
    let after = again.itemAtIndex(1).expect("an agent");
    assert!(
        std::ptr::eq(&*before, &*after),
        "an unchanged list keeps the item that is being chosen"
    );
}

fn the_account_menu_names_the_usage_and_switches_the_account(_mtm: MainThreadMarker) {
    let window = window();
    let work = accounts::add(Harness::Codex, "Work", Kind::Login, None).expect("a login account");
    // A fresh report keeps the menu from asking the agents' own programs.
    let agents = crate::agent::state();
    for account in Harness::ALL.into_iter().flat_map(accounts::all) {
        let report = ide_session::UsageWindow {
            name: "five_hour".into(),
            utilization: Some(40.0),
            resets_at: None,
        };
        ide_ui_agent::learn_usage(&agents, &account.usage_key(), Some(vec![report]));
    }
    let before = config_text();
    std::fs::write(&app().config_path, "[agent]\naccounts = true\n").expect("the settings file");
    crate::state::reload();
    settle();

    let menu = opened(&window, "term.accounts");
    let at = index(&menu, |item| item.title().to_string() == "Work");
    let item = menu.itemAtIndex(at).expect("the account");
    let usage = item.subtitle().map(|text| text.to_string()).unwrap_or_default();
    assert!(usage.contains("40"), "{usage}");
    assert_ne!(item.state(), NSControlStateValueOn, "the own login is in use");
    for title in [
        t("API-Schlüssel hinzufügen …"),
        t("Umbenennen"),
        t("Entfernen"),
        t("ChatGPT-Abo anmelden …"),
    ] {
        index(&menu, |item| item.title().to_string() == title);
    }
    menu.performActionForItemAtIndex(at);
    assert_eq!(accounts::active(Harness::Codex).id, work.id);
    let menu = opened(&window, "term.accounts");
    let at = index(&menu, |item| item.title().to_string() == "Work");
    assert_eq!(
        menu.itemAtIndex(at).map(|item| item.state()),
        Some(NSControlStateValueOn)
    );

    accounts::remove(Harness::Codex, &work.id);
    std::fs::write(&app().config_path, before).expect("the settings file");
    crate::state::reload();
}

fn a_tab_of_another_crate_shows_the_title_status_and_edits_it_is_told(mtm: MainThreadMarker) {
    let window = window();
    window.open_workspace(folder("hosted"));
    settle();
    let workspace = window.selected_workspace().expect("the workspace");
    let tab = window
        .add_hosted(
            workspace.id,
            TabKind::File,
            Some("first".into()),
            "Draft",
            NSView::new(mtm),
        )
        .expect("a tab");
    settle();
    assert_eq!(window.selected_tab_id(), Some(tab));
    let hosted = window.hosted(workspace.id, tab).expect("the hosted tab");
    hosted.set_title("Report");
    hosted.set_status(AgentStatus::Running);
    hosted.set_dirty(true);
    hosted.set_colours(Some(&NSColor::redColor()), None);
    hosted.rekey(Some("second".into()));
    let shown = window.tab(tab).expect("the tab");
    let shown = shown.as_hosted().expect("its hosted part");
    assert_eq!(shown.title(), "Report");
    assert!(shown.is_dirty());
    let ns_window = window.front_ns_window().expect("a window");
    assert!(ns_window.isDocumentEdited(), "the close button marks the edits");
    assert!(window.hosted_with_key(workspace.id, "first").is_none());
    assert_eq!(
        window.hosted_with_key(workspace.id, "second").map(|found| found.id),
        Some(tab)
    );
    window.show_notice("Saved");
    assert_eq!(ns_window.subtitle().to_string(), "Saved");
    hosted.set_dirty(false);
    assert!(!ns_window.isDocumentEdited());
}
