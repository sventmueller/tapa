//! What the iPhone companion learns of this Mac's workspaces and terminals, and the terminal it opens.

use ide_ui_common::workspace_host::TabId;
use ide_ui_companion::Host as _;
use objc2::MainThreadMarker;

use crate::companion::CompanionHost;

use super::support::{folder, until, window};
use super::{Test, settle, test};

pub(super) fn tests() -> Vec<Test> {
    vec![
        test!(the_iphone_sees_each_workspace_with_its_terminals),
        test!(a_terminal_the_iphone_opens_runs_its_command_in_its_workspace),
    ]
}

fn the_iphone_sees_each_workspace_with_its_terminals(_mtm: MainThreadMarker) {
    let window = window();
    window.open_workspace(folder("phone-a"));
    settle();
    let workspace = window.selected_workspace().expect("a workspace");
    let host = CompanionHost;
    assert!(host.workspaces().contains(&workspace.handle()));
    assert_eq!(host.title(workspace.handle()), "phone-a");
    assert!(host.remote(workspace.handle()).is_none(), "a folder on this Mac");
    assert!(host.runs_untrusted());
    assert!(!host.container().is_empty());
    let terminals = host.terminals(workspace.handle());
    assert_eq!(terminals.len(), 1, "a workspace opens with a terminal");
    let tab = terminals[0].tab;
    assert!(host.terminal_view(workspace.handle(), tab).is_some());
    assert_eq!(host.running(workspace.handle(), tab), None);
    assert!(host.terminal_view(workspace.handle(), TabId::new(u64::MAX)).is_none());
    assert!(host.unsaved_below(&workspace.base).is_empty());
    assert!(std::rc::Rc::ptr_eq(&host.state(), &host.state()));
}

fn a_terminal_the_iphone_opens_runs_its_command_in_its_workspace(_mtm: MainThreadMarker) {
    let window = window();
    let project = folder("phone-b");
    window.open_workspace(project.clone());
    settle();
    let workspace = window.selected_workspace().expect("a workspace");
    let terminal = window.workspaces()[0].id;
    window.select_workspace(terminal);
    settle();
    let host = CompanionHost;
    let marker = project.join("ran");
    let command = format!("touch {}", marker.display());
    let tab = host
        .open_terminal(workspace.handle(), &project, Some(command))
        .expect("a terminal opens");
    settle();
    assert_eq!(
        window.selected_workspace().map(|selected| selected.id),
        Some(workspace.id),
        "its workspace comes to the front"
    );
    assert!(host.terminals(workspace.handle()).iter().any(|shown| shown.tab == tab));
    until("the command ran", || marker.exists());
}
