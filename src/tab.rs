//! A tab of a workspace (E20) and what the tab bar and the sidebar show of its sessions (E12).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ide_terminal::Foreground;
use ide_terminal::event::{Notification, Progress};
use ide_ui_common::workspace_host::TabId;
use ide_ui_terminal::{Change, TerminalView};
use ide_ui_workspaces::{Entry, Status};
use objc2::Message;
use objc2::rc::Retained;
use objc2_app_kit::NSView;
use term_ui_panes::Panes;

use crate::hosted::Hosted;

#[derive(Debug, Clone, Default)]
pub(crate) struct Session {
    pub(crate) title: Option<String>,
    pub(crate) folder: PathBuf,
    /// The folder the shell reported last from the other end of ssh, until it reports one on this Mac again.
    pub(crate) elsewhere: Option<PathBuf>,
    pub(crate) branch: Option<String>,
    pub(crate) running: Option<(String, Instant)>,
    pub(crate) last: Option<(String, Duration)>,
    pub(crate) status: Status,
    /// For the history (E8).
    pub(crate) running_line: Option<String>,
    pub(crate) previous_line: Option<String>,
    pub(crate) previous_exit: Option<i32>,
    pub(crate) progress: Option<Progress>,
    pub(crate) notice: Option<String>,
    /// A program reports its status (OSC 7501), from which `status`, `progress` and `notice` come.
    pub(crate) reports: bool,
    /// Asked again only once a command starts or ends, a prompt or a title comes, or the program ends.
    pub(crate) foreground: Option<Foreground>,
}

impl Session {
    /// Where its shell is when it belongs to a remote workspace (E25).
    pub(crate) fn place(&self) -> Option<String> {
        crate::remote::place_of(&self.folder, self.elsewhere.as_deref())
    }

    pub(crate) fn short_folder(&self, home: &std::path::Path) -> String {
        self.place()
            .unwrap_or_else(|| ide_ui_workspaces::model::short_folder(&self.folder, home))
    }
}

/// A workspace's tab, a terminal with its panes or an agent's session in its own view (E21).
pub(crate) trait TabContent {
    fn entry(&self) -> Entry;
    fn view(&self) -> Retained<NSView>;
    /// The programs closing it would end.
    fn busy(&self) -> Vec<String>;
    /// It came to the front, so what needed attention has had it.
    fn seen(&self);
    fn close(&self);
}

pub(crate) struct Tab {
    pub(crate) id: TabId,
    body: Body,
}

enum Body {
    Terminal(Terminal),
    Hosted(Hosted),
}

pub(crate) struct Terminal {
    pub(crate) panes: Panes,
    /// Never borrowed across a call out of this file, as a session's report may come in during one.
    sessions: RefCell<HashMap<u64, Session>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Effect {
    Notify {
        notification: Notification,
        heading: String,
    },
    /// For the history's suggestions (E8).
    Record(ide_suggest::Entry),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Taken {
    pub(crate) shows: bool,
    pub(crate) effect: Option<Effect>,
}

impl Tab {
    pub(crate) fn new(id: TabId, view: &TerminalView, root: Retained<objc2_app_kit::NSView>, folder: PathBuf) -> Tab {
        let panes = Panes::new(objc2::MainThreadOnly::mtm(view), view.id(), root);
        let tab = Tab::with_panes(id, panes);
        tab.add_session(view.id(), folder);
        tab
    }

    /// The caller adds the sessions.
    pub(crate) fn with_panes(id: TabId, panes: Panes) -> Tab {
        Tab {
            id,
            body: Body::Terminal(Terminal {
                panes,
                sessions: RefCell::new(HashMap::new()),
            }),
        }
    }

    pub(crate) fn hosted(id: TabId, hosted: Hosted) -> Tab {
        Tab {
            id,
            body: Body::Hosted(hosted),
        }
    }

    pub(crate) fn terminal(&self) -> Option<&Terminal> {
        match &self.body {
            Body::Terminal(terminal) => Some(terminal),
            Body::Hosted(_) => None,
        }
    }

    pub(crate) fn as_hosted(&self) -> Option<&Hosted> {
        match &self.body {
            Body::Hosted(hosted) => Some(hosted),
            Body::Terminal(_) => None,
        }
    }

    pub(crate) fn add_session(&self, view: u64, folder: PathBuf) {
        if let Some(terminal) = self.terminal() {
            terminal.add_session(view, folder);
        }
    }

    pub(crate) fn focused(&self) -> Option<u64> {
        self.terminal()?.panes.focused()
    }

    pub(crate) fn focused_view(&self) -> Option<Retained<TerminalView>> {
        self.focused().and_then(ide_ui_terminal::find)
    }

    pub(crate) fn holds(&self, view: u64) -> bool {
        self.terminal().is_some_and(|terminal| terminal.panes.holds(view))
    }

    pub(crate) fn changed(&self, view: u64, change: &Change, in_front: bool) -> Taken {
        self.terminal()
            .map(|terminal| terminal.changed(view, change, in_front))
            .unwrap_or_default()
    }

    pub(crate) fn title(&self) -> String {
        let entry = self.entry();
        entry.heading(&ide_core::home())
    }

    pub(crate) fn subtitle(&self, entry: &Entry, home: &std::path::Path) -> String {
        match &self.body {
            Body::Terminal(terminal) => terminal.subtitle(),
            Body::Hosted(_) => entry.detail(home),
        }
    }

    pub(crate) fn context(&self, view: u64) -> Option<ide_suggest::Context> {
        self.terminal()?.context(view)
    }
}

impl Terminal {
    fn add_session(&self, view: u64, folder: PathBuf) {
        self.sessions.borrow_mut().insert(
            view,
            Session {
                folder: folder.clone(),
                ..Session::default()
            },
        );
        crate::branches::follow_session(view, folder);
    }

    fn focused(&self) -> Option<u64> {
        self.panes.focused()
    }

    fn changed(&self, view: u64, change: &Change, in_front: bool) -> Taken {
        let mut sessions = self.sessions.borrow_mut();
        let Some(session) = sessions.get_mut(&view) else {
            return Taken::default();
        };
        let taken = session.take(change, in_front, &ide_core::home());
        if matches!(change, Change::Directory(_) | Change::Prompt) {
            crate::branches::follow_session(view, session.folder.clone());
        }
        taken
    }

    /// Takes the branch read for `folder` unless the shell has left it since; whether that changed what shows.
    pub(crate) fn set_branch(&self, view: u64, folder: &std::path::Path, branch: Option<String>) -> bool {
        self.sessions
            .borrow_mut()
            .get_mut(&view)
            .is_some_and(|session| session.take_branch(folder, branch))
    }

    pub(crate) fn session(&self, view: u64) -> Option<Session> {
        self.sessions.borrow().get(&view).cloned()
    }

    pub(crate) fn pane_sessions(&self) -> Vec<(u64, Session)> {
        let panes = self.panes.sessions();
        let sessions = self.sessions.borrow();
        panes
            .into_iter()
            .filter_map(|view| Some((view, sessions.get(&view)?.clone())))
            .collect()
    }

    pub(crate) fn set_title(&self, view: u64, title: Option<String>) {
        if let Some(session) = self.sessions.borrow_mut().get_mut(&view) {
            session.title = title;
        }
    }

    pub(crate) fn forget_session(&self, view: u64) {
        self.sessions.borrow_mut().remove(&view);
    }
}

impl Session {
    fn take_branch(&mut self, folder: &std::path::Path, branch: Option<String>) -> bool {
        if self.folder != folder || self.branch == branch {
            return false;
        }
        self.branch = branch;
        true
    }

    fn take(&mut self, change: &Change, in_front: bool, home: &std::path::Path) -> Taken {
        let shows = |shows| Taken { shows, effect: None };
        if matches!(
            change,
            Change::Title(_)
                | Change::Prompt
                | Change::CommandStarted(_)
                | Change::CommandFinished(_)
                | Change::Exited(_)
        ) {
            self.foreground = None;
        }
        match change {
            Change::Title(title) => {
                if self.title == *title {
                    return shows(false);
                }
                self.title.clone_from(title);
            }
            Change::Directory(folder) => {
                self.folder.clone_from(folder);
                self.elsewhere = None;
            }
            Change::Elsewhere(folder) => {
                if self.elsewhere.as_ref() == Some(folder) {
                    return shows(false);
                }
                self.elsewhere = Some(folder.clone());
            }
            Change::Prompt => {
                if self.status == Status::Running {
                    self.status = Status::Idle;
                }
                self.progress = None;
            }
            Change::Input | Change::Focused | Change::Field => return shows(false),
            // A banner for every `vite` would be noise in a terminal; Dango opens them in its browser tab.
            Change::DevServer(_) | Change::NotificationClose(_) | Change::NotificationsAlive(_) => return shows(false),
            Change::ProgramStatus(records) => crate::program_status::apply(self, records),
            Change::CommandStarted(command) => {
                let line = command
                    .as_deref()
                    .map(ide_ui_workspaces::model::short_command)
                    .unwrap_or_default();
                self.running = Some((line, Instant::now()));
                self.running_line.clone_from(command);
                self.status = Status::Running;
            }
            Change::CommandFinished(code) => {
                return Taken {
                    shows: true,
                    effect: self.finished(*code).map(Effect::Record),
                };
            }
            Change::Progress(progress) => {
                if self.progress == *progress {
                    return shows(false);
                }
                self.progress = *progress;
            }
            Change::Notification(notification) => {
                if in_front {
                    return shows(false);
                }
                self.status = Status::Attention;
                self.notice = Some(crate::notify::summary(notification));
                let heading = self
                    .title
                    .clone()
                    .filter(|title| worth_showing(title, &self.folder))
                    .unwrap_or_else(|| self.short_folder(home));
                return Taken {
                    shows: true,
                    effect: Some(Effect::Notify {
                        notification: notification.clone(),
                        heading,
                    }),
                };
            }
            Change::Bell => {
                if in_front {
                    return shows(false);
                }
                self.status = Status::Attention;
            }
            Change::Exited(_) => {
                self.status = Status::Ended;
                self.progress = None;
            }
        }
        shows(true)
    }
}

impl Session {
    fn finished(&mut self, code: Option<i32>) -> Option<ide_suggest::Entry> {
        let mut recorded = None;
        if let Some(line) = self.running_line.take() {
            let line = line.trim().to_string();
            recorded = Some(ide_suggest::Entry {
                line: line.clone(),
                folder: self.folder.clone(),
                branch: self.branch.clone(),
                previous: self.previous_line.clone(),
                exit_code: code,
                started: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs()),
            });
            self.previous_line = Some(line);
            self.previous_exit = code;
        }
        if let Some((line, started)) = self.running.take() {
            self.last = (!line.is_empty()).then(|| (line, started.elapsed()));
        }
        self.status = match code {
            Some(0) | None => Status::Succeeded,
            Some(_) => Status::Failed,
        };
        self.progress = None;
        recorded
    }
}

impl Terminal {
    /// Asked of the system once until it may have changed.
    fn foreground(&self, view: u64) -> Option<Foreground> {
        let known = self
            .sessions
            .borrow()
            .get(&view)
            .and_then(|session| session.foreground.clone());
        if known.is_some() {
            return known;
        }
        let front = ide_ui_terminal::find(view)?.with_session(ide_terminal::Session::foreground)?;
        if let Some(session) = self.sessions.borrow_mut().get_mut(&view) {
            session.foreground = Some(front.clone());
        }
        Some(front)
    }

    fn entry(&self, id: u64) -> Entry {
        let focused = self.focused();
        let icon_of = |view: u64| self.foreground(view).map_or(ide_ui_icons::SHELL, |front| icon(&front));
        let shown = focused.map_or(ide_ui_icons::SHELL, icon_of);
        let others = self
            .panes
            .sessions()
            .into_iter()
            .filter(|id| Some(*id) != focused)
            .map(icon_of)
            .collect();
        let sessions = self.sessions.borrow().clone();
        Entry {
            icon: shown,
            others,
            ..summary(id, focused, &sessions)
        }
    }

    fn subtitle(&self) -> String {
        let Some(session) = self.focused().and_then(|id| self.session(id)) else {
            return String::new();
        };
        match &session.running {
            Some((line, _)) if !line.is_empty() => line.clone(),
            _ if session
                .title
                .as_deref()
                .is_some_and(|title| worth_showing(title, &session.folder)) =>
            {
                session.short_folder(&ide_core::home())
            }
            _ => session.branch.clone().unwrap_or_default(),
        }
    }

    fn context(&self, view: u64) -> Option<ide_suggest::Context> {
        let sessions = self.sessions.borrow();
        let session = sessions.get(&view)?;
        Some(ide_suggest::Context {
            folder: session.folder.clone(),
            branch: session.branch.clone(),
            previous: session.previous_line.clone(),
            exit_code: session.previous_exit,
        })
    }
}

impl TabContent for Tab {
    fn entry(&self) -> Entry {
        match &self.body {
            Body::Terminal(terminal) => terminal.entry(self.id.get()),
            Body::Hosted(hosted) => hosted.entry(self.id),
        }
    }

    fn view(&self) -> Retained<NSView> {
        match &self.body {
            Body::Terminal(terminal) => terminal.panes.view().retain(),
            Body::Hosted(hosted) => hosted.view(),
        }
    }

    fn busy(&self) -> Vec<String> {
        match &self.body {
            Body::Terminal(terminal) => terminal.busy(),
            Body::Hosted(hosted) => hosted.busy(),
        }
    }

    fn seen(&self) {
        match &self.body {
            Body::Terminal(terminal) => terminal.seen(),
            Body::Hosted(hosted) => hosted.seen(),
        }
    }

    fn close(&self) {
        match &self.body {
            Body::Terminal(terminal) => terminal.close(),
            Body::Hosted(hosted) => hosted.close(),
        }
    }
}

impl Terminal {
    /// Programs other than the shell, which closing would end (F213).
    fn busy(&self) -> Vec<String> {
        running(self.panes.sessions())
    }

    fn seen(&self) {
        for session in self.sessions.borrow_mut().values_mut() {
            if session.status == Status::Attention {
                session.status = Status::Idle;
            }
            session.notice = None;
        }
    }

    fn close(&self) {
        for view in self.panes.sessions() {
            drop(crate::restore::take_rows(view));
            if let Some(view) = ide_ui_terminal::find(view) {
                view.with_session(ide_terminal::Session::close);
            }
        }
    }
}

fn summary(id: u64, focused: Option<u64>, sessions: &HashMap<u64, Session>) -> Entry {
    let main = focused.and_then(|id| sessions.get(&id)).cloned().unwrap_or_default();
    let status = sessions
        .values()
        .map(|session| session.status)
        .max_by_key(|status| status.urgency())
        .unwrap_or_default();
    let progress = main
        .progress
        .or_else(|| sessions.values().find_map(|session| session.progress));
    let notice = main
        .notice
        .clone()
        .or_else(|| sessions.values().find_map(|session| session.notice.clone()));
    let reports = sessions.values().any(|session| session.reports);
    let last_command = match &main.running {
        Some((line, started)) if !line.is_empty() => Some((line.clone(), started.elapsed())),
        _ => main.last.clone(),
    };
    Entry {
        id,
        kind: ide_ui_workspaces::Kind::Terminal,
        icon: ide_ui_icons::SHELL,
        others: Vec::new(),
        title: main.title.clone().filter(|title| worth_showing(title, &main.folder)),
        place: main.place(),
        folder: main.folder,
        branch: main.branch,
        last_command,
        status,
        progress,
        notice,
        reports,
    }
}

/// Programs other than the shell, which closing would end (F213).
pub(crate) fn running(views: impl IntoIterator<Item = u64>) -> Vec<String> {
    views
        .into_iter()
        .filter_map(ide_ui_terminal::find)
        .filter_map(|view| view.with_session(ide_terminal::Session::foreground))
        .filter_map(crate::programs::running)
        .collect()
}

pub(crate) fn icon(front: &Foreground) -> ide_ui_icons::Icon {
    match front {
        Foreground::Agent(agent) => ide_ui_icons::program_icon(match agent {
            ide_terminal::Agent::Claude => "claude",
            ide_terminal::Agent::Codex => "codex",
            ide_terminal::Agent::Gemini => "gemini",
            ide_terminal::Agent::Antigravity => "agy",
            ide_terminal::Agent::OpenCode => "opencode",
        }),
        Foreground::Remote(_) => ide_ui_icons::REMOTE,
        Foreground::Shell(name) => ide_ui_icons::shell_icon(name),
        Foreground::Other(name) => ide_ui_icons::program_icon(name),
        Foreground::Unknown => ide_ui_icons::SHELL,
    }
}

/// Shells' default titles such as `user@host:~/dir` say no more than the folder the sidebar shows anyway.
pub(crate) fn worth_showing(title: &str, folder: &std::path::Path) -> bool {
    let title = title.trim();
    if title.is_empty() {
        return false;
    }
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let looks_like_a_prompt = title.contains('@') && title.contains(':');
    !(looks_like_a_prompt
        || (!name.is_empty() && title.ends_with(&name))
        || title.starts_with('~')
        || title.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shells_default_title_is_not_worth_showing_but_an_agents_is() {
        let folder = std::path::Path::new("/Users/me/tapa");
        assert!(!worth_showing("me@mac:~/tapa", folder));
        assert!(!worth_showing("~/tapa", folder));
        assert!(!worth_showing("zsh tapa", folder));
        assert!(worth_showing("✳ Refactoring the parser", folder));
    }

    #[test]
    fn a_branch_read_for_a_folder_the_shell_has_left_is_dropped() {
        let mut session = Session {
            folder: "/work/one".into(),
            ..Session::default()
        };
        assert!(session.take_branch("/work/one".as_ref(), Some("main".into())));
        assert!(
            !session.take_branch("/work/one".as_ref(), Some("main".into())),
            "the same branch changes nothing"
        );
        session_take(&mut session, &Change::Directory("/work/two".into()));
        assert!(!session.take_branch("/work/one".as_ref(), Some("late".into())));
        assert_eq!(session.branch.as_deref(), Some("main"));
        assert!(session.take_branch("/work/two".as_ref(), None));
        assert_eq!(session.branch, None);
    }

    #[test]
    fn a_title_that_stays_asks_for_nothing_but_drops_what_ran_in_front() {
        let mut session = Session {
            title: Some("vim".into()),
            foreground: Some(Foreground::Other("vim".into())),
            ..Session::default()
        };
        let mut take = |change| session_take(&mut session, &change).shows;
        assert!(!take(Change::Title(Some("vim".into()))));
        assert!(take(Change::Title(Some("htop".into()))));
        assert!(!take(Change::Input));
        assert!(take(Change::Prompt));
        let mut session = Session {
            title: Some("vim".into()),
            foreground: Some(Foreground::Other("vim".into())),
            ..Session::default()
        };
        session_take(&mut session, &Change::Title(Some("vim".into())));
        assert_eq!(session.foreground, None, "a title event may come with another program");
        session.foreground = Some(Foreground::Other("htop".into()));
        session_take(&mut session, &Change::Input);
        assert!(
            session.foreground.is_some(),
            "typing keeps what runs in front, which the sidebar asks for again only after a command, prompt, title or end"
        );
        session_take(&mut session, &Change::Prompt);
        assert_eq!(session.foreground, None);
    }

    fn session_take(session: &mut Session, change: &Change) -> Taken {
        session.take(change, false, std::path::Path::new("/Users/me"))
    }

    fn folder(path: &str) -> PathBuf {
        PathBuf::from(path)
    }

    #[test]
    fn a_command_that_ends_goes_into_the_history_once_with_what_ran_before() {
        let mut session = Session {
            folder: folder("/nowhere/tapa"),
            ..Session::default()
        };
        assert!(session_take(&mut session, &Change::CommandStarted(Some("  cargo test ".into()))).shows);
        assert_eq!(session.status, Status::Running);
        assert_eq!(
            session.running.as_ref().map(|(line, _)| line.as_str()),
            Some("cargo test")
        );
        let taken = session_take(&mut session, &Change::CommandFinished(Some(101)));
        let Some(Effect::Record(entry)) = taken.effect else {
            panic!("no history entry: {taken:?}");
        };
        assert_eq!(
            (entry.line.as_str(), entry.exit_code, entry.previous),
            ("cargo test", Some(101), None)
        );
        assert_eq!(entry.folder, folder("/nowhere/tapa"));
        assert_eq!(session.status, Status::Failed);
        assert_eq!(session.last.as_ref().map(|(line, _)| line.as_str()), Some("cargo test"));
        session_take(&mut session, &Change::CommandStarted(Some("ls".into())));
        let Some(Effect::Record(entry)) = session_take(&mut session, &Change::CommandFinished(Some(0))).effect else {
            panic!("no history entry");
        };
        assert_eq!(entry.previous.as_deref(), Some("cargo test"));
        assert_eq!(session.status, Status::Succeeded);
        assert_eq!(session.previous_exit, Some(0));
        let again = session_take(&mut session, &Change::CommandFinished(None));
        assert_eq!(again.effect, None, "an end without a command line records nothing");
        assert_eq!(session.status, Status::Succeeded);
    }

    #[test]
    fn a_notification_in_a_tab_out_of_sight_asks_for_one_titled_with_the_folder() {
        let mut session = Session {
            folder: folder("/nowhere/tapa"),
            title: Some("me@mac:~/tapa".into()),
            ..Session::default()
        };
        let notification = Notification {
            body: "Build done".into(),
            ..Notification::default()
        };
        let in_front = session.take(
            &Change::Notification(notification.clone()),
            true,
            std::path::Path::new("/"),
        );
        assert_eq!(in_front, Taken::default(), "the tab in front shows it already");
        assert_eq!(session.status, Status::Idle);
        let taken = session_take(&mut session, &Change::Notification(notification.clone()));
        assert!(taken.shows);
        assert_eq!(
            taken.effect,
            Some(Effect::Notify {
                notification,
                heading: "/nowhere/tapa".into()
            })
        );
        assert_eq!(session.status, Status::Attention);
        assert_eq!(session.notice.as_deref(), Some("Build done"));
        session.title = Some("✳ Fixing the parser".into());
        let Some(Effect::Notify { heading, .. }) =
            session_take(&mut session, &Change::Notification(Notification::default())).effect
        else {
            panic!("no notification");
        };
        assert_eq!(heading, "✳ Fixing the parser");
    }

    #[test]
    fn a_bell_needs_the_user_only_out_of_sight_and_an_end_stops_the_progress() {
        let mut session = Session::default();
        assert!(!session.take(&Change::Bell, true, std::path::Path::new("/")).shows);
        assert!(session_take(&mut session, &Change::Bell).shows);
        assert_eq!(session.status, Status::Attention);
        let progress = Some(Progress {
            state: ide_terminal::event::ProgressState::Normal,
            percent: Some(40),
        });
        assert!(session_take(&mut session, &Change::Progress(progress)).shows);
        assert!(
            !session_take(&mut session, &Change::Progress(progress)).shows,
            "the same progress shows nothing new"
        );
        assert!(session_take(&mut session, &Change::Exited(ide_core::Ending::Code(0))).shows);
        assert_eq!((session.status, session.progress), (Status::Ended, None));
    }

    #[test]
    fn a_folder_over_ssh_shows_until_the_shell_reports_one_here_again() {
        let mut session = Session {
            status: Status::Running,
            ..Session::default()
        };
        assert!(session_take(&mut session, &Change::Elsewhere(folder("/srv/app"))).shows);
        assert!(!session_take(&mut session, &Change::Elsewhere(folder("/srv/app"))).shows);
        assert!(session_take(&mut session, &Change::Directory(folder("/nowhere/here"))).shows);
        assert_eq!(
            (session.elsewhere.clone(), session.folder.clone()),
            (None, folder("/nowhere/here"))
        );
        assert!(session_take(&mut session, &Change::Prompt).shows);
        assert_eq!(session.status, Status::Idle, "a prompt ends what ran");
        for quiet in [Change::Focused, Change::Field, Change::DevServer(Default::default())] {
            assert!(!session_take(&mut session, &quiet).shows);
        }
    }

    #[test]
    fn the_tab_sums_up_its_sessions_with_the_focused_one_first() {
        let session = |status, notice: Option<&str>, title: Option<&str>| Session {
            status,
            notice: notice.map(str::to_string),
            title: title.map(str::to_string),
            folder: folder("/nowhere/tapa"),
            ..Session::default()
        };
        let sessions: HashMap<u64, Session> = [
            (1, session(Status::Running, None, Some("✳ Agent at work"))),
            (2, session(Status::Attention, Some("Tests failed"), None)),
            (3, session(Status::Failed, None, None)),
        ]
        .into_iter()
        .collect();
        let entry = summary(7, Some(1), &sessions);
        assert_eq!(entry.id, 7);
        assert_eq!(entry.status, Status::Attention, "what needs the user wins");
        assert_eq!(
            entry.notice.as_deref(),
            Some("Tests failed"),
            "another pane's notice shows"
        );
        assert_eq!(entry.title.as_deref(), Some("✳ Agent at work"));
        assert_eq!(entry.folder, folder("/nowhere/tapa"));
        assert!(!entry.reports);
        let none = summary(8, None, &HashMap::new());
        assert_eq!((none.status, none.title, none.notice), (Status::default(), None, None));
    }

    #[test]
    fn the_program_in_front_picks_the_icon() {
        assert_eq!(icon(&Foreground::Unknown), ide_ui_icons::SHELL);
        assert_eq!(icon(&Foreground::Remote("host".into())), ide_ui_icons::REMOTE);
        assert_eq!(icon(&Foreground::Shell("zsh".into())), ide_ui_icons::shell_icon("zsh"));
        assert_eq!(
            icon(&Foreground::Agent(ide_terminal::Agent::Codex)),
            ide_ui_icons::program_icon("codex")
        );
        assert_eq!(
            icon(&Foreground::Other("vim".into())),
            ide_ui_icons::program_icon("vim")
        );
    }

    #[test]
    fn what_needs_the_user_shows_first() {
        assert!(Status::Attention.urgency() > Status::Failed.urgency());
        assert!(Status::Running.urgency() > Status::Succeeded.urgency());
    }
}
