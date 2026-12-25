//! How the windows are dressed: the system's colours or a theme, file icons and how much of the desktop shows through.

use ide_theme::{Choice, Transparency};
use serde::{Deserialize, Serialize};

/// The look, in the words of the settings file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// Whether a theme colours the windows; without one they have the system's colours.
    pub themed: bool,
    /// The theme in light and dark alike.
    pub theme: String,
    /// Whether `light` and `dark` take turns as macOS changes.
    pub follow_system: bool,
    /// The theme while macOS is light.
    pub light: String,
    /// The theme while macOS is dark.
    pub dark: String,
    /// Raises faint text of a theme to a readable contrast.
    pub raise_faint: bool,
    /// The set of file icons; empty for the app's own.
    pub icons: String,
    /// How much of the desktop shows through sidebars and bars, in percent; this stays on each Mac.
    pub transparency: u8,
    /// How much of it shows through terminals, agents and code, in percent; this stays on each Mac.
    pub content_transparency: u8,
}

impl Default for Look {
    fn default() -> Look {
        Look::of(&Choice::default(), Transparency::default())
    }
}

impl Look {
    /// The look that `choice` and `transparency` make.
    pub fn of(choice: &Choice, transparency: Transparency) -> Look {
        let choice = choice.clone();
        Look {
            themed: choice.themed,
            theme: choice.theme,
            follow_system: choice.follow_system,
            light: choice.light,
            dark: choice.dark,
            raise_faint: choice.raise,
            icons: choice.icons,
            transparency: transparency.frame,
            content_transparency: transparency.content,
        }
    }

    /// Which theme and icons it asks for.
    pub fn choice(&self) -> Choice {
        Choice {
            themed: self.themed,
            theme: self.theme.clone(),
            follow_system: self.follow_system,
            light: self.light.clone(),
            dark: self.dark.clone(),
            raise: self.raise_faint,
            icons: self.icons.clone(),
        }
    }

    /// How translucent it asks the windows to be.
    pub fn transparency(&self) -> Transparency {
        Transparency {
            frame: self.transparency,
            content: self.content_transparency,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_section_is_read_and_a_percentage_out_of_range_is_brought_into_it() {
        let text = "version = 1\n[look]\nthemed = true\ntheme = \"Nord\"\ntransparency = 37\n";
        let (config, warnings) = crate::Config::parse(text);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.look.choice().wanted(true), Some("Nord"));
        assert_eq!(config.look.transparency().frame, 37);
        assert!(config.look.raise_faint);
        let (config, warnings) = crate::Config::parse("version = 1\n[look]\ntransparency = 95\n");
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert_eq!(config.look.transparency, ide_theme::MOST_TRANSPARENT);
    }

    #[test]
    fn a_look_comes_back_from_what_it_was_made_of() {
        let look = Look {
            themed: true,
            dark: "Nord".into(),
            icons: "Material".into(),
            transparency: 12,
            content_transparency: 34,
            ..Look::default()
        };
        assert_eq!(Look::of(&look.choice(), look.transparency()), look);
    }
}
