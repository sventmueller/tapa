//! Updates through Sparkle (F75), which only release bundles carry and only those whose Info.plist names a feed turn
//! on; Sparkle asks on the second launch whether it may check on its own, and until then the app makes no request.
//! Nothing before the first frame needs it, so it loads a while after that; the menu item goes to the app delegate,
//! which loads it at once when the item is chosen first.

use std::cell::OnceCell;
use std::time::Duration;

use ide_ui_common::util::{item, ns, set_target};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::NSMenuItem;
use objc2_foundation::{NSBundle, NSURL};
use splat_i18n::t;

thread_local! {
    static CONTROLLER: OnceCell<Option<Retained<AnyObject>>> = const { OnceCell::new() };
}

/// How long after the first frame Sparkle loads and starts its updater.
const LOAD_AFTER: Duration = Duration::from_secs(1);

/// Loads Sparkle and starts the updater, once; none in builds without it.
fn controller() -> Option<Retained<AnyObject>> {
    CONTROLLER.with(|cell| cell.get_or_init(load).clone())
}

/// Sparkle.framework in the app's Frameworks folder, where the Info.plist names a feed.
fn framework() -> Option<Retained<NSURL>> {
    let main = NSBundle::mainBundle();
    main.objectForInfoDictionaryKey(&ns("SUFeedURL"))?;
    main.privateFrameworksURL()?
        .URLByAppendingPathComponent(&ns("Sparkle.framework"))
}

fn load() -> Option<Retained<AnyObject>> {
    let url = framework()?;
    let bundle = NSBundle::bundleWithURL(&url)?;
    // SAFETY: Loading runs no initializers that need the app. The hardened runtime refuses the framework unless it
    // carries the app's Team ID, which the release signature gives it.
    if !unsafe { bundle.load() } {
        return None;
    }
    let class = AnyClass::get(c"SPUStandardUpdaterController")?;
    // SAFETY: Sparkle's documented initializer on a freshly allocated instance; both delegates are optional.
    unsafe {
        let allocated: Allocated<AnyObject> = msg_send![class, alloc];
        msg_send![
            allocated,
            initWithStartingUpdater: true,
            updaterDelegate: None::<&AnyObject>,
            userDriverDelegate: None::<&AnyObject>
        ]
    }
}

/// Loads Sparkle a while after the next frame, the first of the app's window.
pub(crate) fn load_later() {
    term_base::main_thread::after_frame(|| {
        term_base::main_after(LOAD_AFTER, || {
            let _ = controller();
        });
    });
}

/// "Nach Updates suchen …" for the app menu, sent to `target`, or none in builds without Sparkle.
pub(crate) fn menu_item(mtm: MainThreadMarker, target: &AnyObject) -> Option<Retained<NSMenuItem>> {
    framework()?;
    let check = item(mtm, t("Nach Updates suchen …"), Some(sel!(termCheckForUpdates:)), "");
    set_target(&check, target);
    Some(check)
}

/// Looks for an update now, as the menu item asks.
pub(crate) fn check(sender: Option<&AnyObject>) {
    if let Some(controller) = controller() {
        // SAFETY: SPUStandardUpdaterController's action for the menu item, with the item as its sender.
        let () = unsafe { msg_send![&*controller, checkForUpdates: sender] };
    }
}

/// Whether the menu item can be chosen: before Sparkle loads, and while it runs no check.
pub(crate) fn can_check() -> bool {
    match CONTROLLER.with(|cell| cell.get().cloned()) {
        None => true,
        Some(None) => false,
        // SAFETY: Sparkle 2's `updater` of the controller and `canCheckForUpdates` of the updater, both properties.
        Some(Some(controller)) => unsafe {
            let updater: Option<Retained<AnyObject>> = msg_send![&*controller, updater];
            updater.is_some_and(|updater| msg_send![&*updater, canCheckForUpdates])
        },
    }
}
