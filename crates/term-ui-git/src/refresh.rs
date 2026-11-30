//! The Git panel's controller for what it shows: building it for a workspace, reading git on the git lane when the
//! folder changed, handing the result to the model and bringing the views in line.

use std::path::Path;
use std::time::Duration;

use term_git::{Git, Policy, Status, StatusOptions, Untracked};

use super::model::{Loaded, Model, Phase, RowKey, Section, Start};
use super::panel::{GitPanel, with_panel};
use super::text::{Problem, problem};
use super::work;
use term_ui::kit::main_after;
use term_ui::workspace_host::{Trust, Workspace};

/// How long changes on disk gather before the panel reads git again.
const DEBOUNCE: Duration = Duration::from_millis(300);

/// How often the ages of the commits on view are said again.
const AGE_INTERVAL: Duration = Duration::from_secs(60);

/// What the panel and its diffs ask `git status` for: an untracked folder as one entry, as `git status` itself shows
/// it, rather than every file below it. Git's own `status.showUntrackedFiles=no` is not followed, since "Alle
/// vormerken" stages untracked files all the same.
pub(crate) const STATUS: StatusOptions = StatusOptions {
    untracked: Untracked::Folders,
    ignored: false,
};

impl GitPanel {
    /// The panel of `workspace`, built for its base path the first time and reading the repository from then on.
    pub(crate) fn attach(workspace: &Workspace) -> Option<objc2::rc::Retained<GitPanel>> {
        if let Some(panel) = crate::host::state().panels.of(*workspace) {
            return Some(panel);
        }
        let root = workspace.project_root()?;
        let root = root.canonicalize().unwrap_or(root);
        let panel = GitPanel::new(workspace.mtm(), workspace, root);
        crate::host::state().panels.insert(panel.id(), panel.clone());
        panel.start_refresh();
        Some(panel)
    }

    /// How git may treat the workspace's repository: neutralised unless the user trusts the workspace (E21, E22).
    pub(crate) fn policy(&self) -> Policy {
        self.controller()
            .map_or(Policy::Untrusted, |workspace| policy_of(&workspace))
    }

    /// The trust in the workspace changed: the repository is found again under the new policy before git runs there.
    pub(crate) fn trust_changed(&self) {
        let mut state = self.state();
        if state.repo.as_ref().is_some_and(|repo| repo.policy() != self.policy()) {
            state.repo = None;
        }
        drop(state);
        if let Some(ui) = self.ui() {
            ui.untrusted.setHidden(self.policy() == Policy::Trusted);
        }
        self.start_refresh();
    }

    /// Says the ages of the commits again every `AGE_INTERVAL` while the panel shows; the timer stops with the first
    /// turn that finds it out of view, and its coming into view starts it again.
    pub(crate) fn schedule_ages(&self) {
        let id = self.id();
        main_after(AGE_INTERVAL, move || {
            with_panel(id, |panel| {
                if panel.refresh_ages() {
                    panel.schedule_ages();
                } else {
                    panel.stop_ages();
                }
            });
        });
    }

    /// Reloads the commit rows, whose views compute their age when they are made; whether the panel shows.
    pub(crate) fn refresh_ages(&self) -> bool {
        let Some(ui) = self.ui() else { return false };
        let page = &ui.page;
        let showing = page.window().is_some_and(|w| w.isVisible()) && !page.isHiddenOrHasHiddenAncestor();
        if !showing {
            return false;
        }
        if !self.read().model.commits.is_empty() {
            let item = self.item_for(&RowKey::Section(Section::Commits));
            // SAFETY: The item is one the data source hands to this view, kept alive by the panel.
            unsafe { ui.outline.reloadItem_reloadChildren(Some(&item), true) };
        }
        true
    }

    /// Something changed on disk: git is read again where the panel or its branch shows, else once it does.
    pub(crate) fn changed(&self) {
        if self.on_view() {
            self.schedule_refresh();
        } else {
            self.mark_unread();
        }
    }

    /// Reads git again once changes on disk have settled.
    pub(crate) fn schedule_refresh(&self) {
        if self.state().schedule_refresh() {
            let id = self.id();
            main_after(DEBOUNCE, move || with_panel(id, GitPanel::start_refresh));
        }
    }

    /// Reads git now, or right after the read that is running.
    pub(crate) fn start_refresh(&self) {
        let start = self.state().start_refresh();
        let limit = match start {
            Start::Queued => return,
            Start::Read { limit } => limit,
        };
        let root = self.root().to_path_buf();
        let policy = self.policy();
        let id = self.id();
        let queued = work::local(
            move || load(&root, policy, limit),
            move |loaded| with_panel(id, |p| p.loaded(loaded)),
        );
        if !queued {
            self.state().refresh_not_started();
            self.schedule_refresh();
        }
    }

    fn loaded(&self, loaded: Option<Loaded>) {
        let again = self.state().refresh_finished();
        let loaded =
            loaded.unwrap_or_else(|| Loaded::Failed(Problem::plain(splat_i18n::t("Git ist unerwartet abgebrochen."))));
        let changed = self.state().apply(loaded);
        if changed {
            self.show_phase();
        }
        if again {
            self.schedule_refresh();
        }
        super::diff::refresh_for(self.root());
    }

    /// Puts every view in line with the state, as far as they are built, and the toolbars and the sidebar's count.
    pub(crate) fn show_phase(&self) {
        let (phase, count) = {
            let state = self.read();
            (state.phase.clone(), state.model.changed_files())
        };
        if let Some(ui) = self.ui() {
            ui.show_phase(self, &phase);
            ui.untrusted.setHidden(self.policy() == Policy::Trusted);
        }
        if phase == Phase::Ready && self.ui().is_some() {
            self.update_header();
            self.reload_outline();
            self.update_busy();
            self.update_banner();
            self.update_problem();
        }
        self.refresh_toolbar();
        if let Some(controller) = self.controller() {
            crate::host::host().set_change_count(controller.id(), count);
        }
    }

    /// Shows `problem` above the list, or hides it.
    pub(crate) fn set_problem(&self, problem: Option<Problem>) {
        self.state().problem = problem;
        self.update_problem();
    }

    fn update_problem(&self) {
        let problem = self.read().problem.clone();
        if let Some(ui) = self.ui() {
            ui.show_problem(problem.as_ref());
        }
    }

    pub(crate) fn report(&self, error: &term_git::Error) {
        if matches!(error, term_git::Error::Cancelled) {
            return;
        }
        let problem = problem(error);
        let hook = problem.hook;
        self.set_problem(Some(problem));
        if hook {
            self.show_problem_output();
        }
    }
}

/// Everything the panel shows, with up to `limit` commits, read on the git lane under `policy`, and its rows and graph.
fn load(root: &Path, policy: Policy, limit: usize) -> Loaded {
    let Some(git) = work::git() else { return Loaded::NoGit };
    read(&git, root, policy, limit)
}

fn read(git: &Git, root: &Path, policy: Policy, limit: usize) -> Loaded {
    if git.program().is_none() {
        return Loaded::NoGit;
    }
    let repo = match git.discover(root, policy) {
        Ok(repo) => repo,
        Err(term_git::Error::NotARepository { .. }) => return Loaded::NotRepository,
        Err(term_git::Error::GitMissing) => return Loaded::NoGit,
        Err(error) => return Loaded::Failed(problem(&error)),
    };
    let status = match repo.status(STATUS) {
        Ok(status) => status,
        Err(error) => return Loaded::Failed(problem(&error)),
    };
    let branches = repo.branches().unwrap_or_default();
    let log = repo
        .history(limit, status.branch.upstream.as_deref())
        .unwrap_or_default();
    let operation = repo.operation().unwrap_or(None);
    let model = Box::new(Model::new(&status, log, repo.stashes().unwrap_or_default(), limit));
    // The rows hold what the panel shows; the entries, which a large tree has by the thousand, stay off the main thread.
    let status = Status {
        entries: Vec::new(),
        ..status
    };
    Loaded::Ready {
        stash_apply: repo.stash_apply().unwrap_or(None).map(Box::new),
        repo,
        status: Box::new(status),
        branches,
        model,
        operation,
    }
}

/// How git may treat the repositories of `workspace`: neutralised unless the user trusts it (E21, E22); a closed
/// workspace counts as untrusted.
pub(crate) fn policy_of(workspace: &Workspace) -> Policy {
    if workspace.load().is_some_and(|w| w.is_trusted()) {
        Policy::Trusted
    } else {
        Policy::Untrusted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_untracked_folder_is_one_row_however_many_files_it_holds() {
        let scratch = term_base::testing::scratch("git-panel-untracked");
        let root = scratch.join("repo");
        let home = scratch.join("home");
        std::fs::create_dir_all(root.join("node_modules/a/b")).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        let environment = vec![
            ("PATH".to_string(), "/usr/bin:/bin".to_string()),
            ("HOME".to_string(), home.to_string_lossy().into_owned()),
            ("GIT_CONFIG_GLOBAL".to_string(), "/dev/null".to_string()),
            ("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()),
        ];
        let made = std::process::Command::new("/usr/bin/git")
            .args(["init", "--quiet"])
            .current_dir(&root)
            .env_clear()
            .envs(environment.clone())
            .status()
            .unwrap();
        assert!(made.success());
        for n in 0..50 {
            std::fs::write(root.join(format!("node_modules/a/b/{n}.js")), "x").unwrap();
        }
        std::fs::write(root.join("top.txt"), "x").unwrap();
        let git = Git::new(&term_process::Supervisor::new(), environment);
        let Loaded::Ready { model, .. } = read(&git, &root, Policy::Untrusted, 10) else {
            panic!("the panel did not read the repository");
        };
        let rows: Vec<&Path> = model.changes.iter().map(|row| row.path()).collect();
        assert_eq!(rows, [Path::new("node_modules/"), Path::new("top.txt")]);
        assert!(model.changes[0].is_folder() && !model.changes[1].is_folder());
    }
}
