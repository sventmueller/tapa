//! The agent tabs' settings (E21).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The agent tabs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Agent {
    /// The size of the conversation's text in points.
    pub font_size: f64,
    /// Whether new tabs offer an agent, by the id its threads name; an agent not listed keeps what the app gives it.
    pub offer: BTreeMap<String, bool>,
    /// Whether the toolbar offers further Claude and Codex accounts; off, every session uses the agent's own login.
    pub accounts: bool,
}

impl Default for Agent {
    fn default() -> Agent {
        Agent {
            font_size: 13.0,
            offer: BTreeMap::new(),
            accounts: false,
        }
    }
}

impl Agent {
    /// Whether new tabs offer the agent `id`, which they do by `default` unless the settings say otherwise.
    pub fn offers(&self, id: &str, default: bool) -> bool {
        self.offer.get(id).copied().unwrap_or(default)
    }
}

/// The tables below `[agent]` that once gave new sessions their mode, model and effort; the last choice in a tab does
/// now, and a file that still has them reads without a warning.
pub(crate) const FORMER: [&str; 3] = ["claude", "codex", "opencode"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_section_reads_sizes_accounts_and_offers() {
        let text =
            "version = 1\n[agent]\nfont_size = 15\naccounts = true\n[agent.offer]\ngemini = true\nopencode = false\n";
        let (config, warnings) = crate::Config::parse(text);
        assert!(warnings.is_empty(), "{warnings:?}");
        let agent = &config.agent;
        assert_eq!(agent.font_size, 15.0);
        assert!(agent.accounts);
        assert!(agent.offers("gemini", false));
        assert!(!agent.offers("opencode", true));
        assert!(agent.offers("claude", true));
        assert!(!agent.offers("antigravity-acp", false));
        let (plain, _) = crate::Config::parse("version = 1\n");
        assert_eq!(plain.agent, Agent::default());
    }

    #[test]
    fn the_former_tables_of_the_agents_are_let_be() {
        let text = "version = 1\n[agent]\naccounts = true\n[agent.claude]\npermission_mode = \"yolo\"\nmodel = \"opus\"\n[agent.codex]\napproval = \"read-only\"\n[agent.opencode]\nmodel = \"anthropic/claude\"\n";
        let (config, warnings) = crate::Config::parse(text);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(config.agent.accounts);
        let mut doc = crate::Document::parse(text).unwrap();
        doc.set(crate::key::AGENT_ACCOUNTS, false);
        assert_eq!(doc.text(), text.replace("accounts = true", "accounts = false"));
    }
}
