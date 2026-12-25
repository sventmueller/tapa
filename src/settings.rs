//! What the settings window needs of the app, and the window for the rest of it.

use std::path::PathBuf;
use std::rc::Rc;

use objc2::MainThreadMarker;
use term_config::theme::Themes;
use term_config::{Config, Warning};
#[cfg(feature = "appkit-tests")]
pub(crate) use term_ui_settings::Pane;
pub(crate) use term_ui_settings::{action_title, apply, config_changed, escape, handles, is_key};
#[cfg(feature = "selftest")]
pub(crate) use term_ui_settings::{installs_pane, ns_window, scroll_to_end, size_state};

use crate::state::{app, try_app};

struct AppHost;

impl term_ui_settings::Host for AppHost {
    fn extensions(&self) -> Rc<ide_ui_extensions::State> {
        Rc::clone(&app().extensions)
    }

    fn config(&self) -> Rc<Config> {
        app().config()
    }

    fn config_path(&self) -> PathBuf {
        app().config_path.clone()
    }

    fn reload(&self) {
        crate::state::reload();
    }

    fn warnings(&self) -> Vec<Warning> {
        app().warnings.borrow().clone()
    }

    fn themes(&self) -> Rc<Themes> {
        app().themes.borrow().clone()
    }

    fn open_file(&self) {
        crate::open::settings();
    }

    fn agents_changed(&self) {
        crate::window::follow_agent_buttons();
    }

    fn rule_folders(&self) -> Vec<PathBuf> {
        let open: Vec<PathBuf> = try_app()
            .map(|app| {
                app.windows()
                    .iter()
                    .flat_map(|window| window.workspaces())
                    .map(|workspace| workspace.base.clone())
                    .collect()
            })
            .unwrap_or_default();
        crate::agent::rule_folders()
            .into_iter()
            .chain(open)
            .chain(crate::recent::folders())
            .collect()
    }

    fn offers_iphone(&self) -> bool {
        crate::companion::available()
    }

    fn confirm(&self, mtm: MainThreadMarker, message: &str, detail: &str, confirm: &str) -> bool {
        crate::quit::confirm(mtm, message, detail, confirm)
    }

    #[cfg(feature = "dictation")]
    fn dictation_choices(&self, config: &term_config::Dictation) -> lowspeak::dictation::Choices {
        crate::dictation::on::choices(config)
    }

    #[cfg(feature = "dictation")]
    fn offers_lowspeak(&self, lowspeak: &lowspeak::dictation::Choices) -> bool {
        crate::dictation::on::lowspeak_offer(lowspeak)
    }

    #[cfg(feature = "dictation")]
    fn answered_lowspeak_offer(&self) {
        crate::dictation::on::answered_offer();
    }
}

/// Once, before the menus are built: the window's host and the sync's, which writes through the window's writer.
pub(crate) fn install() {
    term_ui_settings::install(&AppHost);
    term_config_sync::install(term_config_sync::Host {
        config_path: || try_app().map(|app| app.config_path.clone()),
        apply: |change| apply(change).map_err(|error| ide_core::explain::Explained::of(&error)),
    });
}

pub(crate) fn show() {
    term_ui_settings::show(app().mtm);
}

pub(crate) fn show_agents() {
    term_ui_settings::show_agents(app().mtm);
}

#[cfg(feature = "selftest")]
pub(crate) fn show_pane(id: &str) -> bool {
    term_ui_settings::show_pane(app().mtm, id)
}
