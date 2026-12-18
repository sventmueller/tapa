//! Whether the login session's screen is locked: macOS then finishes no window animation and enters no full screen.

use std::process::Command;

use crate::{Shell, System};

/// False where `ioreg` cannot tell.
pub(crate) fn locked() -> bool {
    locked_in(&mut System)
}

fn locked_in(sh: &mut dyn Shell) -> bool {
    sh.stdout(Command::new("ioreg").args(["-n", "Root", "-d1", "-a"]))
        .is_ok_and(|session| says_locked(&session))
}

fn says_locked(session: &str) -> bool {
    session
        .split_once("<key>CGSSessionScreenIsLocked</key>")
        .is_some_and(|(_, rest)| rest.trim_start().starts_with("<true/>"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::fake::{Call, Fake};

    #[test]
    fn only_a_session_that_says_so_is_locked() {
        for (answer, locked) in [
            ((0, "<key>CGSSessionScreenIsLocked</key>\n\t\t<true/>"), true),
            ((0, "<key>CGSSessionScreenIsLocked</key>\n\t\t<false/>"), false),
            ((0, "<dict></dict>"), false),
            ((1, ""), false),
        ] {
            let mut sh = Fake::new(|_: &Command, _: &Call| (answer.0, answer.1.to_string()));
            assert_eq!(locked_in(&mut sh), locked, "{answer:?}");
        }
    }
}
