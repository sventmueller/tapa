//! A running `opencode serve --stdio`: the process the supervisor started, its address and password, the requests
//! the session sends, the event stream it reads and the thread the events fill.
//!
//! Requests and the stream run on threads of their own; the methods only start a request or take a short lock, so
//! the UI never waits for OpenCode.

mod answer;
mod events;
mod manage;
mod open;
mod reply;
mod resync;

use std::collections::HashMap;
use std::io::BufReader;
use std::net::{Shutdown, TcpStream};
use std::path::PathBuf;
use std::process::{ChildStdin, ChildStdout};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use term_agent_core::{AgentSession, Core, SendFailure, SessionState};
use term_base::LockIgnoringPoison;
use term_process::framing::{self, Line};
use term_process::{ProcessId, Supervisor};
use term_thread::{ErrorKind, RequestState, Status, Thread, Update, UserMessage};

use crate::capabilities::Capabilities;
use crate::http::{Endpoint, HttpError, Response, encode};
use crate::launch::{Launch, Secret};
use crate::mapping::Mapper;
use crate::requests::{AskKind, Offer};
use crate::version::Version;

pub use reply::Reply;
pub(crate) use reply::{raw, unit};
pub use term_agent_core::Choice;

/// The longest line of the server's standard output read; a longer one is dropped.
const STDOUT_LINE_LIMIT: usize = 64 * 1024;

/// What a session tells the UI, on one of the session's threads: never `RemoteControl`, `Login` or `McpLogin`.
/// `McpChanged` names an MCP server whose state changed, which `Session::mcp_servers` tells; after `StreamGap` the
/// thread may lag behind the server until `Session::resync`.
pub type Event = term_agent_core::Event<SessionError>;

/// An answer of the server with an error status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerError {
    /// The HTTP status.
    pub status: u16,
    /// The error's `_tag`, such as `SessionNotFoundError`.
    pub tag: Option<String>,
    /// What the server says.
    pub message: String,
}

impl ServerError {
    pub(crate) fn from_response(response: &Response) -> ServerError {
        let body = response.json().unwrap_or(Value::Null);
        let text = |name: &str| body.get(name).and_then(Value::as_str).map(str::to_string);
        ServerError {
            status: response.status,
            tag: text("_tag"),
            message: text("message").unwrap_or_else(|| String::from_utf8_lossy(&response.body).trim().to_string()),
        }
    }
}

impl std::fmt::Display for ServerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (&self.tag, self.message.is_empty()) {
            (_, false) => write!(f, "{} ({})", self.message, self.status),
            (Some(tag), true) => write!(f, "{tag} ({})", self.status),
            (None, true) => write!(f, "HTTP {}", self.status),
        }
    }
}

/// Why a session cannot do what was asked.
#[derive(Debug, Clone, PartialEq)]
pub enum SessionError {
    /// The program is not there.
    NotFound(PathBuf),
    /// The process did not start or named no address.
    Start(String),
    /// The installed OpenCode is older than this build was tested against, or its version could not be read; the
    /// UI falls back to `opencode acp`.
    Unsupported {
        /// What `opencode --version` named.
        found: Option<Version>,
        /// The oldest release tested.
        tested: Version,
    },
    /// No provider offers a model, so no turn can run before one is connected.
    SignIn,
    /// The request did not reach the server or its answer was not HTTP.
    Http(HttpError),
    /// The server answered with an error.
    Server(ServerError),
    /// The server's answer has another shape than the schema describes.
    Malformed(String),
    /// No request with this id waits for this kind of answer.
    UnknownRequest(String),
    /// The session has no setting, agent or option with this id.
    UnknownOption(String),
    /// A turn is being started; a message can follow once it runs.
    Busy,
    /// No answer came in time.
    Timeout,
    /// The session has ended or has not opened yet.
    Closed,
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionError::NotFound(path) => write!(f, "{} is not there", path.display()),
            SessionError::Start(why) => write!(f, "opencode did not start: {why}"),
            SessionError::Unsupported {
                found: Some(found),
                tested,
            } => write!(f, "opencode {found} is older than {tested}"),
            SessionError::Unsupported { found: None, .. } => f.write_str("the version of opencode is unknown"),
            SessionError::SignIn => f.write_str("opencode has no provider with a model"),
            SessionError::Http(error) => write!(f, "{error}"),
            SessionError::Server(error) => write!(f, "{error}"),
            SessionError::Malformed(why) => write!(f, "opencode answered unexpectedly: {why}"),
            SessionError::UnknownRequest(id) => write!(f, "no request {id} waits for this answer"),
            SessionError::UnknownOption(id) => write!(f, "opencode has no setting {id}"),
            SessionError::Busy => f.write_str("a turn is starting"),
            SessionError::Timeout => f.write_str("opencode did not answer in time"),
            SessionError::Closed => f.write_str("the session has ended"),
        }
    }
}

impl std::error::Error for SessionError {}

impl term_base::explain::Explain for SessionError {
    fn explain(&self) -> String {
        use splat_i18n::{t, tf};
        match self {
            SessionError::SignIn => {
                t("OpenCode hat noch kein Modell. Verbinde einen Anbieter mit „opencode auth login“ im Terminal.")
                    .to_string()
            }
            SessionError::Unsupported { tested, .. } => {
                tf("Diese Version von OpenCode ist älter als {}.", &[&tested.to_string()])
            }
            other => tf("OpenCode: {}", &[&other.to_string()]),
        }
    }
}

impl term_agent_core::Failure for SessionError {
    fn kind(&self) -> term_agent_core::FailureKind {
        use term_agent_core::FailureKind;
        match self {
            SessionError::NotFound(_) => FailureKind::NotFound,
            SessionError::Start(why) => FailureKind::Start(why.clone()),
            SessionError::Unsupported { .. } => FailureKind::Unsupported,
            SessionError::SignIn => FailureKind::SignIn(None),
            _ => FailureKind::Other,
        }
    }
}

impl From<term_agent_core::StartError> for SessionError {
    fn from(error: term_agent_core::StartError) -> SessionError {
        match error {
            term_agent_core::StartError::NotFound(path) => SessionError::NotFound(path),
            term_agent_core::StartError::Start(why) => SessionError::Start(why),
        }
    }
}

type After = Box<dyn FnOnce(&Result<Value, SessionError>, &Arc<Shared>) + Send>;
/// What a request's thread hands its answer to: the `After` and the reply's sender, taken once.
type Handoff = Arc<Mutex<Option<(Option<After>, Sender<Result<Value, SessionError>>)>>>;

struct State {
    mapper: Mapper,
    thread: Arc<Thread>,
    caps: Capabilities,
    /// OpenCode's id of the session, once it is open.
    session_id: Option<String>,
    /// The requests that wait for the user, by OpenCode's id.
    asks: HashMap<String, Offer>,
    /// A prompt went out and has no answer yet.
    starting: bool,
    /// The user stopped a turn the server had not begun yet.
    interrupt: bool,
}

impl SessionState for State {
    fn thread(&self) -> &Arc<Thread> {
        &self.thread
    }
    fn thread_mut(&mut self) -> &mut Arc<Thread> {
        &mut self.thread
    }
}

struct Shared {
    core: Core<State, SessionError>,
    launch: Launch,
    password: Secret,
    endpoint: Mutex<Option<Endpoint>>,
    stdin: Mutex<Option<ChildStdin>>,
    stream: Mutex<Option<TcpStream>>,
}

/// A running OpenCode session; clones share it. It runs until `stop`, the supervisor ends it or the server exits.
#[derive(Clone)]
pub struct Session {
    shared: Arc<Shared>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock_ignoring_poison()
}

/// The address a line of the server's standard output names, `{"url":"http://127.0.0.1:<port>"}`.
fn address_line(line: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(line.trim_ascii()).ok()?;
    value.get("url").and_then(Value::as_str).map(str::to_string)
}

impl Shared {
    fn endpoint(&self) -> Result<Endpoint, SessionError> {
        lock(&self.endpoint).clone().ok_or(SessionError::Closed)
    }

    /// The `location` query of the project folder, which the location-scoped operations take.
    fn location(&self) -> String {
        format!("location%5Bdirectory%5D={}", encode(&self.launch.cwd.to_string_lossy()))
    }

    /// The path of the session's own operation `rest`, such as `/prompt`.
    fn session_path(&self, rest: &str) -> Result<String, SessionError> {
        if self.core.is_ended() {
            return Err(SessionError::Closed);
        }
        let id = self.core.state().session_id.clone().ok_or(SessionError::Closed)?;
        Ok(format!("/api/session/{}{rest}", encode(&id)))
    }

    /// Sends a request on the calling thread and waits for its answer.
    fn request_now(&self, method: &str, target: &str, body: Option<&Value>) -> Result<Value, SessionError> {
        if self.core.is_ended() {
            return Err(SessionError::Closed);
        }
        let response = self
            .endpoint()?
            .request(method, target, body)
            .map_err(SessionError::Http)?;
        if !response.is_success() {
            return Err(SessionError::Server(ServerError::from_response(&response)));
        }
        response.json().map_err(|e| SessionError::Malformed(e.to_string()))
    }

    /// Sends a request on a thread of its own; `after` sees the answer there before the reply does.
    fn call<T>(
        self: &Arc<Self>,
        method: &'static str,
        target: String,
        body: Option<Value>,
        after: Option<After>,
        read: reply::Read<T>,
    ) -> Reply<T> {
        let (tx, reply) = Reply::channel(read);
        let slot: Handoff = Arc::new(Mutex::new(Some((after, tx))));
        let theirs = slot.clone();
        let shared = self.clone();
        let spawned = std::thread::Builder::new().name("opencode-call".into()).spawn(move || {
            let result = shared.request_now(method, &target, body.as_ref());
            if let Some((after, tx)) = lock(&theirs).take() {
                if let Some(after) = after {
                    after(&result, &shared);
                }
                drop(tx.send(result));
            }
        });
        if let Err(error) = spawned
            && let Some((after, tx)) = lock(&slot).take()
        {
            let result = Err(SessionError::Start(error.to_string()));
            if let Some(after) = after {
                after(&result, self);
            }
            drop(tx.send(result));
        }
        reply
    }

    /// Asks the server to stop the session's turn.
    fn interrupt(self: &Arc<Self>) {
        if let Ok(path) = self.session_path("/interrupt") {
            drop(self.call("POST", path, None, None, unit));
        }
    }

    /// Answers every open request as refused and withdraws its entry.
    fn withdraw_asks(self: &Arc<Self>) {
        let asks: Vec<(String, Offer)> = self.core.state().asks.drain().collect();
        let mut updates = Vec::new();
        for (id, offer) in asks {
            let answer = match offer.kind {
                AskKind::Permission => self
                    .session_path(&format!("/permission/{}/reply", encode(&id)))
                    .map(|p| ("POST", p, Some(json!({"decision": "reject"})))),
                AskKind::Form(_) => self
                    .session_path(&format!("/form/{}", encode(&id)))
                    .map(|p| ("DELETE", p, None)),
            };
            if let Ok((method, path, body)) = answer {
                drop(self.call(method, path, body, None, unit));
            }
            updates.push(Update::Resolve {
                key: offer.key,
                state: RequestState::Withdrawn,
            });
        }
        self.core.apply(updates);
    }

    /// Closes the server's input, which ends it, and the event stream.
    fn close(&self) {
        drop(lock(&self.stdin).take());
        if let Some(stream) = lock(&self.stream).take() {
            drop(stream.shutdown(Shutdown::Both));
        }
    }

    /// Reads the server's standard output: the line with its address, then whatever else until the process ends.
    fn read_stdout(self: Arc<Self>, stdout: ChildStdout, url: Sender<String>) {
        let mut reader = BufReader::new(stdout);
        let mut line = Vec::new();
        let mut url = Some(url);
        loop {
            match framing::read_line(&mut reader, &mut line, STDOUT_LINE_LIMIT) {
                Ok(Line::End) | Err(_) => break,
                Ok(Line::TooLong) => {}
                Ok(Line::Read) => {
                    if url.is_some()
                        && let Some(address) = address_line(&line)
                        && let Some(tx) = url.take()
                    {
                        drop(tx.send(address));
                    }
                }
            }
        }
        drop(url);
        self.finish();
    }

    /// The server is gone or was stopped.
    fn finish(&self) {
        if !self.core.begin_end() {
            return;
        }
        self.close();
        let withdrawn: Vec<Update> = (self.core.state().asks.drain())
            .map(|(_, offer)| Update::Resolve {
                key: offer.key,
                state: RequestState::Withdrawn,
            })
            .collect();
        self.core.apply(withdrawn);
        self.core.tell_end(|state, ending| {
            if state.thread.status() == Status::Idle {
                return Vec::new();
            }
            let now = SystemTime::now();
            let mut updates = Vec::new();
            if !ending.asked {
                updates.extend(state.mapper.error(ErrorKind::Process, ending.last_words(), now));
            }
            updates.extend(state.mapper.abandon(now));
            updates
        });
    }

    /// Ends the session after a panic on one of its reading threads, as `finish` does.
    fn end_after_panic(&self) {
        self.core.end_after_panic(|| self.finish());
    }
}

impl Session {
    /// Starts `opencode serve` as `launch` describes, filling `thread`; the version check, the handshake and opening
    /// the session follow on a thread of their own.
    ///
    /// ```no_run
    /// use std::sync::mpsc::channel;
    ///
    /// use term_opencode::{AgentSession, Event, Launch, Session};
    /// use term_process::Supervisor;
    /// use term_thread::{Thread, ThreadId};
    ///
    /// let env: Vec<(String, String)> = std::env::vars().collect();
    /// let launch = Launch::new("/opt/homebrew/bin/opencode", env, "/work");
    /// let thread = Thread::new(ThreadId::from("t1"), term_opencode::AGENT, "/work");
    /// let (tx, rx) = channel();
    /// let session = Session::start(Supervisor::global(), launch, thread, move |event| drop(tx.send(event)))?;
    /// while !session.is_ready() {
    ///     if let Event::Failed(error) = rx.recv()? {
    ///         return Err(error.into());
    ///     }
    /// }
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn start(
        supervisor: &Supervisor,
        launch: Launch,
        thread: Thread,
        sink: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<Session, SessionError> {
        let password = Secret::generate().map_err(|e| SessionError::Start(e.to_string()))?;
        let started = term_agent_core::spawn(
            supervisor,
            &launch.program,
            launch.command(&password),
            launch.name.clone(),
        )?;
        let now = SystemTime::now();
        let origin = u64::try_from(now.duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos()).unwrap_or_default();
        let state = State {
            mapper: Mapper::new(origin),
            thread: Arc::new(thread),
            caps: Capabilities::default(),
            session_id: None,
            asks: HashMap::new(),
            starting: false,
            interrupt: false,
        };
        let shared = Arc::new(Shared {
            core: Core::new("opencode", supervisor, started.id, started.stderr, state, sink),
            launch,
            password,
            endpoint: Mutex::new(None),
            stdin: Mutex::new(Some(started.stdin)),
            stream: Mutex::new(None),
        });
        let weak = Arc::downgrade(&shared);
        supervisor.on_stop(started.id, move || {
            if let Some(shared) = weak.upgrade() {
                shared.core.set_stopping();
                shared.close();
            }
        });
        let stdout = started.stdout;
        let (url_tx, url_rx) = channel();
        let reader = shared.clone();
        let spawned = std::thread::Builder::new()
            .name("opencode-stdout".into())
            .spawn(move || {
                let read = || reader.clone().read_stdout(stdout, url_tx);
                term_base::panic::contain("opencode: reading the server's output", read, || {
                    reader.end_after_panic()
                });
            })
            .and_then(|_| {
                let opener = shared.clone();
                std::thread::Builder::new()
                    .name("opencode-open".into())
                    .spawn(move || open::open(&opener, &url_rx))
            });
        if let Err(e) = spawned {
            supervisor.stop(started.id, term_agent_core::END_GRACE);
            return Err(SessionError::Start(e.to_string()));
        }
        Ok(Session { shared })
    }

    /// The thread as it is now.
    pub fn snapshot(&self) -> Thread {
        Thread::clone(&self.shared.core.state().thread)
    }

    /// Reads the thread without copying it.
    pub fn with_thread<R>(&self, read: impl FnOnce(&Thread) -> R) -> R {
        self.shared.core.with_thread(read)
    }

    /// What the server and the session offer.
    pub fn capabilities(&self) -> Capabilities {
        self.shared.core.state().caps.clone()
    }

    /// OpenCode's id of the session, once it is open; resuming names it.
    pub fn session_id(&self) -> Option<String> {
        self.shared.core.state().session_id.clone()
    }

    /// The supervisor's number for the process.
    pub fn process(&self) -> ProcessId {
        self.shared.core.process()
    }

    /// Sends `message`: it starts a turn, or while one runs, is added to it (`delivery: steer`).
    pub fn send(&self, message: UserMessage) -> Result<(), SessionError> {
        if self.is_ended() {
            return Err(SessionError::Closed);
        }
        let path = self.shared.session_path("/prompt")?;
        let (running, starting, images) = {
            let state = self.shared.core.state();
            (state.mapper.is_running(), state.starting, state.caps.images())
        };
        if starting && !running {
            return Err(SessionError::Busy);
        }
        // Attached files are read here, so the state stays unlocked for the event stream meanwhile.
        let body = crate::prompt::body(&message, images, &self.shared.launch.cwd, running);
        let updates = {
            let mut state = self.shared.core.state();
            let mut updates = Vec::new();
            if running {
                updates.extend(state.mapper.steered(&message, SystemTime::now()));
            } else {
                if state.thread.title().is_empty() {
                    let title = term_thread::title_from(&message.text);
                    if !title.is_empty() {
                        updates.push(Update::Title(title));
                    }
                }
                updates.extend(state.mapper.begin_turn(&message, SystemTime::now()));
                state.starting = true;
            }
            updates
        };
        let user = crate::mapping::user_key(&updates);
        self.shared.core.apply(updates);
        let after: After = Box::new(move |result, shared| {
            let updates = {
                let mut state = shared.core.state();
                if !running {
                    state.starting = false;
                }
                match result {
                    Ok(answer) => {
                        let id = answer.pointer("/data/id").and_then(Value::as_str);
                        user.zip(id)
                            .map(|(key, id)| crate::mapping::chain(key, id))
                            .into_iter()
                            .collect()
                    }
                    Err(error) => {
                        let mut updates = state.mapper.error(ErrorKind::Api, error.to_string(), SystemTime::now());
                        if !running && !state.mapper.is_running() {
                            state.interrupt = false;
                            updates.extend(state.mapper.abandon(SystemTime::now()));
                        }
                        updates
                    }
                }
            };
            shared.core.apply(updates);
            let interrupt = {
                let mut state = shared.core.state();
                state.mapper.is_running() && std::mem::take(&mut state.interrupt)
            };
            if interrupt {
                shared.interrupt();
            }
        });
        drop(self.shared.call("POST", path, Some(body), Some(after), unit));
        Ok(())
    }
}

impl AgentSession for Session {
    fn thread(&self) -> Arc<Thread> {
        self.shared.core.snapshot()
    }

    fn is_ready(&self) -> bool {
        !self.is_ended() && self.shared.core.state().session_id.is_some()
    }

    fn is_ended(&self) -> bool {
        self.shared.core.is_ended()
    }

    fn submit(&self, message: UserMessage) -> Result<Option<String>, SendFailure> {
        self.send(message).map(|()| None).map_err(|e| match e {
            SessionError::Busy => SendFailure::Busy,
            other => SendFailure::Failed(other.to_string()),
        })
    }

    /// Asks OpenCode to stop the turn; open requests are refused and withdrawn.
    fn cancel(&self) {
        if self.is_ended() {
            return;
        }
        self.shared.withdraw_asks();
        let running = {
            let mut state = self.shared.core.state();
            let running = state.mapper.is_running();
            if !running && state.starting {
                state.interrupt = true;
            }
            running
        };
        if running {
            self.shared.interrupt();
        }
    }

    /// Ends the session: the server's input closes, which ends it, then the supervisor stops the process after
    /// `grace`.
    fn stop(&self, grace: Duration) {
        self.shared.core.set_stopping();
        self.shared.close();
        self.shared.core.stop(grace);
    }

    fn answer_option(&self, request: &str, choice: Choice) -> Result<(), String> {
        self.answer(request, choice).map_err(|e| e.to_string())
    }

    fn answer_questions(&self, request: &str, answers: Vec<term_thread::Answer>) -> Result<(), String> {
        Session::answer_questions(self, request, answers).map_err(|e| e.to_string())
    }

    fn settings(&self) -> Option<term_thread::Capabilities> {
        Some(self.capabilities().settings())
    }

    fn set_mode(&self, mode: &str) -> Result<(), String> {
        Session::set_mode(self, mode).map_err(|e| term_base::explain::Explain::explain(&e))
    }

    fn set_option(&self, option: &str, value: &str) -> Result<(), String> {
        Session::set_option(self, option, value).map_err(|e| term_base::explain::Explain::explain(&e))
    }

    fn resync(&self, done: Box<dyn FnOnce(Result<(), String>) + Send>) -> bool {
        Session::resync(self).then(move |result| done(result.map_err(|e| e.to_string())));
        true
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use term_thread::ThreadId;

    use super::*;

    #[test]
    fn a_panic_on_a_reading_thread_ends_the_session_and_stops_the_server() {
        let dir = term_base::testing::scratch("opencode-reader-panic");
        let script = dir.join("opencode");
        std::fs::write(&script, "#!/bin/sh\nexec sleep 30\n").unwrap();
        std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let mut launch = Launch::new(script, vec![("PATH".into(), "/usr/bin:/bin".into())], dir.to_path_buf());
        launch.version = Some(crate::TESTED);
        let supervisor = Supervisor::new();
        let (tx, rx) = channel();
        let thread = Thread::new(ThreadId::from("t"), crate::AGENT, dir.to_path_buf());
        let session = Session::start(&supervisor, launch, thread, move |event| drop(tx.send(event))).unwrap();
        let shared = session.shared.clone();
        term_base::panic::contain("opencode test", || panic!("in the mapper"), || shared.end_after_panic());
        let ended = std::iter::from_fn(|| rx.recv_timeout(Duration::from_secs(10)).ok())
            .any(|event| matches!(event, Event::Ended { .. }));
        assert!(ended, "the tab hears the end");
        assert!(session.is_ended());
        assert!(supervisor.wait(session.process(), Duration::from_secs(10)).is_some());
    }
}
