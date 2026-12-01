//! What a close asks and ends (F213): the pane or the tab ⌘W takes, what closing a window does, whether the user is
//! asked before running programs end, and which workspace takes the place of one left without tabs.

/// What ⌘W closes in the tab in front.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Active {
    /// The active pane, by its session, as other panes stay.
    Pane(u64),
    /// The whole tab.
    Tab,
}

/// What ⌘W closes of a tab with `panes` panes whose active session is `focused`.
pub(crate) fn active(panes: usize, focused: Option<u64>) -> Active {
    match focused {
        Some(view) if panes > 1 => Active::Pane(view),
        _ => Active::Tab,
    }
}

/// What closing a window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Window {
    /// The quick terminal closes with all it shows once the user agreed.
    Quick,
    /// The app's last window quits the app, which keeps every workspace, tab and session for the next start.
    Quit,
    /// Another window closes with all it shows once its editors and the user agreed.
    Close,
}

/// What closing a window does: the quick terminal's, or one while `others_shown`, another of the app's windows shows.
pub(crate) fn window(quick: bool, others_shown: bool) -> Window {
    if quick {
        Window::Quick
    } else if others_shown {
        Window::Close
    } else {
        Window::Quit
    }
}

/// Whether the user is asked before the programs `busy` end, as the settings ask for that while one runs.
pub(crate) fn asks(busy: &[String], confirm_close: bool) -> bool {
    confirm_close && !busy.is_empty()
}

/// The workspace that comes to the front in place of one left without tabs: the first of `workspaces`, each by its id
/// and number of tabs in the sidebar's order, that has tabs; so the Terminal first.
pub(crate) fn next_with_tabs(workspaces: impl IntoIterator<Item = (u64, usize)>) -> Option<u64> {
    workspaces.into_iter().find(|(_, tabs)| *tabs > 0).map(|(id, _)| id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_w_takes_the_active_pane_while_others_stay_and_else_the_tab() {
        assert_eq!(active(3, Some(7)), Active::Pane(7));
        assert_eq!(active(1, Some(7)), Active::Tab, "the last pane takes its tab");
        assert_eq!(active(1, None), Active::Tab, "a tab without panes, such as an agent's");
        assert_eq!(active(2, None), Active::Tab);
    }

    #[test]
    fn the_last_window_quits_and_any_other_closes() {
        assert_eq!(window(false, false), Window::Quit);
        assert_eq!(window(false, true), Window::Close);
        assert_eq!(
            window(true, false),
            Window::Quick,
            "the quick terminal never quits the app"
        );
        assert_eq!(window(true, true), Window::Quick);
    }

    #[test]
    fn the_user_is_asked_only_while_a_program_runs_and_the_settings_ask() {
        let busy = vec!["vim".to_string()];
        assert!(asks(&busy, true));
        assert!(!asks(&busy, false));
        assert!(!asks(&[], true));
    }

    #[test]
    fn a_workspace_without_tabs_gives_way_to_the_first_with_tabs() {
        assert_eq!(
            next_with_tabs([(1, 2), (5, 0), (9, 1)]),
            Some(1),
            "the Terminal comes first"
        );
        assert_eq!(next_with_tabs([(1, 0), (5, 0), (9, 1)]), Some(9));
        assert_eq!(
            next_with_tabs([(1, 0), (5, 0)]),
            None,
            "with the last tab of all nothing shows"
        );
    }
}
