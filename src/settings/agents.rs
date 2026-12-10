//! The agents pane (E21), after Dango's.
//! The app has no agent of its own (E21), so Dango's own agent stays out; it keeps an agent account's API key only when the
//! user adds one (E221).

use std::rc::Rc;

use ide_ui_agent::{AcpAgent, Agent};
use ide_ui_common::util::ns;
use objc2::rc::Retained;
use objc2_app_kit::NSView;
use splat_i18n::{t, tf};
use term_config::{ClaudeMode, CodexApproval, Config, Key, key};

use super::form::{Fields, Form, Items, Read, Shown, Write, secondary};
use super::panes::{check_row, fixed, flag, popup_row, word};

mod install;
mod register;
#[cfg(feature = "selftest")]
pub(crate) use install::existing as installs_target;
pub(super) use install::pane_closed;
#[cfg(feature = "selftest")]
pub(crate) use register::window_text as register_text;

const MODEL_WIDTH: f64 = 220.0;

pub(super) fn pane(fields: &Fields, rules: &super::rules::Rules) -> Retained<NSView> {
    let mut form = Form::new(fields.mtm());
    claude_rows(fields, &mut form);
    codex_rows(fields, &mut form);
    form.heading("OpenCode");
    model_row(
        fields,
        &mut form,
        |c| c.agent.opencode.model.clone(),
        key::AGENT_OPENCODE_MODEL,
        "anthropic/claude-sonnet",
    );
    form.hint(t(
        "Womit neue Sitzungen starten, bis du im Tab etwas anderes wählst. Leere Felder überlassen die Wahl den Einstellungen des Agenten.",
    ));
    offer_rows(fields, &mut form);
    form.heading(t("Konten"));
    check_row(
        fields,
        &mut form,
        "",
        t("Mehrere Konten verwenden"),
        flag(|c| c.agent.accounts, key::AGENT_ACCOUNTS),
    );
    form.hint(t(
        "Zeigt in der Symbolleiste ein Kontomenü, mit dem du für Claude und Codex zwischen dem eigenen Login, weiteren Abos und API-Schlüsseln wechselst. Neue Threads laufen mit dem gewählten Konto.",
    ));
    form.heading(t("Gespeicherte Regeln von Claude"));
    form.wide(&rules.view());
    form.wide(&secondary(
        fields.mtm(),
        t(
            "In einem nicht vertrauten Arbeitsbereich laden Agenten weder Hooks noch MCP-Server noch Einstellungen des Projekts.",
        ),
    ));
    Retained::into_super(form.build())
}

fn claude_rows(fields: &Fields, form: &mut Form) {
    form.heading("Claude");
    let modes = fixed(
        ClaudeMode::ALL
            .iter()
            .map(|mode| (claude_title(*mode), mode.id()))
            .collect(),
    );
    popup_row(
        fields,
        form,
        t("Freigaben:"),
        modes,
        word(
            |c: &Config| c.agent.claude.permission_mode.id().to_string(),
            key::AGENT_CLAUDE_PERMISSION_MODE,
        ),
    );
    model_row(
        fields,
        form,
        |c| c.agent.claude.model.clone(),
        key::AGENT_CLAUDE_MODEL,
        "opus, sonnet …",
    );
    let efforts = efforts(&["low", "medium", "high", "xhigh", "max"]);
    popup_row(
        fields,
        form,
        t("Denkaufwand:"),
        efforts,
        optional(|c| c.agent.claude.effort.clone(), key::AGENT_CLAUDE_EFFORT),
    );
}

fn codex_rows(fields: &Fields, form: &mut Form) {
    form.heading("Codex");
    let approvals = fixed(
        CodexApproval::ALL
            .iter()
            .map(|approval| (codex_title(*approval), approval.id()))
            .collect(),
    );
    popup_row(
        fields,
        form,
        t("Freigaben:"),
        approvals,
        word(
            |c: &Config| c.agent.codex.approval.id().to_string(),
            key::AGENT_CODEX_APPROVAL,
        ),
    );
    model_row(
        fields,
        form,
        |c| c.agent.codex.model.clone(),
        key::AGENT_CODEX_MODEL,
        "gpt-5-codex",
    );
    popup_row(
        fields,
        form,
        t("Denkaufwand:"),
        efforts(&["minimal", "low", "medium", "high"]),
        optional(|c| c.agent.codex.effort.clone(), key::AGENT_CODEX_EFFORT),
    );
}

fn model_row(fields: &Fields, form: &mut Form, get: fn(&Config) -> String, place: Key, example: &str) {
    let (field, _) = fields.text(
        MODEL_WIDTH,
        Box::new(move |c| Shown::Text(get(c))),
        optional_write(place),
    );
    field.setPlaceholderString(Some(&ns(t("Wie beim Agenten"))));
    field.setToolTip(Some(&ns(&tf("Etwa {}", &[example]))));
    form.row(t("Modell:"), &field);
}

/// An empty text removes it from the file.
fn optional(get: fn(&Config) -> String, place: Key) -> (Read, Write) {
    (Box::new(move |c| Shown::Text(get(c))), optional_write(place))
}

fn optional_write(place: Key) -> Write {
    Rc::new(move |doc, shown| {
        let text = shown.text().trim();
        if text.is_empty() {
            doc.remove(place);
        } else {
            doc.set(place, text);
        }
        Ok(true)
    })
}

fn efforts(levels: &'static [&'static str]) -> Items {
    Box::new(move |_| {
        std::iter::once((t("Wie das Modell").to_string(), String::new()))
            .chain(
                levels
                    .iter()
                    .map(|level| (effort_title(level).to_string(), (*level).to_string())),
            )
            .collect()
    })
}

fn effort_title(level: &str) -> &'static str {
    match level {
        "minimal" => t("Minimal"),
        "low" => t("Niedrig"),
        "medium" => t("Mittel"),
        "high" => t("Hoch"),
        "xhigh" => t("Extra hoch"),
        _ => t("Maximal"),
    }
}

fn offer_rows(fields: &Fields, form: &mut Form) {
    form.heading(t("Neue Tabs"));
    let agents: Vec<Agent> = [Agent::Claude, Agent::Codex, Agent::OpenCode]
        .into_iter()
        .chain(AcpAgent::known().into_iter().map(Agent::Acp))
        .collect();
    let target = install::target(fields.mtm());
    for agent in agents {
        let id = agent.id().to_string();
        let default = agent.offered_by_default();
        let read_id = id.clone();
        let (check, _) = fields.check(
            agent.name(),
            Box::new(move |c| Shown::Bool(c.agent.offers(&read_id, default))),
            Rc::new(move |doc, shown| {
                if shown.on() == default {
                    doc.remove_entry(key::AGENT_OFFER, &id);
                } else {
                    doc.set_entry(key::AGENT_OFFER, &id, shown.on());
                }
                Ok(true)
            }),
        );
        let name = agent.name().to_string();
        let line = target.line(agent, &check);
        form.row(&name, &line);
    }
    form.hint(t(
        "Ein Agent startet aus dem PATH der Login-Shell, nie aus dem Arbeitsbereich, sonst aus der Version, die die App auf deinen Wunsch installiert hat. Jeder nutzt seine eigene Anmeldung.",
    ));
    form.heading(t("ACP-Register"));
    form.row("", &target.register_line());
    form.hint(t(
        "Das Register lädt die App nur, wenn du es verlangst; installiert wird erst nach deiner Bestätigung, geprüft gegen die Prüfsumme der Version.",
    ));
}

pub(super) fn shown() {
    if let Some(target) = install::existing() {
        target.refresh();
    }
}

fn claude_title(mode: ClaudeMode) -> &'static str {
    match mode {
        ClaudeMode::Ask => t("Vor Änderungen fragen"),
        ClaudeMode::AcceptEdits => t("Änderungen annehmen"),
        ClaudeMode::Plan => t("Nur planen"),
    }
}

fn codex_title(approval: CodexApproval) -> &'static str {
    match approval {
        CodexApproval::ReadOnly => t("Nur lesen"),
        CodexApproval::Auto => t("Im Projekt arbeiten"),
        CodexApproval::FullAccess => t("Voller Zugriff"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_effort_menus_start_with_the_models_own() {
        let config = Config::default();
        let items = efforts(&["low", "max"])(&config);
        assert_eq!(items.first().map(|(_, value)| value.as_str()), Some(""));
        assert_eq!(
            items.iter().map(|(_, value)| value.as_str()).collect::<Vec<_>>(),
            ["", "low", "max"]
        );
    }
}
