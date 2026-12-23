//! What the running app keeps (F160); it lives on the main thread for the life of the app.

use std::cell::{Cell, OnceCell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use ide_ui_common::workspace_host::WindowId;
use objc2::MainThreadMarker;
use term_config::theme::Themes;
use term_config::{Binding, Config, Warning};

use crate::window::Window;

pub(crate) struct App {
    pub(crate) mtm: MainThreadMarker,
    pub(crate) config_path: PathBuf,
    pub(crate) config: RefCell<Rc<Config>>,
    terminal_config: RefCell<Rc<ide_terminal_config::Config>>,
    /// Looked up on every key press.
    bindings: RefCell<Rc<[Binding]>>,
    pub(crate) themes: RefCell<Rc<Themes>>,
    /// Terminals' shells and agents alike (E21).
    pub(crate) processes: Arc<ide_process::Supervisor>,
    pub(crate) views: Rc<ide_ui_terminal::State>,
    windows: RefCell<Vec<Rc<Window>>>,
    /// The remote workspaces' machines (E25).
    pub(crate) remotes: ide_ui_remote::Remotes,
    next_id: Cell<u64>,
    watcher: RefCell<Option<term_config::Watcher>>,
    pub(crate) warnings: RefCell<Vec<Warning>>,
    /// The settings in force are the user's rather than the defaults that stand in for a file never read so far.
    config_known: Cell<bool>,
    /// For suggestions (E8, F88).
    pub(crate) history: RefCell<ide_suggest::History>,
}

thread_local! {
    static APP: OnceCell<Rc<App>> = const { OnceCell::new() };
}

/// Only on the main thread, after `start`.
#[expect(
    clippy::expect_used,
    reason = "every caller runs on the main thread after the start; `try_app` is for the others"
)]
pub(crate) fn app() -> Rc<App> {
    APP.with(|app| app.get().cloned())
        .expect("the app's state is made at start, on the main thread")
}

pub(crate) fn try_app() -> Option<Rc<App>> {
    APP.try_with(|app| app.get().cloned()).ok().flatten()
}

pub(crate) fn start(mtm: MainThreadMarker) {
    let config_path = std::env::var_os("TAPA_CONFIG").map_or_else(term_config::default_path, PathBuf::from);
    let (config, warnings, config_known) = match Config::load(&config_path) {
        Ok((config, warnings)) => (config, warnings, true),
        Err(error) => (Config::default(), vec![Warning::new(error.to_string())], false),
    };
    for warning in &warnings {
        ide_core::diag::report("settings", warning.text());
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
        config_known: Cell::new(config_known),
        history: RefCell::new(history),
    });
    APP.with(|cell| {
        let _ = cell.set(app);
    });
    watch();
}

/// The terminals take the theme of that appearance.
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

/// A program started outside its bundle has none, and ide-suggest then reads the crate's own (E8).
fn bundled_specs() -> Option<PathBuf> {
    let resources = objc2_foundation::NSBundle::mainBundle().resourcePath()?;
    Some(PathBuf::from(resources.to_string()).join(ide_suggest::SPECS_FILE)).filter(|path| path.is_file())
}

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

pub(crate) fn reload() {
    load(true);
}

/// Unless `always`, only when the file holds other settings than those in force, as the watch also sees the settings
/// window's own writes.
fn load(always: bool) {
    let Some(app) = try_app() else { return };
    let (config, warnings) = match Config::load(&app.config_path) {
        Ok(read) => read,
        // The settings in force stay, as defaults in their place would undo what the user turned off.
        Err(error) => return warn(&app, Warning::new(error.to_string())),
    };
    app.config_known.set(true);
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
    let config = app.config();
    for window in app.windows() {
        window.config_changed(&config);
    }
    crate::menu::rebuild(app.mtm);
    crate::quick::install();
    crate::settings::config_changed();
    crate::agent::config_changed();
    crate::companion::config_changed();
    term_config_sync::config_changed();
    crate::dictation::config_changed();
    let now = app.config();
    if now.editor != before.editor {
        ide_ui_editor::all_settings_changed();
        crate::preview_tab::settings_changed();
    }
    if now.files != before.files {
        ide_ui_files::show_ignored_changed(&crate::files::state());
    }
    if now.agent.accounts != before.agent.accounts {
        crate::window::toolbar::sync_accounts();
    }
}

fn warn(app: &App, warning: Warning) {
    ide_core::diag::report("reading the settings", &warning);
    let warnings = vec![warning];
    if app.warnings.replace(warnings.clone()) != warnings {
        crate::settings::config_changed();
    }
}

impl App {
    /// Whether the settings were read at least once since the start.
    pub(crate) fn knows_config(&self) -> bool {
        self.config_known.get()
    }

    /// Never reused while the app runs.
    pub(crate) fn next_id(&self) -> u64 {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        id
    }

    pub(crate) fn config(&self) -> Rc<Config> {
        self.config.borrow().clone()
    }

    pub(crate) fn terminal_config(&self) -> Rc<ide_terminal_config::Config> {
        self.terminal_config.borrow().clone()
    }

    pub(crate) fn bindings(&self) -> Rc<[Binding]> {
        self.bindings.borrow().clone()
    }

    /// Copied, so that a window called while going through them may open or close windows.
    pub(crate) fn windows(&self) -> Vec<Rc<Window>> {
        self.windows.borrow().clone()
    }

    pub(crate) fn add_window(&self, window: Rc<Window>) {
        self.windows.borrow_mut().push(window);
    }

    pub(crate) fn window(&self, id: WindowId) -> Option<Rc<Window>> {
        self.windows.borrow().iter().find(|window| window.id() == id).cloned()
    }

    pub(crate) fn front(&self) -> Option<Rc<Window>> {
        let app = objc2_app_kit::NSApplication::sharedApplication(self.mtm);
        let key = app.keyWindow().or_else(|| app.mainWindow());
        let windows = self.windows();
        key.and_then(|key| windows.iter().find(|window| window.owns(&key)).cloned())
            .or_else(|| {
                windows
                    .iter()
                    .rev()
                    .find(|window| window.is_shown() && !window.is_asleep())
                    .cloned()
            })
    }

    pub(crate) fn window_of_view(&self, view: u64) -> Option<Rc<Window>> {
        self.windows()
            .into_iter()
            .find(|window| window.tab_of_view(view).is_some())
    }

    pub(crate) fn forget_window(&self, id: WindowId) {
        let gone: Vec<Rc<Window>> = {
            let mut windows = self.windows.borrow_mut();
            let (gone, kept) = std::mem::take(&mut *windows)
                .into_iter()
                .partition(|window| window.id() == id);
            *windows = kept;
            gone
        };
        drop(gone);
    }
}
