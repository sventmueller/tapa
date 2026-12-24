//! What the app keeps for the agent tabs beside the sealed restore, in `agents.json` in the data folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ide_ui_agent::AgentChoice;
use serde::{Deserialize, Serialize};

const FILE: &str = "agents.json";
const WHAT: &str = "the agents' choices";

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    choices: BTreeMap<String, AgentChoice>,
    claude_rule_folders: Vec<PathBuf>,
}

fn path() -> PathBuf {
    ide_core::data_dir().join(FILE)
}

fn load() -> Stored {
    load_from(&path())
}

fn load_from(path: &Path) -> Stored {
    crate::kept::read(path, WHAT).unwrap_or_default()
}

fn update(change: impl FnOnce(&mut Stored) -> bool) {
    update_in(&path(), change);
}

fn update_in(path: &Path, change: impl FnOnce(&mut Stored) -> bool) {
    let _ = crate::kept::update(path, WHAT, change);
}

/// What the user picked last for `agent`; before the first pick Claude asks before changes and Codex works in the
/// project.
pub(crate) fn choice(agent: &str) -> AgentChoice {
    let mut choice = load().choices.remove(agent).unwrap_or_default();
    choice.mode = choice.mode.or_else(|| first_mode(agent).map(str::to_string));
    choice
}

pub(crate) fn remember(agent: &str, choice: AgentChoice) {
    update(|stored| {
        stored.choices.insert(agent.to_string(), choice);
        true
    });
}

pub(crate) fn rule_folders() -> Vec<PathBuf> {
    load().claude_rule_folders
}

pub(crate) fn remember_rule_folder(folder: PathBuf) {
    update(|stored| {
        let new = !stored.claude_rule_folders.contains(&folder);
        if new {
            stored.claude_rule_folders.push(folder);
        }
        new
    });
}

fn first_mode(agent: &str) -> Option<&'static str> {
    use ide_ui_agent::Agent;
    if agent == Agent::Claude.id() {
        Some("default")
    } else if agent == Agent::Codex.id() {
        Some("auto")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_and_codex_start_in_a_mode_that_asks() {
        assert_eq!(first_mode(ide_ui_agent::Agent::Claude.id()), Some("default"));
        assert_eq!(first_mode(ide_ui_agent::Agent::Codex.id()), Some("auto"));
        assert_eq!(first_mode(ide_ui_agent::Agent::OpenCode.id()), None);
    }

    #[test]
    fn a_file_that_does_not_parse_is_neither_reset_nor_written_over() {
        let dir = ide_core::testing::scratch("agents-json");
        let path = dir.join(FILE);
        let damaged = br#"{"choices": "written by a newer version"}"#;
        std::fs::write(&path, damaged).unwrap();
        update_in(&path, |stored| {
            stored.claude_rule_folders.push("/work".into());
            true
        });
        assert_eq!(std::fs::read(&path).unwrap(), damaged);
        assert_eq!(std::fs::read(ide_core::atomic_write::bad_copy(&path)).unwrap(), damaged);
        assert!(load_from(&path).claude_rule_folders.is_empty());

        std::fs::remove_file(&path).unwrap();
        update_in(&path, |stored| {
            stored.claude_rule_folders.push("/work".into());
            true
        });
        assert_eq!(load_from(&path).claude_rule_folders, [PathBuf::from("/work")]);
    }
}
