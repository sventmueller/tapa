//! The self-test's steps as the app's table `src/selftest/table.rs` has them, for `cargo xtask selftest --list` and
//! the paragraph of CLAUDE.md between its markers, which `cargo xtask selftest-docs` writes and a test keeps current.

use crate::root;

macro_rules! steps {
    ($($group:literal { $($usage:literal => $run:expr, $help:literal;)* })*) => {
        const STEPS: &[(&str, &str, &str)] = &[$($(($group, $usage, $help),)*)*];
    };
}

include!("../../src/selftest/table.rs");

const BEGIN: &str = "<!-- selftest-steps -->";
const END: &str = "<!-- /selftest-steps -->";

#[cfg(test)]
pub(crate) fn stems() -> Vec<&'static str> {
    STEPS
        .iter()
        .map(|(_, usage, _)| usage.split_once(':').map_or(*usage, |(stem, _)| stem))
        .collect()
}

pub(crate) fn list() -> String {
    let mut out = String::from("key-binding action names (term-config's Action) run that action\n");
    let mut group = "";
    for (own, usage, help) in STEPS {
        if own != &group {
            group = own;
            out.push_str(&format!("\n{group}:\n"));
        }
        out.push_str(&format!("  {usage:<34} {help}\n"));
    }
    out
}

fn paragraph() -> String {
    let mut out = String::from(
        "Steps (`cargo xtask selftest --list`; one per line in a scenario of `xtask/scenarios`, which `make selftest-suite` runs all of): key-binding action names",
    );
    let mut group = "";
    for (own, usage, help) in STEPS {
        if own != &group {
            group = own;
            out.push_str(&format!("; {group}: "));
        } else {
            out.push_str(", ");
        }
        out.push_str(&format!("`{usage}` ({help})"));
    }
    out
}

fn rewrite(text: &str) -> Result<String, String> {
    let (Some(begin), Some(end)) = (text.find(BEGIN), text.find(END)) else {
        return Err(format!("CLAUDE.md lacks the markers {BEGIN} and {END}"));
    };
    if end < begin {
        return Err(format!("{END} comes before {BEGIN} in CLAUDE.md"));
    }
    Ok(format!(
        "{}{}{}",
        &text[..begin + BEGIN.len()],
        paragraph(),
        &text[end..]
    ))
}

pub(crate) fn main(args: &[String]) -> Result<(), String> {
    let path = root().join("CLAUDE.md");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let wanted = rewrite(&text)?;
    if args.iter().any(|arg| arg == "--check") {
        return if wanted == text {
            Ok(())
        } else {
            Err(
                "CLAUDE.md does not list the self-test's steps as the table has them; run cargo xtask selftest-docs"
                    .into(),
            )
        };
    }
    if wanted != text {
        std::fs::write(&path, wanted).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    println!("selftest-docs: {} steps in CLAUDE.md", STEPS.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_md_lists_the_steps() {
        let text = std::fs::read_to_string(root().join("CLAUDE.md")).expect("CLAUDE.md");
        assert!(
            rewrite(&text).expect("the markers") == text,
            "CLAUDE.md does not list the self-test's steps as the table has them; run cargo xtask selftest-docs"
        );
    }

    #[test]
    fn every_step_has_one_line_of_help() {
        for (_, usage, help) in STEPS {
            assert!(!help.is_empty() && !help.contains('\n'), "the help of {usage}");
        }
    }

    #[test]
    fn the_paragraph_is_one_line() {
        assert!(!paragraph().contains('\n'));
    }
}
