//! Editor tabs in a workspace's folder, and the file list and Git panel of a workspace.

use ide_ui_common::workspace_host::{TabId, TabKind, Tabs, Trust, Workspace};
use ide_ui_workspaces::Panel;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSTextInputClient, NSTextView};
use term_config::Action;

use crate::menu::perform;

use super::support::{folder, until, window};
use super::{Test, settle, test};

pub(super) fn tests() -> Vec<Test> {
    vec![
        test!(a_file_opens_in_an_editor_tab_and_saves_what_was_typed),
        test!(a_new_file_opens_untitled_and_closes_without_asking),
        test!(unsaved_text_out_of_view_survives_the_relief_of_memory),
        test!(the_shared_crates_reach_a_workspaces_tabs_by_key),
        test!(an_editor_tab_comes_back_with_its_file),
        test!(the_file_list_shows_in_place_of_the_workspaces_and_goes),
        test!(the_git_panel_counts_the_changes_of_a_repository),
    ]
}

fn a_file_opens_in_an_editor_tab_and_saves_what_was_typed(mtm: MainThreadMarker) {
    let window = window();
    let project = folder("editor-save");
    let file = project.join("notes.txt");
    std::fs::write(&file, "first\n").expect("a file");
    window.open_workspace(project.clone());
    settle();
    let workspace = window.selected_workspace().expect("the workspace");
    crate::editor_tab::open_in(
        ide_ui_common::workspace_host::WorkspaceId::new(workspace.id),
        &file,
        false,
    );
    settle();
    let tab = workspace.selected_tab().expect("the editor in front");
    let hosted = tab.as_hosted().expect("an editor tab");
    assert_eq!(hosted.kind(), TabKind::File);
    assert_eq!(hosted.title(), "notes.txt");
    assert_eq!(crate::editor_tab::kept(workspace.id, &tab), Some(file.clone()));
    let editor = ide_ui_editor::editor_of_tab(&workspace.handle(), TabId::new(tab.id)).expect("the editor's text");
    let text: &NSTextView = &editor;
    assert_eq!(text.string().to_string(), "first\n");
    text.setSelectedRange(objc2_foundation::NSRange::new(0, 0));
    // SAFETY: A string is what `insertText:replacementRange:` takes, and the range lies inside the text.
    unsafe {
        text.insertText_replacementRange(&ide_ui_common::util::ns("typed "), objc2_foundation::NSRange::new(0, 0))
    };
    settle();
    assert!(hosted.is_dirty(), "the tab marks unsaved text");
    assert!(crate::menu::validate(&super::menus::item(mtm, Action::SaveAll)));
    perform(Action::SaveAll);
    until("the file to be written", || {
        std::fs::read_to_string(&file).is_ok_and(|written| written == "typed first\n")
    });
    until("the tab to be clean", || !hosted.is_dirty());
    assert!(!ide_ui_editor::has_unsaved());
}

fn a_new_file_opens_untitled_and_closes_without_asking(_mtm: MainThreadMarker) {
    let window = window();
    window.open_workspace(folder("editor-new"));
    settle();
    let workspace = window.selected_workspace().expect("the workspace");
    perform(Action::NewFile);
    settle();
    assert_eq!(workspace.tabs().len(), 2);
    let tab = workspace.selected_tab().expect("the new file in front");
    assert_eq!(tab.as_hosted().map(|hosted| hosted.kind()), Some(TabKind::File));
    assert_eq!(
        crate::editor_tab::kept(workspace.id, &tab),
        None,
        "an untitled file is not kept"
    );
    perform(Action::CloseTab);
    settle();
    assert_eq!(workspace.tabs().len(), 1);
}

fn an_editor_tab_comes_back_with_its_file(_mtm: MainThreadMarker) {
    let window = window();
    let project = folder("editor-restore");
    let file = project.join("kept.rs");
    std::fs::write(&file, "fn main() {}\n").expect("a file");
    window.open_workspace(project.clone());
    settle();
    let workspace = window.selected_workspace().expect("the workspace");
    crate::editor_tab::open_in(
        ide_ui_common::workspace_host::WorkspaceId::new(workspace.id),
        &file,
        false,
    );
    settle();
    let mut budget = crate::restore::Budget::new();
    let saved = window.snapshot(10, &mut budget).expect("the window is stored");
    let again = crate::window::Window::reopen(&saved);
    settle();
    let back = again
        .workspaces()
        .into_iter()
        .find(|other| other.base == project)
        .expect("the workspace comes back");
    let titles: Vec<String> = back
        .tabs()
        .iter()
        .filter_map(|tab| tab.as_hosted().map(|hosted| hosted.title()))
        .collect();
    assert_eq!(titles, ["kept.rs"]);
    let missing = crate::editor_tab::reopen(&again, back.id, &project.join("gone.rs"));
    assert_eq!(missing, None, "a file that is gone does not come back");
}

fn the_file_list_shows_in_place_of_the_workspaces_and_goes(_mtm: MainThreadMarker) {
    let window = window();
    let project = folder("files-panel");
    std::fs::write(project.join("a.txt"), "a").expect("a file");
    window.open_workspace(project);
    settle();
    let workspace = window.selected_workspace().expect("the workspace");
    perform(Action::ToggleSidebar);
    settle();
    assert!(!window.sidebar_shown());
    perform(Action::ToggleFiles);
    settle();
    assert!(workspace.panels.borrow().is_open(Panel::Files));
    assert!(window.sidebar_shown(), "a panel brings the sidebar back");
    assert_eq!(workspace.entry().panels, [Panel::Files]);
    perform(Action::ToggleGit);
    settle();
    assert!(
        workspace.panels.borrow().is_open(Panel::Git),
        "the Git panel takes the file list's place"
    );
    assert!(!workspace.panels.borrow().is_open(Panel::Files));
    perform(Action::ToggleGit);
    settle();
    assert_eq!(workspace.panels.borrow().shown(), None);
}

fn git(folder: &std::path::Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(folder)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

fn the_git_panel_counts_the_changes_of_a_repository(_mtm: MainThreadMarker) {
    let window = window();
    let repository = folder("git-panel");
    git(&repository, &["init", "--quiet", "--initial-branch=main"]);
    std::fs::write(repository.join("README.md"), "# readme\n").expect("a file");
    git(&repository, &["add", "README.md"]);
    git(&repository, &["commit", "--quiet", "-m", "first"]);
    std::fs::write(repository.join("a.txt"), "new\n").expect("a file");
    std::fs::write(repository.join("README.md"), "# changed\n").expect("a file");
    window.open_workspace(repository);
    settle();
    let workspace = window.selected_workspace().expect("the workspace");
    assert_eq!(workspace.entry().branch.as_deref(), Some("main"));
    perform(Action::ToggleGit);
    settle();
    assert!(workspace.panels.borrow().is_open(Panel::Git));
    until("the Git panel to count the changes", || workspace.entry().changes == 2);
    perform(Action::ToggleGit);
    settle();
}

fn unsaved_text_out_of_view_survives_the_relief_of_memory(_mtm: MainThreadMarker) {
    let window = window();
    let project = folder("editor-memory");
    let file = project.join("long.txt");
    std::fs::write(&file, "line\n".repeat(2000)).expect("a file");
    window.open_workspace(project);
    settle();
    let workspace = window.selected_workspace().expect("the workspace");
    crate::editor_tab::open_in(workspace.handle().id(), &file, false);
    settle();
    let tab = workspace.selected_tab().expect("the editor in front");
    let editor = ide_ui_editor::editor_of_tab(&workspace.handle(), TabId::new(tab.id)).expect("the editor's text");
    let text: &NSTextView = &editor;
    // SAFETY: A string is what `insertText:replacementRange:` takes, and the range lies inside the text.
    unsafe {
        text.insertText_replacementRange(&ide_ui_common::util::ns("typed "), objc2_foundation::NSRange::new(0, 0))
    };
    settle();
    perform(Action::NewTab);
    settle();
    assert_ne!(workspace.selected_tab().map(|front| front.id), Some(tab.id));
    crate::memory::relieve(std::time::Duration::ZERO);
    settle();
    window.select(tab.id);
    settle();
    let hosted = tab.as_hosted().expect("an editor tab");
    assert!(hosted.is_dirty(), "the text is still unsaved");
    let kept = text.string().to_string();
    assert!(kept.starts_with("typed line\n"), "{:?}", kept.get(..20));
    assert_eq!(kept.lines().count(), 2000);
    perform(Action::SaveAll);
    until("the file to be written", || !hosted.is_dirty());
}

fn the_shared_crates_reach_a_workspaces_tabs_by_key(_mtm: MainThreadMarker) {
    let window = window();
    let project = folder("editor-host");
    let file = project.join("notes.txt");
    std::fs::write(&file, "text\n").expect("a file");
    window.open_workspace(project.clone());
    settle();
    let handle = window.selected_workspace().expect("the workspace").handle();
    assert!(handle.is_open());
    assert_eq!(Workspace::frontmost().map(Workspace::id), Some(handle.id()));
    assert_eq!(handle.project_root(), Some(project));
    assert!(!handle.is_trusted(), "a new folder is not trusted");
    crate::editor_tab::open_in(handle.id(), &file, false);
    settle();
    let tab = handle.selected_tab().expect("the editor in front");
    let key = ide_ui_editor::tab_key(&file);
    assert_eq!(handle.tab_with_key(&key), Some(tab));
    perform(Action::NewTab);
    settle();
    assert_ne!(handle.selected_tab(), Some(tab));
    assert!(handle.select_tab(&key) && !handle.select_tab("nobody"));
    settle();
    assert_eq!(handle.selected_tab(), Some(tab));
    handle.rekey_tab(tab, Some("renamed".into()));
    assert_eq!(
        (handle.tab_with_key(&key), handle.tab_with_key("renamed")),
        (None, Some(tab))
    );
    handle.close_tab(tab);
    settle();
    assert!(!handle.holds_tab(tab));
}
