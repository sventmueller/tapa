//! The self-test's steps for remote workspaces (E25): `remotesheet:` opens the sheet of a new one, `remotefill:` fills
//! it with `host|port|user|password|folder` and connects, or cancels when empty; `askpass:<text>` answers the question
//! of ssh a sheet asks now, `askpass:` cancels it; `remote:<name>` prints each remote workspace with its connection,
//! the stand-ins of its agents, the agents it can start and how many files its read-only copy holds (E207), then the
//! window's heading, `remote:select` selecting it too and `remote:reconnect` connecting it again; `remoteopen:<path>`
//! opens a path from there in the remote workspace in front as an agent's link does, the file of the copy that stands
//! for it (E214). Through the file list of the remote workspace in front, `remotenew:<path>` makes a file of the copy
//! on the server, a folder with a trailing `/`, `remotemove:<from>|<to>` renames one there and `remotedelete:<path>`
//! deletes one there as after the user confirmed (E211); `remotethere:<path>` prints the checksum of what the file
//! holds there, asked of the server and printed once it answered, beside that of the copy's file. `remoterun:` lets the
//! remote workspace in front run programs on its server as the yes to its question does (E209), and `remotesh:<script>`
//! runs `script` in `/bin/sh` in the folder there once it may and prints its exit code and output, such as to look at
//! a bare repository after a push or to set the repository back (E212). Paths are relative to the folder.
//! `TAPA_REMOTE_SSH_OPTIONS` gives ssh a test's own configuration.

use crate::state::app;

/// Runs `step` if it is one of these; whether it was.
pub(super) fn run(step: &str) -> bool {
    if step == "remotesheet:" {
        if let Some(window) = app().front() {
            window.new_remote_workspace();
        }
    } else if let Some(values) = step.strip_prefix("remotefill:") {
        let values: Vec<&str> = values.split('|').collect();
        let filled = app().remotes.fill_shown((values.len() > 1).then_some(&values[..]));
        println!("remotefill: sheet {filled}");
    } else if let Some(text) = step.strip_prefix("askpass:") {
        let answered = app().remotes.answer_shown((!text.is_empty()).then_some(text));
        println!("askpass: {answered:?}");
    } else if let Some(name) = step.strip_prefix("remote:") {
        print(name);
    } else if let Some(path) = step.strip_prefix("remoteopen:") {
        open(path);
    } else if let Some(path) = step.strip_prefix("remotethere:") {
        there(path);
    } else if step == "remoterun:" {
        match in_front() {
            Some((_, remote)) => {
                println!("remoterun: runs there before {:?}", remote.mirror().runs_there());
                remote.mirror().allow_running();
            }
            None => println!("remoterun: no remote workspace in front"),
        }
    } else if let Some(script) = step.strip_prefix("remotesh:") {
        shell_there(script);
    } else if let Some(change) = ["remotenew:", "remotemove:", "remotedelete:"]
        .iter()
        .find_map(|prefix| step.strip_prefix(prefix).map(|rest| (*prefix, rest)))
    {
        change_there(change.0, change.1);
    } else {
        return false;
    }
    true
}

fn print(name: &str) {
    let Some(window) = app().front() else { return };
    for workspace in window.workspaces() {
        let Some(remote) = workspace.remote_machine() else {
            continue;
        };
        if name == "select" {
            window.select_workspace(workspace.id);
        }
        if name == "reconnect" {
            remote.connect();
        }
        let row = crate::remote::sidebar(&remote);
        let agents: Vec<String> = ide_ui_agent::agents(&workspace.base)
            .iter()
            .map(|agent| agent.name().to_string())
            .collect();
        println!(
            "remote {name}: {} | {} | {:?} | stand-ins {:?} | agents {agents:?} | copy {} files",
            workspace.name(),
            row.place(),
            row.connection,
            remote.stand_ins(),
            remote.mirror().len()
        );
    }
    println!("remote {name}: heading {}", window.probe().heading());
}

/// Opens `path` from there in the remote workspace in front, as an agent's link does.
fn open(path: &str) {
    let workspace = app().front().and_then(|window| window.selected_workspace());
    let Some((workspace, remote)) = workspace.and_then(|workspace| {
        let remote = workspace.remote_machine()?;
        Some((workspace, remote))
    }) else {
        return println!("remoteopen: no remote workspace in front");
    };
    let here = remote.here(std::path::Path::new(path));
    crate::remote::open_in_copy(
        &remote,
        ide_ui_common::workspace_host::WorkspaceId::new(workspace.id),
        std::path::Path::new(path),
    );
    println!("remoteopen {path}: {here:?}");
}

/// The remote workspace in front with its machine.
fn in_front() -> Option<(
    std::rc::Rc<crate::workspace::Workspace>,
    std::rc::Rc<ide_ui_remote::Remote>,
)> {
    let workspace = app().front()?.selected_workspace()?;
    let remote = workspace.remote_machine()?;
    Some((workspace, remote))
}

/// Makes, renames or deletes `path` there through the file list of the remote workspace in front, as `step` says.
fn change_there(step: &str, path: &str) {
    let Some((workspace, remote)) = in_front() else {
        return println!("{step} no remote workspace in front");
    };
    let handle = workspace.handle();
    let asked = match step {
        "remotenew:" => {
            let folder = path.ends_with('/');
            let made = remote.base.join(path.trim_end_matches('/'));
            ide_ui_files::selftest::create(&handle, &made, folder)
        }
        "remotemove:" => {
            let (from, to) = path.split_once('|').unwrap_or((path, path));
            ide_ui_files::selftest::rename(&handle, &remote.base.join(from), &remote.base.join(to))
        }
        _ => ide_ui_files::selftest::delete(&handle, &remote.base.join(path)),
    };
    println!("{step}{path}: asked {asked}");
}

/// Prints the checksum of what `path` holds on the server of the remote workspace in front, once it answered, and
/// that of its file in the copy.
fn there(path: &str) {
    let Some((_, remote)) = in_front() else {
        return println!("remotethere {path}: no remote workspace in front");
    };
    let file = remote.base.join(path);
    let here = std::fs::read(&file)
        .ok()
        .map(|bytes| ide_document::Checksum::of(&bytes).hex());
    let mirror = remote.mirror();
    let name = path.to_string();
    let queued = remote.store().lane().ask(
        move || mirror.checksum_there(&file),
        move |answer| println!("remotethere {name}: there {answer:?}, here {here:?}"),
    );
    if queued.is_err() {
        println!("remotethere {path}: the queue refused");
    }
}

/// Runs `script` in `/bin/sh` in the folder there of the remote workspace in front and prints how it ended, once it
/// did.
fn shell_there(script: &str) {
    let Some((_, remote)) = in_front() else {
        return println!("remotesh: no remote workspace in front");
    };
    let server = remote.mirror().git_server();
    let Some(dir) = server.there(&remote.base) else {
        return println!("remotesh: the copy does not know its folder there");
    };
    let args = [std::ffi::OsString::from("-c"), std::ffi::OsString::from(script)];
    let queued = remote.store().lane().ask(
        move || {
            server.run(&ide_git::Job {
                dir: &dir,
                program: "/bin/sh",
                args: &args,
                env: &[],
                input: None,
                limit: Some(std::time::Duration::from_secs(60)),
                cancel: None,
                long: true,
                trace: false,
                forward_agent: false,
            })
        },
        |ran| match ran {
            Some(Ok(ran)) => println!(
                "remotesh: code {} out {:?} err {:?}",
                ran.code,
                String::from_utf8_lossy(&ran.stdout).trim(),
                String::from_utf8_lossy(&ran.stderr).trim()
            ),
            Some(Err(error)) => println!("remotesh: failed: {error}"),
            None => println!("remotesh: the queue failed"),
        },
    );
    if queued.is_err() {
        println!("remotesh: the queue refused");
    }
}
