//! The editor pane (E22).

use objc2::rc::Retained;
use objc2_app_kit::NSView;
use splat_i18n::t;
use term_config::key;

use super::form::{Fields, Form};
use super::panes::{check_row, flag};

pub(super) fn pane(fields: &Fields) -> Retained<NSView> {
    let mut form = Form::new(fields.mtm());
    check_row(
        fields,
        &mut form,
        t("Tastatur:"),
        t("Vim-Tasten"),
        flag(|c| c.editor.vim, key::EDITOR_VIM),
    );
    check_row(
        fields,
        &mut form,
        "",
        t("Vim-Register ist die Zwischenablage"),
        flag(|c| c.editor.vim_clipboard, key::EDITOR_VIM_CLIPBOARD),
    );
    form.gap();
    check_row(
        fields,
        &mut form,
        t("Darstellung:"),
        t("Leerzeichen und Tabulatoren zeigen"),
        flag(|c| c.editor.show_whitespace, key::EDITOR_SHOW_WHITESPACE),
    );
    check_row(
        fields,
        &mut form,
        "",
        t("Lange Zeilen umbrechen"),
        flag(|c| c.editor.wrap, key::EDITOR_WRAP),
    );
    form.hint(t("Markdown bricht immer um."));
    check_row(
        fields,
        &mut form,
        "",
        t("Klammerpaare einfärben"),
        flag(|c| c.editor.bracket_colors, key::EDITOR_BRACKET_COLORS),
    );
    check_row(
        fields,
        &mut form,
        "",
        t("Sticky Scroll"),
        flag(|c| c.editor.sticky_scroll, key::EDITOR_STICKY_SCROLL),
    );
    form.hint(t("Hält die Kopfzeilen der umgebenden Blöcke oben im Editor."));
    form.gap();
    check_row(
        fields,
        &mut form,
        t("Dateiliste:"),
        t("Ignorierte und versteckte Dateien zeigen"),
        flag(|c| c.files.show_ignored, key::FILES_SHOW_IGNORED),
    );
    form.gap();
    form.wide(&super::form::secondary(
        fields.mtm(),
        t("Der Editor startet keine Formatierer und keinen Sprachserver; Sicherungskopien ungesicherter Texte sind verschlüsselt."),
    ));
    Retained::into_super(form.build())
}
