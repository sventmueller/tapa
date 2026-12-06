//! Where a session's report goes in its window.

use ide_ui_terminal::Change;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::window) enum Route {
    Field,
    Focused,
    CloseSession,
    CloseNotification(String),
    /// The answer must carry this identifier.
    Alive(String),
    Take {
        sync_remote: bool,
        reread_git: bool,
        /// Shows only where the user would not see it otherwise.
        notification: bool,
    },
}

/// `shell_done` tells whether the program was the shell rather than a command it was started with; asked only for an
/// end.
pub(in crate::window) fn route(change: &Change, shell_done: impl FnOnce() -> bool) -> Route {
    match change {
        Change::Field => Route::Field,
        Change::Focused => Route::Focused,
        Change::Exited(ide_core::Ending::Code(0)) if shell_done() => Route::CloseSession,
        Change::NotificationClose(id) => Route::CloseNotification(id.clone()),
        Change::NotificationsAlive(id) => Route::Alive(id.clone()),
        _ => Route::Take {
            sync_remote: matches!(change, Change::CommandFinished(_)),
            reread_git: matches!(change, Change::Prompt | Change::Directory(_)),
            notification: matches!(change, Change::Notification(_)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take(sync_remote: bool, reread_git: bool, notification: bool) -> Route {
        Route::Take {
            sync_remote,
            reread_git,
            notification,
        }
    }

    #[test]
    fn a_shell_that_ends_well_closes_its_pane_but_a_command_or_a_failure_stays() {
        let ended = Change::Exited(ide_core::Ending::Code(0));
        assert_eq!(route(&ended, || true), Route::CloseSession);
        assert_eq!(
            route(&ended, || false),
            take(false, false, false),
            "a command's output stays readable"
        );
        let failed = Change::Exited(ide_core::Ending::Code(1));
        assert_eq!(
            route(&failed, || panic!("asked only for a good end")),
            take(false, false, false)
        );
    }

    #[test]
    fn each_report_finds_its_way() {
        let never = || panic!("asked only for an end");
        assert_eq!(route(&Change::Field, never), Route::Field);
        assert_eq!(route(&Change::Focused, never), Route::Focused);
        assert_eq!(
            route(&Change::NotificationClose("a".into()), never),
            Route::CloseNotification("a".into())
        );
        assert_eq!(
            route(&Change::NotificationsAlive("q".into()), never),
            Route::Alive("q".into())
        );
        assert_eq!(
            route(&Change::CommandFinished(Some(0)), never),
            take(true, false, false)
        );
        assert_eq!(route(&Change::Prompt, never), take(false, true, false));
        assert_eq!(
            route(&Change::Directory("/tmp".into()), never),
            take(false, true, false)
        );
        assert_eq!(
            route(&Change::Notification(Default::default()), never),
            take(false, false, true)
        );
        assert_eq!(route(&Change::Bell, never), take(false, false, false));
    }
}
