//! What `term-window-state` needs of the app: where the windows are stored, what they hold and how they open again.

pub(crate) mod sessions;

use std::cell::RefCell;
use std::path::PathBuf;

pub(crate) use ide_restore::{SavedGroup, SavedSession, SavedWindow, SavedWorkspace};
pub(crate) use term_window_state::{
    Budget, changed, pending_rows, prepare, put_rows, reopen, save, save_at_quit, seal_key, take_rows, when_key,
};
use term_window_state::{Collected, Host};

use crate::state::try_app;
use crate::window::Window;

pub(crate) fn install() {
    term_window_state::install(Host {
        folder,
        own_key: || in_test() || std::env::var_os("TAPA_SELFTEST").is_some_and(|_| cfg!(feature = "selftest")),
        enabled: || try_app().is_some_and(|app| app.config().restore.enabled),
        left: || crate::quit::left() || try_app().is_none(),
        collect,
        read: sessions::look_up,
        open: |saved| drop(Window::reopen(saved)),
    });
}

const fn in_test() -> bool {
    cfg!(any(test, feature = "appkit-tests"))
}

pub(crate) fn folder() -> PathBuf {
    if let Some(dir) = std::env::var_os("TAPA_RESTORE_DIR") {
        return PathBuf::from(dir);
    }
    #[cfg(feature = "selftest")]
    if std::env::var_os("TAPA_SELFTEST").is_some()
        && let Some(dir) = std::env::var_os("TAPA_SELFTEST_DIR")
    {
        return PathBuf::from(dir);
    }
    ide_core::data_dir()
}

fn collect() -> Collected {
    let Some(app) = try_app() else { return Collected::NotNow };
    crate::window::store_last_window();
    // Defaults in place of a settings file that cannot be read would store what the user turned off.
    if !app.knows_config() || app.windows().iter().any(|window| window.hosting_later()) {
        return Collected::NotNow;
    }
    let config = app.config();
    if !config.restore.enabled {
        return Collected::Off;
    }
    let lines = config.restore.lines();
    let budget = RefCell::new(Budget::new());
    let windows = app
        .windows()
        .iter()
        .filter(|window| !window.is_quick())
        .filter_map(|window| window.snapshot(lines, &mut budget.borrow_mut()))
        .collect();
    Collected::Windows(windows)
}
