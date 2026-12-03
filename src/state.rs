//! What the running app keeps: the settings and themes in force, the register of shells, the open windows, and the
//! file watch that reloads the settings (F160). It lives on the main thread for the life of the app.

use std::cell::{Cell, OnceCell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use objc2::MainThreadMarker;
use term_config::theme::Themes;
use term_config::{Binding, Config};

use crate::window::Window;

/// The app's state.
pub(crate) struct App {
    pub(crate) mtm: MainThreadMarker,
    pub(crate) config_path: PathBuf,
    pub(crate) config: RefCell<Rc<Config>>,
    /// The part of `config` the terminal reads.
    terminal_config: RefCell<Rc<ide_terminal_config::Config>>,
    /// The key bindings of `config`, looked up on every key press.
    bindings: RefCell<Rc<[Binding]>>,
    pub(crate) themes: RefCell<Rc<Themes>>,
    /// The app's one register of processes, terminals' shells and agents alike (E21).
    pub(crate) processes: Arc<ide_process::Supervisor>,
    pub(crate) views: Rc<ide_ui_terminal::State>,
    pub(crate) windows: RefCell<Vec<Rc<Window>>>,
    /// The remote workspaces' machines (E25).
    pub(crate) remotes: ide_ui_remote::Remotes,
    next_id: Cell<u64>,
    watcher: RefCell<Option<term_config::Watcher>>,
    /// What reading the settings file last complained about, shown in the settings window.
    pub(crate) warnings: RefCell<Vec<term_config::Warning>>,
    /// Every command the sessions ran, for suggestions (E8, F88).
    pub(crate) history: RefCell<ide_suggest::History>,
}

thread_local! {
    static APP: OnceCell<Rc<App>> = const { OnceCell::new() };
}

/// The app's state; only on the main thread, after `start`.
pub(crate) fn app() -> Rc<App> {
    APP.with(|app| app.get().cloned())
        .expect("the app's state is made at start, on the main thread")
}

/// The app's state, unless it is not made yet or this is not the main thread.
pub(crate) fn try_app() -> Option<Rc<App>> {
    APP.try_with(|app| app.get().cloned()).ok().flatten()
}

/// Reads the settings and themes and makes the app's state.
pub(crate) fn start(mtm: MainThreadMarker) {
    let config_path = std::env::var_os("TAPA_CONFIG").map_or_else(term_config::default_path, PathBuf::from);
    let (config, warnings) = Config::load(&config_path).unwrap_or_else(|error| {
        ide_core::diag::report("reading the settings", &error);
        (Config::default(), Vec::new())
    });
    for warning in &warnings {
        ide_core::diag::report("settings", &warning.0);
    }
    ide_ui_terminal::set_option_as_meta(config.terminal.option_as_meta != term_config::OptionAsMeta::None);
    apply_appearance(mtm, config.window.appearance);
    ide_ui_common::ui_size::set(config.window.interface_font_size);
    let themes = load_themes();
    if let Some(specs) = bundled_specs() {
        ide_suggest::use_specs(specs);
    }
    let history = ide_suggest::History::open(&ide_core::data_dir().join("history.sqlite"));
    let app = Rc::new(App {
        mtm,
        config_path,
        bindings: RefCell::new(config.bindings().0.into()),
        terminal_config: RefCell::new(Rc::new(config.terminal_settings.clone())),
        config: RefCell::new(Rc::new(config)),
        themes: RefCell::new(Rc::new(themes)),
        processes: Arc::new(ide_process::Supervisor::global().clone()),
        views: Rc::new(ide_ui_terminal::State::default()),
        windows: RefCell::new(Vec::new()),
        remotes: ide_ui_remote::Remotes::default(),
        next_id: Cell::new(1),
        watcher: RefCell::new(None),
        warnings: RefCell::new(warnings),
        history: RefCell::new(history),
    });
    APP.with(|cell| {
        let _ = cell.set(app);
    });
    watch();
}

/// Draws the whole app light or dark, or as the system has it; the terminals take the theme of that appearance.
fn apply_appearance(mtm: MainThreadMarker, appearance: term_config::Appearance) {
    use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua};
    // SAFETY: AppKit sets its exported appearance names when it loads and never changes them.
    let name = unsafe {
        match appearance {
            term_config::Appearance::System => None,
            term_config::Appearance::Light => Some(NSAppearanceNameAqua),
            term_config::Appearance::Dark => Some(NSAppearanceNameDarkAqua),
        }
    };
    let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
    let wanted = name.and_then(NSAppearance::appearanceNamed);
    let current = app.appearance().map(|own| own.name());
    if current != wanted.as_ref().map(|own| own.name()) {
        app.setAppearance(wanted.as_deref());
    }
}

/// The built-in themes, those in the app's resources and those in the user's themes folder.
fn load_themes() -> Themes {
    let bundled = objc2_foundation::NSBundle::mainBundle()
        .resourcePath()
        .map(|path| PathBuf::from(path.to_string()).join("themes"));
    let own = ide_core::data_dir().join("themes");
    let mut folders: Vec<&std::path::Path> = Vec::new();
    if let Some(bundled) = &bundled {
        folders.push(bundled);
    }
    folders.push(&own);
    Themes::load(&folders)
}

/// The Fig specs among the app's resources (E8); a program started outside its bundle has none there, and
/// ide-suggest then reads the crate's own.
fn bundled_specs() -> Option<PathBuf> {
    let resources = objc2_foundation::NSBundle::mainBundle().resourcePath()?;
    Some(PathBuf::from(resources.to_string()).join(ide_suggest::SPECS_FILE)).filter(|path| path.is_file())
}

/// Reloads the settings whenever their file changes.
fn watch() {
    let app = app();
    let watched = term_config::watch(app.config_path.clone(), || {
        ide_core::main_soon(|| load(false));
    });
    match watched {
        Ok(watcher) => *app.watcher.borrow_mut() = Some(watcher),
        Err(error) => ide_core::diag::report("watching the settings", &error),
    }
}

/// Reads the settings file again and has every window and session take up what changed.
pub(crate) fn reload() {
    load(true);
}

/// Reads the settings file and has every window and session take it up; unless `always`, only when it holds other
/// settings than those in force, as the watch also sees the writes the settings window took up at once.
fn load(always: bool) {
    let Some(app) = try_app() else { return };
    let (config, warnings) = match Config::load(&app.config_path) {
        Ok(read) => read,
        Err(error) => {
            ide_core::diag::report("reading the settings", &error);
            return;
        }
    };
    if !always && *app.config() == config && *app.warnings.borrow() == warnings {
        return;
    }
    ide_ui_terminal::set_option_as_meta(config.terminal.option_as_meta != term_config::OptionAsMeta::None);
    apply_appearance(app.mtm, config.window.appearance);
    ide_ui_common::ui_size::set(config.window.interface_font_size);
    let before = app.config();
    *app.bindings.borrow_mut() = config.bindings().0.into();
    *app.terminal_config.borrow_mut() = Rc::new(config.terminal_settings.clone());
    *app.config.borrow_mut() = Rc::new(config);
    *app.themes.borrow_mut() = Rc::new(load_themes());
    *app.warnings.borrow_mut() = warnings;
    for view in ide_ui_terminal::all_views() {
        view.apply_config();
    }
    for window in app.windows.borrow().iter() {
        window.config_changed();
    }
    crate::menu::rebuild(app.mtm);
    crate::quick::install();
    crate::settings::config_changed();
    crate::agent::config_changed();
    crate::dictation::config_changed();
    let now = app.config();
    if now.editor != before.editor {
        ide_ui_editor::all_settings_changed();
        crate::preview_tab::settings_changed();
    }
    if now.files != before.files {
        ide_ui_files::show_ignored_changed(&crate::files::state());
    }
}

impl App {
    /// A new id for a window or tab, never reused while the app runs.
    pub(crate) fn next_id(&self) -> u64 {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        id
    }

    /// The settings in force.
    pub(crate) fn config(&self) -> Rc<Config> {
        self.config.borrow().clone()
    }

    /// The part of the settings the terminal reads.
    pub(crate) fn terminal_config(&self) -> Rc<ide_terminal_config::Config> {
        self.terminal_config.borrow().clone()
    }

    /// The key bindings in force.
    pub(crate) fn bindings(&self) -> Rc<[Binding]> {
        self.bindings.borrow().clone()
    }

    /// The window `id`, while it is open.
    pub(crate) fn window(&self, id: u64) -> Option<Rc<Window>> {
        self.windows.borrow().iter().find(|window| window.id() == id).cloned()
    }

    /// The window in front, where menu commands act.
    pub(crate) fn front(&self) -> Option<Rc<Window>> {
        let app = objc2_app_kit::NSApplication::sharedApplication(self.mtm);
        let key = app.keyWindow().or_else(|| app.mainWindow());
        let windows = self.windows.borrow();
        key.and_then(|key| windows.iter().find(|window| window.owns(&key)).cloned())
            .or_else(|| windows.iter().rev().find(|window| window.is_shown()).cloned())
    }

    /// The window that holds the session view `view`.
    pub(crate) fn window_of_view(&self, view: u64) -> Option<Rc<Window>> {
        self.windows
            .borrow()
            .iter()
            .find(|window| window.holds_view(view))
            .cloned()
    }

    /// Forgets window `id`, which closed.
    pub(crate) fn forget_window(&self, id: u64) {
        self.windows.borrow_mut().retain(|window| window.id() != id);
    }
}
