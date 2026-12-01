//! What the self-test reads from and does with the parts of `source.rs`, kept out of its production code.

use std::rc::Rc;

#[allow(
    unused_imports,
    reason = "the parts moved here use only some of their module's names"
)]
use super::*;
use crate::driven::{Driven, Sessions};

/// A replay into `thread` in the registry `sessions`, as the self-test plays it; its first batch is the thread the
/// tab already shows, so it is not taken in again.
pub(crate) fn replay(sessions: &Rc<dyn Sessions>, thread: Thread) -> Option<Source> {
    let cwd = thread.cwd().to_path_buf();
    let launch = term_agents::Launch::new(
        term_agents::stand_in::replay_path(thread),
        cwd,
        Vec::new(),
        term_agents::UserChoices::default(),
    );
    match Driven::start(sessions, launch) {
        Ok((driven, _first)) => Some(Source::Session(driven)),
        Err(error) => {
            crate::common::diag::report("playing a recording", error);
            None
        }
    }
}

impl Source {
    /// Plays recorded lines into the replay; what changed, with the thread then.
    pub(crate) fn feed(&mut self, lines: &str) -> (Vec<term_thread::Change>, Option<std::sync::Arc<Thread>>) {
        match self.tab_session() {
            Some(driven) => driven.feed(lines),
            None => (Vec::new(), self.snapshot().map(std::sync::Arc::new)),
        }
    }
}
