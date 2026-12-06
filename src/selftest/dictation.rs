//! The self-test's steps for dictation, with the crate's stand-ins for the microphone, the engine and the keychain,
//! never the real ones.

#[cfg(feature = "dictation")]
mod on {
    use std::time::Duration;

    use ide_ui_dictation::selftest::{self as probe, Answer};
    use lowspeak::models::ApiProvider;
    use lowspeak::transcription::error::TranscriptionError;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSApplication, NSTextView};

    const RECORDING: Duration = Duration::from_millis(400);

    pub(super) fn run(name: &str, argument: &str) -> bool {
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        match name {
            "dictate" => dictate(mtm, Ok(argument.to_string())),
            "dictatefail" => fail(mtm, argument),
            "dictatecancel" => cancel(mtm),
            "dictation" => print(mtm, argument),
            "composer" => composer(argument),
            _ => return false,
        }
        true
    }

    fn focused(mtm: MainThreadMarker) -> Option<Retained<NSTextView>> {
        let app = NSApplication::sharedApplication(mtm);
        let window = app
            .keyWindow()
            .or_else(|| app.mainWindow())
            .or_else(|| app.orderedWindows().iter().find(|w| w.isVisible()))?;
        window.firstResponder()?.downcast::<NSTextView>().ok()
    }

    /// So that no question about a missing key stops the run.
    fn keys() {
        for key in ["sk-selftest-openai", "gsk_selftest-groq"] {
            probe::give_key(key);
        }
    }

    fn dictate(mtm: MainThreadMarker, result: Result<String, TranscriptionError>) {
        keys();
        probe::answer([Answer {
            after: Duration::from_millis(300),
            result,
        }]);
        ide_ui_dictation::toggle(mtm);
        stop_later();
    }

    fn stop_later() {
        ide_core::main_after(RECORDING, || {
            if let Some(mtm) = MainThreadMarker::new() {
                ide_ui_dictation::toggle(mtm);
            }
        });
    }

    fn fail(mtm: MainThreadMarker, how: &str) {
        match how {
            "nospeech" => {
                keys();
                probe::too_short();
                ide_ui_dictation::toggle(mtm);
                stop_later();
            }
            "nokey" => dictate(mtm, Err(TranscriptionError::NoApiKey(ApiProvider::OpenAi))),
            "nomodel" => dictate(mtm, Err(TranscriptionError::ModelNotAvailable)),
            other => crate::selftest::fail(format!("dictatefail: no failure {other}; nospeech, nokey or nomodel")),
        }
    }

    fn cancel(mtm: MainThreadMarker) {
        keys();
        ide_ui_dictation::toggle(mtm);
        ide_core::main_after(RECORDING, || {
            let Some(mtm) = MainThreadMarker::new() else { return };
            let cancelled = focused(mtm).is_some_and(|view| ide_ui_dictation::cancel_in(&view));
            say!("dictatecancel: cancelled {cancelled}");
        });
    }

    fn composer(name: &str) {
        match super::super::agent::front_agent() {
            Some(tab) => {
                tab.focus_composer();
                say!("composer {name}: {:?}", tab.probe().composer_text());
            }
            None => crate::selftest::fail(format!("composer {name}: no agent tab in front")),
        }
    }

    fn print(mtm: MainThreadMarker, name: &str) {
        let field = focused(mtm).and_then(|view| probe::target_of(&view));
        match field {
            Some(target) => {
                let seen = probe::seen(target);
                say!(
                    "dictation {name}: field {target} recording {} listening {} transcribing {} spinning {} line {:?} \
                     button {:?} value {:?}",
                    seen.recording,
                    seen.listening,
                    seen.transcribing,
                    seen.spinning,
                    seen.line,
                    seen.label,
                    seen.value
                );
            }
            None => say!("dictation {name}: no field with the focus takes dictation"),
        }
        let ide_ui_dictation::MenuState { recording, enabled } = ide_ui_dictation::menu_state(mtm);
        say!("dictation {name}: menu enabled {enabled} recording {recording}");
        say!("dictation {name}: keys {:?}", probe::keys_kept());
        let choices = probe::engine_choices();
        let settings = choices.settings;
        say!(
            "dictation {name}: engine {} online {} local {} language {} post-processing {} microphone {:?} \
             vocabulary {:?}",
            settings.mode.raw_value(),
            settings.online_model.raw_value(),
            settings.local_model.raw_value(),
            settings.language.raw_value(),
            settings.post_processing.raw_value(),
            choices.microphone.map(|m| m.id),
            choices.vocabulary
        );
        say!("dictation {name}: fn {:?}", ide_ui_dictation::fn_state());
    }
}

pub(super) fn run(name: &str, argument: &str) {
    #[cfg(feature = "dictation")]
    if !on::run(name, argument) {
        crate::selftest::fail(format!("{name} found no main thread"));
    }
    #[cfg(not(feature = "dictation"))]
    crate::selftest::fail(format!(
        "{name}:{argument}: the app is built without dictation (feature `dictation`)"
    ));
}
