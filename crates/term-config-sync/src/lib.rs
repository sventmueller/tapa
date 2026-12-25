//! The sync of the settings between the user's Macs (F169, E10), as Dango has it (its E112–E114): a folder in iCloud
//! Drive named like the data folder, with a file per Mac that only that Mac writes, merged by `ide_settings_sync`.
//! Reading and writing go through `NSFileCoordinator` on a worker thread with a time limit, since iCloud fetches
//! evicted files only when they are read; an `NSFilePresenter` hears when another Mac wrote. Whether this Mac syncs
//! and the folder it uses live in the user defaults, as they are this Mac's alone.

mod folder;
mod round;
mod rounds;
mod values;

#[cfg(test)]
mod round_tests;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{OnceLock, mpsc};
use std::time::Duration;

use ide_core::explain::{Explain, Explained};
use ide_core::{guarded, main_after, main_soon};
use ide_ui_common::util::ns;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_foundation::{
    NSFileCoordinator, NSFilePresenter, NSObject, NSObjectProtocol, NSOperationQueue, NSURL, NSUserDefaults,
};
use splat_i18n::{t, tf};
use term_config::Document;

use folder::{icloud_folder, icloud_on};
use round::Decision;
use rounds::Rounds;

/// A change of the settings file, which says whether it changed anything.
pub type Change<'a> = Box<dyn FnOnce(&mut Document) -> Result<bool, Explained> + 'a>;

/// What the app does for the sync, on the main thread.
#[derive(Debug, Clone, Copy)]
pub struct Host {
    /// The settings file; `None` before the app reads it.
    pub config_path: fn() -> Option<PathBuf>,
    /// Changes the settings file and puts it in force.
    pub apply: fn(Change<'_>) -> Result<(), Explained>,
}

static HOST: OnceLock<Host> = OnceLock::new();

/// Once, before [`launched`].
pub fn install(host: Host) {
    let _ = HOST.set(host);
}

const ENABLED: &str = "SettingsSync";
const FOLDER: &str = "SettingsSyncFolder";

/// How long reading the folder may take before the round gives up.
const LIMIT: Duration = Duration::from_secs(20);
/// How long local changes rest before they go out.
const SETTLE: Duration = Duration::from_secs(1);

/// What the sync does now, as the settings show it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Status {
    /// Turned off.
    #[default]
    Off,
    /// iCloud Drive is off on this Mac; the sync begins once it is on.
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
    rounds: RefCell<Rounds>,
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
pub fn on_change(f: impl Fn() + 'static) {
    STATE.with(|state| state.listeners.borrow_mut().push(Rc::new(f)));
}

fn defaults() -> Retained<NSUserDefaults> {
    NSUserDefaults::standardUserDefaults()
}

/// Whether this Mac syncs its settings; off at first.
pub fn enabled() -> bool {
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

/// The sync's status now.
pub fn status() -> Status {
    if enabled() {
        STATE.with(|state| state.status.borrow().clone())
    } else {
        Status::Off
    }
}

/// Whether the sync can be turned on: iCloud Drive is on, or the user picked a folder.
pub fn available() -> bool {
    icloud_on() || picked_folder().is_some()
}

/// At launch: starts the sync when it is on.
pub fn launched() {
    if enabled() {
        start();
    }
}

/// Turns the sync on or off and remembers it.
pub fn set_enabled(on: bool) {
    defaults().setBool_forKey(on, &ns(ENABLED));
    if on {
        start();
    } else {
        unwatch();
        STATE.with(|state| state.rounds.borrow_mut().stop());
        set_status(Status::Off);
    }
    changed_now();
}

/// Uses `picked` in place of iCloud Drive's folder, as the way around a refused access.
pub fn use_folder(picked: &Path) {
    // SAFETY: A string is a property-list object, which is what the defaults store.
    unsafe { defaults().setObject_forKey(Some(&ns(&picked.to_string_lossy())), &ns(FOLDER)) };
    unwatch();
    if enabled() {
        start();
    }
    changed_now();
}

/// The app came to the front, perhaps from the System Settings, where the user turned iCloud Drive on.
pub fn activated() {
    if status() == Status::NoICloud && available() {
        start();
    }
}

fn start() {
    match watch() {
        Ok(()) => {
            set_status(Status::Running);
            request();
        }
        Err(why) => set_status(why),
    }
}

/// Watches the sync's folder unless it does already, or says why it cannot.
fn watch() -> Result<(), Status> {
    if !available() {
        unwatch();
        return Err(Status::NoICloud);
    }
    if STATE.with(|state| state.presenter.borrow().is_some()) {
        return Ok(());
    }
    let folder = folder();
    std::fs::create_dir_all(&folder).map_err(|error| Status::Failed(error.explain()))?;
    let presenter = Presenter::new(&folder);
    NSFileCoordinator::addFilePresenter(ProtocolObject::from_ref(&*presenter));
    STATE.with(|state| *state.presenter.borrow_mut() = Some(presenter));
    Ok(())
}

fn unwatch() {
    if let Some(presenter) = STATE.with(|state| state.presenter.borrow_mut().take()) {
        NSFileCoordinator::removeFilePresenter(ProtocolObject::from_ref(&*presenter));
    }
}

/// The settings file changed; its changes go out once things rest.
pub fn config_changed() {
    request();
}

/// A setting changed here, or another Mac wrote: a round follows once things rest.
fn request() {
    if !enabled() {
        return;
    }
    if let Some(timer) = STATE.with(|state| state.rounds.borrow_mut().request()) {
        main_after(SETTLE, move || due(timer));
    }
}

fn due(timer: u64) {
    if !STATE.with(|state| state.rounds.borrow_mut().begin(timer)) {
        return;
    }
    let Some(config) = HOST.get().and_then(|host| (host.config_path)()) else {
        return ended();
    };
    match watch() {
        Ok(()) => run_round(folder(), config),
        Err(why) => {
            ended();
            set_status(why);
        }
    }
}

/// Runs `work` on a worker thread and `then` with what came of it on the main thread; after `LIMIT` without an answer
/// `late` runs there instead, or before it where `then` still has to hear of the end.
fn on_worker<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, SyncError> + Send + 'static,
    late: Late,
    then: fn(Result<T, SyncError>),
) {
    let (sent, received) = mpsc::channel();
    let worker = ide_core::thread::detach("settings-sync", move || {
        let _ = sent.send(work());
    });
    if let Err(unstarted) = worker {
        return then(Err(SyncError::NoThread(unstarted.error)));
    }
    let waited = ide_core::thread::detach("settings-sync-wait", move || {
        let outcome = match (received.recv_timeout(LIMIT), late) {
            (Ok(outcome), _) => outcome,
            (Err(_), Late::GiveUp) => Err(SyncError::TimedOut),
            (Err(_), Late::WaitOn) => {
                main_soon(|| set_status(Status::Failed(SyncError::TimedOut.explain())));
                received.recv().unwrap_or(Err(SyncError::NotWritten))
            }
        };
        main_soon(move || then(outcome));
    });
    if let Err(unstarted) = waited {
        then(Err(SyncError::NoThread(unstarted.error)));
    }
}

#[derive(Clone, Copy)]
enum Late {
    /// For work that only reads.
    GiveUp,
    /// For a write, as a round beside it would write the same file.
    WaitOn,
}

fn run_round(folder: PathBuf, config: PathBuf) {
    let work = move || {
        let device = folder::device_id(&ide_core::paths::data_dir().join("device-id")).map_err(SyncError::Io)?;
        round::decide(&folder, &device, &config)
    };
    on_worker(work, Late::GiveUp, decided);
}

/// Why a round of syncing did not finish.
#[derive(Debug)]
enum SyncError {
    TimedOut,
    Io(std::io::Error),
    Encode(serde_json::Error),
    /// The settings file is no valid TOML.
    Settings(term_config::DocumentError),
    /// This Mac's own file holds something else.
    OwnFile(PathBuf),
    /// The file coordinator refused, in the system's words.
    Coordinator(String),
    /// The coordinator never handed the file over.
    NotRead,
    NotWritten,
    NoThread(std::io::Error),
}

impl Explain for SyncError {
    fn explain(&self) -> String {
        match self {
            SyncError::TimedOut | SyncError::NotRead => t("iCloud Drive hat nicht rechtzeitig geantwortet").to_string(),
            SyncError::Io(error) | SyncError::NoThread(error) => error.explain(),
            SyncError::Encode(error) => error.to_string(),
            SyncError::Settings(why) => why.to_string(),
            SyncError::OwnFile(path) => format!(
                "{}: {}",
                path.file_name().unwrap_or_default().to_string_lossy(),
                t("Die Datei ist beschädigt und bleibt unverändert, bis du sie reparierst.").trim_end_matches('.')
            ),
            SyncError::Coordinator(why) => why.clone(),
            SyncError::NotWritten => t("iCloud Drive hat die Datei nicht zum Schreiben freigegeben").to_string(),
        }
    }
}

fn ended() {
    if STATE.with(|state| state.rounds.borrow_mut().end()) {
        request();
    }
}

/// Applies what a round decided through the settings' writer, which reloads the app, then has this Mac's file say so.
fn decided(outcome: Result<Decision, SyncError>) {
    if !enabled() {
        return ended();
    }
    let mut decision = match outcome {
        Ok(decision) => decision,
        Err(why) => {
            ended();
            return set_status(Status::Failed(why.explain()));
        }
    };
    let status = apply(&mut decision, |change| match HOST.get() {
        Some(host) => (host.apply)(change),
        None => Ok(()),
    });
    set_status(status.clone());
    on_worker(move || round::keep(&decision).map(|()| status), Late::WaitOn, kept);
}

/// What could not be applied leaves this Mac's file again, so that the next round applies it instead of announcing the
/// value it left behind as a change made here.
fn apply(decision: &mut Decision, writer: impl FnOnce(Change<'_>) -> Result<(), Explained>) -> Status {
    let Decision { round, local, .. } = decision;
    if !round.apply.is_empty() {
        let mut missed = Vec::new();
        let applied = writer(Box::new(|doc| {
            let applied = values::apply(doc, &round.apply, local).map_err(|error| Explained(error.to_string()))?;
            missed = applied.missed;
            Ok(applied.changed)
        }));
        if applied.is_err() {
            missed = round.apply.iter().map(|(name, _)| name.clone()).collect();
        }
        for name in &missed {
            round.not_applied(name);
        }
        if let Err(error) = applied {
            ide_core::diag::report("taking over synced settings", &error);
            return Status::Failed(error.0);
        }
    }
    if round.newer.is_empty() {
        Status::Running
    } else {
        Status::Paused
    }
}

/// Shows again what the round came to, in case the write was late and showed as failed.
fn kept(outcome: Result<Status, SyncError>) {
    ended();
    if enabled() {
        set_status(outcome.unwrap_or_else(|why| Status::Failed(why.explain())));
    }
}

/// The note under the sync's switch for `status`, and whether it warns; `available` is whether the sync can be
/// turned on at all.
pub fn note(status: &Status, available: bool) -> (String, bool) {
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
                &[&ide_core::identity().name],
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

struct PresenterIvars {
    url: Retained<NSURL>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and `Presenter` does not implement Drop.
    #[unsafe(super(NSObject))]
    #[name = "TermSettingsSyncPresenter"]
    #[ivars = PresenterIvars]
    struct Presenter;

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
