//! What a session shows of the status its programs report with OSC 7501 (F222): the most pressing record decides
//! the sidebar's dot and the tab's status, with its progress and message. The message is a program's text shown
//! outside the terminal, so it loses the characters that turn text direction or hide.

use ide_terminal::event::{ProgramState, Progress, ProgressState, Record};
use ide_ui_workspaces::Status;

use crate::tab::Session;

/// Takes `records`, all a session's programs report, into `session`.
pub(crate) fn apply(session: &mut Session, records: &[Record]) {
    let Some(record) = records.iter().rev().max_by_key(|record| pressing(record.state)) else {
        if std::mem::take(&mut session.reports) {
            session.status = Status::Idle;
            session.progress = None;
            session.notice = None;
        }
        return;
    };
    session.reports = true;
    session.status = match record.state {
        ProgramState::Idle => Status::Idle,
        ProgramState::Working => Status::Running,
        ProgramState::Done => Status::Succeeded,
        ProgramState::Blocked => Status::Waiting,
        ProgramState::Error => Status::Failed,
    };
    session.progress = matches!(record.state, ProgramState::Working | ProgramState::Blocked).then(|| Progress {
        state: if record.progress.is_some() {
            ProgressState::Normal
        } else {
            ProgressState::Indeterminate
        },
        percent: record.progress,
    });
    session.notice = record
        .msg
        .as_deref()
        .or(record.title.as_deref())
        .map(disarmed)
        .filter(|text| !text.is_empty());
}

/// How pressing a state is for the user: waiting on them first, a failure, work, a result, rest.
fn pressing(state: ProgramState) -> u8 {
    match state {
        ProgramState::Blocked => 4,
        ProgramState::Error => 3,
        ProgramState::Working => 2,
        ProgramState::Done => 1,
        ProgramState::Idle => 0,
    }
}

/// `text` without the characters that change the direction of text or hide (U+200B to U+200F, U+202A to U+202E,
/// U+2060 to U+2069, U+FEFF), as the protocol asks of text shown outside the terminal.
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
    fn the_most_pressing_record_decides_and_an_empty_set_returns_to_rest() {
        let mut session = Session::default();
        apply(
            &mut session,
            &[
                record("", ProgramState::Working, Some(40), Some("Compiling")),
                record("deploy", ProgramState::Blocked, None, Some("Approve \u{202e}apply?")),
            ],
        );
        assert_eq!(session.status, Status::Waiting);
        assert_eq!(session.notice.as_deref(), Some("Approve apply?"));
        assert_eq!(session.progress.map(|p| p.state), Some(ProgressState::Indeterminate));
        assert!(session.reports);
        apply(&mut session, &[record("", ProgramState::Working, Some(40), None)]);
        assert_eq!(
            (session.status, session.progress.and_then(|p| p.percent)),
            (Status::Running, Some(40))
        );
        apply(&mut session, &[]);
        assert_eq!(
            (session.status, session.progress, session.reports),
            (Status::Idle, None, false)
        );
    }
}
