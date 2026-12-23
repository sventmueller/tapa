//! The agent tabs in the app (E21), drawn by Dango's `ide-ui-agent` (E28), which the app serves through `ide_ui_common::workspace_host` and `ide_ui_agent::Host`.

pub(crate) mod accounts;
pub(crate) mod env;
mod files;
mod host;
mod menu;
mod stored;
mod workspace_host;

pub(crate) use host::state;
pub(crate) use menu::AgentMenu;
pub(crate) use stored::rule_folders;

use std::rc::Rc;

use ide_ui_agent::Agent;
use ide_ui_common::workspace_host::{TabId, Workspace as Handle, WorkspaceId};
use splat_i18n::{t, tf};

use crate::state::app;
use crate::window::Window;
use crate::workspace::Workspace;

static WORKSPACES: workspace_host::Workspaces = workspace_host::Workspaces;
static HOST: host::AgentHost = host::AgentHost;

/// Once, before the first window opens.
pub(crate) fn install() {
    ide_ui_common::workspace_host::install(&WORKSPACES);
    crate::window::toolbar::install_activity();
    ide_ui_agent::install(&HOST);
    env::start();
    ide_suggest::install_programs(&env::Programs);
    config_changed();
}

pub(crate) fn config_changed() {
    let config = app().config();
    ide_ui_agent::set_text_size(config.agent.font_size);
    ide_ui_agent::set_offer(config.agent.offer.clone());
    crate::window::follow_agent_buttons();
}

fn find(workspace: WorkspaceId) -> Option<(Rc<Window>, Rc<Workspace>)> {
    crate::window::with_workspace(workspace)
}

fn handle(workspace: WorkspaceId) -> Handle {
    Handle::new(workspace)
}

/// The agents a new tab in `base` can run, with whether each is installed.
pub(crate) fn offered(base: &std::path::Path) -> Vec<(Agent, bool)> {
    let installed = ide_ui_agent::agents(base);
    let mut offered: Vec<(Agent, bool)> = [Agent::Claude, Agent::Codex, Agent::OpenCode]
        .into_iter()
        .filter(Agent::offered)
        .map(|agent| {
            let found = installed.contains(&agent);
            (agent, found)
        })
        .collect();
    for agent in installed.into_iter().filter(Agent::offered) {
        if !offered.iter().any(|(known, _)| *known == agent) {
            offered.push((agent, true));
        }
    }
    offered
}

pub(crate) fn open(window: &Window, agent: Agent) {
    let Some(workspace) = window.selected_workspace() else {
        return;
    };
    if window.is_quick() {
        return objc2_app_kit::NSBeep();
    }
    ide_ui_agent::open_agent(&handle(workspace.id), agent, None);
}

fn agent_of(action: term_config::Action) -> Option<Agent> {
    match action {
        term_config::Action::NewClaudeTab => Some(Agent::Claude),
        term_config::Action::NewCodexTab => Some(Agent::Codex),
        term_config::Action::NewOpenCodeTab => Some(Agent::OpenCode),
        _ => None,
    }
}

pub(crate) fn installed(window: &Window, action: term_config::Action) -> bool {
    let (Some(agent), Some(workspace)) = (agent_of(action), window.selected_workspace()) else {
        return false;
    };
    ide_ui_agent::agents(&workspace.base).contains(&agent)
}

pub(crate) fn switched_off(action: term_config::Action) -> bool {
    agent_of(action).is_some_and(|agent| !agent.offered())
}

pub(crate) fn perform(window: &Window, action: term_config::Action) {
    if let Some(agent) = agent_of(action) {
        open(window, agent);
    }
}

pub(crate) fn shown(workspace: WorkspaceId) {
    ide_ui_agent::show_pending(&handle(workspace));
}

thread_local! {
    /// The sessions by tab key as quitting ended them, for the restore.
    static ENDED: std::cell::RefCell<Vec<(String, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub(crate) fn kept(key: &str) -> Option<String> {
    let open = ide_ui_agent::all()
        .into_iter()
        .find(|tab| tab.tab_key() == key)
        .and_then(|tab| tab.session_id());
    open.or_else(|| {
        ENDED.with(|ended| {
            ended
                .borrow()
                .iter()
                .find(|(own, _)| own == key)
                .map(|(_, session)| session.clone())
        })
    })
}

/// The id of the reopened tab, or `None` when the session is gone.
pub(crate) fn reopen(workspace: WorkspaceId, session: &str) -> Option<TabId> {
    let (window, base) = find(workspace).map(|(window, found)| (window, found.base.clone()))?;
    let (agent, resume) = crate::restore::sessions::take(&base, session)?;
    let tab = ide_ui_agent::restore_agent(&handle(workspace), agent, resume)?;
    Some(window.hosted_with_key(workspace, &tab.tab_key())?.id)
}

pub(crate) fn bring_forward(workspace: WorkspaceId, key: &str) {
    let Some((window, _)) = find(workspace) else {
        return;
    };
    if let Some(tab) = window.hosted_with_key(workspace, key) {
        window.select(tab.id);
        if let Some(ns_window) = window.front_ns_window() {
            ns_window.makeKeyAndOrderFront(None);
        }
        objc2_app_kit::NSApplication::sharedApplication(app().mtm).activate();
    }
}

/// Trust lets the workspace's agents load the project's configuration (E21).
fn ask_trust(workspace: WorkspaceId) {
    let Some((window, workspace)) = find(workspace) else {
        return;
    };
    if workspace.is_trusted() {
        return;
    }
    let detail = tf(
        "Agenten in „{}“ laden dann die Hooks, MCP-Server und Einstellungen des Projekts.",
        &[&workspace.name()],
    );
    if crate::quit::confirm(app().mtm, t("Arbeitsbereich vertrauen?"), &detail, t("Vertrauen")) {
        workspace.set_trusted(true);
        window.refresh_soon();
    }
}

pub(crate) fn quit() {
    let sessions: Vec<(String, String)> = ide_ui_agent::all()
        .into_iter()
        .filter_map(|tab| Some((tab.tab_key(), tab.session_id()?)))
        .collect();
    ENDED.with(|ended| ended.borrow_mut().extend(sessions));
    ide_ui_agent::quit();
    ide_ui_agent::wait_for_writes(WRITES_LIMIT);
    wait_for_outboxes();
}

/// Closing a tab hands the prompts that had not gone out to the upkeep lane, whose one thread works in order.
pub(crate) fn wait_for_outboxes() {
    let (written, all) = std::sync::mpsc::channel();
    let queued = ide_core::lane::UPKEEP.try_run(move || {
        let _ = written.send(());
    });
    if queued.is_err() || all.recv_timeout(WRITES_LIMIT).is_err() {
        ide_core::diag::report(
            "keeping the prompts that have not gone out",
            "not done when the app quit",
        );
    }
}

/// How long quitting waits for the threads' index to reach the disk.
const WRITES_LIMIT: std::time::Duration = std::time::Duration::from_secs(2);
