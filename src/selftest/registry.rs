//! The self-test's steps, listed in `table.rs`, which `cargo xtask selftest-docs` reads to write them into CLAUDE.md.

use std::cell::RefCell;

use term_config::Action;

use super::{
    accessibility, agent, agent_install, basic, browser, checks, dictation, editor_git, files, looks, memory_rounds,
    menus, modal, mouse, preview, remote, steps, switching, wheel, workspace,
};

/// Hands the run to the next step.
pub(super) type Done = Box<dyn FnOnce() + Send>;

#[derive(Clone, Copy)]
pub(super) enum Run {
    /// The runner goes on once the app settled.
    Act(fn(&str)),
    /// Only prints what it sees, so that `expectout:` may run it again until its output holds the text.
    Probe(fn(&str)),
    /// Calls `Done` itself once it is over.
    Then(fn(&str, Done)),
    /// Keeps the output and the probe of the step before it.
    Check(fn(&str, Done)),
}

/// Its group and help are only for `cargo xtask selftest-docs`.
pub(super) struct Step {
    pub(super) usage: &'static str,
    pub(super) run: Run,
}

impl Step {
    pub(super) fn stem(&self) -> &'static str {
        self.usage.split_once(':').map_or(self.usage, |(stem, _)| stem)
    }

    fn bare(&self) -> bool {
        !self.usage.contains(':')
    }
}

macro_rules! steps {
    ($($group:literal { $($usage:literal => $run:expr, $help:literal;)* })*) => {
        pub(super) static STEPS: &[Step] = &[$($(Step { usage: $usage, run: $run },)*)*];
    };
}

include!("table.rs");

pub(super) fn find(text: &str) -> Option<(&'static Step, &str)> {
    match text.split_once(':') {
        Some((stem, argument)) => STEPS
            .iter()
            .find(|step| step.stem() == stem)
            .map(|step| (step, argument)),
        None => STEPS
            .iter()
            .find(|step| step.stem() == text && (step.bare() || action(text).is_none()))
            .map(|step| (step, "")),
    }
}

fn action(name: &str) -> Option<Action> {
    Action::ALL.iter().copied().find(|action| action.name() == name)
}

pub(super) fn perform_action(name: &str) -> bool {
    let found = action(name);
    if let Some(action) = found {
        crate::menu::perform(action);
    }
    found.is_some()
}

pub(super) fn run_now(text: &str) -> bool {
    match find(text) {
        Some((step, argument)) => match step.run {
            Run::Act(run) | Run::Probe(run) => {
                run(argument);
                true
            }
            Run::Then(_) | Run::Check(_) => false,
        },
        None => perform_action(text),
    }
}

pub(super) type Probe = (fn(&str), String);

thread_local! {
    static PROBE: RefCell<Option<Probe>> = const { RefCell::new(None) };
}

pub(super) fn set_probe(probe: Option<Probe>) {
    PROBE.with(|slot| *slot.borrow_mut() = probe);
}

pub(super) fn rerun_probe() -> bool {
    let probe = PROBE.with(|slot| slot.borrow().clone());
    let known = probe.is_some();
    if let Some((run, argument)) = probe {
        run(&argument);
    }
    known
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stem_is_its_own() {
        let mut seen = std::collections::HashSet::new();
        for step in STEPS {
            assert!(seen.insert(step.stem()), "two steps are called {}", step.stem());
        }
    }

    #[test]
    fn usages_are_well_formed() {
        for step in STEPS {
            let stem = step.stem();
            assert!(
                !stem.is_empty() && stem.chars().all(|c| c.is_ascii_lowercase()),
                "{} has no plain word before its colon",
                step.usage
            );
        }
    }

    #[test]
    fn no_step_hides_an_action() {
        for step in STEPS.iter().filter(|step| step.bare()) {
            assert!(
                action(step.stem()).is_none() || step.stem() == "save",
                "{} hides the action of that name",
                step.usage
            );
        }
    }

    #[test]
    fn every_step_is_found_by_its_usage() {
        for step in STEPS {
            let (found, _) = find(step.usage).unwrap_or_else(|| panic!("{} is not found", step.usage));
            assert_eq!(found.stem(), step.stem());
        }
        assert!(find("copy").is_none(), "copy is the action, copy: the step");
        assert_eq!(find("save").map(|(step, _)| step.stem()), Some("save"));
        assert_eq!(find("mergeall:").map(|(step, _)| step.stem()), Some("mergeall"));
        assert_eq!(find("help").map(|(step, _)| step.stem()), Some("help"));
    }
}
