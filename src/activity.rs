//! The state a session shows: what its shell runs, what asked for the user, and what a program reports of itself.

use std::time::{Duration, Instant};

use ide_terminal::event::{Progress, Record};
use ide_ui_workspaces::Status;

use crate::program_status::{self, Report};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Shell {
    /// At a prompt, with no outcome to show.
    #[default]
    Idle,
    Running {
        /// The whole line, where the shell tells it.
        line: Option<String>,
        since: Instant,
    },
    Succeeded,
    Failed,
    Ended,
}

/// What asked for the user out of sight and has not been looked at since.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Unseen {
    notice: Option<String>,
}

/// The command a session has just finished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Finished {
    pub(crate) line: Option<String>,
    pub(crate) took: Duration,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Activity {
    shell: Shell,
    unseen: Option<Unseen>,
    report: Option<Report>,
    /// Told with OSC 9;4, which knows no program.
    progress: Option<Progress>,
}

impl Activity {
    pub(crate) fn status(&self) -> Status {
        let shell = match self.shell {
            Shell::Ended => return Status::Ended,
            Shell::Idle => Status::Idle,
            Shell::Running { .. } => Status::Running,
            Shell::Succeeded => Status::Succeeded,
            Shell::Failed => Status::Failed,
        };
        let work = match &self.report {
            None => shell,
            // Whoever reports knows better than the shell whether the command it runs works or waits.
            Some(report) if matches!(self.shell, Shell::Idle | Shell::Running { .. }) => report.status,
            Some(report) => more_urgent(report.status, shell),
        };
        match self.unseen {
            Some(_) => more_urgent(work, Status::Attention),
            None => work,
        }
    }

    /// The command that runs, shortened and empty where the shell does not tell it, and since when.
    pub(crate) fn running(&self) -> Option<(String, Instant)> {
        let Shell::Running { line, since } = &self.shell else {
            return None;
        };
        Some((short(line.as_deref()), *since))
    }

    pub(crate) fn progress(&self) -> Option<Progress> {
        self.report
            .as_ref()
            .and_then(|report| report.progress)
            .or(self.progress)
    }

    pub(crate) fn notice(&self) -> Option<&str> {
        let reported = self.report.as_ref().and_then(|report| report.notice.as_deref());
        let unseen = self.unseen.as_ref().and_then(|unseen| unseen.notice.as_deref());
        if self.status() == Status::Waiting {
            reported.or(unseen)
        } else {
            unseen.or(reported)
        }
    }

    /// Whether a program reports its own status (OSC 7501).
    pub(crate) fn reports(&self) -> bool {
        self.report.is_some()
    }

    pub(crate) fn started(&mut self, line: Option<String>) {
        self.shell = Shell::Running {
            line,
            since: Instant::now(),
        };
        // What an earlier program reported says nothing of this command.
        self.report = None;
        self.progress = None;
    }

    /// Takes the end of a command; none where none ran.
    pub(crate) fn finished(&mut self, code: Option<i32>) -> Option<Finished> {
        let outcome = match code {
            Some(0) | None => Shell::Succeeded,
            Some(_) => Shell::Failed,
        };
        self.progress = None;
        if self.report.as_ref().is_some_and(Report::is_at_work) {
            self.report = None;
        }
        match std::mem::replace(&mut self.shell, outcome) {
            Shell::Running { line, since } => Some(Finished {
                line,
                took: since.elapsed(),
            }),
            _ => None,
        }
    }

    /// The shell is back at its prompt, whether or not it told how the command ended.
    pub(crate) fn prompted(&mut self) {
        if matches!(self.shell, Shell::Running { .. }) {
            self.shell = Shell::Idle;
        }
        self.progress = None;
    }

    pub(crate) fn ended(&mut self) {
        self.shell = Shell::Ended;
        self.report = None;
        self.progress = None;
    }

    /// Whether that changed anything.
    pub(crate) fn progressed(&mut self, progress: Option<Progress>) -> bool {
        std::mem::replace(&mut self.progress, progress) != progress
    }

    /// Something out of sight asked for the user; a bell comes without a notice and keeps the one before it.
    pub(crate) fn asked(&mut self, notice: Option<String>) {
        let unseen = self.unseen.get_or_insert_default();
        if notice.is_some() {
            unseen.notice = notice;
        }
    }

    pub(crate) fn seen(&mut self) {
        self.unseen = None;
        if let Some(report) = &mut self.report
            && !report.is_at_work()
        {
            report.notice = None;
        }
    }

    pub(crate) fn reported(&mut self, records: &[Record]) {
        self.report = program_status::pressing(records);
        if self.report.as_ref().is_some_and(Report::is_at_work)
            && matches!(self.shell, Shell::Succeeded | Shell::Failed)
        {
            self.shell = Shell::Idle;
        }
    }
}

pub(crate) fn short(line: Option<&str>) -> String {
    line.map(ide_ui_workspaces::model::short_command).unwrap_or_default()
}

fn more_urgent(one: Status, other: Status) -> Status {
    if other.urgency() > one.urgency() { other } else { one }
}

#[cfg(test)]
mod tests {
    use ide_terminal::event::{ProgramState, ProgressState};

    use super::*;

    fn record(state: ProgramState, msg: &str) -> Record {
        Record {
            id: String::new(),
            state,
            kind: None,
            progress: None,
            app: None,
            title: None,
            msg: Some(msg.into()),
        }
    }

    fn running(line: &str) -> Activity {
        let mut activity = Activity::default();
        activity.started(Some(line.into()));
        activity
    }

    #[test]
    fn a_program_that_waits_shows_so_while_its_command_runs() {
        let mut activity = running("deploy");
        activity.reported(&[record(ProgramState::Blocked, "Apply?")]);
        assert_eq!(activity.status(), Status::Waiting);
        assert_eq!(activity.running().map(|(line, _)| line).as_deref(), Some("deploy"));
        activity.seen();
        assert_eq!(
            (activity.status(), activity.notice()),
            (Status::Waiting, Some("Apply?")),
            "looking at it answers nothing"
        );
        activity.reported(&[]);
        assert_eq!((activity.status(), activity.notice()), (Status::Running, None));
    }

    #[test]
    fn the_end_of_the_program_and_a_prompt_leave_nothing_running() {
        let mut ended = running("vim");
        ended.reported(&[record(ProgramState::Working, "Busy")]);
        ended.ended();
        assert_eq!((ended.status(), ended.running()), (Status::Ended, None));
        assert!(!ended.reports());
        let mut prompted = running("vim");
        prompted.prompted();
        assert_eq!((prompted.status(), prompted.running()), (Status::Idle, None));
    }

    #[test]
    fn what_asked_is_seen_without_ending_the_command() {
        let mut activity = running("make");
        activity.asked(Some("Half done".into()));
        activity.asked(None);
        assert_eq!(
            (activity.status(), activity.notice()),
            (Status::Attention, Some("Half done"))
        );
        activity.seen();
        assert_eq!((activity.status(), activity.notice()), (Status::Running, None));
        activity.asked(None);
        assert!(activity.finished(Some(1)).is_some());
        assert_eq!(activity.status(), Status::Attention, "the bell was not seen yet");
        activity.seen();
        assert_eq!(activity.status(), Status::Failed);
    }

    #[test]
    fn a_report_does_not_outlive_its_program() {
        let mut activity = running("deploy");
        activity.reported(&[record(ProgramState::Done, "Deployed")]);
        assert_eq!(activity.status(), Status::Succeeded);
        activity.finished(Some(1));
        assert_eq!(activity.status(), Status::Failed, "the exit code tells more");
        assert_eq!(activity.notice(), Some("Deployed"));
        activity.seen();
        assert_eq!(activity.notice(), None);
        activity.started(Some("ls".into()));
        assert_eq!(activity.status(), Status::Running);
        activity.reported(&[record(ProgramState::Working, "Listing")]);
        activity.finished(Some(0));
        assert_eq!(
            (activity.status(), activity.reports()),
            (Status::Succeeded, false),
            "it works no more"
        );
        activity.reported(&[record(ProgramState::Working, "In the background")]);
        assert_eq!(activity.status(), Status::Running);
    }

    #[test]
    fn a_reports_progress_goes_before_the_terminals() {
        let own = Some(Progress {
            state: ProgressState::Normal,
            percent: Some(40),
        });
        let mut activity = running("make");
        assert!(activity.progressed(own));
        assert!(!activity.progressed(own));
        activity.reported(&[record(ProgramState::Working, "Compiling")]);
        assert_eq!(
            activity.progress().map(|progress| progress.state),
            Some(ProgressState::Indeterminate)
        );
        activity.reported(&[]);
        assert_eq!(activity.progress(), own);
        activity.finished(None);
        assert_eq!(activity.progress(), None);
        assert_eq!(activity.finished(None), None, "nothing ran");
    }
}
