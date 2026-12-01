//! What goes wrong out of the user's sight goes to the system log, where Console.app finds it under the app's name; an
//! app started from the Finder or the Dock has no standard error anyone reads.

use objc2_foundation::NSString;

unsafe extern "C" {
    fn NSLog(format: *const NSString, ...);
}

/// Writes to the system log that `what` failed with `detail`.
pub(crate) fn report(what: &str, detail: &str) {
    let message = NSString::from_str(&format!("{}: {what}: {detail}", term_product::NAME));
    let format = NSString::from_str("%@");
    // SAFETY: A valid format with one object placeholder and that one object, so nothing in the message is read as
    // format.
    unsafe { NSLog(&*format, &*message as *const NSString) };
}
