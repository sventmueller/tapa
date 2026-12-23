//! The panes' views as AppKit builds them, run on the process's main thread, which libtest keeps for itself.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test without libtest's harness, whose failures are panics"
)]

use ide_layout::panes::layout;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSSplitView, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use term_ui_panes::{Direction, Panes, Side};

fn session(mtm: MainThreadMarker) -> Retained<NSView> {
    NSView::new(mtm)
}

fn panes(mtm: MainThreadMarker) -> (Panes, Retained<NSView>) {
    let first = session(mtm);
    let panes = Panes::new(mtm, 1, first.clone());
    panes
        .view()
        .setFrame(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(800.0, 600.0)));
    (panes, first)
}

fn shown(panes: &Panes) -> Retained<NSView> {
    let subviews = panes.view().subviews();
    assert_eq!(subviews.len(), 1, "the container shows one view");
    subviews.objectAtIndex(0)
}

fn shares(panes: &Panes) -> Vec<f64> {
    match panes.to_layout(&|id| Some(id)) {
        Some(layout::Node::Split { shares, .. }) => shares,
        other => panic!("not a split: {other:?}"),
    }
}

fn one_pane_shows_its_session_alone(mtm: MainThreadMarker) {
    let (panes, first) = panes(mtm);
    assert_eq!((panes.len(), panes.focused(), panes.is_empty()), (1, Some(1), false));
    assert!(panes.holds(1) && !panes.holds(2));
    assert_eq!(shown(&panes), first);
    assert!((first.alphaValue() - 1.0).abs() < f64::EPSILON);
}

fn a_split_shows_both_and_dims_the_one_without_focus(mtm: MainThreadMarker) {
    let (panes, first) = panes(mtm);
    let second = session(mtm);
    panes.split(Side::Right, 2, second.clone());
    assert_eq!((panes.sessions(), panes.focused()), (vec![1, 2], Some(2)));
    let split = shown(&panes).downcast::<NSSplitView>().expect("a split view");
    assert!(split.isVertical(), "side by side");
    assert_eq!(split.subviews().len(), 2);
    assert!(first.alphaValue() < 1.0 && (second.alphaValue() - 1.0).abs() < f64::EPSILON);
    panes.focus(1);
    assert_eq!(panes.focused(), Some(1));
    assert!(second.alphaValue() < 1.0 && (first.alphaValue() - 1.0).abs() < f64::EPSILON);
    let third = session(mtm);
    panes.split(Side::Below, 3, third);
    assert_eq!(panes.sessions(), vec![1, 3, 2]);
}

fn stepping_wraps_around(mtm: MainThreadMarker) {
    let (panes, _) = panes(mtm);
    panes.split(Side::Right, 2, session(mtm));
    assert_eq!(panes.step(1), Some(1), "past the last pane to the first");
    assert_eq!(panes.step(-1), Some(2));
}

fn zoom_shows_the_active_pane_alone_and_back(mtm: MainThreadMarker) {
    let (panes, _) = panes(mtm);
    let second = session(mtm);
    panes.split(Side::Right, 2, second.clone());
    panes.toggle_zoom();
    assert!(panes.is_zoomed());
    assert_eq!(shown(&panes), second);
    panes.toggle_zoom();
    assert!(!panes.is_zoomed());
    assert!(shown(&panes).downcast::<NSSplitView>().is_ok());
}

fn resizing_moves_the_divider_and_equalizing_evens_it(mtm: MainThreadMarker) {
    let (panes, _) = panes(mtm);
    panes.split(Side::Right, 2, session(mtm));
    let even = shares(&panes);
    panes.resize(Direction::Right);
    let moved = shares(&panes);
    assert!(moved[0] > even[0], "{even:?} → {moved:?}");
    assert!((moved.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    panes.resize(Direction::Up);
    assert_eq!(shares(&panes), moved, "no split above or below to move");
    panes.equalize();
    assert_eq!(shares(&panes), even);
}

fn removing_takes_the_view_out_and_the_last_empties_the_tab(mtm: MainThreadMarker) {
    let (panes, first) = panes(mtm);
    let second = session(mtm);
    panes.split(Side::Right, 2, second.clone());
    assert!(!panes.remove(2));
    // SAFETY: Read on the main thread, which owns the view tree.
    assert!(unsafe { second.superview() }.is_none());
    assert_eq!((panes.sessions(), panes.focused()), (vec![1], Some(1)));
    assert_eq!(shown(&panes), first);
    assert!(panes.remove(1));
    assert!(panes.is_empty());
    assert!(panes.remove(1), "a session not held leaves the tab empty");
}

fn a_stored_shape_opens_again_with_its_shares(mtm: MainThreadMarker) {
    let (panes, _) = panes(mtm);
    panes.split(Side::Below, 2, session(mtm));
    panes.resize(Direction::Down);
    let stored = panes.to_layout(&|id| Some(id * 10)).expect("a shape");
    let again = Panes::from_layout(mtm, &stored, |document| (*document / 10, session(mtm))).expect("panes");
    assert_eq!(again.sessions(), vec![1, 2]);
    assert_eq!(again.to_layout(&|id| Some(id * 10)), Some(stored));
    let empty: layout::Node<u64> = layout::Node::Pane(layout::Pane {
        documents: Vec::new(),
        selected: 0,
    });
    assert!(Panes::from_layout(mtm, &empty, |_| (0, session(mtm))).is_none());
}

type Test = fn(MainThreadMarker);

fn main() {
    let mtm = MainThreadMarker::new().expect("a test without libtest's harness runs on the main thread");
    let tests: [(&str, Test); 7] = [
        ("one_pane_shows_its_session_alone", one_pane_shows_its_session_alone),
        (
            "a_split_shows_both_and_dims_the_one_without_focus",
            a_split_shows_both_and_dims_the_one_without_focus,
        ),
        ("stepping_wraps_around", stepping_wraps_around),
        (
            "zoom_shows_the_active_pane_alone_and_back",
            zoom_shows_the_active_pane_alone_and_back,
        ),
        (
            "resizing_moves_the_divider_and_equalizing_evens_it",
            resizing_moves_the_divider_and_equalizing_evens_it,
        ),
        (
            "removing_takes_the_view_out_and_the_last_empties_the_tab",
            removing_takes_the_view_out_and_the_last_empties_the_tab,
        ),
        (
            "a_stored_shape_opens_again_with_its_shares",
            a_stored_shape_opens_again_with_its_shares,
        ),
    ];
    for (name, test) in tests {
        test(mtm);
        println!("test {name} ... ok");
    }
}
