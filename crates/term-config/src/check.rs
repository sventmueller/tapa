//! Reading a section leniently: a wrong value costs only its own field, an unknown key is named, and a number out of range is brought into it.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::key::{self, Key, Range};
use crate::{Config, Warning};

/// A place below a section: table keys, and `[n]` for the n-th item of an array.
type Place = Vec<String>;

pub(crate) fn section<T: Serialize + DeserializeOwned>(
    value: Option<toml::Value>,
    name: &str,
    default: T,
    warnings: &mut Vec<Warning>,
) -> T {
    let Some(value) = value else { return default };
    let defaults = toml::Value::try_from(&default).ok();
    let mut dropped = Vec::new();
    let read = match value.clone().try_into::<T>() {
        Ok(read) => read,
        Err(error) => per_field(&value, name, default, &error.to_string(), &mut dropped, warnings),
    };
    let shown = toml::Value::try_from(&read).ok();
    let known = [shown.as_ref(), defaults.as_ref()];
    unknown_keys(&value, known, &mut Vec::new(), name, &dropped, warnings);
    read
}

fn per_field<T: Serialize + DeserializeOwned>(
    value: &toml::Value,
    name: &str,
    default: T,
    error: &str,
    dropped: &mut Vec<Place>,
    warnings: &mut Vec<Warning>,
) -> T {
    let (Some(user), Ok(toml::Value::Table(mut base))) = (value.as_table(), toml::Value::try_from(&default)) else {
        warnings.push(Warning::at(name, format!("{name}: {error}")));
        return default;
    };
    let mut leaves = Vec::new();
    collect_leaves(user, &mut Vec::new(), &mut leaves);
    for (place, leaf) in leaves {
        let mut candidate = base.clone();
        put(&mut candidate, &place, leaf.clone());
        match toml::Value::Table(candidate.clone()).try_into::<T>() {
            Ok(_) => base = candidate,
            Err(error) => {
                let path = dotted(name, &place);
                warnings.push(Warning::at(path.clone(), format!("{path}: {error}")));
                dropped.push(place);
            }
        }
    }
    toml::Value::Table(base).try_into().unwrap_or(default)
}

fn collect_leaves<'a>(table: &'a toml::Table, place: &mut Place, leaves: &mut Vec<(Place, &'a toml::Value)>) {
    for (key, value) in table {
        place.push(key.clone());
        match value {
            toml::Value::Table(child) => collect_leaves(child, place, leaves),
            leaf => leaves.push((place.clone(), leaf)),
        }
        place.pop();
    }
}

fn put(table: &mut toml::Table, place: &[String], value: toml::Value) {
    match place {
        [] => {}
        [last] => {
            table.insert(last.clone(), value);
        }
        [first, rest @ ..] => {
            let child = table
                .entry(first.clone())
                .or_insert_with(|| toml::Value::Table(toml::Table::new()));
            if !child.is_table() {
                *child = toml::Value::Table(toml::Table::new());
            }
            if let toml::Value::Table(child) = child {
                put(child, rest, value);
            }
        }
    }
}

/// An empty table or list is let be, as a field that skips an empty value when written looks the same.
fn unknown_keys(
    user: &toml::Value,
    known: [Option<&toml::Value>; 2],
    place: &mut Place,
    name: &str,
    dropped: &[Place],
    warnings: &mut Vec<Warning>,
) {
    match user {
        toml::Value::Table(table) => {
            for (key, child) in table {
                place.push(key.clone());
                let inner = known.map(|known| known.and_then(|known| known.get(key.as_str())));
                if inner.iter().any(Option::is_some) {
                    unknown_keys(child, inner, place, name, dropped, warnings);
                } else if !is_empty(child) && !dropped.iter().any(|gone| gone.starts_with(place)) {
                    let path = dotted(name, place);
                    warnings.push(Warning::at(path.clone(), format!("unknown setting `{path}`")));
                }
                place.pop();
            }
        }
        toml::Value::Array(items) => {
            for (at, child) in items.iter().enumerate() {
                place.push(format!("[{at}]"));
                let inner = known.map(|known| known.and_then(|known| known.get(at)));
                unknown_keys(child, inner, place, name, dropped, warnings);
                place.pop();
            }
        }
        _ => {}
    }
}

fn is_empty(value: &toml::Value) -> bool {
    match value {
        toml::Value::Table(table) => table.is_empty(),
        toml::Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

fn dotted(name: &str, place: &[String]) -> String {
    let mut text = name.to_string();
    for part in place {
        if part.starts_with('[') {
            text.push_str(part);
        } else if !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            text.push('.');
            text.push_str(part);
        } else {
            text.push_str(&format!(".\"{part}\""));
        }
    }
    text
}

trait Amount: Copy {
    fn to_f64(self) -> f64;
    fn from_f64(value: f64) -> Self;
}

impl Amount for f64 {
    fn to_f64(self) -> f64 {
        self
    }

    fn from_f64(value: f64) -> f64 {
        value
    }
}

impl Amount for u8 {
    fn to_f64(self) -> f64 {
        f64::from(self)
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a value already brought into its range"
    )]
    fn from_f64(value: f64) -> u8 {
        value as u8
    }
}

impl Amount for u16 {
    fn to_f64(self) -> f64 {
        f64::from(self)
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a value already brought into its range"
    )]
    fn from_f64(value: f64) -> u16 {
        value as u16
    }
}

impl Amount for usize {
    #[expect(clippy::cast_precision_loss, reason = "the ranges end far below 2^52")]
    fn to_f64(self) -> f64 {
        self as f64
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a value already brought into its range"
    )]
    fn from_f64(value: f64) -> usize {
        value as usize
    }
}

fn fit<T: Amount>(value: &mut T, name: &str, range: Option<Range>, default: T, warnings: &mut Vec<Warning>) {
    let Some(range) = range else { return };
    let given = value.to_f64();
    let mut fitted = if given.is_nan() {
        default.to_f64()
    } else {
        given.clamp(range.low, range.high)
    };
    if range.whole {
        fitted = fitted.round();
    }
    if fitted.to_bits() != given.to_bits() {
        warnings.push(Warning::at(
            name,
            format!(
                "{name}: {given} is not a value from {} to {}; {fitted} applies",
                range.low, range.high
            ),
        ));
        *value = T::from_f64(fitted);
    }
}

fn fit_key<T: Amount>(value: &mut T, key: Key, default: T, warnings: &mut Vec<Warning>) {
    fit(value, &key.name(), key.range(), default, warnings);
}

pub(crate) fn ranges(config: &mut Config, warnings: &mut Vec<Warning>) {
    let d = Config::default();
    let w = warnings;
    fit_key(
        &mut config.window.interface_font_size,
        key::WINDOW_INTERFACE_FONT_SIZE,
        d.window.interface_font_size,
        w,
    );
    fit_key(&mut config.window.columns, key::WINDOW_COLUMNS, d.window.columns, w);
    fit_key(&mut config.window.rows, key::WINDOW_ROWS, d.window.rows, w);
    fit_key(
        &mut config.look.transparency,
        key::LOOK_TRANSPARENCY,
        d.look.transparency,
        w,
    );
    fit_key(
        &mut config.look.content_transparency,
        key::LOOK_CONTENT_TRANSPARENCY,
        d.look.content_transparency,
        w,
    );
    fit_key(
        &mut config.quick_terminal.size,
        key::QUICK_TERMINAL_SIZE,
        d.quick_terminal.size,
        w,
    );
    fit_key(
        &mut config.quick_terminal.span,
        key::QUICK_TERMINAL_SPAN,
        d.quick_terminal.span,
        w,
    );
    fit_key(
        &mut config.restore.scrollback_lines,
        key::RESTORE_SCROLLBACK_LINES,
        d.restore.scrollback_lines,
        w,
    );
    fit_key(&mut config.terminal_settings.font.size, key::FONT_SIZE, d.font.size, w);
    fit_key(
        &mut config.terminal_settings.font.line_height,
        key::FONT_LINE_HEIGHT,
        d.font.line_height,
        w,
    );
    fit_key(
        &mut config.terminal_settings.theme.minimum_contrast,
        key::THEME_MINIMUM_CONTRAST,
        d.theme.minimum_contrast,
        w,
    );
    fit_key(
        &mut config.terminal_settings.terminal.scrollback,
        key::TERMINAL_SCROLLBACK,
        d.terminal.scrollback,
        w,
    );
    fit_key(&mut config.agent.font_size, key::AGENT_FONT_SIZE, d.agent.font_size, w);
    fit_key(
        &mut config.editor.font_size,
        key::EDITOR_FONT_SIZE,
        d.editor.font_size,
        w,
    );
    for (at, profile) in config.terminal_settings.profiles.iter_mut().enumerate() {
        if let Some(font) = &mut profile.font {
            let size = format!("profile[{at}].font.size");
            fit(&mut font.size, &size, key::FONT_SIZE.range(), d.font.size, w);
            let height = format!("profile[{at}].font.line_height");
            fit(
                &mut font.line_height,
                &height,
                key::FONT_LINE_HEIGHT.range(),
                d.font.line_height,
                w,
            );
        }
        if let Some(theme) = &mut profile.theme {
            let contrast = format!("profile[{at}].theme.minimum_contrast");
            fit(
                &mut theme.minimum_contrast,
                &contrast,
                key::THEME_MINIMUM_CONTRAST.range(),
                d.theme.minimum_contrast,
                w,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Config;

    #[test]
    fn a_section_that_is_no_table_costs_only_itself() {
        let (config, warnings) = Config::parse("version = 1\nfont = 3\n[cursor]\nstyle = \"bar\"\n");
        assert_eq!(config.font, Config::default().font);
        assert_eq!(config.cursor.style, crate::CursorStyle::Bar);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
    }

    #[test]
    fn whole_numbers_beyond_their_range_are_brought_into_it() {
        let text = "version = 1\n[window]\ncolumns = 60000\n[look]\ncontent_transparency = 200\n";
        let (config, warnings) = Config::parse(text);
        let most = crate::key::WINDOW_COLUMNS.range().unwrap().high;
        assert_eq!(f64::from(config.window.columns), most);
        assert_eq!(config.look.content_transparency, ide_theme::MOST_TRANSPARENT);
        assert_eq!(warnings.len(), 2, "{warnings:?}");
    }

    #[test]
    fn a_wrong_value_in_a_profile_costs_only_that_value() {
        let text = "version = 1\n[[profile]]\nname = \"A\"\n[profile.font]\nsize = 900\nline_height = 90\n[profile.theme]\nminimum_contrast = 90\n";
        let (config, warnings) = Config::parse(text);
        let font = config.profiles[0].font.as_ref().unwrap();
        assert_eq!(font.size, crate::key::FONT_SIZE.range().unwrap().high);
        assert_eq!(warnings.len(), 3, "{warnings:?}");
    }
}
