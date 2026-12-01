//! What the agent tabs keep of past sessions without Dango's Agents panel: the thread index,
//! the bookmarks and the past sessions of each base path, which the tab's menu and the restored state read.

mod store;

use std::collections::BTreeSet;
use std::path::Path;
use std::time::SystemTime;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSColor, NSTextField, NSView};
use term_thread::ThreadIndex;

use crate::Resume;
use crate::common::util::ns;
pub(crate) use store::{agent_id_of, past_sessions_cached, read_past, record, rename, set_bookmarked};
pub use store::{is_bookmarked, past_session, wait_for_writes};

/// What the main thread keeps of the index and the bookmarks.
#[derive(Default)]
pub(crate) struct AgentPanels {
    store: store::Store,
}

fn with_state<R>(f: impl FnOnce(&AgentPanels) -> R) -> R {
    f(&crate::host::state().agent_panels)
}

/// Shows that the sessions changed: the sidebar reads the workspaces' work again.
fn reload_all() {
    for tab in crate::all() {
        if let Some(controller) = tab.controller() {
            ide_ui_common::workspace_host::Notices::refresh_activity(&controller);
        }
    }
}

define_class!(
    // SAFETY: NSView has no subclassing requirements and `Flipped` does not implement Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "TermAgentFlippedView"]
    pub(crate) struct Flipped;

    impl Flipped {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

/// A view whose origin is at its top, as the document of a scroll view that starts at the top.
pub(crate) fn flipped(mtm: MainThreadMarker) -> Retained<NSView> {
    // SAFETY: NSView's initializer, called once on the newly allocated object.
    let view: Retained<Flipped> = unsafe { msg_send![Flipped::alloc(mtm), init] };
    Retained::into_super(view)
}

/// The head of a section, in small capitals as the sidebar's sections read.
pub(crate) fn section_label(mtm: MainThreadMarker, title: &str) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&ns(&title.to_uppercase()), mtm);
    label.setFont(Some(&crate::style::bold(10.0)));
    label.setTextColor(Some(&NSColor::secondaryLabelColor()));
    label
}

fn bookmarks_file() -> std::path::PathBuf {
    ThreadIndex::default_dir().join("bookmarks.json")
}

fn bookmarks() -> BTreeSet<String> {
    bookmarks_in(&bookmarks_file())
}

fn bookmarks_in(file: &Path) -> BTreeSet<String> {
    term_base::atomic_write::read_json(file)
        .unwrap_or_else(|error| {
            term_base::diag::report("reading the bookmarks", error);
            None
        })
        .unwrap_or_default()
}

/// Writes the bookmarks `marks`.
fn write_bookmarks(marks: &BTreeSet<String>) -> std::io::Result<()> {
    write_bookmarks_to(&bookmarks_file(), marks)
}

/// Writes `marks` as the bookmarks in `file`, unless `file` holds something it could not read as bookmarks.
fn write_bookmarks_to(file: &Path, marks: &BTreeSet<String>) -> std::io::Result<()> {
    term_base::atomic_write::read_json::<BTreeSet<String>>(file)?;
    term_base::atomic_write::write(file, &serde_json::to_vec(marks).unwrap_or_default())
}

/// The sessions of `cwd` that can be resumed, newest first: the index's, then — experimental — those the CLI saved
/// from a terminal. Reads the disk; the main thread takes `past_sessions_cached`.
pub(crate) fn past_sessions(cwd: &Path, limit: usize) -> Vec<(Resume, SystemTime)> {
    term_agents::history::past_sessions(&environment(), cwd, limit)
}

/// The session `session` of `cwd` as `past_sessions` lists it, read without listing the others.
pub(crate) fn find_past_session(index: &ThreadIndex, cwd: &Path, session: &str) -> Option<Resume> {
    term_agents::history::find_past_session(index, &environment(), cwd, session)
}

/// The login shell's environment as far as it is known, which names the CLI's configuration folder.
fn environment() -> Vec<(String, String)> {
    ide_ui_common::workspace_host::environment(std::time::Duration::ZERO)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_replace_the_file_whole_and_leave_no_scratch_file() {
        let dir = term_base::testing::scratch("bookmarks");
        let file = dir.path().join("threads").join("bookmarks.json");
        let first: BTreeSet<String> = ["a".to_string(), "b".to_string()].into();
        write_bookmarks_to(&file, &first).unwrap();
        assert_eq!(bookmarks_in(&file), first);
        let second: BTreeSet<String> = ["c".to_string()].into();
        write_bookmarks_to(&file, &second).unwrap();
        assert_eq!(bookmarks_in(&file), second);
        let names: Vec<_> = std::fs::read_dir(file.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["bookmarks.json"]);
    }

    #[test]
    fn bookmarks_that_do_not_parse_are_kept_and_never_written_over() {
        let dir = term_base::testing::scratch("bookmarks-damaged");
        let file = dir.path().join("bookmarks.json");
        std::fs::write(&file, b"{\"newer\": true}").unwrap();
        assert!(bookmarks_in(&file).is_empty());
        let marks: BTreeSet<String> = ["a".to_string()].into();
        assert!(write_bookmarks_to(&file, &marks).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"{\"newer\": true}");
        assert_eq!(
            std::fs::read(term_base::atomic_write::bad_copy(&file)).unwrap(),
            b"{\"newer\": true}"
        );
    }
}
