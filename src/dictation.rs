//! Dictation through Lowspeak in the agent composer and the editor, in builds with the feature `dictation`: the
//! crate's host, the settings it reads and the menu action; without the feature the action is never available.

use objc2::MainThreadMarker;

#[cfg(feature = "dictation")]
pub(crate) mod on {
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use ide_core::LockIgnoringPoison;
    use ide_ui_dictation::choices::{Microphone, Stored};
    use ide_ui_dictation::{Refused, Secrets};
    use lowspeak::dictation::Choices;
    use objc2_foundation::NSUserDefaults;
    use term_config::{Action, Dictation};
    use term_seal::secrets::{Keychain, Memory, Remembered, SecretError, SecretStore};

    use crate::state::{app, try_app};

    thread_local! {
        static STATE: Rc<ide_ui_dictation::State> = Rc::new(ide_ui_dictation::State::default());
    }

    /// The `[dictation]` section as the app read it last; lowspeak's threads read it at each start.
    static CONFIG: Mutex<Option<Dictation>> = Mutex::new(None);

    /// The user default that says Lowspeak's choices were offered and the user answered.
    const OFFERED: &str = "DictationLowspeakOffered";

    /// The user default that says the app asked macOS for the Accessibility permission once.
    const ASKED: &str = "DictationAccessibilityAsked";

    pub(super) struct DictationHost;

    impl ide_ui_dictation::Host for DictationHost {
        fn state(&self) -> Rc<ide_ui_dictation::State> {
            STATE.with(Rc::clone)
        }

        fn choices(&self) -> Choices {
            CONFIG
                .lock_ignoring_poison()
                .as_ref()
                .map_or_else(ide_ui_dictation::choices::defaults, choices)
        }

        fn with_fn(&self) -> bool {
            CONFIG
                .lock_ignoring_poison()
                .as_ref()
                .is_none_or(|config| config.with_fn)
        }

        fn permission_asked(&self) -> bool {
            user_default(ASKED)
        }

        fn remember_permission_asked(&self) {
            set_user_default(ASKED);
        }

        fn shortcut(&self) -> String {
            let Some(app) = try_app() else { return String::new() };
            app.bindings()
                .iter()
                .find(|binding| binding.action == Action::ToggleDictation)
                .map(|binding| ide_ui_dictation::written_shortcut(&binding.chord.to_string()))
                .unwrap_or_default()
        }

        fn secrets(&self) -> Arc<dyn Secrets> {
            let store: Arc<dyn SecretStore> = if self.selftest() {
                Arc::new(Memory::default())
            } else {
                Arc::new(Keychain)
            };
            Arc::new(Keys(Remembered::new(store)))
        }

        fn notes_too_short(&self) -> bool {
            true
        }

        fn selftest(&self) -> bool {
            cfg!(feature = "selftest") && std::env::var_os("TAPA_SELFTEST").is_some()
        }
    }

    /// The dictation's keys in the keychain, which the crate waits for only so long.
    struct Keys(Remembered);

    impl Secrets for Keys {
        fn get(&self, account: &str, limit: Option<Duration>) -> Option<Result<Option<String>, Refused>> {
            self.0.get(account, limit).map(|read| read.map_err(refused))
        }

        fn when(&self, account: &str, then: Box<dyn FnOnce() + Send>) {
            self.0.when(account, then);
        }

        fn write(&self, account: &str, secret: Option<&str>, limit: Duration) -> Option<Result<(), Refused>> {
            self.0
                .write(account, secret, limit)
                .map(|written| written.map_err(refused))
        }
    }

    fn refused(error: SecretError) -> Refused {
        Refused {
            reason: error.to_string(),
            explained: splat_i18n::tf("Der Schlüsselbund lehnt ab: {}", &[&error.to_string()]),
        }
    }

    fn user_default(key: &str) -> bool {
        NSUserDefaults::standardUserDefaults().boolForKey(&ide_ui_common::util::ns(key))
    }

    fn set_user_default(key: &str) {
        NSUserDefaults::standardUserDefaults().setBool_forKey(true, &ide_ui_common::util::ns(key));
    }

    /// The choices `config` holds; an empty or unknown name falls back alone to Lowspeak's default.
    pub(crate) fn choices(config: &Dictation) -> Choices {
        Choices::from(&Stored {
            mode: config.mode.clone(),
            local_model: config.local_model.clone(),
            online_model: config.online_model.clone(),
            language: config.language.clone(),
            post_processing: config.post_processing.clone(),
            microphone: Some(Microphone {
                id: config.microphone.clone(),
                name: config.microphone_name.clone(),
            }),
            vocabulary: config.vocabulary.clone(),
        })
    }

    /// The choices of the settings in force.
    pub(crate) fn current() -> Choices {
        ide_ui_dictation::Host::choices(&DictationHost)
    }

    /// Whether Lowspeak's choices wait to be offered: the user never answered, and Lowspeak has some other than its
    /// defaults, which are the app's too.
    pub(crate) fn lowspeak_offer(lowspeak: &Choices) -> bool {
        !user_default(OFFERED) && *lowspeak != ide_ui_dictation::choices::defaults()
    }

    /// Notes that the user answered the offer, which then does not come again; taking the choices over is the
    /// settings' write of their file.
    pub(crate) fn answered_offer() {
        set_user_default(OFFERED);
    }

    /// Takes the settings in force, which the engine reads at the start of each dictation.
    pub(super) fn config_changed() {
        let config = app().config().dictation.clone();
        let with_fn = config.with_fn;
        let before = CONFIG.lock_ignoring_poison().replace(config);
        if before.is_none_or(|old| old.with_fn != with_fn) {
            ide_ui_dictation::fn_setting_changed(with_fn);
        }
        ide_ui_dictation::shortcut_changed();
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// A stored section and what Lowspeak reads of it, names the settings do not know falling back alone.
        #[test]
        fn the_section_gives_lowspeaks_choices_and_the_empty_one_its_defaults() {
            assert_eq!(
                choices(&Dictation::default()),
                ide_ui_dictation::choices::defaults(),
                "an empty microphone is the system's default"
            );
            let choices = choices(&Dictation {
                mode: "local".into(),
                local_model: "telepathy".into(),
                language: "de".into(),
                microphone: "usb".into(),
                microphone_name: "Headset".into(),
                vocabulary: vec!["Postgres".into(), "postgres".into(), "<x>".into()],
                ..Dictation::default()
            });
            let stored = Stored::from(&choices);
            assert_eq!((stored.mode.as_str(), stored.language.as_str()), ("local", "de"));
            assert_eq!(
                stored.local_model,
                Stored::default().local_model,
                "an unknown model falls back alone"
            );
            assert_eq!(stored.microphone.map(|m| m.name).as_deref(), Some("Headset"));
            assert_eq!(stored.vocabulary, ["Postgres", "x"]);
        }
    }
}

/// Before the menus are built: the crate's host, and leaving out macOS's own dictation item of the Edit menu.
pub(crate) fn install() {
    #[cfg(feature = "dictation")]
    {
        ide_ui_dictation::install(&on::DictationHost);
        ide_ui_dictation::prepare();
    }
}

/// After launch: the settings, fn, and releasing the local model when the app quits.
pub(crate) fn launched() {
    #[cfg(feature = "dictation")]
    {
        on::config_changed();
        ide_ui_dictation::launched();
    }
}

/// The settings file was read again.
pub(crate) fn config_changed() {
    #[cfg(feature = "dictation")]
    on::config_changed();
}

/// The menu action: starts or ends a dictation in the field with the focus.
pub(crate) fn toggle(mtm: MainThreadMarker) {
    #[cfg(feature = "dictation")]
    ide_ui_dictation::toggle(mtm);
    #[cfg(not(feature = "dictation"))]
    let _ = mtm;
}

/// Whether the menu action can run now.
pub(crate) fn can_toggle(mtm: MainThreadMarker) -> bool {
    #[cfg(feature = "dictation")]
    return ide_ui_dictation::menu_state(mtm).enabled;
    #[cfg(not(feature = "dictation"))]
    {
        let _ = mtm;
        false
    }
}

/// Whether a dictation records, for the title of the menu item; `None` in a build without dictation.
pub(crate) fn recording() -> Option<bool> {
    #[cfg(feature = "dictation")]
    return Some(MainThreadMarker::new().is_some_and(|mtm| ide_ui_dictation::menu_state(mtm).recording));
    #[cfg(not(feature = "dictation"))]
    None
}

/// Whether the build carries dictation.
pub(crate) const BUILT: bool = cfg!(feature = "dictation");
