//! The self-test's steps for remote workspaces (E25).
//! `TAPA_REMOTE_SSH_OPTIONS` gives ssh a test's own configuration.

use crate::state::app;

pub(super) fn sheet(_: &str) {
    if let Some(window) = super::basic::front("remotesheet") {
        window.new_remote_workspace();
    }
}

pub(super) fn fill(values: &str) {
    let values: Vec<&str> = values.split('|').collect();
    let filled = app().remotes.fill_shown((values.len() > 1).then_some(&values[..]));
    say!("remotefill: sheet {filled}");
}

pub(super) fn askpass(text: &str) {
    let answered = app().remotes.answer_shown((!text.is_empty()).then_some(text));
    say!("askpass: {answered:?}");
}

pub(super) fn allow_running(_: &str) {
    match in_front() {
        Some((_, remote)) => {
            say!("remoterun: runs there before {:?}", remote.mirror().runs_there());
            remote.mirror().allow_running();
        }
        None => crate::selftest::fail("remoterun: no remote workspace in front"),
    }
}

pub(super) fn new_there(path: &str) {
    change_there("remotenew:", path);
}

pub(super) fn move_there(paths: &str) {
    change_there("remotemove:", paths);
}

pub(super) fn delete_there(path: &str) {
    change_there("remotedelete:", path);
}

pub(super) fn print(name: &str) {
    let Some(window) = super::basic::front("remote") else {
        return;
    };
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
        say!(
            "remote {name}: {} | {} | {:?} | stand-ins {:?} | agents {agents:?} | copy {} files",
            workspace.name(),
            row.place(),
            row.connection,
            remote.stand_ins(),
            remote.mirror().len()
        );
    }
    say!("remote {name}: heading {}", window.probe().heading());
}

pub(super) fn open(path: &str) {
    let workspace = app().front().and_then(|window| window.selected_workspace());
    let Some((workspace, remote)) = workspace.and_then(|workspace| {
        let remote = workspace.remote_machine()?;
        Some((workspace, remote))
    }) else {
        return crate::selftest::fail("remoteopen: no remote workspace in front");
    };
    let here = remote.here(std::path::Path::new(path));
    crate::remote::open_in_copy(
        &remote,
        ide_ui_common::workspace_host::WorkspaceId::new(workspace.id),
        std::path::Path::new(path),
    );
    say!("remoteopen {path}: {here:?}");
}

fn in_front() -> Option<(
    std::rc::Rc<crate::workspace::Workspace>,
    std::rc::Rc<ide_ui_remote::Remote>,
)> {
    let workspace = app().front()?.selected_workspace()?;
    let remote = workspace.remote_machine()?;
    Some((workspace, remote))
}

fn change_there(step: &str, path: &str) {
    let Some((workspace, remote)) = in_front() else {
        return crate::selftest::fail(format!("{step} no remote workspace in front"));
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
    say!("{step}{path}: asked {asked}");
}

pub(super) fn there(path: &str) {
    let Some((_, remote)) = in_front() else {
        return crate::selftest::fail(format!("remotethere {path}: no remote workspace in front"));
    };
    let file = remote.base.join(path);
    let here = std::fs::read(&file)
        .ok()
        .map(|bytes| ide_document::Checksum::of(&bytes).hex());
    let mirror = remote.mirror();
    let name = path.to_string();
    let queued = remote.store().lane().ask(
        move || mirror.checksum_there(&file),
        move |answer| say!("remotethere {name}: there {answer:?}, here {here:?}"),
    );
    if queued.is_err() {
        say!("remotethere {path}: the queue refused");
    }
}

pub(super) fn shell_there(script: &str) {
    let Some((_, remote)) = in_front() else {
        return crate::selftest::fail("remotesh: no remote workspace in front");
    };
    let server = remote.mirror().git_server();
    let Some(dir) = server.there(&remote.base) else {
        return say!("remotesh: the copy does not know its folder there");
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
            Some(Ok(ran)) => say!(
                "remotesh: code {} out {:?} err {:?}",
                ran.code,
                String::from_utf8_lossy(&ran.stdout).trim(),
                String::from_utf8_lossy(&ran.stderr).trim()
            ),
            Some(Err(error)) => say!("remotesh: failed: {error}"),
            None => say!("remotesh: the queue failed"),
        },
    );
    if queued.is_err() {
        say!("remotesh: the queue refused");
    }
}
