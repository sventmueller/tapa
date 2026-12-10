//! The sync of the settings between the user's Macs (F169, E10), as Dango has it (its E112–E114): a folder in iCloud
//! Drive named like the data folder, with a file per Mac that only that Mac writes, merged by `ide_core::settings_sync`.
//! Reading and writing go through `NSFileCoordinator` on a worker thread with a time limit, since iCloud fetches
//! evicted files only when they are read; an `NSFilePresenter` hears when another Mac wrote. Whether this Mac syncs
//! and the folder it uses live in the user defaults, as they are this Mac's alone.

mod values;

#[cfg(test)]
mod round_tests;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use block2::RcBlock;
use ide_core::explain::Explain;
use ide_core::settings_sync::{DeviceFile, Inputs, Round};
use ide_core::{guarded, main_after, main_soon};
use ide_ui_common::util::ns;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_foundation::{
    NSFileCoordinator, NSFileCoordinatorReadingOptions, NSFileCoordinatorWritingOptions, NSFileManager,
    NSFilePresenter, NSObject, NSObjectProtocol, NSOperationQueue, NSURL, NSUserDefaults,
};
use serde_json::{Map, Value};
use splat_i18n::{t, tf};

use crate::state::try_app;

const ENABLED: &str = "SettingsSync";
const FOLDER: &str = "SettingsSyncFolder";

/// How long reading the folder may take before the round gives up.
const LIMIT: Duration = Duration::from_secs(20);
/// How long local changes rest before they go out.
const SETTLE: Duration = Duration::from_secs(1);

/// What the sync does now, as the settings show it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum Status {
    /// Turned off.
    #[default]
    Off,
    /// iCloud Drive is off on this Mac.
    NoICloud,
    /// It runs.
    Running,
    /// Another Mac runs a newer version of the app, whose files this one leaves out.
    Paused,
    /// The folder could not be read or written, with why.
    Failed(String),
}

#[derive(Default)]
struct State {
    status: RefCell<Status>,
    presenter: RefCell<Option<Retained<Presenter>>>,
    /// Counts the requests for a round, so that a burst of changes makes one.
    asked: Cell<u64>,
    running: Cell<bool>,
    listeners: RefCell<Vec<Rc<dyn Fn()>>>,
}

thread_local! {
    static STATE: State = State::default();
}

fn set_status(status: Status) {
    let changed = STATE.with(|state| state.status.replace(status.clone()) != status);
    if changed {
        changed_now();
    }
}

fn changed_now() {
    let listeners = STATE.with(|state| state.listeners.borrow().clone());
    for listener in listeners {
        listener();
    }
}

/// Calls `f` whenever the sync's status, switch or folder changes.
pub(crate) fn on_change(f: impl Fn() + 'static) {
    STATE.with(|state| state.listeners.borrow_mut().push(Rc::new(f)));
}

fn icloud_drive() -> PathBuf {
    ide_core::paths::home().join("Library/Mobile Documents/com~apple~CloudDocs")
}

/// The folder in iCloud Drive, named like the data folder, so debug and release builds keep apart and the product's
/// name stays out (E19).
fn icloud_folder() -> PathBuf {
    let name = ide_core::paths::data_dir()
        .file_name()
        .map_or_else(|| term_product::BUNDLE_ID.into(), |n| n.to_string_lossy().into_owned());
    icloud_drive().join(name)
}

fn icloud_on() -> bool {
    NSFileManager::defaultManager().ubiquityIdentityToken().is_some() && icloud_drive().is_dir()
}

fn defaults() -> Retained<NSUserDefaults> {
    NSUserDefaults::standardUserDefaults()
}

/// Whether this Mac syncs its settings; off at first.
pub(crate) fn enabled() -> bool {
    defaults().boolForKey(&ns(ENABLED))
}

fn picked_folder() -> Option<PathBuf> {
    defaults()
        .stringForKey(&ns(FOLDER))
        .map(|path| PathBuf::from(path.to_string()))
        .filter(|path| !path.as_os_str().is_empty())
}

/// The folder the sync uses: the one the user picked, else iCloud Drive's.
fn folder() -> PathBuf {
    picked_folder().unwrap_or_else(icloud_folder)
}

/// This Mac's id, made once and kept in the data folder, never synced.
fn device_id() -> String {
    let path = ide_core::paths::data_dir().join("device-id");
    if let Ok(id) = std::fs::read_to_string(&path)
        && !id.trim().is_empty()
    {
        return id.trim().to_string();
    }
    let mut bytes = [0u8; 8];
    if let Ok(mut random) = std::fs::File::open("/dev/urandom") {
        let _ = std::io::Read::read_exact(&mut random, &mut bytes);
    }
    let id: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(error) = std::fs::write(&path, &id) {
        ide_core::diag::report("keeping this Mac's id for the settings sync", error.explain());
    }
    id
}

/// The sync's status now.
pub(crate) fn status() -> Status {
    if !enabled() {
        return Status::Off;
    }
    let status = STATE.with(|state| state.status.borrow().clone());
    if status == Status::Off && picked_folder().is_none() && !icloud_on() {
        return Status::NoICloud;
    }
    status
}

/// Whether the sync can be turned on: iCloud Drive is on, or the user picked a folder.
pub(crate) fn available() -> bool {
    icloud_on() || picked_folder().is_some()
}

/// At launch: starts the sync when it is on.
pub(crate) fn launched() {
    if enabled() {
        start();
    }
}

/// Turns the sync on or off and remembers it.
pub(crate) fn set_enabled(on: bool) {
    defaults().setBool_forKey(on, &ns(ENABLED));
    if on {
        start();
    } else {
        if let Some(presenter) = STATE.with(|state| state.presenter.borrow_mut().take()) {
            NSFileCoordinator::removeFilePresenter(ProtocolObject::from_ref(&*presenter));
        }
        STATE.with(|state| state.asked.set(state.asked.get() + 1));
        set_status(Status::Off);
    }
    changed_now();
}

/// Uses `picked` in place of iCloud Drive's folder, as the way around a refused access.
pub(crate) fn use_folder(picked: &Path) {
    // SAFETY: A string is a property-list object, which is what the defaults store.
    unsafe { defaults().setObject_forKey(Some(&ns(&picked.to_string_lossy())), &ns(FOLDER)) };
    if let Some(presenter) = STATE.with(|state| state.presenter.borrow_mut().take()) {
        NSFileCoordinator::removeFilePresenter(ProtocolObject::from_ref(&*presenter));
    }
    if enabled() {
        start();
    }
    changed_now();
}

/// Watches the sync's folder and asks for a round.
fn start() {
    if picked_folder().is_none() && !icloud_on() {
        return set_status(Status::Off);
    }
    if STATE.with(|state| state.presenter.borrow().is_none()) {
        let folder = folder();
        if let Err(error) = std::fs::create_dir_all(&folder) {
            set_status(Status::Failed(error.explain()));
            return;
        }
        let presenter = Presenter::new(&folder);
        NSFileCoordinator::addFilePresenter(ProtocolObject::from_ref(&*presenter));
        STATE.with(|state| *state.presenter.borrow_mut() = Some(presenter));
    }
    set_status(Status::Running);
    request();
}

/// The settings file changed; its changes go out once things rest.
pub(crate) fn config_changed() {
    request();
}

/// A setting changed here, or another Mac wrote: a round follows once things rest.
fn request() {
    if !enabled() {
        return;
    }
    let asked = STATE.with(|state| {
        let asked = state.asked.get() + 1;
        state.asked.set(asked);
        asked
    });
    main_after(SETTLE, move || {
        let current = STATE.with(|state| state.asked.get() == asked);
        if !current || !enabled() {
            return;
        }
        if STATE.with(|state| state.running.replace(true)) {
            return main_after(SETTLE, request);
        }
        let Some(config) = try_app().map(|app| app.config_path.clone()) else {
            STATE.with(|state| state.running.set(false));
            return;
        };
        run_round(folder(), device_id(), config);
    });
}

/// What a round hands the main thread: its decision and the values of this Mac it was made from.
struct Outcome {
    round: Round,
    local: Map<String, Value>,
}

/// Reads the folder, decides and writes this Mac's file on a worker thread, within `LIMIT`; the main thread applies.
fn run_round(folder: PathBuf, device: String, config: PathBuf) {
    let (sent, received) = mpsc::channel();
    let worker = ide_core::thread::detach("settings-sync", move || {
        let _ = sent.send(round_in(&folder, &device, &config));
    });
    if let Err(unstarted) = worker {
        return finished(Err(SyncError::NoThread(unstarted.error)));
    }
    let waited = ide_core::thread::detach("settings-sync-wait", move || {
        let outcome = received.recv_timeout(LIMIT).unwrap_or(Err(SyncError::TimedOut));
        main_soon(move || finished(outcome));
    });
    if let Err(unstarted) = waited {
        finished(Err(SyncError::NoThread(unstarted.error)));
    }
}

/// Why a round of syncing did not finish.
#[derive(Debug)]
enum SyncError {
    TimedOut,
    Io(std::io::Error),
    Encode(serde_json::Error),
    /// The settings file could not be read, in its reader's words.
    Settings(String),
    /// The file coordinator refused, in the system's words.
    Coordinator(String),
    /// The coordinator never handed the file over.
    NotWritten,
    NoThread(std::io::Error),
}

impl Explain for SyncError {
    fn explain(&self) -> String {
        match self {
            SyncError::TimedOut => t("iCloud Drive hat nicht rechtzeitig geantwortet").to_string(),
            SyncError::Io(error) | SyncError::NoThread(error) => error.explain(),
            SyncError::Encode(error) => error.to_string(),
            SyncError::Settings(why) | SyncError::Coordinator(why) => why.clone(),
            SyncError::NotWritten => t("iCloud Drive hat die Datei nicht zum Schreiben freigegeben").to_string(),
        }
    }
}

fn round_in(folder: &Path, device: &str, config: &Path) -> Result<Outcome, SyncError> {
    let mut own = None;
    let mut written = None;
    let mut others = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(SyncError::Io)?.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let Some(bytes) = coordinated_read(&path) else { continue };
        let Ok(file) = serde_json::from_slice::<DeviceFile>(&bytes) else {
            continue;
        };
        if file.device == device {
            own = Some(file);
            written = Some(bytes);
        } else {
            others.push(file);
        }
    }
    let text = match std::fs::read_to_string(config) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(SyncError::Io(error)),
    };
    let local = values::flatten(&text).map_err(SyncError::Settings)?;
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    let inputs = Inputs {
        device,
        others: &others,
        local: &local,
        shared: &values::shared,
        schema: u64::from(term_config::VERSION),
        migrate: &values::migrate,
        now,
    };
    let round = ide_core::settings_sync::round(own, &inputs);
    let bytes = serde_json::to_vec_pretty(&round.own).map_err(SyncError::Encode)?;
    // Writing an unchanged file would wake this Mac's own presenter into another round.
    if written.as_deref() != Some(bytes.as_slice()) {
        coordinated_write(&folder.join(format!("{device}.json")), &bytes)?;
    }
    Ok(Outcome { round, local })
}

fn coordinated_read(path: &Path) -> Option<Vec<u8>> {
    let url = NSURL::fileURLWithPath(&ns(&path.to_string_lossy()));
    let read: RefCell<Option<Vec<u8>>> = RefCell::new(None);
    let block = RcBlock::new(|at: NonNull<NSURL>| {
        guarded((), || {
            // SAFETY: The coordinator hands a valid URL for the call.
            let at = unsafe { at.as_ref() };
            if let Some(path) = at.path() {
                *read.borrow_mut() = std::fs::read(path.to_string()).ok();
            }
        });
    });
    let coordinator = NSFileCoordinator::initWithFilePresenter(NSFileCoordinator::alloc(), None);
    let mut error = None;
    coordinator.coordinateReadingItemAtURL_options_error_byAccessor(
        &url,
        NSFileCoordinatorReadingOptions::empty(),
        Some(&mut error),
        &block,
    );
    drop(block);
    read.into_inner()
}

fn coordinated_write(path: &Path, bytes: &[u8]) -> Result<(), SyncError> {
    let url = NSURL::fileURLWithPath(&ns(&path.to_string_lossy()));
    let outcome: RefCell<Result<(), SyncError>> = RefCell::new(Err(SyncError::NotWritten));
    let block = RcBlock::new(|at: NonNull<NSURL>| {
        guarded((), || {
            // SAFETY: The coordinator hands a valid URL for the call.
            let at = unsafe { at.as_ref() };
            if let Some(path) = at.path() {
                *outcome.borrow_mut() = std::fs::write(path.to_string(), bytes).map_err(SyncError::Io);
            }
        });
    });
    let coordinator = NSFileCoordinator::initWithFilePresenter(NSFileCoordinator::alloc(), None);
    let mut error = None;
    coordinator.coordinateWritingItemAtURL_options_error_byAccessor(
        &url,
        NSFileCoordinatorWritingOptions::ForReplacing,
        Some(&mut error),
        &block,
    );
    drop(block);
    if let Some(error) = error {
        return Err(SyncError::Coordinator(error.localizedDescription().to_string()));
    }
    outcome.into_inner()
}

/// Applies what a round decided through the settings' writer, which reloads the app.
fn finished(outcome: Result<Outcome, SyncError>) {
    STATE.with(|state| state.running.set(false));
    if !enabled() {
        return;
    }
    let Outcome { round, local } = match outcome {
        Ok(outcome) => outcome,
        Err(why) => return set_status(Status::Failed(why.explain())),
    };
    set_status(if round.newer.is_empty() {
        Status::Running
    } else {
        Status::Paused
    });
    if round.apply.is_empty() {
        return;
    }
    if let Err(error) = crate::settings::apply(|doc| values::apply(doc, &round.apply, &local)) {
        ide_core::diag::report("taking over synced settings", &error);
        set_status(Status::Failed(error));
    }
}

/// The note under the sync's switch for `status`, and whether it warns; `available` is whether the sync can be
/// turned on at all.
pub(crate) fn note(status: &Status, available: bool) -> (String, bool) {
    match status {
        _ if !available => (
            t("iCloud Drive ist auf diesem Mac aus. Schalte es in den Systemeinstellungen ein, oder wähle einen Ordner.")
                .to_string(),
            false,
        ),
        Status::Off => (String::new(), false),
        Status::NoICloud => (t("iCloud Drive ist auf diesem Mac aus.").to_string(), true),
        Status::Running => (
            t("Gleicht ab. Fenstergröße, Mikrofon, iPhone sowie Befehle, Ordner und Umgebung der Profile bleiben auf diesem Mac.")
                .to_string(),
            false,
        ),
        Status::Paused => (
            tf(
                "Abgleich pausiert: Ein anderer Mac nutzt eine neuere Version. Aktualisiere {} auf diesem Mac.",
                &[term_product::NAME],
            ),
            true,
        ),
        Status::Failed(why) => (
            tf(
                "Abgleich fehlgeschlagen: {}. Erlaube den Zugriff auf iCloud Drive oder wähle den Ordner selbst.",
                &[why],
            ),
            true,
        ),
    }
}

pub(crate) struct PresenterIvars {
    url: Retained<NSURL>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and `Presenter` does not implement Drop.
    #[unsafe(super(NSObject))]
    #[name = "TermSettingsSyncPresenter"]
    #[ivars = PresenterIvars]
    pub(crate) struct Presenter;

    unsafe impl NSObjectProtocol for Presenter {}

    unsafe impl NSFilePresenter for Presenter {
        #[unsafe(method_id(presentedItemURL))]
        fn presented_item_url(&self) -> Option<Retained<NSURL>> {
            Some(self.ivars().url.clone())
        }

        #[unsafe(method_id(presentedItemOperationQueue))]
        fn presented_item_operation_queue(&self) -> Retained<NSOperationQueue> {
            NSOperationQueue::mainQueue()
        }

        #[unsafe(method(presentedSubitemDidChangeAtURL:))]
        fn presented_subitem_did_change(&self, _url: &NSURL) {
            guarded((), request);
        }

        #[unsafe(method(presentedItemDidChange))]
        fn presented_item_did_change(&self) {
            guarded((), request);
        }
    }
);

impl Presenter {
    fn new(folder: &Path) -> Retained<Presenter> {
        let url = NSURL::fileURLWithPath_isDirectory(&ns(&folder.to_string_lossy()), true);
        let this = Self::alloc().set_ivars(PresenterIvars { url });
        // SAFETY: NSObject's initializer, called once on the newly allocated object.
        unsafe { msg_send![super(this), init] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sync_that_cannot_run_says_how_to_turn_it_on_without_warning() {
        let (text, warns) = note(&Status::Running, false);
        assert!(
            text.starts_with("iCloud Drive ist auf diesem Mac aus. Schalte"),
            "{text}"
        );
        assert!(!warns);
    }

    #[test]
    fn only_what_keeps_the_sync_from_working_warns() {
        assert_eq!(note(&Status::Off, true), (String::new(), false));
        assert!(!note(&Status::Running, true).1);
        assert!(note(&Status::NoICloud, true).1);
        assert!(note(&Status::Paused, true).1);
        let (text, warns) = note(&Status::Failed("kein Zugriff".into()), true);
        assert!(warns && text.contains("kein Zugriff"), "{text}");
    }
}
