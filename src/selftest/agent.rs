//! The agent steps of the self-test (E21), each with a stand-in, never a real CLI.

use std::path::PathBuf;
use std::rc::Rc;

use ide_ui_agent::{AcpAgent, Agent, AgentTab};
use ide_ui_common::workspace_host::Workspace as Handle;

use super::stand_in;
use crate::state::app;
use crate::tab::TabContent;

/// Before the first step, so that no CLI installed on the Mac ever starts.
pub(crate) fn prepare() {
    let project = project();
    let _ = std::fs::create_dir_all(&project);
    let _ = std::fs::write(project.join("hello.txt"), "hello\n");
    match stand_in::claude(&project) {
        Ok(program) => ide_session::stand_in::set_test_program(program),
        Err(error) => crate::selftest::fail(format!("the claude stand-in: {error}")),
    }
    let exe = std::env::current_exe().unwrap_or_default();
    ide_session::stand_in::set_test_codex(Some(ide_codex::Launch::new(
        exe.clone(),
        stand_in::env("codex"),
        &project,
    )));
    ide_session::stand_in::set_test_opencode(Some(ide_opencode::Launch::new(
        exe,
        stand_in::env("opencode"),
        &project,
    )));
    ide_session::stand_in::set_test_launch(None);
}

fn project() -> PathBuf {
    stand_in::dir().with_file_name("agent-project")
}

/// Fails `step` without one.
fn agent_tab(step: &str) -> Option<Rc<AgentTab>> {
    let tab = front_agent();
    if tab.is_none() {
        crate::selftest::fail(format!("no agent tab for {step}"));
    }
    tab
}

pub(super) fn say_to(text: &str) {
    if let Some(tab) = agent_tab("agentsay") {
        ide_ui_agent::probe::tab(&tab).type_and_send(text);
    }
}

pub(super) fn focus(_: &str) {
    match app().front().and_then(|window| window.selected_workspace()) {
        Some(workspace) => ide_ui_agent::toggle_focus(&Handle::new(workspace.id)),
        None => crate::selftest::fail("no workspace for agentfocus"),
    }
}

pub(super) fn dialog(name: &str) {
    if let Some(tab) = agent_tab("agentdialog") {
        say!(
            "agentdialog {name}: {:?}",
            ide_ui_agent::probe::tab(&tab).dialog_texts()
        );
    }
}

pub(super) fn dialog_search(text: &str) {
    if let Some(tab) = agent_tab("agentdialogsearch")
        && !ide_ui_agent::probe::tab(&tab).search_dialog(text)
    {
        crate::selftest::fail(format!("no overlay search field for {text}"));
    }
}

pub(super) fn dialog_press(title: &str) {
    if let Some(tab) = agent_tab("agentdialogpress")
        && !ide_ui_agent::probe::tab(&tab).press_dialog_button(title)
    {
        crate::selftest::fail(format!("no overlay button {title}"));
    }
}

pub(super) fn work_press(title: &str) {
    if !ide_ui_activity::press(title) {
        crate::selftest::fail(format!("no activity button {title}"));
    }
}

pub(super) fn args(name: &str) {
    say!("agentargs {name}: {:?}", stand_in::claude_args());
}

pub(super) fn link(text: &str) {
    let Some(tab) = agent_tab("agentlink") else { return };
    match ide_ui_agent::probe::timeline(&tab).click_link(text) {
        Some(address) => say!("agentlink {text}: {address:?}"),
        None => crate::selftest::fail(format!("no link {text} in the timeline")),
    }
}

pub(super) fn searches(name: &str) {
    say!("agentsearches {name}: {}", ide_ui_agent::probe::agent_searches());
}

pub(super) fn work(part: &str) {
    let Some(tab) = front_agent() else {
        return crate::selftest::fail(format!("agentwork {part}: no agent tab"));
    };
    match part {
        "subagents" => ide_ui_agent::probe::tab(&tab).press_work(ide_ui_agent::work::Part::Subagents),
        "background" => ide_ui_agent::probe::tab(&tab).press_work(ide_ui_agent::work::Part::Background),
        "all" => tab.show_work(ide_ui_agent::work::Part::All, None),
        other => return crate::selftest::fail(format!("agentwork {other}: no such part")),
    }
    say!("agentwork {part}: {:?}", ide_ui_activity::lines());
}

pub(super) fn work_lines(name: &str) {
    say!(
        "agentworklines {name}: {:?} (updated in place {} times)",
        ide_ui_activity::lines(),
        ide_ui_activity::updated_in_place()
    );
    if let Some(view) = ide_ui_activity::view() {
        let dir = std::env::var_os("TAPA_SELFTEST_DIR").map_or_else(|| PathBuf::from("target/selftest"), PathBuf::from);
        super::steps::view_picture(&view, &dir.join(format!("{name}.png")));
    }
}

pub(super) fn open(kind: &str) {
    let Some(window) = app().front() else {
        return crate::selftest::fail(format!("no window for agent:{kind}"));
    };
    window.open_workspace(project());
    let Some(workspace) = window.selected_workspace() else {
        return crate::selftest::fail(format!("agent:{kind} opened no workspace"));
    };
    let handle = Handle::new(workspace.id);
    if kind == "claude"
        && let Some(fixture) = std::env::var("TAPA_SELFTEST_AGENT")
            .ok()
            .and_then(|value| value.strip_prefix("replay:").map(PathBuf::from))
    {
        let tab = ide_ui_agent::probe::open_replay_in(&handle, workspace.base.clone(), "Claude");
        match std::fs::read_to_string(&fixture) {
            Ok(lines) => ide_ui_agent::probe::tab(&tab).feed(&lines),
            Err(error) => crate::selftest::fail(format!("{}: {error}", fixture.display())),
        }
        return;
    }
    let agent = match kind {
        "claude" => Agent::Claude,
        "codex" => Agent::Codex,
        "opencode" => Agent::OpenCode,
        other => {
            let Some(id) = other.strip_prefix("acp:") else {
                return crate::selftest::fail(format!("no agent {other}"));
            };
            let Some(preset) = AcpAgent::presets().into_iter().find(|preset| preset.id() == id) else {
                let Some(entry) = AcpAgent::find(id) else {
                    return crate::selftest::fail(format!("no ACP preset or registry entry {id}"));
                };
                ide_session::stand_in::set_test_launch(None);
                if ide_ui_agent::open_agent(&handle, Agent::Acp(entry), None).is_none() {
                    crate::selftest::fail(format!("agent:{kind} opened no tab"));
                }
                return;
            };
            let exe = std::env::current_exe().unwrap_or_default();
            ide_session::stand_in::set_test_launch(Some(ide_acp::Launch::new(
                id,
                id,
                exe,
                Vec::new(),
                stand_in::env("acp:basic"),
                &workspace.base,
            )));
            Agent::Acp(preset)
        }
    };
    if ide_ui_agent::open_agent(&handle, agent, None).is_none() {
        crate::selftest::fail(format!("agent:{kind} opened no tab"));
    }
}

pub(super) fn front_agent() -> Option<Rc<AgentTab>> {
    let workspace = app().front()?.selected_workspace()?;
    ide_ui_agent::of_workspace(&Handle::new(workspace.id))
        .into_iter()
        .last()
}

pub(super) fn answer(how: &str) {
    let Some(tab) = front_agent() else {
        return crate::selftest::fail("no agent tab to answer");
    };
    let what = match how {
        "allow" => ide_ui_agent::probe::ALLOW_ONCE,
        "always" => ide_ui_agent::probe::ALLOW_ALWAYS,
        "deny" => ide_ui_agent::probe::DENY,
        other => return crate::selftest::fail(format!("agentanswer:{other} is not allow, deny or always")),
    };
    let asked =
        ide_ui_agent::probe::tab(&tab).entry_ids(|kind| matches!(kind, ide_thread::EntryKind::PermissionRequest(_)));
    match asked.last() {
        Some(id) => ide_ui_agent::probe::tab(&tab).permission(*id, what),
        None => crate::selftest::fail(format!("agentanswer {how}: no approval waits")),
    }
}

pub(super) fn text(name: &str) {
    let Some(tab) = front_agent() else {
        return crate::selftest::fail(format!("no agent tab for agenttext:{name}"));
    };
    let seen = ide_ui_agent::probe::tab(&tab).inspect();
    say!("agenttext {name} title {:?}: {:?}", seen.title, seen.visible);
    say!(
        "agenttext {name} cards: {:?}",
        ide_ui_agent::probe::timeline(&tab).visible_summaries()
    );
}

pub(super) fn rows(name: &str) {
    let Some(workspace) = app().front().and_then(|window| window.selected_workspace()) else {
        return crate::selftest::fail("no workspace for agentrowcount");
    };
    let mut rows: Vec<_> = ide_ui_agent::of_workspace(&Handle::new(workspace.id))
        .iter()
        .map(|tab| {
            (
                ide_ui_agent::probe::timeline(tab).count(),
                ide_ui_agent::probe::timeline(tab).rows_in_table(),
            )
        })
        .collect();
    rows.sort_unstable();
    say!("agentrowcount {name}: {rows:?}");
}

pub(super) fn status(name: &str) {
    let Some(window) = app().front() else {
        return crate::selftest::fail("no window for agentstatus");
    };
    let Some(workspace) = window.selected_workspace() else {
        return crate::selftest::fail("no workspace for agentstatus");
    };
    let Some(tab) = front_agent() else {
        return crate::selftest::fail(format!("agentstatus {name}: no agent tab"));
    };
    let shown = window
        .hosted_with_key(workspace.id, &tab.tab_key())
        .map(|hosted| hosted.entry().status);
    say!(
        "agentstatus {name}: agent {:?}, tab {shown:?}, sidebar {:?}, live {}, parked {}, trusted {}, note {}, app active {}",
        tab.agent_status(),
        workspace.entry().mark(),
        ide_ui_agent::probe::tab(&tab).is_live(),
        ide_ui_agent::probe::tab(&tab).is_parked_for_selftest(),
        workspace.is_trusted(),
        ide_ui_agent::probe::tab(&tab).trust_note_shown(),
        objc2_app_kit::NSApplication::sharedApplication(app().mtm).isActive()
    );
}

pub(super) fn sleep(name: &str) {
    let Some(window) = app().front() else {
        return crate::selftest::fail("no window for agentsleep");
    };
    let Some(tab) = front_agent() else {
        return crate::selftest::fail(format!("agentsleep {name}: no agent tab"));
    };
    if window
        .selected_workspace()
        .and_then(|workspace| window.hosted_with_key(workspace.id, &tab.tab_key()))
        .is_some_and(|hosted| window.selected_tab_id() == Some(hosted.id))
    {
        window.select_relative(-1);
    }
    ide_ui_agent::probe::tab(&tab).check_parking_for_selftest();
    say!("agentsleep {name}: asked to park");
}

pub(super) fn processes(name: &str) {
    let running: Vec<String> = ide_process::Supervisor::global()
        .running()
        .into_iter()
        .map(|process| format!("{:?} {}", process.kind, process.label))
        .collect();
    say!("processes {name}: {running:?}");
}
