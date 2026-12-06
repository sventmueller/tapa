//! Keeps the tests' windows off the owner's screen and the app from taking the keyboard; a modal alert fails the test
//! instead of waiting for a click that never comes.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use objc2::ffi::NSInteger;
use objc2::runtime::{AnyClass, Bool, Imp, Sel};
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSApplication, NSWindow};
use objc2_core_foundation::CGFloat;

type Order = unsafe extern "C-unwind" fn(&NSWindow, Sel, NSInteger, NSInteger);
type Alpha = unsafe extern "C-unwind" fn(&NSWindow, Sel, CGFloat);

static ORDER: OnceLock<Order> = OnceLock::new();
static ALPHA: OnceLock<Alpha> = OnceLock::new();
static ACTIVATIONS: AtomicUsize = AtomicUsize::new(0);
static TERMINATIONS: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C-unwind" fn order(window: &NSWindow, cmd: Sel, place: NSInteger, relative: NSInteger) {
    window.setAlphaValue(0.0);
    window.setIgnoresMouseEvents(true);
    if let Some(original) = ORDER.get() {
        // SAFETY: The original implementation of the same selector, called with the arguments it was given.
        unsafe { original(window, cmd, place, relative) };
    }
}

unsafe extern "C-unwind" fn alpha(window: &NSWindow, cmd: Sel, _value: CGFloat) {
    if let Some(original) = ALPHA.get() {
        // SAFETY: The original implementation of the same selector, called with transparency in place of the value.
        unsafe { original(window, cmd, 0.0) };
    }
}

unsafe extern "C-unwind" fn activate(_app: &NSApplication, _cmd: Sel) {
    ACTIVATIONS.fetch_add(1, Ordering::Relaxed);
}

unsafe extern "C-unwind" fn activate_ignoring(_app: &NSApplication, _cmd: Sel, _ignoring: Bool) {
    ACTIVATIONS.fetch_add(1, Ordering::Relaxed);
}

unsafe extern "C-unwind" fn terminate(_app: &NSApplication, _cmd: Sel, _sender: *const objc2::runtime::AnyObject) {
    TERMINATIONS.fetch_add(1, Ordering::Relaxed);
}

/// In the tests asking to quit never ends the process.
pub(crate) fn terminations() -> usize {
    TERMINATIONS.load(Ordering::Relaxed)
}

unsafe extern "C-unwind" fn modal(_receiver: &NSApplication, _cmd: Sel) -> NSInteger {
    panic!("a modal alert ran, which nobody answers in a test");
}

unsafe extern "C-unwind" fn modal_for(_receiver: &NSApplication, _cmd: Sel, _window: &NSWindow) -> NSInteger {
    panic!("a modal window ran, which nobody answers in a test");
}

/// # Safety
/// `imp` has the signature of the method it replaces.
unsafe fn replace(class: &AnyClass, selector: Sel, imp: Imp) -> Imp {
    let method = class
        .instance_method(selector)
        .unwrap_or_else(|| panic!("{} has no {selector:?}", class.name().to_string_lossy()));
    // SAFETY: The caller passes an implementation of the method's signature.
    unsafe { method.set_implementation(imp) }
}

/// Once, before the first window.
pub(super) fn install() {
    let window = AnyClass::get(c"NSWindow").expect("AppKit is linked");
    let app = AnyClass::get(c"NSApplication").expect("AppKit is linked");
    let alert = AnyClass::get(c"NSAlert").expect("AppKit is linked");
    // SAFETY: Each implementation and each kept original has the signature of the selector it replaces.
    unsafe {
        let original = replace(
            window,
            sel!(orderWindow:relativeTo:),
            std::mem::transmute::<Order, Imp>(order),
        );
        let _ = ORDER.set(std::mem::transmute::<Imp, Order>(original));
        let original = replace(window, sel!(setAlphaValue:), std::mem::transmute::<Alpha, Imp>(alpha));
        let _ = ALPHA.set(std::mem::transmute::<Imp, Alpha>(original));
        type Activate = unsafe extern "C-unwind" fn(&NSApplication, Sel);
        type ActivateIgnoring = unsafe extern "C-unwind" fn(&NSApplication, Sel, Bool);
        type Modal = unsafe extern "C-unwind" fn(&NSApplication, Sel) -> NSInteger;
        type ModalFor = unsafe extern "C-unwind" fn(&NSApplication, Sel, &NSWindow) -> NSInteger;
        replace(app, sel!(activate), std::mem::transmute::<Activate, Imp>(activate));
        replace(
            app,
            sel!(activateIgnoringOtherApps:),
            std::mem::transmute::<ActivateIgnoring, Imp>(activate_ignoring),
        );
        type Terminate = unsafe extern "C-unwind" fn(&NSApplication, Sel, *const objc2::runtime::AnyObject);
        replace(app, sel!(terminate:), std::mem::transmute::<Terminate, Imp>(terminate));
        replace(
            app,
            sel!(runModalForWindow:),
            std::mem::transmute::<ModalFor, Imp>(modal_for),
        );
        replace(alert, sel!(runModal), std::mem::transmute::<Modal, Imp>(modal));
    }
}

pub(super) fn check(mtm: MainThreadMarker) -> Result<(), String> {
    let app = NSApplication::sharedApplication(mtm);
    if app.isActive() {
        return Err("the app became active".into());
    }
    let seen: Vec<String> = app
        .windows()
        .iter()
        .filter(|window| window.isVisible() && window.alphaValue() > 0.0)
        .map(|window| window.title().to_string())
        .collect();
    if seen.is_empty() {
        Ok(())
    } else {
        Err(format!("windows could be seen: {seen:?}"))
    }
}
