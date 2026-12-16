//! The places in the settings file the app writes; a test resolves each against the serialized defaults, so a renamed field fails it.

/// The values a number setting may take.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    /// The least.
    pub low: f64,
    /// The greatest.
    pub high: f64,
    /// Whether only whole numbers fit.
    pub whole: bool,
}

/// A setting's place in the file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    path: &'static [&'static str],
    range: Option<Range>,
}

impl Key {
    /// The tables on the way and the field's own name.
    pub fn path(self) -> &'static [&'static str] {
        self.path
    }

    /// The values it may take, for a number.
    pub fn range(self) -> Option<Range> {
        self.range
    }

    /// The dotted name, such as `font.size`.
    pub fn name(self) -> String {
        self.path.join(".")
    }
}

/// A table whose entries the user or the app names, such as `[keys]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Map(&'static [&'static str]);

impl Map {
    /// The tables on the way and the table's own name.
    pub fn path(self) -> &'static [&'static str] {
        self.0
    }
}

/// A field's place inside one `[[profile]]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileKey(&'static [&'static str]);

impl ProfileKey {
    /// The tables on the way inside the profile and the field's own name.
    pub fn path(self) -> &'static [&'static str] {
        self.0
    }
}

macro_rules! keys {
    ($($name:ident = [$first:literal $(, $part:literal)*] $(in $low:literal ..= $high:literal $($whole:ident)?)?;)*) => {
        $(
            #[doc = concat!("The setting `", $first, $(".", $part,)* "`.")]
            pub const $name: Key = Key {
                path: &[$first $(, $part)*],
                range: keys!(@range $($low, $high $(, $whole)?)?),
            };
        )*
        /// Every key, for the tests that resolve them.
        pub const ALL: &[Key] = &[$($name),*];
    };
    (@range) => { None };
    (@range $low:literal, $high:literal) => { Some(Range { low: $low, high: $high, whole: false }) };
    (@range $low:literal, $high:literal, whole) => { Some(Range { low: $low, high: $high, whole: true }) };
}

keys! {
    DEFAULT_PROFILE = ["default_profile"];
    WINDOW_APPEARANCE = ["window", "appearance"];
    WINDOW_INTERFACE_FONT_SIZE = ["window", "interface_font_size"] in 10.0..=18.0;
    WINDOW_SIDEBAR = ["window", "sidebar"];
    WINDOW_RENAME_ON_CLICK = ["window", "rename_on_click"];
    WINDOW_CONFIRM_CLOSE = ["window", "confirm_close"];
    WINDOW_INHERIT_DIRECTORY_TAB = ["window", "inherit_directory", "tab"];
    WINDOW_INHERIT_DIRECTORY_WINDOW = ["window", "inherit_directory", "window"];
    WINDOW_INHERIT_DIRECTORY_SPLIT = ["window", "inherit_directory", "split"];
    WINDOW_COLUMNS = ["window", "columns"] in 20.0..=1000.0 whole;
    WINDOW_ROWS = ["window", "rows"] in 5.0..=500.0 whole;
    QUICK_TERMINAL_POSITION = ["quick_terminal", "position"];
    QUICK_TERMINAL_SIZE = ["quick_terminal", "size"] in 0.1..=1.0;
    QUICK_TERMINAL_SPAN = ["quick_terminal", "span"] in 0.2..=1.0;
    QUICK_TERMINAL_AUTOHIDE = ["quick_terminal", "autohide"];
    RESTORE_ENABLED = ["restore", "enabled"];
    RESTORE_SCROLLBACK = ["restore", "scrollback"];
    RESTORE_SCROLLBACK_LINES = ["restore", "scrollback_lines"] in 0.0..=10000.0 whole;
    IPHONE_ENABLED = ["iphone", "enabled"];
    FONT_FAMILY = ["font", "family"];
    FONT_SIZE = ["font", "size"] in 6.0..=72.0;
    FONT_LIGATURES = ["font", "ligatures"];
    FONT_FEATURES = ["font", "features"];
    FONT_VARIATIONS = ["font", "variations"];
    FONT_LINE_HEIGHT = ["font", "line_height"] in 0.5..=3.0;
    THEME_LIGHT = ["theme", "light"];
    THEME_DARK = ["theme", "dark"];
    THEME_MINIMUM_CONTRAST = ["theme", "minimum_contrast"] in 1.0..=21.0;
    CURSOR_STYLE = ["cursor", "style"];
    CURSOR_BLINK = ["cursor", "blink"];
    CURSOR_GUIDE = ["cursor", "guide"];
    TERMINAL_SCROLLBACK = ["terminal", "scrollback"] in 0.0..=100000.0 whole;
    TERMINAL_OPTION_AS_META = ["terminal", "option_as_meta"];
    TERMINAL_COPY_ON_SELECT = ["terminal", "copy_on_select"];
    TERMINAL_ALLOW_CLIPBOARD_READ = ["terminal", "allow_clipboard_read"];
    TERMINAL_KITTY_KEYBOARD = ["terminal", "kitty_keyboard"];
    TERMINAL_SHELL_INTEGRATION = ["terminal", "shell_integration"];
    TERMINAL_SSH_INTEGRATION = ["terminal", "ssh_integration"];
    TERMINAL_BLOCKS = ["terminal", "blocks"];
    TERMINAL_PASTE_PROTECTION = ["terminal", "paste_protection"];
    INPUT_FIELD = ["input", "field"];
    INPUT_VIM = ["input", "vim"];
    INPUT_SUGGESTIONS = ["input", "suggestions"];
    INPUT_MENU_AS_YOU_TYPE = ["input", "menu_as_you_type"];
    INPUT_HIGHLIGHTING = ["input", "highlighting"];
    INPUT_UNDERLINE_ERRORS = ["input", "underline_errors"];
    AGENT_FONT_SIZE = ["agent", "font_size"] in 10.0..=24.0;
    AGENT_ACCOUNTS = ["agent", "accounts"];
    AGENT_CLAUDE_PERMISSION_MODE = ["agent", "claude", "permission_mode"];
    AGENT_CLAUDE_MODEL = ["agent", "claude", "model"];
    AGENT_CLAUDE_EFFORT = ["agent", "claude", "effort"];
    AGENT_CODEX_APPROVAL = ["agent", "codex", "approval"];
    AGENT_CODEX_MODEL = ["agent", "codex", "model"];
    AGENT_CODEX_EFFORT = ["agent", "codex", "effort"];
    AGENT_OPENCODE_MODEL = ["agent", "opencode", "model"];
    BROWSER_SEARCH_ENGINE = ["browser", "search_engine"];
    EDITOR_FONT_SIZE = ["editor", "font_size"] in 8.0..=36.0;
    EDITOR_VIM = ["editor", "vim"];
    EDITOR_VIM_CLIPBOARD = ["editor", "vim_clipboard"];
    EDITOR_SHOW_WHITESPACE = ["editor", "show_whitespace"];
    EDITOR_WRAP = ["editor", "wrap"];
    EDITOR_BRACKET_COLORS = ["editor", "bracket_colors"];
    FILES_SHOW_IGNORED = ["files", "show_ignored"];
    DICTATION_MODE = ["dictation", "mode"];
    DICTATION_LOCAL_MODEL = ["dictation", "local_model"];
    DICTATION_ONLINE_MODEL = ["dictation", "online_model"];
    DICTATION_LANGUAGE = ["dictation", "language"];
    DICTATION_POST_PROCESSING = ["dictation", "post_processing"];
    DICTATION_MICROPHONE = ["dictation", "microphone"];
    DICTATION_MICROPHONE_NAME = ["dictation", "microphone_name"];
    DICTATION_VOCABULARY = ["dictation", "vocabulary"];
    DICTATION_WITH_FN = ["dictation", "with_fn"];
}

/// Whether new tabs offer an agent, by its id.
pub const AGENT_OFFER: Map = Map(&["agent", "offer"]);
/// Key bindings, chord to action.
pub const KEYS: Map = Map(&["keys"]);
/// Every map, for the tests that resolve them.
pub const MAPS: &[Map] = &[AGENT_OFFER, KEYS];

/// A profile's name.
pub const PROFILE_NAME: ProfileKey = ProfileKey(&["name"]);
/// The profile it inherits from.
pub const PROFILE_INHERITS: ProfileKey = ProfileKey(&["inherits"]);
/// Its whole face.
pub const PROFILE_FONT: ProfileKey = ProfileKey(&["font"]);
/// Its face's family.
pub const PROFILE_FONT_FAMILY: ProfileKey = ProfileKey(&["font", "family"]);
/// Its face's size.
pub const PROFILE_FONT_SIZE: ProfileKey = ProfileKey(&["font", "size"]);
/// Both its colours.
pub const PROFILE_THEME: ProfileKey = ProfileKey(&["theme"]);
/// Its colours in the light appearance.
pub const PROFILE_THEME_LIGHT: ProfileKey = ProfileKey(&["theme", "light"]);
/// Its colours in the dark appearance.
pub const PROFILE_THEME_DARK: ProfileKey = ProfileKey(&["theme", "dark"]);
/// Its program instead of the login shell.
pub const PROFILE_COMMAND: ProfileKey = ProfileKey(&["command"]);
/// Its environment.
pub const PROFILE_ENV: ProfileKey = ProfileKey(&["env"]);
/// Its folder.
pub const PROFILE_DIRECTORY: ProfileKey = ProfileKey(&["directory"]);
/// Every profile key, for the tests that resolve them.
pub const PROFILE_KEYS: &[ProfileKey] = &[
    PROFILE_NAME,
    PROFILE_INHERITS,
    PROFILE_FONT,
    PROFILE_FONT_FAMILY,
    PROFILE_FONT_SIZE,
    PROFILE_THEME,
    PROFILE_THEME_LIGHT,
    PROFILE_THEME_DARK,
    PROFILE_COMMAND,
    PROFILE_ENV,
    PROFILE_DIRECTORY,
];

/// The key named `name`, such as `font.size`.
pub fn named(name: &str) -> Option<Key> {
    ALL.iter().copied().find(|key| key.name() == name)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{Config, Font, Profile, ThemeChoice};

    /// Settings whose every field is written out, as the defaults leave out empty lists and tables.
    pub(crate) fn full() -> toml::Value {
        let mut config = Config::default();
        config.font.features = vec!["ss01".into()];
        config.font.variations.insert("wght".into(), 450.0);
        config.keys.insert("cmd+j".into(), "find".into());
        toml::Value::try_from(config).unwrap()
    }

    fn resolves(root: &toml::Value, path: &[&str]) -> bool {
        path.iter()
            .try_fold(root, |value, part| value.as_table()?.get(*part))
            .is_some()
    }

    #[test]
    fn every_key_is_a_field_of_the_settings() {
        let full = full();
        for key in ALL {
            assert!(resolves(&full, key.path()), "{} is no setting", key.name());
        }
    }

    #[test]
    fn every_map_is_a_table_of_the_settings() {
        let config = full();
        for map in MAPS {
            let table = map.path().iter().try_fold(&config, |value, part| value.get(*part));
            assert!(table.is_some_and(toml::Value::is_table), "{:?} is no table", map.path());
        }
    }

    #[test]
    fn every_profile_key_is_a_field_of_a_profile() {
        let profile = Profile {
            name: "Full".into(),
            inherits: Some("Base".into()),
            font: Some(Font::default()),
            theme: Some(ThemeChoice::default()),
            command: Some(vec!["zsh".into()]),
            env: [("A".to_string(), "b".to_string())].into(),
            directory: Some("/tmp".into()),
        };
        let profile = toml::Value::try_from(profile).unwrap();
        for key in PROFILE_KEYS {
            assert!(resolves(&profile, key.path()), "{:?} is no profile field", key.path());
        }
    }

    #[test]
    fn each_default_lies_in_its_range() {
        let defaults = toml::Value::try_from(Config::default()).unwrap();
        for key in ALL {
            let Some(range) = key.range() else { continue };
            let value = key
                .path()
                .iter()
                .try_fold(&defaults, |value, part| value.get(*part))
                .unwrap();
            #[expect(clippy::cast_precision_loss, reason = "the defaults are small")]
            let number = value
                .as_float()
                .or_else(|| value.as_integer().map(|n| n as f64))
                .unwrap();
            assert!((range.low..=range.high).contains(&number), "{}: {number}", key.name());
        }
    }

    #[test]
    fn a_key_is_found_by_its_dotted_name() {
        assert_eq!(named("font.size"), Some(FONT_SIZE));
        assert_eq!(named("font.sise"), None);
    }
}
