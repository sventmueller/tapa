//! The sections of the settings file and their defaults.

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};

use serde::{Deserialize, Serialize};

use crate::Warning;
use crate::agent::Agent;
use crate::browser::Browser;
use crate::check::section;
use crate::dictation::Dictation;
use crate::editor::{Editor, Files};
use crate::iphone::Iphone;
use crate::keys::Binding;
use crate::look::Look;
use crate::quick::QuickTerminal;
use crate::restore::Restore;

/// The version this build writes; `migrate` brings older files up to it.
pub const VERSION: u32 = 1;

/// All settings; what the terminal reads of them is `terminal_settings`, reached as if it were the settings' own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    /// The version of the file's layout.
    pub version: u32,
    /// The terminal's part, which the terminal's crates share with another app.
    #[serde(flatten)]
    pub terminal_settings: ide_terminal_config::Config,
    /// Windows, tabs and panes.
    pub window: Window,
    /// Theme, file icons and transparency.
    pub look: Look,
    /// The drop-down terminal of the global hotkey (F45).
    pub quick_terminal: QuickTerminal,
    /// What comes back after quitting (F71).
    pub restore: Restore,
    /// The agent tabs (E21).
    pub agent: Agent,
    /// The iPhone companion app.
    pub iphone: Iphone,
    /// The browser tabs (E22).
    pub browser: Browser,
    /// The editor tabs (E22).
    pub editor: Editor,
    /// The file list of a workspace's sidebar entry (E22).
    pub files: Files,
    /// Dictation through Lowspeak.
    pub dictation: Dictation,
    /// Key bindings on top of the defaults, chord to action; an empty action unbinds the chord.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keys: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            version: VERSION,
            terminal_settings: ide_terminal_config::Config::default(),
            window: Window::default(),
            look: Look::default(),
            quick_terminal: QuickTerminal::default(),
            restore: Restore::default(),
            agent: Agent::default(),
            iphone: Iphone::default(),
            browser: Browser::default(),
            editor: Editor::default(),
            files: Files::default(),
            dictation: Dictation::default(),
            keys: BTreeMap::new(),
        }
    }
}

impl Deref for Config {
    type Target = ide_terminal_config::Config;

    fn deref(&self) -> &ide_terminal_config::Config {
        &self.terminal_settings
    }
}

impl DerefMut for Config {
    fn deref_mut(&mut self) -> &mut ide_terminal_config::Config {
        &mut self.terminal_settings
    }
}

impl Config {
    /// The defaults with the user's changes over them, and warnings for unknown chords or actions.
    pub fn bindings(&self) -> (Vec<Binding>, Vec<Warning>) {
        crate::keys::merged(&self.keys)
    }
}

/// Whether the app follows the system's light or dark appearance or keeps one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    /// As the system has it.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl Appearance {
    /// Its word in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            Appearance::System => "system",
            Appearance::Light => "light",
            Appearance::Dark => "dark",
        }
    }
}

/// Windows, tabs and panes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Window {
    /// Light, dark, or as the system has it, for the whole app.
    pub appearance: Appearance,
    /// The interface's text size in points; the code, the terminal and the agent tabs have sizes of their own.
    pub interface_font_size: f64,
    /// New windows show the sidebar of workspaces (E9, E20).
    pub sidebar: bool,
    /// A click on the selected workspace's name or its pencil renames it; without, only the row's menu does.
    pub rename_on_click: bool,
    /// Which new sessions start in the folder of the one in front (F51).
    pub inherit_directory: Inherit,
    /// Asks before closing a tab, window or the app while a program runs (F213).
    pub confirm_close: bool,
    /// Columns of a new window.
    pub columns: u16,
    /// Rows of a new window.
    pub rows: u16,
}

impl Default for Window {
    fn default() -> Window {
        Window {
            appearance: Appearance::System,
            interface_font_size: 13.0,
            sidebar: true,
            rename_on_click: true,
            inherit_directory: Inherit::default(),
            confirm_close: true,
            columns: 100,
            rows: 30,
        }
    }
}

/// Where a new session takes the folder of the session in front from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Inherit {
    /// Not read since new tabs start in their workspace's folder (E20); kept so that older files read as before.
    pub tab: bool,
    /// A new window, from the selected workspace's folder.
    pub window: bool,
    /// A new pane.
    pub split: bool,
}

impl Default for Inherit {
    fn default() -> Inherit {
        Inherit {
            tab: true,
            window: false,
            split: true,
        }
    }
}

/// Reads each section of `table` on its own, so a mistake in one leaves the others as the user wrote them.
pub(crate) fn read(mut table: toml::Table, warnings: &mut Vec<Warning>) -> Config {
    let defaults = Config::default();
    let own = defaults.terminal_settings;
    let mut take = |name: &str| table.remove(name);
    let font = section(take("font"), "font", own.font, warnings);
    let theme = section(take("theme"), "theme", own.theme, warnings);
    let cursor = section(take("cursor"), "cursor", own.cursor, warnings);
    let window = section(take("window"), "window", defaults.window, warnings);
    let look = section(take("look"), "look", defaults.look, warnings);
    let terminal = section(take("terminal"), "terminal", own.terminal, warnings);
    let input = section(take("input"), "input", own.input, warnings);
    let quick_terminal = section(
        take("quick_terminal"),
        "quick_terminal",
        defaults.quick_terminal,
        warnings,
    );
    let restore = section(take("restore"), "restore", defaults.restore, warnings);
    let mut agent = take("agent");
    if let Some(agent) = agent.as_mut().and_then(toml::Value::as_table_mut) {
        for former in crate::agent::FORMER {
            agent.remove(former);
        }
    }
    let agent = section(agent, "agent", defaults.agent, warnings);
    let iphone = section(take("iphone"), "iphone", defaults.iphone, warnings);
    let browser = section(take("browser"), "browser", defaults.browser, warnings);
    let editor = section(take("editor"), "editor", defaults.editor, warnings);
    let files = section(take("files"), "files", defaults.files, warnings);
    let dictation = section(take("dictation"), "dictation", defaults.dictation, warnings);
    let default_profile = section(
        take("default_profile"),
        "default_profile",
        own.default_profile,
        warnings,
    );
    let profiles = section(take("profile"), "profile", own.profiles, warnings);
    let keys = section(take("keys"), "keys", defaults.keys, warnings);
    table.remove("version");
    for unknown in table.keys() {
        warnings.push(Warning::at(unknown.as_str(), format!("unknown setting `{unknown}`")));
    }
    let mut config = Config {
        version: VERSION,
        terminal_settings: ide_terminal_config::Config {
            default_profile,
            font,
            theme,
            cursor,
            terminal,
            input,
            profiles,
        },
        window,
        look,
        quick_terminal,
        restore,
        agent,
        iphone,
        browser,
        editor,
        files,
        dictation,
        keys,
    };
    crate::check::ranges(&mut config, warnings);
    config
}
