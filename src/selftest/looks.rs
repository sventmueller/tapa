//! The self-test's step `emphasize:`; a self-test running behind another app never gets the emphasized selection of a
//! key window on its own.

use objc2_app_kit::{NSTableView, NSView};

use crate::state::app;

pub(super) fn run(on: &str) {
    if !matches!(on, "on" | "off") {
        return crate::selftest::fail(format!("emphasize:{on} is not on or off"));
    }
    let Some(content) = app()
        .front()
        .and_then(|window| window.front_ns_window())
        .and_then(|window| window.contentView())
    else {
        return crate::selftest::fail("no window for emphasize");
    };
    let mut rows = 0;
    emphasize(&content, on == "on", &mut rows);
    say!("emphasize {on}: {rows} selected rows");
}

fn emphasize(view: &NSView, on: bool, rows: &mut usize) {
    if let Some(table) = view.downcast_ref::<NSTableView>() {
        for row in 0..table.numberOfRows() {
            if !table.isRowSelected(row) {
                continue;
            }
            if let Some(row_view) = table.rowViewAtRow_makeIfNecessary(row, false) {
                row_view.setEmphasized(on);
                *rows += 1;
            }
        }
    }
    for child in view.subviews().iter() {
        emphasize(&child, on, rows);
    }
}
