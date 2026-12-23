//! The panes whose controls each edit one setting: window, font, colours, cursor, terminal and input.

use std::rc::Rc;

use ide_core::explain::Explained;
use ide_ui_common::{
    style::space,
    util::{label, ns, set_action},
};
use objc2::rc::Retained;
use objc2::sel;
use objc2_app_kit::{NSButton, NSStackView, NSView};
use objc2_foundation::NSArray;
use splat_i18n::{t, tf};
use term_config::key::{self, Key, Range};
use term_config::{Config, CursorStyle, OptionAsMeta, QuickPosition, number, strings};

use super::form::{Fields, Form, Items, Read, Shown, Write};

/// A checkbox row: its label, the checkbox's title, how to read it and where it is written.
type CheckRow = (&'static str, &'static str, fn(&Config) -> bool, Key);

pub(super) fn flag(get: fn(&Config) -> bool, place: Key) -> (Read, Write) {
    (
        Box::new(move |config| Shown::Bool(get(config))),
        Rc::new(move |doc, shown| {
            doc.set(place, shown.on());
            Ok(true)
        }),
    )
}

pub(super) fn word(get: fn(&Config) -> String, place: Key) -> (Read, Write) {
    (
        Box::new(move |config| Shown::Text(get(config))),
        Rc::new(move |doc, shown| {
            doc.set(place, shown.text());
            Ok(true)
        }),
    )
}

pub(super) fn amount(get: fn(&Config) -> f64, place: Key) -> (Read, Write) {
    (
        Box::new(move |config| Shown::Text(format_number(get(config)))),
        Rc::new(move |doc, shown| {
            let value = read_in(shown.text(), place)?;
            doc.set(place, number(value));
            Ok(true)
        }),
    )
}

/// `value` with the decimal separator of the user's region.
pub(super) fn format_number(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        let separator = objc2_foundation::NSLocale::currentLocale()
            .decimalSeparator()
            .to_string();
        format!("{value}").replace('.', &separator)
    }
}

pub(super) fn read_in(text: &str, place: Key) -> Result<f64, Explained> {
    let range = place.range().unwrap_or(Range {
        low: f64::MIN,
        high: f64::MAX,
        whole: false,
    });
    let text = text.trim().replace(',', ".");
    match text.parse::<f64>() {
        Ok(value) if (range.low..=range.high).contains(&value) && (!range.whole || value.fract() == 0.0) => Ok(value),
        _ => Err(Explained(tf(
            "„{}“ ist keine Zahl von {} bis {}.",
            &[&text, &format_number(range.low), &format_number(range.high)],
        ))),
    }
}

/// Fixed choices of title and the value the file writes.
pub(super) fn fixed(choices: Vec<(&'static str, &'static str)>) -> Items {
    Box::new(move |_| {
        choices
            .iter()
            .map(|(title, value)| ((*title).to_string(), (*value).to_string()))
            .collect()
    })
}

pub(super) fn text_row(fields: &Fields, form: &mut Form, title: &str, width: f64, (read, write): (Read, Write)) {
    let (field, _) = fields.text(width, read, write);
    form.row(title, &field);
}

pub(super) fn check_row(fields: &Fields, form: &mut Form, title: &str, label: &str, (read, write): (Read, Write)) {
    let (button, _) = fields.check(label, read, write);
    form.row(title, &button);
}

pub(super) fn popup_row(fields: &Fields, form: &mut Form, title: &str, items: Items, (read, write): (Read, Write)) {
    let (button, _) = fields.popup(items, read, write);
    form.row(title, &button);
}

pub(super) fn window(fields: &Fields) -> (Retained<NSView>, Retained<super::sync::SyncRow>) {
    let mut form = Form::new(fields.mtm());
    popup_row(
        fields,
        &mut form,
        t("Erscheinungsbild:"),
        fixed(vec![
            (t("Wie das System"), "system"),
            (t("Hell"), "light"),
            (t("Dunkel"), "dark"),
        ]),
        word(|c| c.window.appearance.id().to_string(), key::WINDOW_APPEARANCE),
    );
    form.gap();
    font_sizes(fields, &mut form);
    form.gap();
    check_row(
        fields,
        &mut form,
        t("Fenster:"),
        t("Seitenleiste in neuen Fenstern zeigen"),
        flag(|c| c.window.sidebar, key::WINDOW_SIDEBAR),
    );
    form.hint(t(
        "Die Seitenleiste listet die Arbeitsbereiche; ihre Taste in der Werkzeugleiste blendet sie je Fenster aus.",
    ));
    check_row(
        fields,
        &mut form,
        "",
        t("Arbeitsbereich per Klick auf den Namen umbenennen"),
        flag(|c| c.window.rename_on_click, key::WINDOW_RENAME_ON_CLICK),
    );
    form.hint(t(
        "Ausgeschaltet zeigt die Zeile keinen Stift, und umbenannt wird nur über das Kontextmenü der Zeile.",
    ));
    check_row(
        fields,
        &mut form,
        "",
        t("Vor dem Schließen laufender Programme fragen"),
        flag(|c| c.window.confirm_close, key::WINDOW_CONFIRM_CLOSE),
    );
    form.gap();
    size_row(fields, &mut form);
    form.gap();
    let inherit: [CheckRow; 2] = [
        (
            t("Ordner übernehmen:"),
            t("Neues Fenster"),
            |c| c.window.inherit_directory.window,
            key::WINDOW_INHERIT_DIRECTORY_WINDOW,
        ),
        (
            "",
            t("Neuer Bereich"),
            |c| c.window.inherit_directory.split,
            key::WINDOW_INHERIT_DIRECTORY_SPLIT,
        ),
    ];
    for (title, check, get, path) in inherit {
        check_row(fields, &mut form, title, check, flag(get, path));
    }
    form.hint(t("Ein neues Fenster startet im Ordner des Arbeitsbereichs, ein neuer Bereich in dem der aktiven Sitzung. Neue Tabs starten immer im Ordner ihres Arbeitsbereichs."));
    quick_and_restore(fields, &mut form);
    form.gap();
    let engines = fixed(
        term_config::SearchEngine::ALL
            .iter()
            .map(|engine| (engine.name(), engine.id()))
            .collect(),
    );
    popup_row(
        fields,
        &mut form,
        t("Suchmaschine:"),
        engines,
        word(
            |c: &Config| c.browser.search_engine.id().to_string(),
            key::BROWSER_SEARCH_ENGINE,
        ),
    );
    form.gap();
    // SAFETY: A nil target and no action until `set_action` gives it both.
    let open =
        unsafe { NSButton::buttonWithTitle_target_action(&ns(t("Im Texteditor öffnen")), None, None, fields.mtm()) };
    set_action(&open, fields.target(), sel!(termSettingsOpenFile:));
    form.row(t("Einstellungsdatei:"), &open);
    let sync = super::sync::section(fields.mtm(), &mut form);
    iphone_section(fields, &mut form);
    (Retained::into_super(form.build()), sync)
}

/// The switch that lets the iPhone app reach this Mac, in a build that may use iCloud.
fn iphone_section(fields: &Fields, form: &mut Form) {
    if crate::host::host().offers_iphone() {
        form.heading(t("iPhone"));
        check_row(
            fields,
            form,
            "",
            t("Mit der iPhone-App verbinden"),
            flag(|c| c.iphone.enabled, key::IPHONE_ENABLED),
        );
        form.hint(t(
            "Zeigt der iPhone-App über deinen iCloud-Account die Arbeitsbereiche dieses Macs und nimmt ihre Befehle an. Ausgeschaltet schreibt dieser Mac nichts mehr in iCloud.",
        ));
    }
}

/// The text sizes in one place, as Dango has them.
fn font_sizes(fields: &Fields, form: &mut Form) {
    let sizes: [(&str, (Read, Write)); 4] = [
        (
            t("Oberfläche"),
            amount(|c| c.window.interface_font_size, key::WINDOW_INTERFACE_FONT_SIZE),
        ),
        (t("Editor"), amount(|c| c.editor.font_size, key::EDITOR_FONT_SIZE)),
        (t("Terminal"), amount(|c| c.font.size, key::FONT_SIZE)),
        (t("Agenten"), amount(|c| c.agent.font_size, key::AGENT_FONT_SIZE)),
    ];
    form.heading(t("Schriftgrößen"));
    for (at, (caption, (read, write))) in sizes.into_iter().enumerate() {
        let (field, _) = fields.text(60.0, read, write);
        form.row(caption, &field);
        if at == 0 {
            form.hint(t(
                "Der Oberfläche folgen Seitenleiste, Tabs, Panels, Fenstertitel und die Leisten des Editors.",
            ));
        }
    }
}

fn size_row(fields: &Fields, form: &mut Form) {
    let mtm = fields.mtm();
    let (read, write) = amount(|c| f64::from(c.window.columns), key::WINDOW_COLUMNS);
    let (columns, _) = fields.text(60.0, read, write);
    let (read, write) = amount(|c| f64::from(c.window.rows), key::WINDOW_ROWS);
    let (rows, _) = fields.text(60.0, read, write);
    let (columns_caption, rows_caption) = (label(mtm, t("Spalten")), label(mtm, t("Zeilen")));
    ide_ui_common::util::set_title_element(&columns, &columns_caption);
    ide_ui_common::util::set_title_element(&rows, &rows_caption);
    let views: [Retained<NSView>; 4] = [
        Retained::into_super(Retained::into_super(columns)),
        Retained::into_super(Retained::into_super(columns_caption)),
        Retained::into_super(Retained::into_super(rows)),
        Retained::into_super(Retained::into_super(rows_caption)),
    ];
    let row = NSStackView::stackViewWithViews(&NSArray::from_retained_slice(&views), mtm);
    row.setSpacing(space::S);
    row.setAlignment(objc2_app_kit::NSLayoutAttribute::FirstBaseline);
    form.row(t("Fenstergröße:"), &row);
}

/// The quick terminal (F45) and the restore (F71).
fn quick_and_restore(fields: &Fields, form: &mut Form) {
    form.gap();
    check_row(
        fields,
        form,
        t("Schnelles Terminal:"),
        t("Ausblenden, wenn es den Fokus verliert"),
        flag(|c| c.quick_terminal.autohide, key::QUICK_TERMINAL_AUTOHIDE),
    );
    let edges = fixed(vec![
        (t("Oben"), "top"),
        (t("Unten"), "bottom"),
        (t("Links"), "left"),
        (t("Rechts"), "right"),
    ]);
    let edge = |c: &Config| {
        match c.quick_terminal.position {
            QuickPosition::Top => "top",
            QuickPosition::Bottom => "bottom",
            QuickPosition::Left => "left",
            QuickPosition::Right => "right",
        }
        .to_string()
    };
    popup_row(
        fields,
        form,
        t("Rand:"),
        edges,
        word(edge, key::QUICK_TERMINAL_POSITION),
    );
    text_row(
        fields,
        form,
        t("Tiefe:"),
        60.0,
        amount(|c| c.quick_terminal.size, key::QUICK_TERMINAL_SIZE),
    );
    text_row(
        fields,
        form,
        t("Breite:"),
        60.0,
        amount(|c| c.quick_terminal.span, key::QUICK_TERMINAL_SPAN),
    );
    form.hint(t("Anteil am Bildschirm, von 0,1 bis 1"));
    form.gap();
    check_row(
        fields,
        form,
        t("Wiederherstellen:"),
        t("Fenster, Tabs und Bereiche nach dem Neustart"),
        flag(|c| c.restore.enabled, key::RESTORE_ENABLED),
    );
    check_row(
        fields,
        form,
        "",
        t("Auch den Verlauf, verschlüsselt"),
        flag(|c| c.restore.scrollback, key::RESTORE_SCROLLBACK),
    );
    #[expect(clippy::cast_precision_loss, reason = "a line count far below 2^52")]
    let lines = |c: &Config| c.restore.scrollback_lines as f64;
    text_row(
        fields,
        form,
        t("Zeilen je Sitzung:"),
        70.0,
        amount(lines, key::RESTORE_SCROLLBACK_LINES),
    );
}

pub(super) fn font(fields: &Fields) -> Retained<NSView> {
    let mut form = Form::new(fields.mtm());
    let families: Items = Box::new(|_| {
        super::fonts::monospaced()
            .into_iter()
            .map(|family| (family.clone(), family))
            .collect()
    });
    popup_row(
        fields,
        &mut form,
        t("Schrift:"),
        families,
        word(|c| c.font.family.clone(), key::FONT_FAMILY),
    );
    text_row(
        fields,
        &mut form,
        t("Zeilenhöhe:"),
        60.0,
        amount(|c| c.font.line_height, key::FONT_LINE_HEIGHT),
    );
    check_row(
        fields,
        &mut form,
        "",
        t("Ligaturen"),
        flag(|c| c.font.ligatures, key::FONT_LIGATURES),
    );
    let features: Write = Rc::new(|doc, shown| {
        let list: Vec<&str> = shown.text().split_whitespace().collect();
        if list.is_empty() {
            doc.remove(key::FONT_FEATURES);
        } else {
            doc.set(key::FONT_FEATURES, strings(list));
        }
        Ok(true)
    });
    form.gap();
    let (field, _) = fields.text(260.0, Box::new(|c| Shown::Text(c.font.features.join(" "))), features);
    field.setPlaceholderString(Some(&ns("ss01 -calt cv05=2")));
    form.row(t("OpenType-Features:"), &field);
    let (field, _) = fields.text(
        260.0,
        Box::new(|c| Shown::Text(variations_text(c))),
        Rc::new(write_variations),
    );
    field.setPlaceholderString(Some(&ns("wght=450")));
    form.row(t("Achsen:"), &field);
    form.hint(t("Mehrere Einträge durch Leerzeichen trennen."));
    Retained::into_super(form.build())
}

fn variations_text(config: &Config) -> String {
    config
        .font
        .variations
        .iter()
        .map(|(tag, value)| format!("{tag}={}", format_number(*value)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn write_variations(doc: &mut term_config::Document, shown: &Shown) -> Result<bool, Explained> {
    let mut table = toml_edit::InlineTable::new();
    for entry in shown.text().split_whitespace() {
        let parsed = entry
            .split_once('=')
            .and_then(|(tag, value)| Some((tag.trim(), value.trim().replace(',', ".").parse::<f64>().ok()?)));
        let Some((tag, value)) = parsed.filter(|(tag, _)| tag.len() == 4) else {
            return Err(Explained(tf("„{}“ ist keine Achse wie wght=450.", &[entry])));
        };
        table.insert(tag, number(value));
    }
    if table.is_empty() {
        doc.remove(key::FONT_VARIATIONS);
    } else {
        doc.set(key::FONT_VARIATIONS, toml_edit::Value::InlineTable(table));
    }
    Ok(true)
}

pub(super) fn themes(dark: bool) -> Items {
    Box::new(move |_| {
        let themes = crate::host::host().themes();
        let (mut fitting, mut others): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        for name in themes.names() {
            if themes.get(name, dark, false).is_dark() == dark {
                fitting.push(name.to_string());
            } else {
                others.push(name.to_string());
            }
        }
        fitting
            .into_iter()
            .chain(others)
            .map(|name| (name.clone(), name))
            .collect()
    })
}

pub(super) fn theme(fields: &Fields) -> Retained<NSView> {
    let mut form = Form::new(fields.mtm());
    popup_row(
        fields,
        &mut form,
        t("Hell:"),
        themes(false),
        word(|c| c.theme.light.clone(), key::THEME_LIGHT),
    );
    popup_row(
        fields,
        &mut form,
        t("Dunkel:"),
        themes(true),
        word(|c| c.theme.dark.clone(), key::THEME_DARK),
    );
    text_row(
        fields,
        &mut form,
        t("Mindestkontrast:"),
        60.0,
        amount(|c| c.theme.minimum_contrast, key::THEME_MINIMUM_CONTRAST),
    );
    form.hint(t(
        "1 lässt die Farben des Themes, wie sie sind; 4,5 ist die Grenze für lesbaren Text.",
    ));
    Retained::into_super(form.build())
}

pub(super) fn cursor(fields: &Fields) -> Retained<NSView> {
    let mut form = Form::new(fields.mtm());
    let styles = fixed(vec![
        (t("Block"), "block"),
        (t("Strich"), "bar"),
        (t("Unterstrich"), "underline"),
    ]);
    let style = |c: &Config| {
        match c.cursor.style {
            CursorStyle::Block => "block",
            CursorStyle::Bar => "bar",
            CursorStyle::Underline => "underline",
        }
        .to_string()
    };
    popup_row(fields, &mut form, t("Form:"), styles, word(style, key::CURSOR_STYLE));
    check_row(
        fields,
        &mut form,
        "",
        t("Blinken"),
        flag(|c| c.cursor.blink, key::CURSOR_BLINK),
    );
    check_row(
        fields,
        &mut form,
        "",
        t("Zeile des Cursors hervorheben"),
        flag(|c| c.cursor.guide, key::CURSOR_GUIDE),
    );
    Retained::into_super(form.build())
}

pub(super) fn terminal(fields: &Fields) -> Retained<NSView> {
    let mut form = Form::new(fields.mtm());
    #[expect(clippy::cast_precision_loss, reason = "a line count far below 2^52")]
    let scrollback = |c: &Config| c.terminal.scrollback as f64;
    text_row(
        fields,
        &mut form,
        t("Verlauf in Zeilen:"),
        90.0,
        amount(scrollback, key::TERMINAL_SCROLLBACK),
    );
    let metas = fixed(vec![
        (t("Keine"), "none"),
        (t("Linke"), "left"),
        (t("Rechte"), "right"),
        (t("Beide"), "both"),
    ]);
    let meta = |c: &Config| {
        match c.terminal.option_as_meta {
            OptionAsMeta::None => "none",
            OptionAsMeta::Left => "left",
            OptionAsMeta::Right => "right",
            OptionAsMeta::Both => "both",
        }
        .to_string()
    };
    popup_row(
        fields,
        &mut form,
        t("⌥ als Meta:"),
        metas,
        word(meta, key::TERMINAL_OPTION_AS_META),
    );
    form.hint(t("Die gewählte Wahltaste sendet Escape-Folgen statt Sonderzeichen."));
    form.gap();
    check_row(
        fields,
        &mut form,
        t("Zwischenablage:"),
        t("Auswahl sofort kopieren"),
        flag(|c| c.terminal.copy_on_select, key::TERMINAL_COPY_ON_SELECT),
    );
    check_row(
        fields,
        &mut form,
        "",
        t("Programme dürfen die Zwischenablage lesen (OSC 52)"),
        flag(|c| c.terminal.allow_clipboard_read, key::TERMINAL_ALLOW_CLIPBOARD_READ),
    );
    check_row(
        fields,
        &mut form,
        "",
        t("Mehrzeiliges Einsetzen vorher zeigen"),
        flag(|c| c.terminal.paste_protection, key::TERMINAL_PASTE_PROTECTION),
    );
    form.gap();
    check_row(
        fields,
        &mut form,
        t("Tastatur:"),
        t("Kitty-Tastaturprotokoll"),
        flag(|c| c.terminal.kitty_keyboard, key::TERMINAL_KITTY_KEYBOARD),
    );
    form.hint(t(
        "Gibt Programmen wie Neovim jede Taste mit ihren Sondertasten weiter.",
    ));
    form.gap();
    integration_rows(fields, &mut form);
    Retained::into_super(form.build())
}

fn integration_rows(fields: &Fields, form: &mut Form) {
    check_row(
        fields,
        form,
        t("Shell:"),
        t("Shell-Integration"),
        flag(|c| c.terminal.shell_integration, key::TERMINAL_SHELL_INTEGRATION),
    );
    form.hint(t(
        "Ermöglicht Prompt-Sprünge, Befehlsblöcke und den Ordner neuer Sitzungen.",
    ));
    check_row(
        fields,
        form,
        "",
        t("Shell-Integration auch über SSH"),
        flag(|c| c.terminal.ssh_integration, key::TERMINAL_SSH_INTEGRATION),
    );
    check_row(
        fields,
        form,
        "",
        t("Befehle als Blöcke markieren"),
        flag(|c| c.terminal.blocks, key::TERMINAL_BLOCKS),
    );
}

pub(super) fn input(fields: &Fields) -> Retained<NSView> {
    let mut form = Form::new(fields.mtm());
    check_row(
        fields,
        &mut form,
        t("Neue Sitzungen:"),
        t("Mit Eingabefeld"),
        flag(|c| c.input.field, key::INPUT_FIELD),
    );
    check_row(
        fields,
        &mut form,
        "",
        t("Vim-Tasten im Eingabefeld"),
        flag(|c| c.input.vim, key::INPUT_VIM),
    );
    check_row(
        fields,
        &mut form,
        "",
        t("Vorschläge beim Tippen"),
        flag(|c| c.input.suggestions, key::INPUT_SUGGESTIONS),
    );
    check_row(
        fields,
        &mut form,
        "",
        t("Vorschlagsliste beim Tippen öffnen"),
        flag(|c| c.input.menu_as_you_type, key::INPUT_MENU_AS_YOU_TYPE),
    );
    check_row(
        fields,
        &mut form,
        "",
        t("Befehle einfärben"),
        flag(|c| c.input.highlighting, key::INPUT_HIGHLIGHTING),
    );
    check_row(
        fields,
        &mut form,
        "",
        t("Unbekannte Befehle unterstreichen"),
        flag(|c| c.input.underline_errors, key::INPUT_UNDERLINE_ERRORS),
    );
    Retained::into_super(form.build())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_read_in_their_range_and_with_either_decimal_mark() {
        assert_eq!(read_in(" 13,5 ", key::FONT_SIZE), Ok(13.5));
        assert!(read_in("13.5", key::WINDOW_ROWS).is_err());
        assert!(read_in("100", key::FONT_SIZE).is_err());
        assert!(read_in("big", key::FONT_SIZE).is_err());
        assert_eq!(format_number(14.0), "14");
        let separator = objc2_foundation::NSLocale::currentLocale()
            .decimalSeparator()
            .to_string();
        assert_eq!(format_number(1.25), format!("1{separator}25"));
    }

    #[test]
    fn the_sizes_the_settings_allow_are_those_the_views_take() {
        let range = |place: Key| place.range().map(|range| (range.low, range.high));
        assert_eq!(
            range(key::WINDOW_INTERFACE_FONT_SIZE),
            Some((ide_ui_common::ui_size::MIN, ide_ui_common::ui_size::MAX))
        );
        assert_eq!(
            range(key::AGENT_FONT_SIZE),
            Some((ide_ui_agent::CHAT_FONT_MIN, ide_ui_agent::CHAT_FONT_MAX))
        );
    }
}
