//! The app as a library, which `main.rs` starts and the AppKit tests drive: windows, menus and agents over the crates.

mod about;
mod activity;
mod agent;
mod app;
mod branches;
mod browser;
mod companion;
mod defer;
mod diag;
mod dictation;
mod editor_tab;
mod encodings;
mod feedback;
mod files;
mod git_passwords;
mod host;
mod hosted;
mod kept;
mod look;
mod memory;
mod menu;
mod migrate;
mod notify;
mod open;
mod palette;
mod panels;
mod panics;
mod port_holder;
mod preview_tab;
mod program_status;
mod programs;
mod quick;
mod quit;
mod recent;
mod remote;
mod restore;
mod secrets;
#[cfg(feature = "selftest")]
mod selftest;
mod settings;
mod state;
mod switcher;
mod tab;
#[cfg(feature = "appkit-tests")]
#[doc(hidden)]
#[expect(clippy::expect_used, clippy::panic, reason = "a test that cannot go on fails")]
pub mod tests;
mod updates;
mod window;
mod workspace;

use objc2::MainThreadMarker;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_foundation::NSBundle;

/// Runs the app until it quits; the start hands the crates the product's identity (E3).
pub fn run() {
    // A stand-in of a remote workspace's agent program starts the app this way to run the program there (E25).
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some(ide_remote::stand_in::MODE) {
        std::process::exit(ide_remote::stand_in::run(&args[2..]));
    }
    // A terminal of a remote workspace runs its session there through the app too (E25).
    if args.get(1).map(String::as_str) == Some(ide_remote::stand_in::TERMINAL_MODE) {
        std::process::exit(ide_remote::stand_in::run_terminal(&args[2..]));
    }
    // ssh starts the app's own executable as its askpass with the question as the only argument (E25).
    if std::env::var_os(ide_remote::askpass::SOCKET_VAR).is_some()
        && let Some(prompt) = std::env::args().nth(1)
    {
        std::process::exit(ide_remote::askpass::helper(&prompt));
    }
    #[cfg(feature = "selftest")]
    if let Some(code) = selftest::stand_in::run() {
        std::process::exit(code);
    }
    ide_health::startup::mark("main");
    splat_i18n::install(&localized_strings());
    let bundle_id = NSBundle::mainBundle()
        .bundleIdentifier()
        .map_or_else(|| term_product::BUNDLE_ID.to_string(), |id| id.to_string());
    ide_core::set_identity(ide_core::Identity {
        name: term_product::NAME.into(),
        version: env!("CARGO_PKG_VERSION").into(),
        bundle_id,
        project_dir: term_product::PROJECT_DIR.into(),
        previous_project_dirs: Vec::new(),
        command: term_product::COMMAND.into(),
        url_scheme: term_product::URL_SCHEME.into(),
    });
    ide_core::diag::install(Box::new(diag::report));
    panics::install();
    ide_ui_terminal_render::gpu::warm_up();
    migrate::run();
    ide_ui_terminal::install(&host::AppHost);
    #[expect(clippy::expect_used, reason = "macOS runs main on the main thread")]
    let mtm = MainThreadMarker::new().expect("the app starts on the main thread");
    state::start(mtm);
    ide_health::startup::mark("state");
    ide_core::settings::on_unwritten(|path, _, error| {
        if path.file_name().is_some_and(|name| name == "settings.json") {
            ide_ui_common::unsaved::warn(error);
        }
    });
    remote::start();
    agent::install();
    // It looks for the agent tabs' sessions through the agents' host.
    restore::install();
    restore::prepare();
    browser::install();
    editor_tab::install();
    files::install();
    panels::install();
    preview_tab::start(mtm);
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let delegate = app::AppDelegate::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    dictation::install();
    settings::install();
    menu::install(&app, &delegate, mtm);
    quick::install();
    ide_process::leftovers::record(
        ide_process::Supervisor::global(),
        &ide_core::paths::data_dir().join("processes"),
    )
    .keep();
    ide_health::startup::mark("menus");
    app.run();
}

fn localized_strings() -> String {
    NSBundle::mainBundle()
        .pathForResource_ofType(
            Some(&ide_ui_common::util::ns("Localizable")),
            Some(&ide_ui_common::util::ns("strings")),
        )
        .and_then(|path| std::fs::read_to_string(path.to_string()).ok())
        .unwrap_or_default()
}
