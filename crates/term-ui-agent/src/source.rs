//! Where a tab's thread comes from: its own session in the registry, on any path, which a recording played for the
//! self-test can take the place of.

use term_base::explain::Explained;

pub use term_agents::history::Resume;
use term_agents::{FailureKind, Handle, Offer, PathKind, PermissionAnswer, PlanAnswer};
use term_thread::{Answer, Thread, UserMessage};

use crate::driven::Driven;
#[cfg(feature = "selftest")]
mod selftest_probe;
#[cfg(feature = "selftest")]
pub(crate) use selftest_probe::*;

/// What keeps a tab from running a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Problem {
    /// The agent cannot skip the project's configuration and the workspace is not trusted (E16); the words for the
    /// user.
    Untrusted(String),
    /// No `claude` on the login shell's PATH.
    NotFound,
    /// The CLI has no usable sign-in.
    SignIn(String),
    /// The process did not start.
    Start(String),
    /// The agent's program is neither on the login shell's PATH outside the workspace nor installed by the app;
    /// the installation the app offers, if any.
    Missing(Option<Box<term_agents::install::Plan>>),
    /// The app installs the agent; how far it got.
    Installing(String),
    /// The ACP agent wants a sign-in before it opens a session.
    AcpSignIn,
    /// The ACP agent's program ended on its own after its session opened; the last line it wrote to stderr.
    Exited(Option<String>),
}

pub(crate) enum Source {
    /// Nothing runs yet, or any more.
    Idle,
    /// Looking for `claude` and the login shell's environment.
    Starting,
    /// The tab's own session, which the app's registry runs: Claude, Codex or OpenCode over their own protocols, an
    /// agent over ACP; in the self-test, a played recording.
    Session(Driven),
}

impl Source {
    /// The Claude session of the tab's own, for what only Claude Code does.
    pub(crate) fn session(&self) -> Option<Handle> {
        self.handle().filter(|handle| handle.kind() == PathKind::Claude)
    }

    /// The handle of the tab's own session, on any path, for what only some paths offer.
    pub(crate) fn handle(&self) -> Option<Handle> {
        self.tab_session().and_then(Driven::handle)
    }

    /// The tab's own session in the registry, or the recording that plays instead.
    pub(crate) fn tab_session(&self) -> Option<&Driven> {
        match self {
            Source::Session(driven) => Some(driven),
            _ => None,
        }
    }

    /// The thread as of the driver's last flush, when there is one.
    pub(crate) fn snapshot(&self) -> Option<Thread> {
        self.tab_session().and_then(Driven::snapshot)
    }

    pub(crate) fn capabilities(&self) -> Option<Offer> {
        match self {
            Source::Session(driven) => driven.offer(),
            _ => None,
        }
    }

    pub(crate) fn is_live(&self) -> bool {
        match self {
            Source::Session(driven) => driven.is_live(),
            Source::Idle | Source::Starting => false,
        }
    }

    /// The modes and settings of a session on another path than Claude, as an ACP agent's.
    pub(crate) fn acp_capabilities(&self) -> Option<term_thread::Capabilities> {
        self.tab_session().and_then(Driven::settings)
    }

    /// Whether the tab runs Codex over its app-server.
    pub(crate) fn is_codex(&self) -> bool {
        self.handle().is_some_and(|handle| handle.kind() == PathKind::Codex)
    }

    pub(crate) fn authenticate(&self, method: &str) -> Result<(), String> {
        self.handle()
            .map_or_else(|| Err(term_agents::no_session_to_sign_in()), |s| s.authenticate(method))
    }

    /// Sets the setting `option` of a session on another path than Claude to `value`.
    pub(crate) fn set_option(&self, option: &str, value: &str) -> Result<(), Explained> {
        self.tab_session()
            .map_or_else(|| Err(crate::driven::gone()), |driven| driven.set_option(option, value))
    }

    /// Switches a session on another path than Claude to the mode `mode`.
    pub(crate) fn set_acp_mode(&self, mode: &str) -> Result<(), Explained> {
        self.tab_session()
            .map_or_else(|| Err(crate::driven::gone()), |driven| driven.set_mode(mode))
    }

    /// Answers the permission request `request` with the option at `option` in its list, or dismisses it.
    pub(crate) fn answer_option(&self, request: &str, option: Option<usize>) -> Result<(), Explained> {
        match self.tab_session() {
            Some(driven) => driven.answer_option(request, option),
            None => Err(term_agents::words::gone()),
        }
    }

    /// Sends `message` as a prompt, into the turn that runs for Claude; the CLI's id for it, which an ACP agent does
    /// not give.
    pub(crate) fn send(&self, message: UserMessage) -> Result<Option<String>, Explained> {
        match self {
            Source::Session(driven) => driven.steer(message),
            _ => Err(term_agents::words::gone()),
        }
    }

    pub(crate) fn interrupt(&self) {
        if let Some(driven) = self.tab_session() {
            driven.stop_turn();
        }
    }

    /// Answers the permission request `request`, with an edited input and rules to keep where Claude takes them.
    pub(crate) fn answer(&self, request: &str, answer: PermissionAnswer) -> Result<(), Explained> {
        match self.tab_session().filter(|driven| !driven.is_replay()) {
            Some(driven) => driven.answer_permission_as(request, answer),
            None => Err(term_agents::words::gone()),
        }
    }

    /// Answers the questions of request `request`, whichever agent asked them; an MCP server's form of Codex takes
    /// the answers as its fields.
    pub(crate) fn answer_questions(&self, request: &str, answers: Vec<Answer>) -> Result<(), Explained> {
        match self.tab_session().filter(|driven| !driven.is_replay()) {
            Some(driven) => driven.answer_questions(request, answers),
            None => Err(term_agents::words::gone()),
        }
    }

    /// Answers a plan; what a recording played for the self-test changed, which a session reports as an event.
    pub(crate) fn answer_plan(&self, request: &str, answer: PlanAnswer) -> Result<Vec<term_thread::Change>, Explained> {
        #[cfg(feature = "selftest")]
        if let Some(driven) = self.tab_session().filter(|driven| driven.is_replay()) {
            return Ok(driven.replay_plan(request, answer));
        }
        match self.tab_session() {
            Some(driven) => driven.answer_plan(request, answer).map(|()| Vec::new()),
            None => Err(term_agents::words::gone()),
        }
    }

    pub(crate) fn stop_task(&self, task: &str) {
        if let Some(driven) = self.tab_session() {
            driven.stop_task(task);
        }
    }

    pub(crate) fn background(&self, call: &str) {
        if let Some(session) = self.session() {
            session.background(call);
        }
    }

    /// Switches the session's permission mode; `refused` gets the CLI's reason when it says no.
    pub(crate) fn set_mode(&self, mode: &str, refused: impl FnOnce(String) + Send + 'static) {
        if let Some(session) = self.session() {
            session.set_permission_mode(mode, refused);
        }
    }

    pub(crate) fn set_model(&self, model: &str) {
        if let Some(driven) = self.tab_session() {
            driven.set_model(model);
        }
    }

    pub(crate) fn set_effort(&self, level: &str) {
        if let Some(session) = self.session() {
            session.set_effort(level);
        }
    }

    /// Ends the process: input closed, then the supervisor's signals, which the registry sends.
    pub(crate) fn end(&self) {
        if let Some(driven) = self.tab_session() {
            driven.leave();
        }
    }
}

/// What a failure Claude Code reports means for the tab.
pub(crate) fn problem_of(kind: &FailureKind) -> Option<Problem> {
    match kind {
        FailureKind::SignIn(why) => Some(Problem::SignIn(why.clone().unwrap_or_default())),
        FailureKind::NotFound => Some(Problem::NotFound),
        FailureKind::Start(why) => Some(Problem::Start(why.clone())),
        _ => None,
    }
}
