//! What showing or hiding a workspace's panel does (E22): a panel opening shows the sidebar if it was hidden and brings
//! its workspace forward, and the panel that showed before lets go of what it holds unless it is the one opening.

use term_ui_sidebar::Panel;

/// What follows from a panel opening or closing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Switch {
    /// The sidebar shows first, as it was hidden.
    pub(crate) show_sidebar: bool,
    /// The panel's workspace comes forward, as another was selected.
    pub(crate) bring_forward: bool,
    /// The panel that showed before and goes.
    pub(crate) let_go: Option<Panel>,
}

/// What follows from `panel` opening or closing, `open`, while `before` showed, the sidebar was `sidebar_shown` and the
/// panel's workspace `selected`.
pub(crate) fn switch(panel: Panel, open: bool, before: Option<Panel>, sidebar_shown: bool, selected: bool) -> Switch {
    Switch {
        show_sidebar: open && !sidebar_shown,
        bring_forward: open && !selected,
        let_go: before.filter(|gone| !(open && *gone == panel)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_a_panel_shows_it_where_the_user_works_and_lets_the_other_go() {
        let opened = switch(Panel::Git, true, Some(Panel::Files), false, false);
        assert_eq!(
            opened,
            Switch {
                show_sidebar: true,
                bring_forward: true,
                let_go: Some(Panel::Files),
            }
        );
        let again = switch(Panel::Git, true, Some(Panel::Git), true, true);
        assert_eq!(again.let_go, None, "the panel that opens keeps what it holds");
        assert!(!again.show_sidebar && !again.bring_forward);
    }

    #[test]
    fn closing_a_panel_lets_it_go_and_moves_nothing() {
        let closed = switch(Panel::Files, false, Some(Panel::Files), false, false);
        assert_eq!(
            closed,
            Switch {
                show_sidebar: false,
                bring_forward: false,
                let_go: Some(Panel::Files),
            }
        );
        assert_eq!(switch(Panel::Files, false, None, true, true).let_go, None);
    }
}
