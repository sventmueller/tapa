//! How a session ends: when its connection closes, as the agent exited or was stopped, and after a panic on the
//! thread that runs the connection, which is told as that end is, so the tab does not stay running.

use std::sync::atomic::Ordering;
use std::time::Duration;

use term_base::LockIgnoringPoison;
use term_thread::{ErrorKind, Status, Update};

use super::{Event, Shared, now};

impl Shared {
    /// The connection ended: the process is gone or was stopped.
    pub(super) fn finish(&self, result: Result<(), agent_client_protocol::Error>) {
        if self.ended.swap(true, Ordering::SeqCst) {
            return;
        }
        *self.connection.lock_ignoring_poison() = None;
        self.withdraw_asks();
        let stopping = self.stopping.load(Ordering::SeqCst);
        if !stopping {
            self.await_stderr();
        }
        let stderr = self.stderr.lock_ignoring_poison().text();
        let running = self.state().thread.status() != Status::Idle;
        if stopping && running {
            let mut updates = self.state().mapper.settle(now());
            updates.push(Update::Status(Status::Idle));
            self.apply(updates);
        }
        if !stopping && (running || result.is_err()) {
            let message = match &result {
                Err(e) if stderr.trim().is_empty() => e.message.clone(),
                _ => stderr
                    .trim()
                    .lines()
                    .rev()
                    .take(20)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join("\n"),
            };
            let mut updates = self.state().mapper.error(ErrorKind::Process, message, now());
            updates.push(Update::Status(Status::Idle));
            self.apply(updates);
        }
        self.supervisor.stop(self.process, Duration::from_millis(500));
        self.emit(Event::Ended { stderr });
    }

    /// Ends the session after a panic on the thread that runs its connection as `finish` does; when the panic came
    /// from `finish` itself, before it told the end, the agent is stopped and the end told here.
    pub(super) fn end_after_panic(&self) {
        let began = self.ended.load(Ordering::SeqCst);
        if began || term_base::lane::contained(|| self.finish(Ok(()))).is_none() {
            self.supervisor.stop(self.process, Duration::from_millis(500));
            let stderr = self.stderr.lock_ignoring_poison().text();
            self.emit(Event::Ended { stderr });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use term_process::Supervisor;
    use term_thread::{Thread, ThreadId};

    use crate::{Event, Launch, Session};

    #[test]
    fn a_panic_on_the_connection_s_thread_ends_the_session_and_stops_the_agent() {
        let dir = term_base::testing::scratch("acp-connection-panic");
        let script = dir.join("agent");
        std::fs::write(&script, "#!/bin/sh\nexec sleep 30\n").unwrap();
        std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let env = vec![("PATH".into(), "/usr/bin:/bin".into())];
        let mut launch = Launch::new("stand-in", "Stand-in", script, Vec::new(), env, dir.to_path_buf());
        launch.trusted = true;
        let supervisor = Supervisor::new();
        let (tx, rx) = channel();
        let thread = Thread::new(ThreadId::from("t"), launch.agent.clone(), launch.cwd.clone());
        let session = Session::start(&supervisor, launch, thread, move |event| drop(tx.send(event))).unwrap();
        let shared = session.shared.clone();
        term_base::panic::contain("acp test", || panic!("in the mapper"), || shared.end_after_panic());
        let ended = std::iter::from_fn(|| rx.recv_timeout(Duration::from_secs(10)).ok())
            .any(|event| matches!(event, Event::Ended { .. }));
        assert!(ended, "the tab hears the end");
        let stopped = supervisor.wait(shared.process, Duration::from_secs(10));
        assert!(stopped.is_some(), "the agent is stopped and the supervisor forgets it");
    }
}
