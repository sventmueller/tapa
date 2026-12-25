//! The object AppKit talks to in the settings window; each call hands over to the open window's state.

use ide_core::guarded;
use ide_ui_common::panel::{PanelRow, tint_symbols};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSControl, NSControlTextEditingDelegate, NSTableColumn, NSTableRowView, NSTableView, NSTableViewDataSource,
    NSTableViewDelegate, NSView, NSWindowDelegate,
};
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol};

use super::{Pane, with_open};

define_class!(
    // SAFETY: NSObject has no subclassing requirements and `Target` does not implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TermSettingsTarget"]
    pub(crate) struct Target;

    unsafe impl NSObjectProtocol for Target {}

    unsafe impl NSControlTextEditingDelegate for Target {}

    unsafe impl NSWindowDelegate for Target {
        #[unsafe(method(windowWillClose:))]
        fn will_close(&self, _notification: &NSNotification) {
            guarded((), super::closed);
        }
    }

    unsafe impl NSTableViewDataSource for Target {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn row_count(&self, _table: &NSTableView) -> isize {
            guarded(0, || isize::try_from(Pane::ALL.len()).unwrap_or(0))
        }
    }

    unsafe impl NSTableViewDelegate for Target {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view_for(&self, _table: &NSTableView, _column: Option<&NSTableColumn>, row: isize) -> Option<Retained<NSView>> {
            guarded(None, || {
                let pane = usize::try_from(row).ok().and_then(|at| Pane::ALL.get(at))?;
                Some(super::window::sidebar_cell(self.mtm(), *pane))
            })
        }

        #[unsafe(method_id(tableView:rowViewForRow:))]
        fn row_view(&self, table: &NSTableView, _row: isize) -> Option<Retained<NSTableRowView>> {
            guarded(None, || Some(PanelRow::kept(table)))
        }

        #[unsafe(method(tableView:didAddRowView:forRow:))]
        fn row_added(&self, table: &NSTableView, _view: &NSTableRowView, _row: isize) {
            guarded((), || tint_symbols(table));
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selection_changed(&self, notification: &NSNotification) {
            guarded((), || {
                if let Some(table) = notification.object().and_then(|table| table.downcast::<NSTableView>().ok()) {
                    tint_symbols(&table);
                }
                with_open(|settings| settings.follow_sidebar());
            });
        }
    }

    impl Target {
        #[unsafe(method(termSettingsChanged:))]
        fn changed(&self, sender: Option<&AnyObject>) {
            guarded((), || {
                let tag = tag_of(sender);
                with_open(|settings| settings.changed(tag));
            });
        }

        #[unsafe(method(termSettingsAddProfile:))]
        fn add_profile(&self, _sender: Option<&AnyObject>) {
            guarded((), || {
                with_open(|settings| settings.add_profile());
            });
        }

        #[unsafe(method(termSettingsDeleteProfile:))]
        fn delete_profile(&self, _sender: Option<&AnyObject>) {
            guarded((), || {
                with_open(|settings| settings.delete_profile());
            });
        }

        #[unsafe(method(termSettingsRecord:))]
        fn record(&self, sender: Option<&AnyObject>) {
            guarded((), || {
                let tag = tag_of(sender);
                with_open(|settings| settings.record(tag));
            });
        }

        #[unsafe(method(termSettingsOpenFile:))]
        fn open_file(&self, _sender: Option<&AnyObject>) {
            guarded((), || crate::host::host().open_file());
        }
    }
);

fn tag_of(sender: Option<&AnyObject>) -> isize {
    sender
        .and_then(|sender| sender.downcast_ref::<NSControl>())
        .map_or(-1, |control| control.tag())
}

impl Target {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Target> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSObject's designated initializer, called once on the newly allocated object.
        unsafe { msg_send![super(this), init] }
    }
}
