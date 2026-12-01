//! What the four agent sessions share (E21): the [`AgentSession`] trait the driver in `term-agents` calls without
//! asking which path it drives, the [`Core`] of every session's life (its process under the supervisor, the thread
//! behind the state lock, the events and one end, also after a panic), the [`Event`] each session tells and the
//! user's answers, and the helpers each protocol needs alike: the bounded writer to an agent's input, reading its
//! output by lines, `--version`, unified diffs and attachments as text.
//!
//! One panic policy holds for every path: a panic of the one who hears an event is caught and reported through
//! `term_base::diag::report`, and costs that event, not the session. Locks are taken with
//! `term_base::LockIgnoringPoison`.

#![forbid(unsafe_code)]

pub mod answer;
pub mod attach;
pub mod core;
pub mod diff;
pub mod event;
pub mod lines;
pub mod reply;
pub mod session;
pub mod version;
pub mod writer;

pub use answer::{Choice, PermissionAnswer, PlanAnswer};
pub use core::{Core, END_GRACE, Ending, SessionState, StartError, Started, spawn};
pub use event::{Event, Failure, FailureKind};
pub use session::{AgentSession, SendFailure, unsupported};
pub use version::Version;
pub use writer::{WriteError, Writer};
