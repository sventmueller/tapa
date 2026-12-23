//! Guards that end a window's state set for longer than one call, also when a panic caught by `guarded` unwinds past
//! the step that set it.

use std::cell::Cell;

use ide_ui_common::workspace_host::WindowId;

#[must_use = "the flag is lowered as soon as this drops"]
pub(super) struct Lowers<'a>(Option<&'a Cell<bool>>);

impl<'a> Lowers<'a> {
    pub(super) fn new(flag: &'a Cell<bool>) -> Self {
        Self(Some(flag))
    }

    /// Leaves the flag raised, as a later step lowers it.
    pub(super) fn keep(mut self) {
        self.0 = None;
    }
}

impl Drop for Lowers<'_> {
    fn drop(&mut self) {
        if let Some(flag) = self.0 {
            flag.set(false);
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
    fn a_flag_is_lowered_when_dropped_also_by_a_panic_and_stays_when_kept() {
        let flag = Cell::new(true);
        drop(Lowers::new(&flag));
        assert!(!flag.get());
        flag.set(true);
        Lowers::new(&flag).keep();
        assert!(flag.get());
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _lowers = Lowers::new(&flag);
            panic!("a step failed");
        }));
        assert!(unwound.is_err());
        assert!(
            !flag.get(),
            "a panic leaves nothing raised that would stop the windows being stored"
        );
    }
}
