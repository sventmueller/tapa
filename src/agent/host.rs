//! The app as the agent tabs' host beside the workspace (E3, E21).

use std::cell::OnceCell;
use std::path::Path;
use std::rc::Rc;

use ide_ui_agent::{AgentChoice, Hit};
use ide_ui_common::workspace_host::WorkspaceId;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::NSWindow;

use super::find;
use crate::state::app;
use crate::tab::Tab;

/// How many rows of a terminal an agent gets as `@terminal`.
const RECENT_ROWS: usize = 200;

pub(crate) struct AgentHost;

thread_local! {
    static STATE: OnceCell<Rc<ide_ui_agent::State>> = const { OnceCell::new() };
}

/// The agent tabs' state, which also keeps the accounts' usage reports.
pub(crate) fn state() -> Rc<ide_ui_agent::State> {
    STATE.with(|state| state.get_or_init(Rc::default).clone())
}

impl ide_ui_agent::StateHost for AgentHost {
    fn state(&self) -> Rc<ide_ui_agent::State> {
        state()
    }

    fn is_quitting(&self) -> bool {
        crate::quit::left()
    }

    fn defer(&self, key: ide_core::defer::Key, job: Box<dyn FnOnce()>) {
        crate::defer::hand_in(key, job);
    }
}

impl ide_ui_agent::ContextHost for AgentHost {
    fn recent_output(&self, workspace: WorkspaceId) -> Option<(String, String)> {
        let (_, workspace) = find(workspace)?;
        let terminals: Vec<Rc<Tab>> = workspace
            .tabs()
            .into_iter()
            .filter(|tab| tab.terminal().is_some())
            .collect();
        let tab = workspace
            .selected_tab()
            .filter(|tab| tab.terminal().is_some())
            .or_else(|| terminals.last().cloned())?;
        let view = tab.focused_view()?;
        let rows = view.with_session(ide_terminal::Session::rows_text)?.rows;
        let mut rows: Vec<String> = rows.into_iter().rev().skip_while(|row| row.trim().is_empty()).collect();
        rows.truncate(RECENT_ROWS);
        rows.reverse();
        Some((tab.title(), rows.join("\n")))
    }

    fn query_files(&self, workspace: WorkspaceId, query: &str, limit: usize, answer: Box<dyn FnOnce(Vec<Hit>) + Send>) {
        let Some((_, workspace)) = find(workspace) else {
            return answer(Vec::new());
        };
        let base = workspace.base.clone();
        let query = query.to_string();
        ide_core::thread::detach_or_run("files after @", move || {
            answer(super::files::matching(&base, &query, limit));
        });
    }

    fn tab_windows(&self, workspace: WorkspaceId) -> Vec<Retained<NSWindow>> {
        find(workspace).map_or_else(Vec::new, |(window, _)| window.workspace_ns_windows(workspace.get()))
    }
}

impl ide_ui_agent::TrustPolicyHost for AgentHost {
    fn trust(&self, workspace: WorkspaceId, _folder: &Path) {
        if let Some((window, workspace)) = find(workspace) {
            workspace.set_trusted(true);
            window.refresh_soon();
        }
    }
}

impl ide_ui_agent::ChoicesHost for AgentHost {
    fn agent_choice(&self, agent: &str) -> AgentChoice {
        super::stored::choice(agent, &app().config().agent)
    }

    fn remember_choice(&self, agent: &str, choice: AgentChoice) {
        super::stored::remember(agent, choice, &app().config().agent);
    }

    fn remember_claude_rules(&self, cwd: &Path) {
        super::stored::remember_rule_folder(cwd.to_path_buf());
    }

    fn agent_account(&self, harness: ide_session::accounts::Harness) -> Option<ide_session::accounts::Chosen> {
        super::accounts::chosen(harness)
    }

    fn account_usage_changed(&self) {
        crate::window::toolbar::refresh_accounts();
    }
}

impl ide_ui_agent::SessionEventsHost for AgentHost {
    fn turn_ended(&self, workspace: WorkspaceId, _cwd: &Path) {
        if let Some((window, workspace)) = find(workspace) {
            crate::remote::sync(workspace.remote_machine(), ide_ui_remote::Trigger::AgentTool);
            workspace.refresh_branch();
            window.refresh_soon();
        }
    }

    fn tool_ended(&self, _workspace: WorkspaceId, cwd: &Path) {
        ide_ui_remote::sync_in(cwd, ide_ui_remote::Trigger::AgentTool);
    }

    fn post_notice(&self, workspace: WorkspaceId, key: &str, title: &str, body: &str) {
        crate::notify::post_agent(workspace.get(), key, title, body);
    }

    fn thread_changed(&self, _tab: &ide_ui_agent::AgentTab) {
        ide_ui_companion::thread_changed();
    }
}

impl ide_ui_agent::ViewsHost for AgentHost {
    fn open_terminal(&self, workspace: WorkspaceId, cwd: &Path) {
        if let Some((window, workspace)) = find(workspace) {
            window.select_workspace(workspace.id);
            window.new_tab_in(Some(cwd.to_path_buf()));
        }
    }

    fn show_changes(&self, workspace: WorkspaceId) {
        if let Some((window, _)) = find(workspace) {
            window.set_panel_open(workspace.get(), ide_ui_workspaces::Panel::Git, true);
        }
    }

    fn show_agents_settings(&self, _mtm: MainThreadMarker) {
        crate::settings::show_agents();
    }
}

impl ide_ui_agent::DictationHost for AgentHost {
    #[cfg(feature = "dictation")]
    fn dictation(&self, mtm: MainThreadMarker) -> Option<ide_ui_agent::Dictation> {
        let mic = ide_ui_dictation::mic(mtm, 13.0);
        Some(ide_ui_agent::Dictation {
            view: Retained::into_super(mic.view.clone()),
            button: Retained::into_super(Retained::into_super(mic.button.clone())),
            line: ide_ui_dictation::line(mtm),
            kept: Box::new(mic),
        })
    }

    #[cfg(feature = "dictation")]
    fn dictate_into(
        &self,
        dictation: &ide_ui_agent::Dictation,
        text: &objc2_app_kit::NSTextView,
        field: Rc<dyn ide_ui_agent::DictatedField>,
    ) {
        if let Some(mic) = dictation.kept.downcast_ref::<ide_ui_dictation::Mic>() {
            ide_ui_dictation::register(Rc::new(Composer(field)), text, mic, &dictation.line);
        }
    }

    #[cfg(feature = "dictation")]
    fn is_dictating(&self, text: &objc2_app_kit::NSTextView) -> bool {
        ide_ui_dictation::is_dictating_in(&crate::dictation::on::state(), text)
    }

    #[cfg(feature = "dictation")]
    fn send_dictation(&self, text: &objc2_app_kit::NSTextView) -> bool {
        ide_ui_dictation::send_in(&crate::dictation::on::state(), text)
    }

    #[cfg(feature = "dictation")]
    fn cancel_dictation(&self, text: &objc2_app_kit::NSTextView) -> bool {
        ide_ui_dictation::cancel_in(text)
    }
}

/// An agent tab's composer as a field that dictation goes into, which shows a notice in its workspace once it closed.
#[cfg(feature = "dictation")]
struct Composer(Rc<dyn ide_ui_agent::DictatedField>);

#[cfg(feature = "dictation")]
impl ide_ui_dictation::DictationField for Composer {
    fn notice(&self, text: &str) -> bool {
        self.0.notice(text)
    }

    fn is_open(&self) -> bool {
        self.0.is_open()
    }

    fn changed(&self) {
        self.0.changed();
    }

    fn send(&self) {
        self.0.send();
    }
}
