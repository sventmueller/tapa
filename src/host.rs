//! What the crates ask of the app (E3), answered from its state.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use ide_core::Spawner;
use ide_core::explain::Explained;
use ide_terminal_config::Config;
use ide_ui_common::workspace_host::WindowId;
use ide_ui_terminal::{Change, Opened};
use term_config::theme::Themes;

use crate::state::{app, try_app};

pub(crate) struct AppHost;

impl ide_ui_terminal::StateHost for AppHost {
    fn state(&self) -> Rc<ide_ui_terminal::State> {
        app().views.clone()
    }
    fn try_state(&self) -> Option<Rc<ide_ui_terminal::State>> {
        try_app().map(|app| app.views.clone())
    }
}

impl ide_ui_terminal::SettingsHost for AppHost {
    fn config(&self) -> Rc<Config> {
        app().terminal_config()
    }
    fn themes(&self) -> Rc<Themes> {
        app().themes.borrow().clone()
    }
    fn switch_off(&self, path: &[&str]) {
        let written = crate::settings::apply(|doc| {
            let key = term_config::key::named(&path.join("."))
                .ok_or_else(|| Explained(format!("no setting {}", path.join("."))))?;
            doc.set(key, false);
            Ok(true)
        });
        if let Err(error) = written {
            ide_core::diag::report("switching a setting off", error);
        }
    }
}

impl ide_ui_terminal::SessionsHost for AppHost {
    fn spawner(&self) -> Arc<dyn Spawner> {
        app().processes.clone()
    }
    fn image_budget(&self) -> Option<ide_terminal::graphics::ImageBudget> {
        try_app().map(|app| app.views.image_budget().clone())
    }
    fn defer(&self, key: ide_ui_common::defer::Key, job: Box<dyn FnOnce()>) {
        crate::defer::hand_in(key, job);
    }
}

impl ide_ui_terminal::EventsHost for AppHost {
    fn opened(&self, window: WindowId, what: Opened) {
        match what {
            Opened::Url(url) => crate::open::url(&url),
            Opened::File { path, .. } => {
                let workspace = app().window(window).and_then(|window| window.selected_workspace());
                match workspace
                    .as_ref()
                    .and_then(|workspace| Some((workspace, workspace.remote_machine()?)))
                {
                    Some((workspace, remote)) => {
                        crate::remote::open_in_copy(&remote, workspace.id, &path);
                    }
                    None => crate::open::file(&path),
                }
            }
            Opened::TerminalHere(folder) => {
                if let Some(window) = app().window(window) {
                    window.new_tab_in(Some(folder));
                }
            }
            Opened::ClosePane(view) => {
                if let Some(window) = app().window(window) {
                    window.close_view(view);
                }
            }
        }
    }
    fn changed(&self, view: u64, change: Change) {
        let Some(app) = try_app() else { return };
        if let Some(window) = app.window_of_view(view) {
            window.session_changed(view, change);
        }
    }
}

impl ide_ui_terminal::SuggestHost for AppHost {
    fn suggest(&self, view: u64, prefix: &str) -> Option<String> {
        let app = try_app()?;
        if !app.config().input.suggestions {
            return None;
        }
        let context = app.window_of_view(view)?.context(view)?;
        let history = app.history.borrow();
        if prefix.is_empty() {
            history.next_command(&context)
        } else {
            history.suggest(prefix, &context)
        }
    }
    fn context(&self, view: u64) -> Option<ide_suggest::Context> {
        let app = try_app()?;
        if !app.config().input.suggestions {
            return None;
        }
        app.window_of_view(view)?.context(view)
    }
}

impl ide_ui_terminal::MenuHost for AppHost {}

impl ide_ui_terminal::PortsHost for AppHost {
    fn port_holder(&self, port: u16, answer: Box<dyn FnOnce(Option<ide_ui_terminal::PortHolder>)>) {
        crate::port_holder::find(port, answer);
    }
}

pub(crate) fn home() -> PathBuf {
    ide_core::home()
}
