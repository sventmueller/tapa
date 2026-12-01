//! The windows of a workspace that stayed off screen go (E20): after `AWAY` its tab windows become what the restore
//! keeps of a tab whose window is not built yet, and showing the workspace again builds them anew at the same place.
//! The tabs' views stay with the tabs, so what runs in them keeps running.

use std::time::Duration;

use super::Window;
use crate::state::try_app;

/// How long the windows of a workspace off screen stay built; rebuilding costs about 65 ms per tab window, which a
/// workspace switched to now and then should not pay.
const AWAY: Duration = Duration::from_secs(15 * 60);

impl Window {
    /// The windows of workspace `id` left the screen; they go once it has stayed away for `AWAY`.
    pub(super) fn went_away(&self, id: u64) {
        let departure = self.away.borrow_mut().went(id);
        let window = self.id();
        term_base::main_after(away(), move || {
            if let Some(window) = try_app().and_then(|app| app.window(window)) {
                window.release_if_away(id, departure);
            }
        });
    }

    /// Lets go of the windows of workspace `id` off screen, as departure `departure` came due, while it is still the
    /// last and the workspace is neither selected nor the window closing.
    fn release_if_away(&self, id: u64, departure: u64) {
        let selected = self.workspaces.selected_id() == Some(id);
        let kept = selected || self.closing.get() || self.is_quick() || crate::quit::left();
        if !self.away.borrow_mut().due(id, departure, kept) {
            return;
        }
        self.sync_order();
        let gone = self.frames.away_of(id);
        if gone.is_empty() {
            return;
        }
        for frame in gone {
            self.frames.release(&frame);
        }
        term_base::memory::give_back_soon();
    }
}

/// `AWAY`, which the self-test shortens with `TAPA_SELFTEST_AWAY_MS`.
fn away() -> Duration {
    #[cfg(feature = "selftest")]
    if let Some(ms) = std::env::var("TAPA_SELFTEST_AWAY_MS")
        .ok()
        .and_then(|ms| ms.parse().ok())
    {
        return Duration::from_millis(ms);
    }
    AWAY
}
