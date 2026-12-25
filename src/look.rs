//! The look of every window as the settings and macOS ask for it, and the `Host` of the settings both apps share.

use std::time::Duration;

use ide_ui_common::appearance::{self, Wish};
use ide_ui_extensions::Shop;
use objc2::MainThreadMarker;
use term_config::{Appearance, Config, key};

use crate::state::{app, try_app};

/// How long git waits for the login shell's environment.
const SHELL: Duration = Duration::from_secs(10);

struct AppHost;

/// Dresses the app as it starts, before any window opens, and has it follow macOS from then on.
pub(crate) fn start(mtm: MainThreadMarker) {
    ide_ui_extensions::install(&AppHost);
    app().extensions.open(Shop::shared(environment), mtm);
    again();
    app().extensions.keep(appearance::follow(mtm, again));
    app().extensions.keep([ide_ui_icons::on_change(mtm, || {
        for window in app().windows() {
            window.refresh();
        }
    })]);
}

fn environment() -> Vec<(String, String)> {
    crate::agent::env::environment(SHELL).unwrap_or_default()
}

/// Dresses the app as the settings say now.
pub(crate) fn again() {
    if let Some(app) = try_app() {
        let wish = wish(&app.config());
        app.extensions.remember(&wish.choice);
        dress(&wish);
    }
}

fn dress(wish: &Wish) {
    let app = app();
    app.extensions.dress(app.mtm, wish);
}

fn wish(config: &Config) -> Wish {
    Wish {
        dark: match config.window.appearance {
            Appearance::System => None,
            Appearance::Light => Some(false),
            Appearance::Dark => Some(true),
        },
        choice: config.look.choice(),
        transparency: config.look.transparency(),
    }
}

impl ide_ui_extensions::Host for AppHost {
    fn wish(&self) -> Wish {
        wish(&app().config())
    }

    fn store(&self, wish: &Wish) -> bool {
        let appearance = match wish.dark {
            None => Appearance::System,
            Some(false) => Appearance::Light,
            Some(true) => Appearance::Dark,
        };
        let look = term_config::Look::of(&wish.choice, wish.transparency);
        let written = crate::settings::apply(|doc| {
            doc.set(key::WINDOW_APPEARANCE, appearance.id());
            doc.set(key::LOOK_THEMED, look.themed);
            doc.set(key::LOOK_THEME, look.theme.as_str());
            doc.set(key::LOOK_FOLLOW_SYSTEM, look.follow_system);
            doc.set(key::LOOK_LIGHT, look.light.as_str());
            doc.set(key::LOOK_DARK, look.dark.as_str());
            doc.set(key::LOOK_RAISE_FAINT, look.raise_faint);
            doc.set(key::LOOK_ICONS, look.icons.as_str());
            doc.set(key::LOOK_TRANSPARENCY, i64::from(look.transparency));
            doc.set(key::LOOK_CONTENT_TRANSPARENCY, i64::from(look.content_transparency));
            Ok(true)
        });
        if let Err(error) = &written {
            ide_core::diag::report("the look's settings", error);
        }
        written.is_ok()
    }

    fn show(&self, wish: &Wish) {
        dress(wish);
    }

    fn open_look(&self) {
        term_ui_settings::show_pane(app().mtm, "appearance");
    }

    fn open_extensions(&self) {
        term_ui_settings::show_pane(app().mtm, "extensions");
    }
}
