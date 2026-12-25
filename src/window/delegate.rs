//! The delegate of each of the app's `NSWindow`s; closing asks first while programs run (F213).
//! A tab's delegate goes with the tab when tabs trade windows in full screen, and with it the tab's undo.

use std::cell::Cell;

use dispatch2::MainThreadBound;
use ide_core::guarded;
use ide_ui_common::workspace_host::{TabId, WindowId};
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{NSWindow, NSWindowDelegate};
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSUndoManager};

/// Whether the user agreed to close the window. AppKit may ask `windowShouldClose:` twice for one closing, but a
/// window that stays open after all has to ask again the next time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Consent {
    #[default]
    Missing,
    /// For the current turn of the main loop.
    Given,
}

pub(crate) struct Ivars {
    pub(crate) window: WindowId,
    pub(crate) tab: Option<TabId>,
    consent: Cell<Consent>,
    undo: Retained<NSUndoManager>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and `Delegate` does not implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TermWindowDelegate"]
    #[ivars = Ivars]
    pub(crate) struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSWindowDelegate for Delegate {
        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self, _sender: &NSWindow) -> bool {
            // A panic while asking keeps the window, which would otherwise close without asking about unsaved files.
            guarded(false, || self.may_close())
        }

        #[unsafe(method_id(windowWillReturnUndoManager:))]
        fn will_return_undo_manager(&self, _window: &NSWindow) -> Option<Retained<NSUndoManager>> {
            Some(self.ivars().undo.clone())
        }

        #[unsafe(method(windowWillClose:))]
        fn will_close(&self, _notification: &NSNotification) {
            guarded((), || self.closing());
        }

        #[unsafe(method(windowDidBecomeKey:))]
        fn did_become_key(&self, notification: &NSNotification) {
            guarded((), || {
                self.became_key();
                if let Some(ns_window) = notification
                    .object()
                    .and_then(|object| object.downcast::<NSWindow>().ok())
                {
                    super::toolbar::follow_agents(&ns_window);
                }
            });
        }

        #[unsafe(method(windowDidEndLiveResize:))]
        fn did_end_live_resize(&self, _notification: &NSNotification) {
            guarded((), || {
                if let (Some(window), Some(tab)) = (crate::window::by_id(self.ivars().window), self.ivars().tab) {
                    window.frames.sync_group(tab);
                }
            });
        }

        #[unsafe(method(windowDidResignKey:))]
        fn did_resign_key(&self, _notification: &NSNotification) {
            guarded((), || {
                if let Some(window) = crate::window::by_id(self.ivars().window)
                    && let Some(quick) = window.quick.get()
                {
                    quick.resigned(window.id());
                }
            });
        }
    }
);

impl Delegate {
    pub(crate) fn new(mtm: MainThreadMarker, window: WindowId, tab: Option<TabId>) -> Retained<Delegate> {
        let this = Self::alloc(mtm).set_ivars(Ivars {
            window,
            tab,
            consent: Cell::new(Consent::default()),
            undo: NSUndoManager::new(mtm),
        });
        // SAFETY: NSObject's designated initializer, called once on the newly allocated object.
        unsafe { msg_send![super(this), init] }
    }

    fn may_close(&self) -> bool {
        if self.ivars().consent.get() == Consent::Given {
            return true;
        }
        let Some(window) = crate::window::by_id(self.ivars().window) else {
            return true;
        };
        let agreed = match self.ivars().tab {
            Some(tab) => window.may_close_tab(tab),
            None => window.may_close_window(),
        };
        if agreed {
            self.ivars().consent.set(Consent::Given);
            let this = MainThreadBound::new(self.retain(), self.mtm());
            ide_core::main_soon(move || {
                if let Some(mtm) = MainThreadMarker::new() {
                    this.get(mtm).ivars().consent.set(Consent::default());
                }
            });
        }
        agreed
    }

    fn closing(&self) {
        let Some(window) = crate::window::by_id(self.ivars().window) else {
            return;
        };
        match self.ivars().tab {
            Some(tab) => window.tab_window_closed(tab),
            None => window.closed(),
        }
    }

    fn became_key(&self) {
        let Some(window) = crate::window::by_id(self.ivars().window) else {
            return;
        };
        match self.ivars().tab {
            Some(tab) => window.tab_became_key(tab),
            None => window.front_seen(),
        }
        crate::remote::sync(
            window
                .selected_workspace()
                .and_then(|workspace| workspace.remote_machine()),
            ide_ui_remote::Trigger::Focus,
        );
    }
}
