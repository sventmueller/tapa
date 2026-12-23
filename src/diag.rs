//! What goes wrong out of the user's sight goes to the system log, where Console.app finds it under the app's name, and
//! to `app.log` in the log folder, which outlasts the system log; an app started from the Finder or the Dock has no
//! standard error anyone reads.

use objc2_foundation::NSString;

unsafe extern "C" {
    fn NSLog(format: *const NSString, ...);
}

pub(crate) fn report(what: &str, detail: &str) {
    let message = NSString::from_str(&format!("{}: {what}: {detail}", term_product::NAME));
    let format = NSString::from_str("%@");
    // SAFETY: One object placeholder and that one object, so nothing in the message is read as format.
    unsafe { NSLog(&*format, &*message as *const NSString) };
    ide_health::app_log::append(what, detail);
}
