//! The agents pane as the self-test drives it.

use ide_acp::Plan;
use objc2::rc::Retained;

use super::install::{Target, existing};

/// The open agents pane.
pub struct InstallsPane(Retained<Target>);

/// The agents pane, once the window showed it.
pub fn installs_pane() -> Option<InstallsPane> {
    existing().map(InstallsPane)
}

impl InstallsPane {
    /// Opens the window of the registry with what is known of it now.
    pub fn show_register(&self) {
        self.0.show_register_window();
    }

    /// Installs agent `id` by `plan` without the question the button asks first.
    pub fn install(&self, id: &str, name: &str, plan: Plan) {
        self.0.install(id, name, plan, false);
    }

    /// Goes back to the version of agent `id` before.
    pub fn rollback(&self, id: &str) {
        self.0.rollback(id, id);
    }

    /// The pane's agent lines as they read.
    pub fn lines(&self) -> Vec<String> {
        self.0.lines_text()
    }

    /// What the registry's window shows, while it is open.
    pub fn register_lines(&self) -> Option<Vec<String>> {
        super::register::window_text()
    }
}
