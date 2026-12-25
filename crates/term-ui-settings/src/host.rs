use std::path::PathBuf;
use std::rc::Rc;
use std::sync::OnceLock;

use objc2::MainThreadMarker;
use term_config::theme::Themes;
use term_config::{Config, Warning};

/// What the window needs of the app, on the main thread.
pub trait Host: Sync {
    /// What the app keeps of extensions.
    fn extensions(&self) -> Rc<ide_ui_extensions::State>;
    /// The settings in force.
    fn config(&self) -> Rc<Config>;
    /// The settings file.
    fn config_path(&self) -> PathBuf;
    /// Reads the settings file again and puts it in force, which ends in [`crate::config_changed`].
    fn reload(&self);
    /// What the settings file got wrong when it was read last.
    fn warnings(&self) -> Vec<Warning>;
    /// The built-in themes and those of the user.
    fn themes(&self) -> Rc<Themes>;
    /// Opens the settings file in the user's editor.
    fn open_file(&self);
    /// An agent was installed or removed.
    fn agents_changed(&self);
    /// The folders whose allow rules the user may want to see, the likeliest first.
    fn rule_folders(&self) -> Vec<PathBuf>;
    /// Whether this build can be linked with the iPhone app.
    fn offers_iphone(&self) -> bool;
    /// Asks the user before something that cannot be taken back.
    fn confirm(&self, mtm: MainThreadMarker, message: &str, detail: &str, confirm: &str) -> bool;
    /// The dictation the settings ask for, as Lowspeak takes it.
    #[cfg(feature = "dictation")]
    fn dictation_choices(&self, config: &term_config::Dictation) -> lowspeak::dictation::Choices;
    /// Whether taking over `lowspeak`, the choices of the Lowspeak app, is still to be offered.
    #[cfg(feature = "dictation")]
    fn offers_lowspeak(&self, lowspeak: &lowspeak::dictation::Choices) -> bool;
    /// The user took the offer or turned it down, so it does not come again.
    #[cfg(feature = "dictation")]
    fn answered_lowspeak_offer(&self);
}

static HOST: OnceLock<&'static dyn Host> = OnceLock::new();

/// Once, before anything else of this crate is called.
pub fn install(host: &'static dyn Host) {
    let _ = HOST.set(host);
}

#[expect(
    clippy::expect_used,
    reason = "the app installs its host before it has a menu to open the window from"
)]
pub(crate) fn host() -> &'static dyn Host {
    *HOST.get().expect("the host is installed at the start")
}
