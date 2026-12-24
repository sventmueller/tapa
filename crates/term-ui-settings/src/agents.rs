//! The agents pane (E21), after Dango's.
//! The app has no agent of its own (E21), so Dango's own agent stays out; it keeps an agent account's API key only when the
//! user adds one (E221).

use std::rc::Rc;

use ide_ui_agent::{AcpAgent, Agent};
use objc2::rc::Retained;
use objc2_app_kit::NSView;
use splat_i18n::t;
use term_config::key;

use super::form::{Fields, Form, Shown, secondary};
use super::panes::{check_row, flag};

mod install;
#[cfg(feature = "selftest")]
mod probe;
mod register;
pub(super) use install::pane_closed;
#[cfg(feature = "selftest")]
pub use probe::{InstallsPane, installs_pane};

pub(super) fn pane(fields: &Fields, rules: &super::rules::Rules) -> Retained<NSView> {
    let mut form = Form::new(fields.mtm());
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
