//! The windows of a workspace that stayed off screen go (E20), at once while memory is short; the tabs' views stay
//! with the tabs, so what runs in them keeps running.

use std::cell::Cell;
use std::time::Duration;

use dispatch2::{DispatchObject, DispatchQueue, DispatchRetained, DispatchSource};
use objc2::MainThreadMarker;

use super::Window;

/// How long the windows of a workspace off screen stay built; rebuilding costs about 65 ms per tab window, which a
/// workspace switched to now and then should not pay.
const AWAY: Duration = Duration::from_secs(15 * 60);

impl Window {
    pub(super) fn went_away(&self, id: u64) {
        let departure = self.away.borrow_mut().went(id);
        let window = self.id();
        ide_core::main_after(away(), move || {
            if let Some(window) = crate::window::by_id(window) {
                window.release_if_away(id, departure);
            }
        });
    }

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
        ide_core::memory::give_back_soon();
    }
}

/// Lets go of the windows of every workspace off screen now, without waiting for their timers.
fn release_all_away(window: &Window) {
    if window.closing.get() || window.is_quick() || crate::quit::left() {
        return;
    }
    let selected = window.workspaces.selected_id();
    let gone: Vec<_> = window
        .workspaces
        .all()
        .iter()
        .filter(|workspace| Some(workspace.id) != selected)
        .flat_map(|workspace| window.frames.away_of(workspace.id))
        .collect();
    for frame in &gone {
        window.frames.release(frame);
    }
    if !gone.is_empty() {
        ide_core::memory::give_back_soon();
    }
}

thread_local! {
    static PRESSURE: Cell<Option<DispatchRetained<DispatchSource>>> = const { Cell::new(None) };
}

/// Follows the system's reports of memory pressure for the life of the app.
pub(crate) fn watch_memory(_mtm: MainThreadMarker) {
    const WARN: usize = 2;
    const CRITICAL: usize = 4;
    extern "C" fn changed(_: *mut std::ffi::c_void) {
        ide_core::guarded((), memory_short);
    }
    // SAFETY: The type is the system's constant, which takes no handle and these mask bits.
    let source = unsafe {
        DispatchSource::new(
            &raw const dispatch2::_dispatch_source_type_memorypressure as *mut _,
            0,
            WARN | CRITICAL,
            Some(DispatchQueue::main()),
        )
    };
    source.set_event_handler_f(changed);
    source.activate();
    PRESSURE.with(|watch| watch.set(Some(source)));
}

pub(crate) fn memory_short() {
    let Some(app) = crate::state::try_app() else { return };
    for window in app.windows() {
        release_all_away(&window);
    }
}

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
