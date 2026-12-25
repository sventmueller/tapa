//! The quick terminal (F45); its hotkey is registered with Carbon, which needs no accessibility permission.

mod hotkey;

use std::cell::Cell;

use ide_ui_common::workspace_host::WindowId;
use term_config::{Action, QuickPosition};

use crate::state::app;
use crate::window::Window;

thread_local! {
    static WINDOW: Cell<Option<WindowId>> = const { Cell::new(None) };
}

/// Again after the settings changed.
pub(crate) fn install() {
    let chords: Vec<term_config::Chord> = app()
        .bindings()
        .iter()
        .filter(|binding| binding.action == Action::QuickTerminal)
        .map(|binding| binding.chord.clone())
        .collect();
    hotkey::register(&chords);
}

pub(crate) fn toggle() {
    let app = app();
    let window = WINDOW.get().and_then(|id| app.window(id)).unwrap_or_else(|| {
        let window = Window::open_quick();
        WINDOW.set(Some(window.id()));
        window
    });
    let Some(quick) = window.quick_terminal() else { return };
    if quick.in_front() {
        quick.slide_out();
    } else {
        quick.slide_in();
    }
}

pub(crate) fn in_front() -> bool {
    WINDOW
        .get()
        .and_then(|id| app().window(id))
        .is_some_and(|window| window.quick_terminal().is_some_and(|quick| quick.in_front()))
}

/// Where the quick terminal is meant to be, which AppKit's window tells only once a slide is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Place {
    #[default]
    Away,
    /// Shown, or on its way in.
    Here,
    /// On its way out with the slide of this number.
    Leaving(u64),
}

#[derive(Debug, Default)]
pub(crate) struct Slides {
    place: Cell<Place>,
    count: Cell<u64>,
}

impl Slides {
    pub(crate) fn is_here(&self) -> bool {
        self.place.get() == Place::Here
    }

    pub(crate) fn come(&self) {
        self.place.set(Place::Here);
    }

    /// The number of the slide out to start; none where it is away or leaving already.
    pub(crate) fn leave(&self) -> Option<u64> {
        if !self.is_here() {
            return None;
        }
        self.count.set(self.count.get() + 1);
        self.place.set(Place::Leaving(self.count.get()));
        Some(self.count.get())
    }

    /// Slide out `number` is over; whether the window goes now, as it does not where it was called back.
    pub(crate) fn left(&self, number: u64) -> bool {
        let goes = self.place.get() == Place::Leaving(number);
        if goes {
            self.place.set(Place::Away);
        }
        goes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

impl From<QuickPosition> for Edge {
    fn from(position: QuickPosition) -> Edge {
        match position {
            QuickPosition::Top => Edge::Top,
            QuickPosition::Bottom => Edge::Bottom,
            QuickPosition::Left => Edge::Left,
            QuickPosition::Right => Edge::Right,
        }
    }
}

/// x, y, width and height from the bottom left: where it shows, and where it waits just beyond the screen's edge.
pub(crate) fn frames(visible: [f64; 4], full: [f64; 4], edge: Edge, size: f64, span: f64) -> ([f64; 4], [f64; 4]) {
    let [vx, vy, vw, vh] = visible;
    let [fx, fy, fw, fh] = full;
    match edge {
        Edge::Top | Edge::Bottom => {
            let (width, height) = ((vw * span).round(), (vh * size).round());
            let x = vx + ((vw - width) / 2.0).round();
            if edge == Edge::Top {
                ([x, vy + vh - height, width, height], [x, fy + fh, width, height])
            } else {
                ([x, vy, width, height], [x, fy - height, width, height])
            }
        }
        Edge::Left | Edge::Right => {
            let (width, height) = ((vw * size).round(), (vh * span).round());
            let y = vy + ((vh - height) / 2.0).round();
            if edge == Edge::Left {
                ([vx, y, width, height], [fx - width, y, width, height])
            } else {
                ([vx + vw - width, y, width, height], [fx + fw, y, width, height])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: [f64; 4] = [0.0, 0.0, 1440.0, 900.0];
    /// Below a 25 point menu bar, beside a 60 point Dock at the bottom.
    const VISIBLE: [f64; 4] = [0.0, 60.0, 1440.0, 815.0];

    #[test]
    fn a_call_during_the_slide_out_brings_it_back() {
        let slides = Slides::default();
        assert_eq!(slides.leave(), None, "it is away");
        slides.come();
        let first = slides.leave().expect("a slide out");
        assert!(!slides.is_here(), "the next press of the hotkey calls it back");
        assert_eq!(slides.leave(), None, "it leaves already");
        slides.come();
        assert!(!slides.left(first), "the slide it was called back from hides nothing");
        assert!(slides.is_here());
        let second = slides.leave().expect("a slide out");
        assert!(!slides.left(first));
        assert!(slides.left(second));
        assert!(!slides.left(second));
        assert!(!slides.is_here());
    }

    #[test]
    fn from_the_top_it_hangs_below_the_menu_bar_and_waits_above_the_screen() {
        let (shown, hidden) = frames(VISIBLE, FULL, Edge::Top, 0.4, 1.0);
        assert_eq!(shown, [0.0, 875.0 - 326.0, 1440.0, 326.0]);
        assert_eq!(hidden, [0.0, 900.0, 1440.0, 326.0]);
    }

    #[test]
    fn a_partial_span_is_centred_on_its_edge() {
        let (shown, _) = frames(VISIBLE, FULL, Edge::Bottom, 0.5, 0.5);
        assert_eq!(shown, [360.0, 60.0, 720.0, 408.0]);
        let (shown, hidden) = frames(VISIBLE, FULL, Edge::Right, 0.25, 1.0);
        assert_eq!(shown, [1080.0, 60.0, 360.0, 815.0]);
        assert_eq!(hidden[0], 1440.0, "waits right of the screen");
        let (_, hidden) = frames(VISIBLE, FULL, Edge::Left, 0.25, 1.0);
        assert_eq!(hidden[0], -360.0);
    }

    #[test]
    fn a_second_screen_keeps_its_origin() {
        let full = [1440.0, -200.0, 1920.0, 1080.0];
        let (shown, hidden) = frames(full, full, Edge::Top, 0.5, 1.0);
        assert_eq!(shown, [1440.0, 340.0, 1920.0, 540.0]);
        assert_eq!(hidden[1], 880.0);
    }
}
