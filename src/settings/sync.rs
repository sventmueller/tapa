//! The switch of the settings sync on the General page, as Dango has it: greyed with the reason while iCloud Drive is
//! off, and a way around a refused access, picking the folder in an open panel.

use std::cell::RefCell;

use ide_core::guarded;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSAccessibility, NSButton, NSColor, NSControlSize, NSOpenPanel, NSSwitch, NSTextField};
use objc2_foundation::NSObjectProtocol;
use splat_i18n::t;

use super::form::Form;
use super::layout;
use ide_ui_common::util::{ns, set_action};

pub(crate) struct SyncIvars {
    switch: RefCell<Option<Retained<NSSwitch>>>,
    note: RefCell<Option<Retained<NSTextField>>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and `SyncRow` does not implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TermSettingsSync"]
    #[ivars = SyncIvars]
    pub(crate) struct SyncRow;

    unsafe impl NSObjectProtocol for SyncRow {}

    impl SyncRow {
        #[unsafe(method(termToggleSettingsSync:))]
        fn toggle(&self, sender: Option<&AnyObject>) {
            guarded((), || {
                let on = sender
                    .and_then(|sender| sender.downcast_ref::<NSSwitch>())
                    .is_some_and(|switch| switch.state() != 0);
                crate::settings_sync::set_enabled(on);
                self.reload();
            });
        }

        #[unsafe(method(termChooseSyncFolder:))]
        fn choose(&self, _sender: Option<&AnyObject>) {
            guarded((), || {
                let panel = NSOpenPanel::openPanel(self.mtm());
                panel.setCanChooseDirectories(true);
                panel.setCanChooseFiles(false);
                panel.setCanCreateDirectories(true);
                panel.setMessage(Some(&ns(t(
                    "Wähle einen Ordner in iCloud Drive, den deine Macs für den Abgleich teilen.",
                ))));
                if panel.runModal() != objc2_app_kit::NSModalResponseOK {
                    return;
                }
                if let Some(picked) = panel.URL().and_then(|url| url.path()) {
                    crate::settings_sync::use_folder(std::path::Path::new(&picked.to_string()));
                }
                self.reload();
            });
        }
    }
);

impl SyncRow {
    fn new(mtm: MainThreadMarker) -> Retained<SyncRow> {
        let this = Self::alloc(mtm).set_ivars(SyncIvars {
            switch: RefCell::new(None),
            note: RefCell::new(None),
        });
        // SAFETY: NSObject's initializer, called once on the newly allocated object.
        unsafe { msg_send![super(this), init] }
    }

    /// Shows the switch and the note as the sync is now.
    pub(crate) fn reload(&self) {
        let (Some(switch), Some(note)) = (self.ivars().switch.borrow().clone(), self.ivars().note.borrow().clone())
        else {
            return;
        };
        let on = crate::settings_sync::enabled();
        let available = crate::settings_sync::available();
        switch.setState(isize::from(on));
        switch.setEnabled(available || on);
        let (text, warn) = crate::settings_sync::note(&crate::settings_sync::status(), available);
        note.setStringValue(&ns(&text));
        let color = if warn {
            NSColor::systemRedColor()
        } else {
            NSColor::secondaryLabelColor()
        };
        note.setTextColor(Some(&color));
        layout::show(&note, !text.is_empty());
    }
}

/// Adds the section of the settings sync to `form`; the row it gives back answers the controls' actions.
pub(super) fn section(mtm: MainThreadMarker, form: &mut Form) -> Retained<SyncRow> {
    let target = SyncRow::new(mtm);
    let title = t("Über iCloud Drive mit meinen anderen Macs abgleichen");
    let switch = NSSwitch::new(mtm);
    switch.setControlSize(NSControlSize::Small);
    switch.setAccessibilityLabel(Some(&ns(title)));
    set_action(&switch, &target, sel!(termToggleSettingsSync:));
    // SAFETY: The button sends its action to the target, which answers it, set right below.
    let choose = unsafe { NSButton::buttonWithTitle_target_action(&ns(t("Ordner wählen …")), None, None, mtm) };
    set_action(&choose, &target, sel!(termChooseSyncFolder:));
    let note = layout::note_field(mtm, "", layout::TEXT);
    form.heading(t("Abgleich:"));
    form.row("", &switch);
    form.under(&note);
    form.row(t("Ordner"), &choose);
    *target.ivars().switch.borrow_mut() = Some(switch);
    *target.ivars().note.borrow_mut() = Some(note);
    target
}
