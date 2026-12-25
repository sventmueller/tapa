//! The settings window (F159, E14), writing single fields into the settings file, which stays the truth: comments and unknown keys survive, and what the file gets wrong shows as warnings instead of being overwritten.

mod agents;
mod dictation;
mod editor;
mod file;
mod fonts;
mod form;
mod host;
mod keys;
mod layout;
mod panes;
mod profiles;
mod rules;
mod sync;
mod target;
mod window;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ide_core::explain::Explain;
use ide_ui_common::util::ns;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSTextField, NSTextView, NSWindow};
use objc2_foundation::NSUserDefaults;
use splat_i18n::t;
use term_config::{Action, Chord, unique_profile_name};

pub use file::{SettingsError, apply};
pub use host::{Host, install};

#[cfg(feature = "selftest")]
pub use agents::{InstallsPane, installs_pane};
use form::Fields;
use host::host;
pub use keys::title as action_title;
use target::Target;

/// The window's panes, in sidebar order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(missing_docs, reason = "each is named after its page")]
pub enum Pane {
    Window,
    Appearance,
    Extensions,
    Terminal,
    Editor,
    Agents,
    Dictation,
    Profiles,
    Keys,
}

impl Pane {
    /// All of them, in that order.
    pub const ALL: [Pane; 9] = [
        Pane::Window,
        Pane::Appearance,
        Pane::Extensions,
        Pane::Terminal,
        Pane::Editor,
        Pane::Agents,
        Pane::Dictation,
        Pane::Profiles,
        Pane::Keys,
    ];

    /// Also the name the self-test opens the pane by.
    pub fn id(self) -> &'static str {
        match self {
            Pane::Window => "window",
            Pane::Appearance => "appearance",
            Pane::Extensions => "extensions",
            Pane::Terminal => "terminal",
            Pane::Editor => "editor",
            Pane::Agents => "agents",
            Pane::Dictation => "dictation",
            Pane::Profiles => "profiles",
            Pane::Keys => "keys",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Pane::Window => t("Allgemein"),
            // „Darstellung“ alone is the View menu's name in every other language.
            Pane::Appearance => layout::plain(t("Darstellung:")),
            Pane::Extensions => t("Erweiterungen"),
            Pane::Terminal => t("Terminal"),
            Pane::Editor => t("Editor"),
            Pane::Agents => t("Agenten"),
            Pane::Dictation => t("Diktat"),
            Pane::Profiles => t("Profile"),
            Pane::Keys => t("Tastenkürzel"),
        }
    }

    fn symbol(self) -> &'static str {
        match self {
            Pane::Window => "gearshape",
            Pane::Appearance => "paintpalette",
            Pane::Extensions => "puzzlepiece.extension",
            Pane::Terminal => "terminal",
            Pane::Editor => "doc.text",
            Pane::Agents => "sparkles",
            Pane::Dictation => "mic",
            Pane::Profiles => "person.crop.circle",
            Pane::Keys => "keyboard",
        }
    }

    /// The pane a former run remembered as `id`, also by the names of those merged into another since.
    fn remembered(id: &str) -> Option<Pane> {
        match id {
            "font" | "theme" | "cursor" => Some(Pane::Appearance),
            "input" => Some(Pane::Terminal),
            _ => Pane::ALL.into_iter().find(|pane| pane.id() == id),
        }
    }

    fn index(self) -> usize {
        Pane::ALL.iter().position(|pane| *pane == self).unwrap_or(0)
    }
}

pub(crate) struct Settings {
    mtm: MainThreadMarker,
    window: Retained<NSWindow>,
    parts: window::Parts,
    _target: Retained<Target>,
    notice: Retained<NSTextField>,
    shown: Cell<Option<Pane>>,
    sync: Retained<sync::SyncRow>,
    look: Retained<ide_ui_extensions::LookSettings>,
    _extensions: Retained<ide_ui_extensions::ExtensionsPage>,
    fields: Fields,
    notes: Rc<RefCell<Vec<String>>>,
    chosen: profiles::Chosen,
    chord_fields: Vec<Retained<NSTextField>>,
    rules: Retained<rules::Rules>,
    recording: RefCell<Option<Retained<AnyObject>>>,
}

thread_local! {
    static OPEN: RefCell<Option<Rc<Settings>>> = const { RefCell::new(None) };
    static CLOSED: RefCell<Option<Rc<Settings>>> = const { RefCell::new(None) };
}

const LAST_PANE: &str = "SettingsPane";
const FRAME_NAME: &str = "SettingsSidebar";
const ESCAPE: u16 = 0x35;

fn last_pane() -> Pane {
    let saved = NSUserDefaults::standardUserDefaults().stringForKey(&ns(LAST_PANE));
    saved
        .and_then(|id| Pane::remembered(&id.to_string()))
        .unwrap_or(Pane::Window)
}

fn remember_pane(pane: Pane) {
    // SAFETY: A string is a property-list object, which is what the defaults store.
    unsafe { NSUserDefaults::standardUserDefaults().setObject_forKey(Some(&ns(pane.id())), &ns(LAST_PANE)) };
}

/// Holds no borrow of the window while `f` runs, so `f` may reload the settings.
fn with_open<R>(f: impl FnOnce(&Settings) -> R) -> Option<R> {
    let open = OPEN.with(|cell| cell.borrow().clone())?;
    Some(f(&open))
}

/// Lines the open window's list up with its page again, after a change of the interface size.
fn align_open() {
    // The window follows the size while it is built, before it is open.
    let _ = with_open(|settings| settings.parts.align());
}

/// Opens the window, or brings it to the front.
pub fn show(mtm: MainThreadMarker) {
    if with_open(|settings| settings.window.makeKeyAndOrderFront(None)).is_some() {
        return;
    }
    let settings = Rc::new(Settings::new(mtm));
    OPEN.with(|cell| *cell.borrow_mut() = Some(settings.clone()));
    settings.show_pane(last_pane());
    if !settings.window.setFrameUsingName(&ns(FRAME_NAME)) {
        settings.window.center();
    }
    settings.window.setFrameAutosaveName(&ns(FRAME_NAME));
    settings.window.makeKeyAndOrderFront(None);
    settings.parts.align();
}

/// Opens the window on the agents' pane.
pub fn show_agents(mtm: MainThreadMarker) {
    show(mtm);
    with_open(|settings| settings.show_pane(Pane::Agents));
}

/// Opens the window on the pane `id`; `false` for one there is not.
pub fn show_pane(mtm: MainThreadMarker, id: &str) -> bool {
    let Some(pane) = Pane::ALL.iter().find(|pane| pane.id() == id) else {
        return false;
    };
    show(mtm);
    with_open(|settings| settings.show_pane(*pane));
    true
}

/// Scrolls the page shown to its end.
#[cfg(feature = "selftest")]
pub fn scroll_to_end() {
    with_open(|settings| {
        let page = settings.shown.get().and_then(|pane| settings.parts.page(pane));
        if let Some(document) = page.and_then(|scroll| scroll.documentView()) {
            document.scrollPoint(objc2_foundation::NSPoint::new(0.0, document.frame().size.height));
        }
    });
}

/// The open window's size as the interface size makes it: the content's width, the sidebar's row height and the
/// largest text of the page shown.
#[cfg(feature = "selftest")]
pub fn size_state() -> Option<String> {
    fn largest(view: &objc2_app_kit::NSView) -> f64 {
        let own = view
            .downcast_ref::<objc2_app_kit::NSTextField>()
            .and_then(|field| field.font())
            .map_or(0.0, |font| font.pointSize());
        view.subviews().iter().map(|child| largest(&child)).fold(own, f64::max)
    }
    with_open(|settings| {
        let width = settings
            .window
            .contentRectForFrameRect(settings.window.frame())
            .size
            .width;
        let page = settings.shown.get().and_then(|pane| settings.parts.page(pane));
        let text = page
            .and_then(|scroll| scroll.documentView())
            .map_or(0.0, |view| largest(&view));
        format!(
            "width {width:.0}, row {:.1}, text {text:.1}",
            settings.parts.table.rowHeight()
        )
    })
}

/// The window while it is open.
#[cfg(feature = "selftest")]
pub fn ns_window() -> Option<Retained<NSWindow>> {
    with_open(|settings| settings.window.clone()).filter(|window| window.isVisible())
}

/// The settings in force changed, or what the file got wrong did.
pub fn config_changed() {
    with_open(|settings| settings.refresh(None));
}

/// Closes the settings window for the close actions while it is in front, instead of the terminal behind it.
pub fn handles(action: Action) -> bool {
    if !matches!(action, Action::Close | Action::CloseTab | Action::CloseWindow) {
        return false;
    }
    with_open(|settings| settings.window.clone())
        .filter(|window| window.isKeyWindow())
        .map(|window| window.performClose(None))
        .is_some()
}

/// Whether the window has the keyboard.
pub fn is_key() -> bool {
    with_open(|settings| settings.window.isKeyWindow()).unwrap_or(false)
}

/// Closes the window for a plain Escape in it; whether `event` was one.
pub fn escape(event: &NSEvent) -> bool {
    let modifiers = NSEventModifierFlags::Command
        | NSEventModifierFlags::Control
        | NSEventModifierFlags::Option
        | NSEventModifierFlags::Shift;
    if event.keyCode() != ESCAPE || event.modifierFlags().intersects(modifiers) || !owns_event(event) {
        return false;
    }
    let window = with_open(|settings| {
        let editing = settings
            .window
            .firstResponder()
            .is_some_and(|responder| responder.downcast_ref::<NSTextView>().is_some());
        (settings.recording.borrow().is_none() && !editing).then(|| settings.window.clone())
    })
    .flatten();
    window.map(|window| window.performClose(None)).is_some()
}

/// Once per run: the open window's sync row follows the sync's status.
fn listen_to_sync() {
    thread_local! {
        static LISTENING: Cell<bool> = const { Cell::new(false) };
    }
    if !LISTENING.with(|listening| listening.replace(true)) {
        term_config_sync::on_change(|| {
            with_open(|settings| settings.sync.reload());
        });
    }
}

fn closed() {
    with_open(|settings| {
        settings.window.makeFirstResponder(None);
        settings.stop_recording();
    });
    agents::pane_closed();
    let open = OPEN.with(|cell| cell.borrow_mut().take());
    if let Some(open) = open {
        // The window's delegate is among what it holds, and AppKit is still inside that delegate's call.
        CLOSED.with(|cell| *cell.borrow_mut() = Some(open));
        ide_core::main_soon(|| CLOSED.with(|cell| drop(cell.borrow_mut().take())));
    }
}

fn owns_event(event: &NSEvent) -> bool {
    with_open(|settings| {
        event
            .window(settings.mtm)
            .is_some_and(|window| std::ptr::eq(&*window, &*settings.window))
    })
    .unwrap_or(false)
}

impl Settings {
    fn new(mtm: MainThreadMarker) -> Settings {
        let target = Target::new(mtm);
        let fields = Fields::new(mtm, Retained::into_super(Retained::into_super(target.clone())));
        let notes = Rc::new(RefCell::new(Vec::new()));
        let chosen: profiles::Chosen = Rc::new(RefCell::new(host().config().default_profile.clone()));
        let (keys_view, chord_fields) = keys::pane(&fields, &notes);
        let rules = rules::Rules::new(mtm);
        let (window_view, sync) = panes::window(&fields);
        let (look_view, look) = panes::appearance(&fields);
        let extensions = ide_ui_extensions::ExtensionsPage::new(&host().extensions(), mtm);
        let views = vec![
            window_view,
            look_view,
            layout::page(mtm, &extensions.view(layout::WIDTH)),
            panes::terminal(&fields),
            editor::pane(&fields),
            agents::pane(&fields, &rules),
            dictation::pane(&fields),
            profiles::pane(&fields, &chosen),
            keys_view,
        ];
        let notice = window::notice(mtm);
        fields.refresh(&host().config(), None);
        let parts = window::build(mtm, &target, &views, &notice);
        sync.reload();
        listen_to_sync();
        Settings {
            mtm,
            window: parts.window.clone(),
            parts,
            _target: target,
            notice,
            shown: Cell::new(None),
            sync,
            look,
            _extensions: extensions,
            fields,
            notes,
            chosen,
            chord_fields,
            rules,
            recording: RefCell::new(None),
        }
    }

    fn show_pane(&self, pane: Pane) {
        if self.shown.get() == Some(pane) {
            return;
        }
        self.stop_recording();
        self.shown.set(Some(pane));
        self.parts.select(pane);
        if pane == Pane::Agents {
            self.rules.reload();
            agents::shown();
        }
        remember_pane(pane);
        self.refresh(None);
    }

    /// Shows the pane the user marked in the sidebar.
    fn follow_sidebar(&self) {
        if let Some(pane) = self.parts.marked() {
            self.show_pane(pane);
        }
    }

    /// `force` is a field updated even while it is edited.
    fn refresh(&self, force: Option<isize>) {
        let config = host().config();
        self.fields.refresh(&config, force);
        self.look.reload();
        self.sync.reload();
        let mut lines: Vec<String> = host()
            .warnings()
            .iter()
            .map(|warning| warning.text().to_owned())
            .collect();
        lines.extend(keys::warnings(&config));
        lines.extend(self.notes.borrow().iter().cloned());
        lines.dedup();
        let text = lines
            .iter()
            .map(|line| format!("⚠︎ {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        self.notice.setStringValue(&ns(&text));
        self.notice.setHidden(text.is_empty());
    }

    fn changed(&self, tag: isize) {
        let Some((shown, write)) = self.fields.taken(tag, &host().config()) else {
            return;
        };
        self.notes.borrow_mut().clear();
        if let Err(error) = apply(|doc| write(doc, &shown)) {
            self.notes.borrow_mut().push(error.explain());
        }
        self.refresh(Some(tag));
    }

    fn add_profile(&self) {
        let name = unique_profile_name(&host().config(), t("Neues Profil"));
        self.notes.borrow_mut().clear();
        let added = apply(|doc| {
            doc.add_profile(&name).map_err(|error| profiles::explain(&error))?;
            Ok(true)
        });
        match added {
            Ok(()) => *self.chosen.borrow_mut() = name,
            Err(error) => self.notes.borrow_mut().push(error.explain()),
        }
        self.refresh(None);
    }

    fn delete_profile(&self) {
        let name = self.chosen.borrow().clone();
        if !host().config().profiles.iter().any(|p| p.name == name) || !profiles::confirm_delete(self.mtm, &name) {
            return;
        }
        self.notes.borrow_mut().clear();
        let deleted = apply(|doc| {
            doc.delete_profile(&name).map_err(|error| profiles::explain(&error))?;
            Ok(true)
        });
        if let Err(error) = deleted {
            self.notes.borrow_mut().push(error.explain());
        }
        self.refresh(None);
    }

    /// `tag` is the action's index in `Action::ALL`.
    fn record(&self, tag: isize) {
        let Some((&action, field)) = usize::try_from(tag)
            .ok()
            .and_then(|at| Some((Action::ALL.get(at)?, self.chord_fields.get(at)?)))
        else {
            return;
        };
        self.stop_recording();
        field.setStringValue(&ns(""));
        field.setPlaceholderString(Some(&ns(t("Kürzel drücken …"))));
        let monitor = keys::record(move |chord| {
            ide_core::main_soon(move || {
                with_open(|settings| settings.recorded(action, chord));
            });
        });
        *self.recording.borrow_mut() = monitor;
    }

    fn recorded(&self, action: Action, chord: Option<Chord>) {
        self.stop_recording();
        if let Some(chord) = chord {
            self.notes.borrow_mut().clear();
            let notes = self.notes.clone();
            if let Err(error) = apply(|doc| Ok(keys::bind(doc, action, &[chord], &notes))) {
                self.notes.borrow_mut().push(error.explain());
            }
        }
        self.refresh(None);
    }

    fn stop_recording(&self) {
        let recording = self.recording.borrow_mut().take();
        if let Some(monitor) = recording {
            keys::stop(&monitor);
        }
        for field in &self.chord_fields {
            field.setPlaceholderString(Some(&ns(t("Kein Kürzel"))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pane_has_its_own_identifier() {
        let ids: std::collections::HashSet<&str> = Pane::ALL.iter().map(|pane| pane.id()).collect();
        assert_eq!(ids.len(), Pane::ALL.len());
        assert!(Pane::ALL.iter().enumerate().all(|(at, pane)| pane.index() == at));
    }

    #[test]
    fn a_remembered_pane_opens_also_where_another_took_it_over() {
        assert!(Pane::ALL.iter().all(|pane| Pane::remembered(pane.id()) == Some(*pane)));
        for former in ["font", "theme", "cursor"] {
            assert_eq!(Pane::remembered(former), Some(Pane::Appearance));
        }
        assert_eq!(Pane::remembered("input"), Some(Pane::Terminal));
        assert_eq!(Pane::remembered("nonsense"), None);
    }
}
