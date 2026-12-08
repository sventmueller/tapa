//! The frame and sidebar width of the window last resized or arranged, for new windows. Kept apart from the restored
//! state and also with restoring off, as macOS apps keep their window size; not sealed, as sizes are no secret.

use std::cell::RefCell;
use std::path::Path;

use objc2_foundation::NSRect;
use serde::{Deserialize, Serialize};
use term_config::Config;

use super::frame::{Look, TabWindow};
use super::geometry;
use crate::state::app;

const FILE: &str = "window.json";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct Last {
    /// Origin and size in screen points.
    pub(crate) frame: [f64; 4],
    #[serde(default = "default_width")]
    pub(crate) sidebar_width: f64,
    /// The settings' columns and rows of a new window when the frame was taken.
    #[serde(default)]
    pub(crate) columns: u16,
    #[serde(default)]
    pub(crate) rows: u16,
}

fn default_width() -> f64 {
    geometry::SIDEBAR_WIDTH
}

impl Last {
    /// None once the settings' columns or rows changed, as the user then asked for that size.
    fn frame_for(&self, config: &Config) -> Option<[f64; 4]> {
        let [_, _, width, height] = self.frame;
        let same = self.columns == config.window.columns && self.rows == config.window.rows;
        (same && width > 0.0 && height > 0.0).then_some(self.frame)
    }

    fn look_for(this: Option<&Last>, config: &Config) -> Look {
        let width = this.map_or(geometry::SIDEBAR_WIDTH, |last| last.sidebar_width);
        Look {
            collapsed: !config.window.sidebar,
            width: width.clamp(geometry::SIDEBAR_MIN, geometry::SIDEBAR_MAX),
        }
    }
}

#[derive(Default)]
struct Kept {
    read: bool,
    last: Option<Last>,
    changed: bool,
}

thread_local! {
    static KEPT: RefCell<Kept> = RefCell::new(Kept::default());
}

fn with<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    if !KEPT.with(|kept| kept.borrow().read) {
        let last = read(&crate::restore::folder().join(FILE));
        KEPT.with(|kept| {
            let mut kept = kept.borrow_mut();
            if !kept.read {
                kept.read = true;
                kept.last = last;
            }
        });
    }
    KEPT.with(|kept| f(&mut kept.borrow_mut()))
}

impl Kept {
    fn remember(&mut self, last: Last) {
        if self.last != Some(last) {
            self.last = Some(last);
            self.changed = true;
        }
    }

    fn take_changed(&mut self) -> Option<Last> {
        self.last.filter(|_| std::mem::take(&mut self.changed))
    }
}

fn read(path: &Path) -> Option<Last> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

pub(super) fn remember(frame: &TabWindow, look: Look) {
    let full_screen = frame
        .ns()
        .styleMask()
        .contains(objc2_app_kit::NSWindowStyleMask::FullScreen);
    if full_screen {
        return;
    }
    let config = app().config();
    let rect = frame.ns().frame();
    let last = Last {
        frame: [rect.origin.x, rect.origin.y, rect.size.width, rect.size.height],
        sidebar_width: look.width,
        columns: config.window.columns,
        rows: config.window.rows,
    };
    with(|kept| kept.remember(last));
}

pub(crate) fn store() {
    if let Some(window) = crate::state::try_app()
        .and_then(|app| app.front())
        .filter(|window| !window.is_quick())
        && let Some(front) = window.front_frame().filter(|front| front.ns().isVisible())
    {
        remember(&front, front.look());
    }
    let Some(last) = with(Kept::take_changed) else {
        return;
    };
    let dir = crate::restore::folder();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(json) = serde_json::to_vec(&last)
        && let Err(error) = ide_core::atomic_write::write(&dir.join(FILE), &json)
    {
        ide_core::diag::report("storing the window size", &error);
    }
}

pub(super) fn frame(config: &Config) -> Option<NSRect> {
    let [x, y, width, height] = with(|kept| kept.last)?.frame_for(config)?;
    Some(NSRect::new(
        objc2_foundation::NSPoint::new(x, y),
        objc2_foundation::NSSize::new(width, height),
    ))
}

pub(super) fn look(config: &Config) -> Look {
    Last::look_for(with(|kept| kept.last).as_ref(), config)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn last() -> Last {
        Last {
            frame: [100.0, 200.0, 1100.0, 700.0],
            sidebar_width: 280.0,
            columns: Config::default().window.columns,
            rows: Config::default().window.rows,
        }
    }

    #[test]
    fn a_new_window_takes_the_last_frame_until_the_settings_size_changes() {
        let mut config = Config::default();
        assert_eq!(last().frame_for(&config), Some([100.0, 200.0, 1100.0, 700.0]));
        config.window.columns += 10;
        assert_eq!(last().frame_for(&config), None, "the new columns win");
        config.window.columns -= 10;
        config.window.rows += 1;
        assert_eq!(last().frame_for(&config), None, "the new rows win");
    }

    #[test]
    fn the_sidebar_follows_the_setting_and_keeps_its_width() {
        let mut config = Config::default();
        config.window.sidebar = false;
        let look = Last::look_for(Some(&last()), &config);
        assert!(look.collapsed);
        assert!((look.width - 280.0).abs() < f64::EPSILON);
        config.window.sidebar = true;
        let look = Last::look_for(None, &config);
        assert!(!look.collapsed);
        assert!((look.width - geometry::SIDEBAR_WIDTH).abs() < f64::EPSILON);
        let wide = Last {
            sidebar_width: 9000.0,
            ..last()
        };
        assert!((Last::look_for(Some(&wide), &config).width - geometry::SIDEBAR_MAX).abs() < f64::EPSILON);
    }

    #[test]
    fn a_size_is_written_once_after_each_change() {
        let mut kept = Kept::default();
        assert_eq!(kept.take_changed(), None);
        kept.remember(last());
        assert_eq!(kept.take_changed(), Some(last()));
        assert_eq!(kept.take_changed(), None, "written already");
        kept.remember(last());
        assert_eq!(kept.take_changed(), None, "the same size again is no change");
        let moved = Last {
            frame: [0.0, 0.0, 800.0, 600.0],
            ..last()
        };
        kept.remember(moved);
        assert_eq!(kept.take_changed(), Some(moved));
    }

    #[test]
    fn a_file_that_is_not_there_or_not_json_reads_as_nothing() {
        let dir = std::env::temp_dir().join(format!("tapa-last-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(read(&dir.join("missing.json")), None);
        std::fs::write(dir.join(FILE), b"not json").unwrap();
        assert_eq!(read(&dir.join(FILE)), None);
        std::fs::write(dir.join(FILE), serde_json::to_vec(&last()).unwrap()).unwrap();
        assert_eq!(read(&dir.join(FILE)), Some(last()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_with_only_the_frame_still_reads() {
        let back: Last = serde_json::from_str(r#"{"frame":[1.0,2.0,800.0,600.0]}"#).unwrap();
        assert!((back.sidebar_width - geometry::SIDEBAR_WIDTH).abs() < f64::EPSILON);
        assert_eq!(back.frame_for(&Config::default()), None, "taken under other settings");
        let json = serde_json::to_string(&last()).unwrap();
        assert_eq!(serde_json::from_str::<Last>(&json).unwrap(), last());
    }
}
