//! The management of the tab's agent the overlays ask, which `term_agents::manage` runs for every path.

use std::path::PathBuf;

use dispatch2::MainThreadBound;
use ide_ui_common::workspace_host::Trust;
use objc2::MainThreadMarker;
use term_agents::manage::model::Scope;
pub(crate) use term_agents::manage::{Done, Manage};
use term_base::explain::Explained;

use crate::tab::AgentTab;

/// The management of `tab`'s agent.
pub(crate) fn of(tab: &AgentTab) -> Box<dyn Manage> {
    let state = tab.state.borrow();
    let place = term_agents::manage::Place {
        agent: tab.agent.clone(),
        cwd: tab.cwd.clone(),
        thread: state.thread().clone(),
        trusted: tab.controller.is_trusted(),
        caps: state.acp_caps().cloned(),
        offer: state.claude_caps().cloned(),
        environment: ide_ui_common::workspace_host::environment,
    };
    term_agents::manage::open(state.source().handle().as_ref(), place)
}

/// Removes the allow rule `rule` Claude stored in `scope` of `project` through Claude's own writer, or straight from
/// the settings file where Claude Code is missing or too old for that writer; `done` runs on the main thread.
pub fn remove_claude_rule(
    mtm: MainThreadMarker,
    project: PathBuf,
    scope: Scope,
    rule: String,
    done: impl FnOnce(Result<(), Explained>) + 'static,
) {
    let bound = MainThreadBound::new(done, mtm);
    let back: Done<()> = Box::new(move |result| {
        crate::common::util::main_soon(move || {
            if let Some(mtm) = MainThreadMarker::new() {
                (bound.into_inner(mtm))(result);
            }
        });
    });
    term_agents::manage::remove_allow_rule(project, scope, rule, ide_ui_common::workspace_host::environment, back);
}
