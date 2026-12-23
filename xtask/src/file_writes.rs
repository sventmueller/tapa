//! The app's files are written through `ide_core::atomic_write`: a direct write that a crash or a full disk stops
//! leaves half a file, which the next start would take for a damaged one.

use std::path::{Path, PathBuf};

use crate::{Error, files};

const DIRECT: [&str; 2] = ["fs::write(", "File::create("];

/// The lines of `text` that write a file directly, its unit tests aside.
fn direct(text: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut lines = text.lines().enumerate().peekable();
    while let Some((at, line)) = lines.next() {
        let tests_follow = line.trim() == "#[cfg(test)]"
            && lines
                .peek()
                .is_some_and(|(_, next)| next.starts_with("mod ") && next.ends_with('{'));
        if tests_follow {
            for (_, inside) in lines.by_ref() {
                if inside == "}" {
                    break;
                }
            }
            continue;
        }
        let code = line.split("//").next().unwrap_or_default();
        if DIRECT.iter().any(|call| code.contains(call)) {
            found.push(at + 1);
        }
    }
    found
}

/// Tests and the self-test make up the files they need.
fn makes_up_files(relative: &Path) -> bool {
    let test_file = relative
        .file_stem()
        .is_some_and(|name| name == "tests" || name.to_string_lossy().ends_with("_tests"));
    test_file
        || relative.components().any(|part| {
            ["tests", "selftest", "benches", "examples"]
                .iter()
                .any(|dir| part.as_os_str() == *dir)
        })
}

pub(crate) fn broken(root: &Path, files: &[PathBuf]) -> Result<Vec<String>, Error> {
    let mut broken = Vec::new();
    for file in files {
        let relative = file.strip_prefix(root).unwrap_or(file);
        if relative.starts_with("xtask") || makes_up_files(relative) {
            continue;
        }
        let text = files::read_to_string(file)?;
        for line in direct(&text) {
            broken.push(format!(
                "{}:{line}: writes a file directly; `ide_core::atomic_write` leaves the old one whole when it fails",
                file.display()
            ));
        }
    }
    Ok(broken)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direct_write_is_found_outside_unit_tests_and_comments() {
        let text = "fn a() {\n    std::fs::write(path, text)?;\n}\n// fs::write(path)\n#[cfg(test)]\nmod tests {\n    fn b() {\n        std::fs::write(path, text).unwrap();\n    }\n}\nfn c() {\n    File::create(path)?;\n}\n";
        assert_eq!(direct(text), [2, 12]);
        assert!(direct("fn a() { atomic_write::write(path, text)?; }\n").is_empty());
    }

    #[test]
    fn tests_and_the_self_test_may_write() {
        for path in [
            "src/tests/editor.rs",
            "src/selftest/files.rs",
            "crates/a/src/round_tests.rs",
            "crates/a/tests/x.rs",
        ] {
            assert!(makes_up_files(Path::new(path)), "{path}");
        }
        assert!(!makes_up_files(Path::new("src/kept.rs")));
    }
}
