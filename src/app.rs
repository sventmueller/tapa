//! The app's delegate (F213, F216).

use std::cell::Cell;

use ide_core::guarded;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationDelegate, NSApplicationTerminateReply, NSMenuItem, NSMenuItemValidation,
};
use objc2_foundation::{
    NSArray, NSData, NSDictionary, NSError, NSNotification, NSObject, NSObjectProtocol, NSString, NSURL,
};
use term_config::Action;

use crate::feedback::Page;
use crate::state::try_app;
use crate::window::Window;

pub(crate) struct Ivars {
    /// It then opens instead of the first window.
    opened_at_launch: Cell<bool>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and `AppDelegate` does not implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TermAppDelegate"]
    #[ivars = Ivars]
    pub(crate) struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _notification: &NSNotification) {
            guarded((), || {
                ide_health::startup::mark("launched");
                crate::window::spoken_tab::install();
                crate::window::watch_presses();
                crate::memory::start();
                let restored = crate::restore::reopen();
                ide_health::startup::mark("restored");
                if !restored && !self.ivars().opened_at_launch.get() {
                    Window::open(None, None);
                }
                ide_health::startup::mark("window");
                NSApplication::sharedApplication(self.mtm()).activate();
                crate::updates::load_later();
                // Not needed for the first frame, which it would hold up by about 10 ms.
                ide_core::main_after(std::time::Duration::from_millis(300), || {
                    guarded((), crate::editor_tab::offer_recovered);
                });
                crate::dictation::launched();
                crate::companion::install();
                // CloudKit and iCloud Drive's folder answer slowly at times, and neither is needed for the first frame.
                ide_core::main_after(std::time::Duration::from_millis(300), || {
                    guarded((), || {
                        if let Some(mtm) = MainThreadMarker::new() {
                            crate::companion::launched(mtm);
                        }
                        term_config_sync::launched();
                    });
                });
                let traffic = ide_core::logs_dir().join(ide_claude::record::FOLDER);
                let _ = ide_core::lane::DISK.try_run(move || ide_claude::record::prune(&traffic));
                // The start peaks at about twice what the app then holds.
                ide_core::memory::give_back_soon();
                #[cfg(feature = "selftest")]
                crate::selftest::start();
            });
        }

        #[unsafe(method(application:didRegisterForRemoteNotificationsWithDeviceToken:))]
        fn registered_for_pushes(&self, _app: &NSApplication, _token: &NSData) {
            guarded((), || ide_ui_companion::latency("registered for pushes"));
        }

        #[unsafe(method(application:didFailToRegisterForRemoteNotificationsWithError:))]
        fn failed_to_register_for_pushes(&self, _app: &NSApplication, error: &NSError) {
            guarded((), || {
                ide_core::diag::report("registering for the iPhone's pushes", error.localizedDescription());
            });
        }

        #[unsafe(method(application:didReceiveRemoteNotification:))]
        fn received_push(&self, _app: &NSApplication, user_info: &NSDictionary<NSString, AnyObject>) {
            guarded((), || ide_ui_companion::received_push(user_info));
        }

        #[unsafe(method(applicationDidBecomeActive:))]
        fn did_become_active(&self, _notification: &NSNotification) {
            guarded((), crate::window::app_activated);
        }

        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _sender: &NSApplication) -> NSApplicationTerminateReply {
            guarded(NSApplicationTerminateReply::TerminateNow, || crate::quit::should_terminate(self.mtm()))
        }

        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn terminate_after_last_window(&self, _sender: &NSApplication) -> bool {
            false
        }

        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn should_handle_reopen(&self, _sender: &NSApplication, visible: bool) -> bool {
            guarded(true, || {
                let none = try_app().is_none_or(|app| {
                    app.windows()
                        .iter()
                        .all(|window| window.is_quick() || window.is_asleep())
                });
                if !visible && none {
                    Window::open(None, None);
                }
                true
            })
        }

        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _application: &NSApplication, urls: &NSArray<NSURL>) {
            guarded((), || {
                self.ivars().opened_at_launch.set(true);
                for url in urls.iter() {
                    let Some(text) = url.absoluteString() else { continue };
                    if let Some(request) = crate::open::request(&text.to_string()) {
                        crate::open::carry_out(request);
                    }
                }
            });
        }
    }

    unsafe impl NSMenuItemValidation for AppDelegate {
        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            guarded(true, || crate::menu::validate(item))
        }
    }

    impl AppDelegate {
        #[unsafe(method(termAbout:))]
        fn about(&self, _sender: Option<&AnyObject>) {
            guarded((), || crate::about::show(self.mtm()));
        }

        #[unsafe(method(termCheckForUpdates:))]
        fn check_for_updates(&self, sender: Option<&AnyObject>) {
            guarded((), || crate::updates::check(sender));
        }

        #[unsafe(method(termReportProblem:))]
        fn report_problem(&self, _sender: Option<&AnyObject>) {
            guarded((), || crate::feedback::open(Page::Problem));
        }

        #[unsafe(method(termSuggestFeature:))]
        fn suggest_feature(&self, _sender: Option<&AnyObject>) {
            guarded((), || crate::feedback::open(Page::Idea));
        }

        #[unsafe(method(termOpenRepository:))]
        fn open_repository(&self, _sender: Option<&AnyObject>) {
            guarded((), || crate::feedback::open(Page::Repository));
        }

        #[unsafe(method(termAction:))]
        fn action(&self, sender: Option<&AnyObject>) {
            guarded((), || {
                let tag = sender
                    .and_then(|sender| sender.downcast_ref::<NSMenuItem>())
                    .map_or(-1, |item| item.tag());
                if let Some(action) = usize::try_from(tag).ok().and_then(|tag| Action::ALL.get(tag)) {
                    crate::menu::perform(*action);
                }
            });
        }
    }
);

impl AppDelegate {
    pub(crate) fn new(mtm: MainThreadMarker) -> Retained<AppDelegate> {
        let this = Self::alloc(mtm).set_ivars(Ivars {
            opened_at_launch: Cell::new(false),
        });
        // SAFETY: NSObject's designated initializer, called once on the newly allocated object.
        unsafe { msg_send![super(this), init] }
    }
}
