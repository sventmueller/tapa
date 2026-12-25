//! What a session shows of the status its programs report with OSC 7501 (F222).

use ide_terminal::event::{ProgramState, Progress, ProgressState, Record};
use ide_ui_workspaces::Status;

/// The most pressing of the statuses a session's programs report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Report {
    pub(crate) status: Status,
    pub(crate) progress: Option<Progress>,
    pub(crate) notice: Option<String>,
}

impl Report {
    /// Whether the program works or waits, which it can only while it runs.
    pub(crate) fn is_at_work(&self) -> bool {
        matches!(self.status, Status::Running | Status::Waiting)
    }
}

pub(crate) fn pressing(records: &[Record]) -> Option<Report> {
    let record = records.iter().rev().max_by_key(|record| rank(record.state))?;
    let status = match record.state {
        ProgramState::Idle => Status::Idle,
        ProgramState::Working => Status::Running,
        ProgramState::Done => Status::Succeeded,
        ProgramState::Blocked => Status::Waiting,
        ProgramState::Error => Status::Failed,
    };
    let progress = matches!(record.state, ProgramState::Working | ProgramState::Blocked).then(|| Progress {
        state: if record.progress.is_some() {
            ProgressState::Normal
        } else {
            ProgressState::Indeterminate
        },
        percent: record.progress,
    });
    let notice = record
        .msg
        .as_deref()
        .or(record.title.as_deref())
        .map(disarmed)
        .filter(|text| !text.is_empty());
    Some(Report {
        status,
        progress,
        notice,
    })
}

fn rank(state: ProgramState) -> u8 {
    match state {
        ProgramState::Blocked => 4,
        ProgramState::Error => 3,
        ProgramState::Working => 2,
        ProgramState::Done => 1,
        ProgramState::Idle => 0,
    }
}

/// The protocol asks this of text shown outside the terminal.
fn disarmed(text: &str) -> String {
    text.chars()
        .filter(
            |c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, state: ProgramState, progress: Option<u8>, msg: Option<&str>) -> Record {
        Record {
            id: id.into(),
            state,
            kind: None,
            progress,
            app: None,
            title: None,
            msg: msg.map(str::to_string),
        }
    }

    #[test]
    fn the_most_pressing_record_decides_and_an_empty_set_reports_nothing() {
        let report = pressing(&[
            record("", ProgramState::Working, Some(40), Some("Compiling")),
            record("deploy", ProgramState::Blocked, None, Some("Approve \u{202e}apply?")),
        ])
        .expect("a report");
        assert_eq!(report.status, Status::Waiting);
        assert_eq!(report.notice.as_deref(), Some("Approve apply?"));
        assert_eq!(report.progress.map(|p| p.state), Some(ProgressState::Indeterminate));
        assert!(report.is_at_work());
        let report = pressing(&[record("", ProgramState::Working, Some(40), None)]).expect("a report");
        assert_eq!(
            (report.status, report.progress.and_then(|p| p.percent)),
            (Status::Running, Some(40))
        );
        assert_eq!(pressing(&[]), None);
    }
}
