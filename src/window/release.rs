//! The windows of a workspace that stayed off screen go (E20): after `AWAY` its tab windows become what the restore
//! keeps of a tab whose window is not built yet, and showing the workspace again builds them anew at the same place.
//! The tabs' views stay with the tabs, so what runs in them keeps running.

use std::rc::Rc;
use std::time::Duration;

use super::Window;
use super::frame::TabWindow;
use super::restore::RestoredFrame;
use crate::state::try_app;

/// How long the windows of a workspace off screen stay built; rebuilding costs about 65 ms per tab window, which a
/// workspace switched to now and then should not pay.
const AWAY: Duration = Duration::from_secs(15 * 60);

impl Window {
    /// The windows of workspace `id` left the screen; they go once it has stayed away for `AWAY`.
    pub(super) fn went_away(&self, id: u64) {
        let token = self.next_away.get() + 1;
        self.next_away.set(token);
        self.away.borrow_mut().insert(id, token);
        let window = self.id();
        term_base::main_after(away(), move || {
            if let Some(window) = try_app().and_then(|app| app.window(window)) {
                window.release_if_away(id, token);
            }
        });
    }

    /// Workspace `id` shows again, so its windows stay.
    pub(super) fn came_back(&self, id: u64) {
        self.away.borrow_mut().remove(&id);
    }

    fn release_if_away(&self, id: u64, token: u64) {
        let still_away = self.away.borrow().get(&id) == Some(&token);
        let selected = self.selected_workspace().is_some_and(|workspace| workspace.id == id);
        if !still_away || selected || self.closing.get() || self.is_quick() || crate::quit::left() {
            return;
        }
        self.away.borrow_mut().remove(&id);
        self.sync_order();
        let gone: Vec<Rc<TabWindow>> = self
            .frames
            .borrow()
            .iter()
            .filter(|frame| frame.workspace == id && !frame.is_shown())
            .cloned()
            .collect();
        if gone.is_empty() {
            return;
        }
        for frame in gone {
            self.release(&frame);
        }
        term_base::memory::give_back_soon();
    }

    /// Lets go of `frame`, a window off screen, keeping what builds it again.
    fn release(&self, frame: &TabWindow) {
        self.frames.borrow_mut().retain(|own| own.tab != frame.tab);
        self.restored_frames
            .borrow_mut()
            .insert(frame.tab, RestoredFrame::of(frame));
        if self.last_key.get() == Some(frame.tab) {
            self.last_key.set(None);
        }
        frame.release();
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
