//! The self-test's steps for what the editor and the Git panel ask of the app since Dango's E345–E364: git conflicts
//! resolved in the editor, the local history, the encoding chosen for a file and git's password sheet.

use std::path::Path;

use ide_document::Charset;
use ide_ui_editor::EditorTextView;
use objc2::rc::Retained;
use objc2_app_kit::{NSButton, NSTextField, NSView};

use super::basic::front;
use super::files::{editor_in_front, git};
use crate::selftest::fail;
use crate::state::app;

const CONFLICTED: &str = "conflict.txt";
const LATIN1_FILE: &str = "latin1.txt";
/// "Grüße" in ISO 8859-1.
const LATIN1: &[u8] = b"Gr\xFC\xDFe\n";
/// Git joins conflicting places with fewer than four unchanged lines between them into one.
const BASE: &str = "alpha\none\nmiddle 1\nmiddle 2\nmiddle 3\nmiddle 4\nmiddle 5\ntwo\nomega\n";
const OURS: &str = "alpha\none ours\nmiddle 1\nmiddle 2\nmiddle 3\nmiddle 4\nmiddle 5\ntwo ours\nomega\n";
const THEIRS: &str = "alpha\none theirs\nmiddle 1\nmiddle 2\nmiddle 3\nmiddle 4\nmiddle 5\ntwo theirs\nomega\n";

pub(super) fn git_conflict(path: &str) {
    match conflicted_repository(Path::new(path)) {
        Ok(()) => say!("gitconflict: {path}/{CONFLICTED} has two conflicting places, {LATIN1_FILE} beside it"),
        Err(error) => fail(format!("gitconflict {path}: {error}")),
    }
}

/// A repository whose merge of `topic` stopped at two places of `CONFLICTED` both branches changed, with a file in
/// ISO 8859-1 beside it.
fn conflicted_repository(folder: &Path) -> Result<(), String> {
    if folder.exists() {
        let _ = std::fs::remove_dir_all(folder);
    }
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    git(folder, &["init", "--quiet", "--initial-branch=main"])?;
    git(folder, &["config", "user.name", "Selftest"])?;
    git(folder, &["config", "user.email", "selftest@example.invalid"])?;
    git(folder, &["config", "commit.gpgsign", "false"])?;
    let commit = |text: &str, message: &str| {
        std::fs::write(folder.join(CONFLICTED), text).map_err(|error| error.to_string())?;
        git(folder, &["add", CONFLICTED])?;
        git(folder, &["commit", "--quiet", "-m", message])
    };
    commit(BASE, "Base")?;
    git(folder, &["switch", "--quiet", "-c", "topic"])?;
    commit(THEIRS, "Theirs")?;
    git(folder, &["switch", "--quiet", "main"])?;
    commit(OURS, "Ours")?;
    if git(folder, &["merge", "--quiet", "topic"]).is_ok() {
        return Err("the merge did not stop at conflicts".into());
    }
    std::fs::write(folder.join(LATIN1_FILE), LATIN1).map_err(|error| error.to_string())
}

pub(super) fn conflict_diff(file: &str) {
    on_front(|workspace| ide_ui_git::probe::show_conflict_diff(&workspace.handle(), Path::new(file)));
}

pub(super) fn resolve_offered(file: &str) {
    on_front(|workspace| {
        let offered = ide_ui_git::probe::offers_resolve(&workspace.handle(), Path::new(file));
        say!("resolveoffered {file}: {offered}");
    });
}

pub(super) fn resolve(file: &str) {
    on_front(|workspace| {
        if !ide_ui_git::probe::offers_resolve(&workspace.handle(), Path::new(file)) {
            return fail(format!("resolve {file}: the diff tab offers no „Konflikte lösen“"));
        }
        ide_ui_git::probe::press_resolve(&workspace.handle(), Path::new(file));
    });
}

pub(super) fn conflict_bar(name: &str) {
    let Some(view) = editor("conflictbar") else { return };
    let bar = ide_ui_editor::probe::conflict_bar(&view);
    let places = ide_ui_editor::probe::git_conflict_places(&view);
    let open = places
        .as_ref()
        .map(|places| places.iter().filter(|(open, _)| *open).count());
    say!("conflictbar {name}: {bar:?}, open places {open:?}");
}

pub(super) fn conflict_press(title: &str) {
    let Some(view) = editor("conflictpress") else { return };
    if !ide_ui_editor::probe::press_conflict_button(&view, title) {
        fail(format!("conflictpress: the bar has no button {title}"));
    }
}

pub(super) fn history(name: &str) {
    let Some(view) = editor("history") else { return };
    let versions = ide_ui_editor::probe::history_versions(&view);
    let text = view.document().text().to_string();
    let plain = !text.is_empty() && holds(&ide_core::data_dir().join("history"), text.as_bytes());
    say!("history {name}: {versions} versions, plain text on disk {plain}");
}

/// Whether a file below `dir` holds `bytes`.
fn holds(dir: &Path, bytes: &[u8]) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().map(|entry| entry.path()).any(|path| {
        if path.is_dir() {
            holds(&path, bytes)
        } else {
            std::fs::read(&path).is_ok_and(|held| held.windows(bytes.len()).any(|part| part == bytes))
        }
    })
}

pub(super) fn encoding(name: &str) {
    let Some(view) = editor("encoding") else { return };
    if name != "show" {
        match Charset::named(name) {
            Some(charset) => ide_ui_editor::probe::open_with_encoding(&view, charset),
            None => return fail(format!("encoding: no encoding {name}")),
        }
    }
    let kept = view
        .document()
        .path()
        .and_then(crate::encodings::chosen)
        .map(Charset::label);
    say!(
        "encoding {name}: {:?}, kept {kept:?}, read-only {:?}, text {:?}",
        ide_ui_editor::probe::encoding_label(&view),
        view.document().read_only(),
        view.document().text().to_string()
    );
}

/// Points origin of the repository in front at a server on the loopback interface that wants a password for
/// everything, as a private repository over https does, and fetches from it.
pub(super) fn git_asks(_: &str) {
    let Some(base) = front("gitasks")
        .and_then(|window| window.selected_workspace())
        .map(|workspace| workspace.base.clone())
    else {
        return fail("gitasks: no workspace");
    };
    let port = match refusing_server() {
        Ok(port) => port,
        Err(error) => return fail(format!("gitasks: {error}")),
    };
    let url = format!("http://ada@127.0.0.1:{port}/private.git");
    let _ = git(&base, &["remote", "remove", "origin"]);
    if let Err(error) = git(&base, &["remote", "add", "origin", &url]) {
        return fail(format!("gitasks: {error}"));
    }
    on_front(|workspace| {
        ide_ui_git::probe::click(&workspace.handle(), ide_ui_git::probe::Control::Fetch);
    });
    say!("gitasks: fetching from {url}");
}

/// A server that answers every request with 401; it serves until the app quits.
fn refusing_server() -> Result<u16, String> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
    let port = listener.local_addr().map_err(|error| error.to_string())?.port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = std::io::BufReader::new(&stream);
            let mut line = String::new();
            while std::io::BufRead::read_line(&mut reader, &mut line).is_ok_and(|n| n > 2) {
                line.clear();
            }
            let reply = "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"selftest\"\r\n\
                         Content-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = std::io::Write::write_all(&mut &stream, reply.as_bytes());
        }
    });
    Ok(port)
}

pub(super) fn sheet_text(name: &str) {
    let sheet = front("sheettext")
        .and_then(|window| window.front_ns_window())
        .and_then(|window| window.attachedSheet());
    let Some(content) = sheet.and_then(|sheet| sheet.contentView()) else {
        return say!("sheettext {name}: no sheet");
    };
    let mut texts = Vec::new();
    collect(&content, &mut texts);
    say!("sheettext {name}: {}", texts.join(" | "));
}

fn collect(view: &NSView, into: &mut Vec<String>) {
    for subview in view.subviews().iter() {
        if let Some(field) = subview.downcast_ref::<NSTextField>() {
            into.push(field.stringValue().to_string());
        } else if let Some(button) = subview.downcast_ref::<NSButton>() {
            into.push(format!("[{}]", button.title()));
        }
        collect(&subview, into);
    }
}

fn editor(step: &str) -> Option<Retained<EditorTextView>> {
    let view = app()
        .front()
        .and_then(|window| window.selected_workspace())
        .and_then(|workspace| editor_in_front(&workspace));
    if view.is_none() {
        fail(format!("{step}: no editor in front"));
    }
    view
}

fn on_front(act: impl FnOnce(&crate::workspace::Workspace)) {
    match front("the step").and_then(|window| window.selected_workspace()) {
        Some(workspace) => act(&workspace),
        None => fail("no workspace in front"),
    }
}
