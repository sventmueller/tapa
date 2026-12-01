//! Fetch, pull and push, with progress and cancel: a pull that cannot fast-forward asks how to join the branches, and
//! a pull that a commit asked for is followed by a push.

use std::cell::Cell;

use splat_i18n::t;
use term_git::{Error, PullMode, PullOptions, Repository};

use super::model::Task;
use super::panel::{GitPanel, with_panel};
use super::text::Problem;
use super::{sheets, work};

#[derive(Default)]
pub(crate) struct Remote {
    /// Whether a push follows the pull that runs.
    push_after_pull: Cell<bool>,
}

impl Remote {
    /// Fetches, pulls or pushes.
    pub(crate) fn run(&self, panel: &GitPanel, task: Task) {
        self.start(panel, task, PullMode::default());
    }

    /// What follows a commit: a push for `Task::Push`, a pull and then a push for `Task::Pull`.
    pub(crate) fn after_commit(&self, panel: &GitPanel, task: Task) {
        self.push_after_pull.set(task == Task::Pull);
        self.run(panel, task);
    }

    /// Runs `task`, which talks to the remote; a pull joins diverged branches as `mode` says.
    fn start(&self, panel: &GitPanel, task: Task, mode: PullMode) {
        let Some(repo) = panel.repo() else { return };
        let cancel = term_git::Cancel::new();
        if !panel.begin(task, Some(cancel.clone())) {
            return;
        }
        let id = panel.id();
        let has_upstream = panel.read().branch.upstream.is_some();
        work::long(
            move || {
                let mut progress = super::progress::sink(id);
                match task {
                    Task::Fetch => repo.fetch(&term_git::FetchOptions::default(), &mut progress, &cancel),
                    Task::Pull => {
                        let options = PullOptions {
                            mode,
                            ..PullOptions::default()
                        };
                        repo.pull(&options, &mut progress, &cancel)
                    }
                    _ => push(&repo, has_upstream, &mut progress, &cancel),
                }
            },
            move |result| with_panel(id, |panel| panel.remote().pull_done(panel, task, result)),
        );
    }

    /// A pull that cannot fast-forward asks how to join the branches instead of only saying so.
    fn pull_done(&self, panel: &GitPanel, task: Task, result: Option<term_git::Result<()>>) {
        let diverged = matches!(result, Some(Err(Error::NotFastForward { .. })));
        let window = panel.controller().and_then(|c| c.window());
        let (true, Task::Pull, Some(window)) = (diverged, task, window) else {
            self.done(panel, result);
            return;
        };
        panel.end();
        let id = panel.id();
        sheets::pull_mode(&window, move |mode| {
            with_panel(id, |panel| match mode {
                Some(mode) => panel.remote().start(panel, Task::Pull, mode),
                None => {
                    panel.remote().push_after_pull.set(false);
                    panel.start_refresh();
                }
            });
        });
    }

    /// A git command that may take minutes is over: a pull that a commit asked for is followed by its push; else the
    /// problem shows, if any, and git is read again.
    pub(crate) fn done(&self, panel: &GitPanel, result: Option<term_git::Result<()>>) {
        panel.end();
        let push = self.push_after_pull.take();
        if push && matches!(result, Some(Ok(()))) {
            self.run(panel, Task::Push);
            return;
        }
        match result {
            Some(Ok(())) | Some(Err(Error::Cancelled)) => {}
            Some(Err(error)) => panel.report(&error),
            None => panel.set_problem(Some(Problem::plain(t("Git ist unerwartet abgebrochen.")))),
        }
        panel.start_refresh();
    }
}

/// Pushes the branch; one without an upstream goes to `origin`, or the only remote, and gets it as its upstream.
fn push(
    repo: &Repository,
    has_upstream: bool,
    progress: &mut dyn FnMut(&term_git::Progress),
    cancel: &term_git::Cancel,
) -> term_git::Result<()> {
    let mut options = term_git::PushOptions::default();
    if !has_upstream {
        let remotes = repo.remotes()?;
        let remote = remotes
            .iter()
            .find(|r| r.name == "origin")
            .or_else(|| remotes.first())
            .ok_or_else(|| Error::NoUpstream { output: String::new() })?;
        options = term_git::PushOptions {
            remote: Some(remote.name.clone()),
            refspec: Some("HEAD".into()),
            set_upstream: true,
        };
    }
    repo.push(&options, progress, cancel).map(drop)
}
