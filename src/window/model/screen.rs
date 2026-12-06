//! Where a window fits on the screens.

use objc2_foundation::NSRect;

pub(in crate::window) fn mostly_within(frame: NSRect, visible: NSRect) -> bool {
    let left = frame.origin.x.max(visible.origin.x);
    let right = (frame.origin.x + frame.size.width).min(visible.origin.x + visible.size.width);
    let bottom = frame.origin.y.max(visible.origin.y);
    let top = (frame.origin.y + frame.size.height).min(visible.origin.y + visible.size.height);
    (right - left).max(0.0) * (top - bottom).max(0.0) >= 0.5 * frame.size.width * frame.size.height
}

/// None when it fits already.
pub(in crate::window) fn fitted(mut frame: NSRect, visible: NSRect) -> Option<NSRect> {
    if frame.size.width <= visible.size.width && frame.size.height <= visible.size.height {
        return None;
    }
    frame.size.width = frame.size.width.min(visible.size.width);
    frame.size.height = frame.size.height.min(visible.size.height);
    frame.origin.x = frame.origin.x.clamp(
        visible.origin.x,
        visible.origin.x + visible.size.width - frame.size.width,
    );
    frame.origin.y = frame.origin.y.clamp(
        visible.origin.y,
        visible.origin.y + visible.size.height - frame.size.height,
    );
    Some(frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_foundation::{NSPoint, NSSize};

    fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
    }

    #[test]
    fn a_window_counts_as_on_a_screen_while_half_of_it_shows_there() {
        let screen = rect(0.0, 0.0, 1000.0, 800.0);
        assert!(mostly_within(rect(100.0, 100.0, 400.0, 300.0), screen));
        assert!(
            mostly_within(rect(800.0, 100.0, 400.0, 300.0), screen),
            "half of it shows"
        );
        assert!(!mostly_within(rect(900.0, 100.0, 400.0, 300.0), screen));
        assert!(
            !mostly_within(rect(-2000.0, 0.0, 400.0, 300.0), screen),
            "a screen now gone"
        );
    }

    #[test]
    fn a_window_too_big_for_its_screen_shrinks_into_it() {
        let screen = rect(0.0, 25.0, 1000.0, 775.0);
        assert_eq!(fitted(rect(10.0, 30.0, 400.0, 300.0), screen), None);
        let fitted = fitted(rect(500.0, -100.0, 1400.0, 500.0), screen).unwrap_or(screen);
        assert_eq!(fitted, rect(0.0, 25.0, 1000.0, 500.0));
    }
}
