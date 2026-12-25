//! The self-test's steps as the app's table `src/selftest/table.rs` has them, for `cargo xtask selftest --list`.

macro_rules! steps {
    ($($group:literal { $($usage:literal => $run:expr, $help:literal;)* })*) => {
        const STEPS: &[(&str, &str, &str)] = &[$($(($group, $usage, $help),)*)*];
    };
}

include!("../../src/selftest/table.rs");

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_has_one_line_of_help() {
        for (_, usage, help) in STEPS {
            assert!(!help.is_empty() && !help.contains('\n'), "the help of {usage}");
        }
    }
}
