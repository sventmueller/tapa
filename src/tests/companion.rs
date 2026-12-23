//! What the iPhone companion learns of this Mac's workspaces and terminals, and the terminal it opens.

use ide_companion::{Action, TypedKey, Want};
use ide_ui_common::workspace_host::TabId;
use ide_ui_companion::{
    AccountsHost as _, PlacesHost as _, SidebarHost as _, StateHost as _, SummariesHost as _, TerminalsHost as _,
    TrustPolicyHost as _,
};
use ide_ui_terminal::TerminalView;
use objc2::MainThreadMarker;
use objc2::rc::Retained;

use crate::companion::CompanionHost;
use crate::window::Window;

use super::support::{folder, until, window};
use super::{Test, settle, test};

pub(super) fn tests() -> Vec<Test> {
    vec![
        test!(the_iphone_sees_each_workspace_with_its_terminals),
        test!(a_terminal_the_iphone_opens_runs_its_command_in_its_workspace),
        test!(a_restored_terminal_the_iphone_asks_for_starts_before_its_turn),
        test!(the_iphone_types_keys_and_pastes_and_closes_a_terminal),
        test!(the_iphone_switches_the_accounts_only_while_they_are_on),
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

fn a_restored_terminal_the_iphone_asks_for_starts_before_its_turn(_mtm: MainThreadMarker) {
    let window = window();
    let (behind, front) = (folder("phone-behind"), folder("phone-front"));
    window.open_workspace(behind.clone());
    window.open_workspace(front);
    settle();
    let saved = window
        .snapshot(100, &mut crate::restore::Budget::new())
        .expect("a window with workspaces is stored");
    let again = Window::reopen(&saved);
    let workspace = again
        .workspaces()
        .into_iter()
        .find(|workspace| workspace.base == behind)
        .expect("the workspace behind comes back");
    let tab = workspace.tabs()[0].clone();
    let started = |view: Option<Retained<TerminalView>>| view.is_some_and(|view| view.with_session(|_| ()).is_some());
    assert!(!started(tab.focused_view()), "its shell waits for its turn");
    assert!(started(CompanionHost.terminal_view(workspace.handle(), tab.id)));
    again.close_window();
    settle();
}

/// Sends `action` as the iPhone does and gives what the Mac answered.
fn sent(action: &Action) -> Vec<String> {
    ide_ui_companion::carry_out_here("appkit", action)
}

fn the_iphone_types_keys_and_pastes_and_closes_a_terminal(_mtm: MainThreadMarker) {
    let window = window();
    let project = folder("phone-keys");
    window.open_workspace(project.clone());
    settle();
    let workspace = window.selected_workspace().expect("a workspace");
    let snapshot = ide_ui_companion::snapshot(&CompanionHost.state(), "Mac", "appkit");
    assert!(
        snapshot.types,
        "the iPhone offers its keys only where the Mac says that it takes them"
    );
    let shown = snapshot
        .workspaces
        .iter()
        .find(|shown| shown.name == "phone-keys")
        .expect("the iPhone sees the workspace");
    let session = snapshot
        .sessions
        .iter()
        .find(|session| session.workspace == shown.id)
        .expect("the iPhone sees its terminal")
        .id
        .clone();
    let marker = project.join("pasted");
    let paste = Action::TypeText {
        session: session.clone(),
        text: format!("touch {}", marker.display()),
        enter: false,
        running: None,
    };
    let answers = sent(&paste);
    assert!(answers.iter().any(|answer| answer.contains("done")), "{answers:?}");
    let enter = Action::TypeKeys {
        session: session.clone(),
        keys: vec![TypedKey::Enter],
        running: None,
    };
    let answers = sent(&enter);
    assert!(answers.iter().any(|answer| answer.contains("done")), "{answers:?}");
    until("the pasted command ran", || marker.exists());
    let lines = sent(&Action::Fetch(Want::Terminal {
        session: session.clone(),
    }));
    assert!(lines.iter().any(|answer| answer.contains("touch")), "{lines:?}");
    sent(&Action::Close { session });
    settle();
    assert!(workspace.tabs().is_empty(), "the terminal closes on the Mac");
}

fn the_iphone_switches_the_accounts_only_while_they_are_on(_mtm: MainThreadMarker) {
    use ide_session::accounts::{Harness, Kind, OWN};

    use crate::agent::accounts;
    use crate::state::app;

    let host = CompanionHost;
    assert!(host.accounts().is_empty(), "off by default");
    let before = std::fs::read_to_string(&app().config_path).unwrap_or_default();
    std::fs::write(&app().config_path, "[agent]\naccounts = true\n").expect("the settings file");
    crate::state::reload();
    let work = accounts::add(Harness::Claude, "Work", Kind::Login, None).expect("a login account");
    let claude = host.accounts().into_iter().find(|kept| kept.harness == Harness::Claude);
    let claude = claude.expect("Claude's accounts are listed");
    assert_eq!(claude.active, OWN);
    assert!(claude.all.iter().any(|account| account.id == work.id));
    host.use_account(Harness::Claude, &work.id);
    assert_eq!(accounts::active(Harness::Claude).id, work.id);
    accounts::remove(Harness::Claude, &work.id);
    std::fs::write(&app().config_path, before).expect("the settings file");
    crate::state::reload();
    assert!(host.accounts().is_empty(), "it goes with the setting");
}
