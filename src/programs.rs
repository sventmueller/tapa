//! The names the app gives what runs in front of a session: in the question before closing ends it (F213), in the
//! activity view and in the tab switcher.

use ide_terminal::{Agent, Foreground};

/// The name of a coding agent as its command is typed.
pub(crate) fn agent_name(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => "claude",
        Agent::Codex => "codex",
        Agent::Gemini => "gemini",
        Agent::Antigravity => "antigravity",
        Agent::OpenCode => "opencode",
    }
}

/// The program that runs while `front` is in front, which closing the session would end; none while the shell waits or
/// nobody knows.
pub(crate) fn running(front: Foreground) -> Option<String> {
    match front {
        Foreground::Agent(agent) => Some(agent_name(agent).to_string()),
        Foreground::Remote(name) | Foreground::Other(name) => Some(name),
        Foreground::Shell(_) | Foreground::Unknown => None,
    }
}

/// What the tab switcher names `front` by: also the shell, nothing where nobody knows.
pub(crate) fn listed(front: Foreground) -> String {
    match front {
        Foreground::Agent(agent) => agent_name(agent).to_string(),
        Foreground::Shell(name) | Foreground::Remote(name) | Foreground::Other(name) => name,
        Foreground::Unknown => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_names_every_program_but_the_waiting_shell() {
        assert_eq!(running(Foreground::Agent(Agent::Claude)).as_deref(), Some("claude"));
        assert_eq!(running(Foreground::Other("vim".into())).as_deref(), Some("vim"));
        assert_eq!(running(Foreground::Remote("ssh".into())).as_deref(), Some("ssh"));
        assert_eq!(running(Foreground::Shell("zsh".into())), None);
        assert_eq!(running(Foreground::Unknown), None);
    }

    #[test]
    fn agents_go_by_their_own_names_and_the_switcher_lists_the_shell_too() {
        assert_eq!(agent_name(Agent::OpenCode), "opencode");
        assert_eq!(agent_name(Agent::Antigravity), "antigravity");
        assert_eq!(listed(Foreground::Agent(Agent::Codex)), "codex");
        assert_eq!(listed(Foreground::Shell("fish".into())), "fish");
        assert_eq!(listed(Foreground::Unknown), "");
    }
}
