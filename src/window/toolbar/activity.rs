//! What the activity view lists: the agent sessions, the terminals' commands and the supervised processes.

use std::path::Path;
use std::rc::Rc;
use std::time::SystemTime;

use ide_process::{Kind, Supervisor};
use ide_ui_activity::model::{Action, Line, Section, Tint, duration, process_line};
use ide_ui_common::workspace_host::WorkspaceId;
use objc2_app_kit::NSToolbarItem;
use splat_i18n::{t, tf};

use crate::switcher;
use crate::tab::Tab;

thread_local! {
    static STATE: Rc<ide_ui_activity::State> = Rc::new(ide_ui_activity::State::default());
}

struct ActivityHost;

impl ide_ui_activity::Host for ActivityHost {
    fn state(&self) -> Rc<ide_ui_activity::State> {
        STATE.with(Rc::clone)
    }

    fn sections(&self, _: Option<WorkspaceId>) -> Vec<Section> {
        let now = SystemTime::now();
        vec![
            ide_ui_agent::activity_section(&ide_ui_agent::all(), now),
            Section::new(t("Prozesse"), processes(now)),
        ]
    }
}

pub(crate) fn install() {
    ide_ui_activity::install(&ActivityHost);
}

pub(super) fn toggle(item: &NSToolbarItem) {
    STATE.with(|state| ide_ui_activity::toggle(state, item));
}

fn processes(now: SystemTime) -> Vec<Line> {
    let mut lines = Vec::new();
    let home = ide_core::home();
    for window in switcher::windows_front_first() {
        for workspace in window.workspaces() {
            for (index, tab) in workspace.tabs().iter().enumerate() {
                append_commands(&mut lines, tab, index + 1, &home);
            }
        }
    }
    lines.extend(
        Supervisor::global()
            .running()
            .iter()
            // Agent sessions and running terminal commands have their own entries. Git helpers are transient.
            .filter(|process| !matches!(process.kind, Kind::Agent | Kind::Terminal | Kind::Git))
            .map(|process| process_line(process, now, None)),
    );
    lines
}

fn append_commands(lines: &mut Vec<Line>, tab: &Tab, number: usize, home: &Path) {
    let Some(terminal) = tab.terminal() else { return };
    let panes = terminal.panes.sessions();
    for (index, pane) in panes.iter().copied().enumerate() {
        let Some(session) = terminal.session(pane) else {
            continue;
        };
        if session.activity.status() == ide_ui_workspaces::Status::Ended {
            continue;
        }
        let running = session.activity.running();
        let title = if let Some((line, _)) = running.as_ref().filter(|(line, _)| !line.is_empty()) {
            line.clone()
        } else {
            match crate::programs::running(switcher::foreground(pane)) {
                Some(program) => program,
                None => continue,
            }
        };
        let position = if panes.len() > 1 {
            format!("{number}.{}", index + 1)
        } else {
            number.to_string()
        };
        let position = tf("Tab {}", &[&position]);
        let mut detail = format!("{position} · {}", session.short_folder(home));
        if let Some((_, start)) = running {
            detail = format!("{} · {detail}", duration(start.elapsed().as_secs()));
        }
        let show = Action::new(format!("show-pane:{pane}"), move || switcher::bring_forward(pane));
        lines.push(Line::new("terminal", Tint::Secondary, title, detail).button(t("Zeigen"), show));
    }
}
