use ide_ui_common::workspace_host::TabId;
use objc2::MainThreadMarker;
use term_config::Action;

use crate::menu::perform;
use crate::state::app;
use crate::window::Window;

use super::support::{config_text, folder, window};
use super::{Test, settle, test};

pub(super) fn tests() -> Vec<Test> {
    vec![
        test!(a_window_comes_back_with_its_workspaces_tabs_and_panes),
        test!(the_stored_windows_are_sealed_with_a_key_beside_them_and_open_again),
        test!(with_restoring_off_nothing_is_stored),
    ]
}

fn panes_of(window: &Window, tab: TabId) -> usize {
    window
        .tab(tab)
        .and_then(|tab| tab.terminal().map(|terminal| terminal.panes.len()))
        .unwrap_or(0)
}

fn a_window_comes_back_with_its_workspaces_tabs_and_panes(_mtm: MainThreadMarker) {
    let window = window();
    let alpha = folder("restore-alpha");
    let beta = folder("restore-beta");
    window.open_workspace(beta.clone());
    window.open_workspace(alpha.clone());
    settle();
    let workspace = window.selected_workspace().expect("alpha");
    window.set_workspace_name(workspace.id, "Alpha");
    perform(Action::ToggleTrust);
    perform(Action::NewTab);
    perform(Action::SplitRight);
    settle();
    let mut budget = crate::restore::Budget::new();
    let saved = window
        .snapshot(100, &mut budget)
        .expect("a window with workspaces is stored");
    assert_eq!(saved.workspaces.len(), 2, "the Terminal is not stored");
    let stored = &saved.workspaces[saved.selected.expect("a selected workspace")];
    assert_eq!(stored.base, alpha);
    assert_eq!(stored.name.as_deref(), Some("Alpha"));
    assert!(stored.trusted);
    assert!(saved.frame.is_some());

    let again = Window::reopen(&saved);
    settle();
    assert_ne!(again.id(), window.id());
    let bases: Vec<_> = again
        .workspaces()
        .iter()
        .map(|workspace| workspace.base.clone())
        .collect();
    assert_eq!(bases.len(), 3);
    assert!(bases.contains(&alpha) && bases.contains(&beta), "{bases:?}");
    let back = again.selected_workspace().expect("the selected workspace comes back");
    assert_eq!(back.base, alpha);
    assert_eq!(back.name(), "Alpha");
    assert!(back.is_trusted());
    let tabs = back.tabs();
    assert_eq!(tabs.len(), 2);
    assert_eq!(
        tabs.iter().map(|tab| panes_of(&again, tab.id)).max(),
        Some(2),
        "the split comes back"
    );
    again.close_window();
    settle();
    assert!(app().window(again.id()).is_none());
}

fn the_stored_windows_are_sealed_with_a_key_beside_them_and_open_again(_mtm: MainThreadMarker) {
    let window = window();
    let project = folder("restore-disk");
    window.open_workspace(project.clone());
    settle();
    crate::restore::save_at_quit();
    let data = ide_core::data_dir();
    assert!(
        data.join("restore.key").is_file(),
        "the tests keep their key beside the state, not in the keychain"
    );
    let sealed = std::fs::read(data.join("restore.sealed")).expect("the stored windows");
    assert!(!sealed.is_empty());
    assert!(
        !sealed
            .windows(project.as_os_str().len())
            .any(|part| part == project.as_os_str().as_encoded_bytes()),
        "the folders are sealed, not written plainly"
    );
    assert!(crate::restore::reopen(), "a window opens from what was stored");
    settle();
    let opened: Vec<_> = app()
        .windows()
        .into_iter()
        .filter(|other| other.id() != window.id() && !other.is_asleep())
        .collect();
    assert_eq!(opened.len(), 1);
    assert!(opened[0].workspaces().iter().any(|workspace| workspace.base == project));
}

fn with_restoring_off_nothing_is_stored(_mtm: MainThreadMarker) {
    let before = config_text();
    let window = window();
    window.open_workspace(folder("restore-off"));
    settle();
    std::fs::write(&app().config_path, format!("{before}\n[restore]\nenabled = false\n")).expect("the settings file");
    crate::state::reload();
    crate::restore::save_at_quit();
    assert!(!ide_core::data_dir().join("restore.sealed").exists());
    assert!(!crate::restore::reopen());
    std::fs::write(&app().config_path, "[restore\n").expect("the settings file");
    crate::state::reload();
    crate::restore::save_at_quit();
    assert!(
        !ide_core::data_dir().join("restore.sealed").exists(),
        "a broken file does not turn storing the windows on again"
    );
    std::fs::write(&app().config_path, before).expect("the settings file");
    crate::state::reload();
}
