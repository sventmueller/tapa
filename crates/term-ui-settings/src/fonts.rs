//! The installed monospaced font families the font pop-up offers.

use std::cell::OnceCell;

thread_local! {
    static FAMILIES: OnceCell<Vec<String>> = const { OnceCell::new() };
}

/// Sorted, read once per run.
pub(super) fn monospaced() -> Vec<String> {
    FAMILIES.with(|cell| cell.get_or_init(read).clone())
}

fn read() -> Vec<String> {
    objc2::MainThreadMarker::new().map_or_else(Vec::new, ide_ui_common::fonts::monospaced_families)
}
