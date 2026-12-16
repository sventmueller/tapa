//! The self-test's steps for files, the sidebar's panels and git (E22), after Dango's `git` scenario.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ide_ui_common::workspace_host::{TabId, TabKind};
use ide_ui_workspaces::Panel;
use objc2::rc::Retained;
use objc2_app_kit::{NSButton, NSTextField, NSView, NSWindow};

use super::basic::front;
use crate::state::app;
use crate::window::Window;
use crate::workspace::Workspace;

pub(super) fn git_repo(path: &str) {
    match make_repository(Path::new(path)) {
        Ok(done) => say!("gitrepo: {done}"),
        Err(error) => crate::selftest::fail(format!("gitrepo {path}: {error}")),
    }
}

pub(super) fn open_step(path: &str) {
    if let Some(window) = front("open") {
        open(&window, path);
    }
}

pub(super) fn editor_text_step(name: &str) {
    if let Some(window) = front("editortext") {
        editor_text(&window, name);
    }
}

pub(super) fn editor_type(text: &str) {
    let editor = front("editortype")
        .and_then(|window| window.selected_workspace())
        .and_then(|workspace| editor_in_front(&workspace));
    match editor {
        Some(editor) => ide_ui_editor::type_text(&editor, text),
        None => crate::selftest::fail("editortype: no editor in front"),
    }
}

pub(super) fn editor_scroll_step(to: &str) {
    if let Some(window) = front("editorscroll") {
        editor_scroll(&window, to);
    }
}

pub(super) fn panel(which: &str) {
    let Some(window) = front("panel") else { return };
    match which {
        "files" => show_panel(&window, Panel::Files),
        "git" => show_panel(&window, Panel::Git),
        "back" => {
            window.probe().panel_back();
            say!("panel back: sidebar {}", window.probe().sidebar_state());
        }
        _ => crate::selftest::fail(format!("no panel {which}")),
    }
}

pub(super) fn files_step(name: &str) {
    if let Some(window) = front("files") {
        files(&window, name);
    }
}

pub(super) fn git_views(name: &str) {
    let (panels, built) = ide_ui_git::selftest::views_built();
    say!("gitviews {name}: {panels} panels, {built} with views");
}

pub(super) fn files_click_step(path: &str) {
    if let Some(window) = front("filesclick") {
        files_click(&window, path);
    }
}

pub(super) fn git_panel_step(name: &str) {
    if let Some(window) = front("gitpanel") {
        git_panel(&window, name);
    }
}

pub(super) fn git_stage(file: &str) {
    on_front(|workspace| ide_ui_git::selftest::stage(&workspace.handle(), Path::new(file)));
}

pub(super) fn git_commit(message: &str) {
    on_front(|workspace| ide_ui_git::selftest::commit(&workspace.handle(), message));
}

pub(super) fn git_push(_: &str) {
    on_front(|workspace| {
        ide_ui_git::selftest::click(&workspace.handle(), ide_ui_git::selftest::Control::Push);
    });
}

pub(super) fn git_refresh(_: &str) {
    on_front(|workspace| ide_ui_git::refresh(&workspace.handle()));
}

pub(super) fn branch_menu(name: &str) {
    on_front(|workspace| {
        let seen = ide_ui_git::toolbar_seen(&workspace.handle());
        say!("branchmenu {name}: {seen:?}");
    });
}

pub(super) fn worktree_step(branch: &str, done: super::registry::Done) {
    if let Some(window) = front("worktree") {
        worktree(&window, branch);
    }
    super::basic::after(WORKTREE_TIME, done);
}

fn on_front(act: impl FnOnce(&Workspace)) {
    if let Some(window) = front("the step") {
        on_workspace(&window, act);
    }
}

const WORKTREE_TIME: Duration = Duration::from_millis(2500);

fn on_workspace(window: &Window, act: impl FnOnce(&Workspace)) {
    match window.selected_workspace() {
        Some(workspace) => act(&workspace),
        None => crate::selftest::fail("no workspace"),
    }
}

pub(super) fn git(folder: &Path, arguments: &[&str]) -> Result<(), String> {
    let output = Command::new("git")
        .current_dir(folder)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(arguments)
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

fn make_repository(folder: &Path) -> Result<String, String> {
    if folder.exists() {
        let _ = std::fs::remove_dir_all(folder);
    }
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    git(folder, &["init", "--quiet", "--initial-branch=main"])?;
    git(folder, &["config", "user.name", "Selftest"])?;
    git(folder, &["config", "user.email", "selftest@example.invalid"])?;
    git(folder, &["config", "commit.gpgsign", "false"])?;
    std::fs::write(
        folder.join("README.md"),
        "# Selftest\n\nA repository of the self-test.\n",
    )
    .map_err(|error| error.to_string())?;
    git(folder, &["add", "README.md"])?;
    git(folder, &["commit", "--quiet", "-m", "First commit"])?;
    std::fs::write(folder.join("a.txt"), "a new file\n").map_err(|error| error.to_string())?;
    Ok(folder.display().to_string())
}

fn path_in(window: &Window, argument: &str) -> PathBuf {
    let path = PathBuf::from(argument);
    if path.is_absolute() {
        return path;
    }
    window
        .selected_workspace()
        .map_or(path.clone(), |workspace| workspace.base.join(&path))
}

pub(super) fn open(window: &Window, argument: &str) {
    let path = path_in(window, argument);
    crate::editor_tab::open(window, &path);
    say!("open {}", path.display());
}

fn editor_text(window: &Window, name: &str) {
    let Some(workspace) = window.selected_workspace() else {
        return crate::selftest::fail(format!("editortext {name}: no workspace"));
    };
    let Some(editor) = editor_in_front(&workspace) else {
        return crate::selftest::fail(format!("editortext {name}: no editor in front"));
    };
    let shown = (*editor).string().to_string();
    let held = editor.document().text().to_string();
    say!(
        "editortext {name}: {shown:?} (document {}, unsaved {}, read-only {:?})",
        if shown == held { "the same" } else { "differs" },
        editor.document().is_dirty(),
        editor.document().read_only()
    );
}

fn editor_scroll(window: &Window, to: &str) {
    let editor = window
        .selected_workspace()
        .and_then(|workspace| editor_in_front(&workspace));
    let Some(view) = editor else {
        return crate::selftest::fail(format!("editorscroll {to}: no editor in front"));
    };
    use objc2_app_kit::NSStandardKeyBindingResponding;
    let Some(scroll) = view.enclosingScrollView() else {
        return crate::selftest::fail(format!("editorscroll {to}: no scroll view"));
    };
    // SAFETY: The text view's own scroll actions on the main thread; they take no sender.
    unsafe {
        match to {
            "top" => view.scrollToBeginningOfDocument(None),
            "end" => view.scrollToEndOfDocument(None),
            _ => {}
        }
    }
    view.displayIfNeeded();
    let first = ide_ui_editor::byte_y_near(&view, 0).unwrap_or_default();
    let at = view.convertPoint_toView(objc2_foundation::NSPoint::new(0.0, first), Some(&scroll));
    let below = if scroll.isFlipped() {
        at.y
    } else {
        scroll.bounds().size.height - at.y
    };
    say!(
        "editorscroll {to}: first line {below:.1} below the top, content inset {:.1}, clip at {:.1}",
        scroll.contentInsets().top,
        scroll.contentView().bounds().origin.y
    );
}

pub(super) fn front_editor_scroll() -> Option<Retained<objc2_app_kit::NSScrollView>> {
    let workspace = app().front()?.selected_workspace()?;
    editor_in_front(&workspace)?.enclosingScrollView()
}

pub(super) fn editor_in_front(workspace: &Workspace) -> Option<Retained<ide_ui_editor::EditorTextView>> {
    let tab = workspace.selected_tab()?;
    tab.as_hosted().filter(|hosted| hosted.kind() == TabKind::File)?;
    ide_ui_editor::editor_of_tab(&workspace.handle(), TabId::new(tab.id))
}

pub(super) fn save(_: &str) {
    let Some(workspace) = app().front().and_then(|window| window.selected_workspace()) else {
        return crate::selftest::fail("save: no workspace");
    };
    let Some(editor) = editor_in_front(&workspace) else {
        return crate::selftest::fail("save: no editor in front");
    };
    let written = ide_ui_editor::save(&editor, false);
    let file = editor
        .document()
        .path()
        .and_then(|path| std::fs::read_to_string(path).ok());
    say!(
        "save: written {written}, unsaved {}, file {file:?}",
        editor.document().is_dirty()
    );
}

fn show_panel(window: &std::rc::Rc<Window>, panel: Panel) {
    on_workspace(window, |workspace| {
        window.set_panel_open(workspace.id, panel, true);
        say!("panel {panel:?}: sidebar {}", window.probe().sidebar_state());
    });
}

fn files(window: &Window, name: &str) {
    on_workspace(window, |workspace| {
        let handle = workspace.handle();
        say!(
            "files {name}: watching {}, rows {:?}",
            ide_ui_files::selftest::watching(&handle),
            ide_ui_files::selftest::row_names(&handle)
        );
    });
}

fn files_click(window: &Window, argument: &str) {
    let (argument, double) = argument
        .strip_suffix('!')
        .map_or((argument, false), |argument| (argument, true));
    let path = path_in(window, argument);
    on_workspace(window, |workspace| {
        let clicked = ide_ui_files::selftest::click(&workspace.handle(), &path, double);
        if !clicked {
            crate::selftest::fail(format!("no file row {argument}"));
        }
    });
}

fn git_panel(window: &Window, name: &str) {
    on_workspace(window, |workspace| {
        let Some(seen) = ide_ui_git::selftest::seen(&workspace.handle()) else {
            return crate::selftest::fail(format!("gitpanel {name}: no panel"));
        };
        say!(
            "gitpanel {name}: {} on {:?}, upstream {:?} {:?}, staged {:?}, changes {:?}, commits {}, top {:?}, \
             problem {:?}, busy {}, untrusted note {}",
            seen.phase,
            seen.branch,
            seen.upstream,
            seen.ahead_behind,
            seen.staged,
            seen.changes,
            seen.commits,
            seen.top,
            seen.problem,
            seen.busy,
            ide_ui_git::selftest::untrusted_note(&workspace.handle())
        );
    });
}

fn worktree(window: &Window, branch: &str) {
    let Some(workspace) = window.selected_workspace() else {
        return crate::selftest::fail("worktree: no workspace");
    };
    let chosen = ide_ui_git::toolbar_choose(&workspace.handle(), splat_i18n::t("Neuer Worktree …"));
    if !chosen {
        return crate::selftest::fail("the branch pull-down offers no new worktree");
    }
    let (branch, window_id) = (branch.to_string(), window.id());
    ide_core::main_after(Duration::from_millis(300), move || {
        let Some(window) = crate::state::try_app().and_then(|app| app.window(window_id)) else {
            return crate::selftest::fail("the window of worktree closed");
        };
        let Some(sheet) = window.front_ns_window().and_then(|ns| ns.attachedSheet()) else {
            return crate::selftest::fail(format!("worktree {branch}: no sheet"));
        };
        if !answer(&sheet, &branch) {
            crate::selftest::fail(format!("the sheet of worktree {branch} took no answer"));
        }
    });
}

fn answer(sheet: &NSWindow, text: &str) -> bool {
    let Some(content) = sheet.contentView() else {
        return false;
    };
    let mut fields = Vec::new();
    let mut buttons = Vec::new();
    collect(&content, &mut fields, &mut buttons);
    let Some(field) = fields.into_iter().find(|field| field.isEditable()) else {
        return false;
    };
    field.setStringValue(&ide_ui_common::util::ns(text));
    let Some(button) = buttons
        .into_iter()
        .find(|button| button.title().to_string() == splat_i18n::t("Anlegen"))
    else {
        return false;
    };
    // SAFETY: A click on the sheet's button, whose target is the alert, as a person's click would be.
    unsafe { button.performClick(None) };
    true
}

fn collect(view: &NSView, fields: &mut Vec<Retained<NSTextField>>, buttons: &mut Vec<Retained<NSButton>>) {
    for child in view.subviews().iter() {
        if let Ok(field) = child.clone().downcast::<NSTextField>() {
            fields.push(field);
        } else if let Ok(button) = child.clone().downcast::<NSButton>() {
            buttons.push(button);
        }
        collect(&child, fields, buttons);
    }
}
