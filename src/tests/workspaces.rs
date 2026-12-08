use ide_ui_workspaces::RowAction;
use objc2::MainThreadMarker;
use term_config::Action;

use crate::menu::perform;

use super::support::{folder, window};
use super::{Test, settle, test};

pub(super) fn tests() -> Vec<Test> {
    vec![
        test!(a_folder_opens_as_a_workspace_once_and_is_remembered),
        test!(workspaces_step_in_their_order_and_wrap_around),
        test!(a_workspace_takes_a_name_and_gives_it_back),
        test!(trust_follows_the_menu_and_the_row),
        test!(the_rows_menu_opens_a_tab_and_closes_the_workspace),
        test!(the_terminal_is_never_closed_as_a_workspace),
        test!(a_switch_in_full_screen_trades_the_windows_and_keeps_their_toolbars),
    ]
}

fn a_folder_opens_as_a_workspace_once_and_is_remembered(_mtm: MainThreadMarker) {
    let window = window();
    let project = folder("project-a");
    window.open_workspace(project.clone());
    settle();
    assert_eq!(window.workspaces().len(), 2);
    let workspace = window.selected_workspace().expect("a workspace");
    assert!(!workspace.scratch);
    assert_eq!(workspace.base, project);
    assert_eq!(workspace.name(), "project-a");
    assert_eq!(workspace.tabs().len(), 1, "a workspace opens with a tab");
    window.open_workspace(project.clone());
    settle();
    assert_eq!(
        window.workspaces().len(),
        2,
        "the same folder brings its workspace forward"
    );
    assert!(crate::recent::folders().contains(&project));
}

fn workspaces_step_in_their_order_and_wrap_around(_mtm: MainThreadMarker) {
    let window = window();
    window.open_workspace(folder("step-a"));
    window.open_workspace(folder("step-b"));
    settle();
    let ids: Vec<u64> = window.workspaces().iter().map(|workspace| workspace.id).collect();
    assert_eq!(ids.len(), 3);
    let selected = || window.selected_workspace().map(|workspace| workspace.id);
    window.select_workspace(ids[0]);
    settle();
    assert_eq!(selected(), Some(ids[0]));
    perform(Action::NextWorkspace);
    settle();
    assert_eq!(selected(), Some(ids[1]));
    perform(Action::PreviousWorkspace);
    perform(Action::PreviousWorkspace);
    settle();
    assert_eq!(
        selected(),
        Some(ids[2]),
        "stepping back from the Terminal wraps to the last"
    );
    let shown = window.front_ns_window().expect("a window shows");
    assert!(
        window.workspace_ns_windows(ids[2]).contains(&shown),
        "the selected workspace's tab shows"
    );
}

fn a_workspace_takes_a_name_and_gives_it_back(_mtm: MainThreadMarker) {
    let window = window();
    window.open_workspace(folder("named"));
    settle();
    let workspace = window.selected_workspace().expect("a workspace");
    window.set_workspace_name(workspace.id, "  Mine  ");
    assert_eq!(workspace.name(), "Mine");
    window.set_workspace_name(workspace.id, "");
    assert_eq!(workspace.name(), "named");
    let scratch = window.workspaces()[0].clone();
    window.set_workspace_name(scratch.id, "Other");
    assert_eq!(scratch.custom_name(), None, "the Terminal keeps its name");
    perform(Action::RenameWorkspace);
    settle();
}

fn trust_follows_the_menu_and_the_row(_mtm: MainThreadMarker) {
    let window = window();
    window.open_workspace(folder("trusted"));
    settle();
    let workspace = window.selected_workspace().expect("a workspace");
    assert!(!workspace.is_trusted());
    let title = crate::menu::title(Action::ToggleTrust);
    perform(Action::ToggleTrust);
    assert!(workspace.is_trusted());
    assert_ne!(crate::menu::title(Action::ToggleTrust), title);
    window.row_action(workspace.id, RowAction::ToggleTrust);
    assert!(!workspace.is_trusted());
}

fn the_rows_menu_opens_a_tab_and_closes_the_workspace(_mtm: MainThreadMarker) {
    let window = window();
    window.open_workspace(folder("rows"));
    settle();
    let workspace = window.selected_workspace().expect("a workspace");
    let scratch = window.workspaces()[0].id;
    window.select_workspace(scratch);
    window.row_action(workspace.id, RowAction::NewTab);
    settle();
    assert_eq!(
        window.selected_workspace().map(|selected| selected.id),
        Some(workspace.id)
    );
    assert_eq!(workspace.tabs().len(), 2);
    window.row_action(workspace.id, RowAction::Rename);
    window.row_action(workspace.id, RowAction::Close);
    settle();
    assert_eq!(window.workspaces().len(), 1);
    assert_eq!(window.selected_workspace().map(|selected| selected.id), Some(scratch));
    assert!(
        window.front_ns_window().is_some(),
        "the Terminal takes the closed workspace's place"
    );
}

fn the_terminal_is_never_closed_as_a_workspace(_mtm: MainThreadMarker) {
    let window = window();
    let scratch = window.selected_workspace().expect("the Terminal");
    perform(Action::CloseWorkspace);
    window.close_workspace(scratch.id);
    settle();
    assert_eq!(window.workspaces().len(), 1);
    assert_eq!(window.tabs().len(), 1);
}

fn a_switch_in_full_screen_trades_the_windows_and_keeps_their_toolbars(_mtm: MainThreadMarker) {
    let window = window();
    let scratch = window.selected_workspace().expect("the Terminal workspace").id;
    window.open_workspace(folder("traded"));
    settle();
    let other = window.selected_workspace().expect("a workspace").id;
    perform(Action::NewTab);
    settle();
    window.select_workspace(scratch);
    settle();
    let shell = window.front_ns_window().expect("a window shows");
    let toolbar = shell.toolbar().expect("a toolbar");
    crate::window::exchange_to(&window, other);
    settle();
    let coming = window.workspace_ns_windows(other);
    assert_eq!(coming.len(), 2, "both tabs of the workspace show: {coming:?}");
    assert!(
        coming.contains(&shell),
        "the workspace that comes takes over the window that showed"
    );
    let kept = shell.toolbar().expect("a toolbar");
    assert!(std::ptr::eq(&*kept, &*toolbar), "the window keeps its toolbar");
    assert!(
        window.workspace_ns_windows(scratch).iter().all(|own| !own.isVisible()),
        "the workspace that went is off screen"
    );
    crate::window::exchange_to(&window, scratch);
    settle();
    assert_eq!(window.selected_workspace().map(|workspace| workspace.id), Some(scratch));
    assert!(
        window.workspace_ns_windows(scratch).contains(&shell),
        "the workspace comes back into the window in front"
    );
    assert!(
        window.workspace_ns_windows(other).iter().all(|own| !own.isVisible()),
        "both tabs of the workspace that went are off screen"
    );
}
