//! What a window goes through from opening to closing, and guards that end a step of it, also when a panic caught by
//! `guarded` unwinds past the step.

use std::cell::Cell;

use ide_ui_common::workspace_host::WindowId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    Open,
    /// Tabs come back from what was stored and stay off screen until all are there.
    Restoring,
    /// It shows, but workspaces behind still wait for their agents, files and pages. Nothing is stored before they came
    /// back, so that a quit before keeps them.
    Hosting,
    /// For good, so that tabs closing with the window do not close it again.
    Closing,
}

/// Has a window in one stage until this drops, and in another from then on. A window that closes stays closing.
#[must_use = "the stage ends as soon as this drops"]
pub(super) struct During<'a> {
    stage: &'a Cell<Stage>,
    own: Stage,
    then: Stage,
}

impl<'a> During<'a> {
    pub(super) fn new(stage: &'a Cell<Stage>, own: Stage, then: Stage) -> Self {
        if stage.get() != Stage::Closing {
            stage.set(own);
        }
        Self { stage, own, then }
    }

    /// Leaves the stage as it is, as a later step ends it.
    pub(super) fn keep(mut self) {
        self.then = self.own;
    }
}

impl Drop for During<'_> {
    fn drop(&mut self) {
        if self.stage.get() == self.own {
            self.stage.set(self.then);
        }
    }
}

/// Forgets the closing window of this id once dropped, so that a step of the closing that fails leaves no window
/// behind that the app takes for open.
pub(super) struct Forgets(pub(super) WindowId);

impl Drop for Forgets {
    fn drop(&mut self) {
        if let Some(app) = crate::state::try_app() {
            app.forget_window(self.0);
        }
        ide_core::memory::give_back_soon();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stage_ends_when_dropped_also_by_a_panic_and_stays_when_kept() {
        let stage = Cell::new(Stage::Open);
        let restoring = During::new(&stage, Stage::Restoring, Stage::Open);
        assert_eq!(stage.get(), Stage::Restoring);
        drop(restoring);
        assert_eq!(stage.get(), Stage::Open);
        During::new(&stage, Stage::Hosting, Stage::Open).keep();
        assert_eq!(stage.get(), Stage::Hosting);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _hosting = During::new(&stage, Stage::Hosting, Stage::Open);
            let _restoring = During::new(&stage, Stage::Restoring, Stage::Hosting);
            panic!("a step failed");
        }));
        assert!(unwound.is_err());
        assert_eq!(
            stage.get(),
            Stage::Open,
            "a panic leaves nothing behind that would stop the windows being stored"
        );
    }

    #[test]
    fn a_window_that_closes_stays_closing() {
        let stage = Cell::new(Stage::Open);
        let hosting = During::new(&stage, Stage::Hosting, Stage::Open);
        stage.set(Stage::Closing);
        drop(hosting);
        assert_eq!(stage.get(), Stage::Closing);
        drop(During::new(&stage, Stage::Restoring, Stage::Open));
        assert_eq!(stage.get(), Stage::Closing);
    }
}
