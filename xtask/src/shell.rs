//! How tasks start programs, so that tests can hand in `fake::Fake`, which starts nothing.

use std::process::{Command, ExitStatus, Output, Stdio};

use crate::Error;

pub(crate) trait Shell {
    fn status(&mut self, cmd: &mut Command) -> std::io::Result<ExitStatus>;

    fn output(&mut self, cmd: &mut Command) -> std::io::Result<Output>;

    fn run(&mut self, cmd: &mut Command) -> Result<(), Error> {
        let status = self.status(cmd).map_err(|source| spawn(cmd, source))?;
        if status.success() {
            Ok(())
        } else {
            Err(failed(cmd, status))
        }
    }

    /// Standard error goes to the terminal.
    fn stdout(&mut self, cmd: &mut Command) -> Result<String, Error> {
        let out = self
            .output(cmd.stderr(Stdio::inherit()))
            .map_err(|source| spawn(cmd, source))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(failed(cmd, out.status))
        }
    }
}

pub(crate) fn spawn(cmd: &Command, source: std::io::Error) -> Error {
    Error::Spawn {
        command: format!("{cmd:?}"),
        source,
    }
}

pub(crate) fn failed(cmd: &Command, status: ExitStatus) -> Error {
    Error::Failed {
        command: format!("{cmd:?}"),
        status,
    }
}

pub(crate) struct System;

impl Shell for System {
    fn status(&mut self, cmd: &mut Command) -> std::io::Result<ExitStatus> {
        cmd.status()
    }

    fn output(&mut self, cmd: &mut Command) -> std::io::Result<Output> {
        cmd.output()
    }
}

#[cfg(test)]
pub(crate) mod fake {
    use std::ffi::OsStr;
    use std::os::unix::process::ExitStatusExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, ExitStatus, Output};

    use super::Shell;

    #[derive(Clone, PartialEq, Eq)]
    pub(crate) struct Call {
        pub(crate) program: String,
        pub(crate) args: Vec<String>,
    }

    impl Call {
        pub(crate) fn of(cmd: &Command) -> Call {
            Call {
                program: cmd.get_program().to_string_lossy().into_owned(),
                args: cmd.get_args().map(|arg| arg.to_string_lossy().into_owned()).collect(),
            }
        }

        /// By that name or a path that ends in it.
        pub(crate) fn runs(&self, program: &str) -> bool {
            self.program == program || Path::new(&self.program).file_name().is_some_and(|name| name == program)
        }

        pub(crate) fn is(&self, program: &str, args: &[&str]) -> bool {
            self.runs(program) && starts_with(&self.args, args)
        }

        pub(crate) fn git(&self, args: &[&str]) -> bool {
            self.is("git", &["-C"]) && self.args.get(2..).is_some_and(|rest| starts_with(rest, args))
        }

        pub(crate) fn has(&self, args: &[&str]) -> bool {
            args.is_empty() || self.args.windows(args.len()).any(|run| starts_with(run, args))
        }

        pub(crate) fn after(&self, flag: &str) -> Option<&str> {
            let at = self.args.iter().position(|arg| arg == flag)?;
            self.args.get(at + 1).map(String::as_str)
        }

        pub(crate) fn line(&self) -> String {
            std::iter::once(&self.program)
                .chain(&self.args)
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(" ")
        }
    }

    fn starts_with(args: &[String], prefix: &[&str]) -> bool {
        args.len() >= prefix.len() && args.iter().zip(prefix).all(|(arg, wanted)| arg == wanted)
    }

    impl std::fmt::Debug for Call {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{:?}", self.line())
        }
    }

    impl std::fmt::Display for Call {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(&self.line())
        }
    }

    impl PartialEq<str> for Call {
        fn eq(&self, other: &str) -> bool {
            self.line() == other
        }
    }

    impl PartialEq<&str> for Call {
        fn eq(&self, other: &&str) -> bool {
            self.line() == *other
        }
    }

    impl PartialEq<String> for Call {
        fn eq(&self, other: &String) -> bool {
            self.line() == *other
        }
    }

    pub(crate) fn env(cmd: &Command, key: &str) -> Option<String> {
        cmd.get_envs()
            .find(|(name, _)| *name == key)
            .and_then(|(_, value)| value)
            .map(|value| value.to_string_lossy().into_owned())
    }

    /// Without a flag, the last argument.
    pub(crate) fn arg(cmd: &Command, flag: Option<&str>) -> PathBuf {
        let args: Vec<&OsStr> = cmd.get_args().collect();
        let found = match flag {
            Some(flag) => args.iter().position(|a| *a == flag).and_then(|at| args.get(at + 1)),
            None => args.last(),
        };
        PathBuf::from(found.expect("the command has the argument"))
    }

    pub(crate) fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xtask-{name}-{}", std::process::id()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Exit code and what it prints.
    pub(crate) type Answer = (i32, String);

    pub(crate) fn for_real(cmd: &Command) -> Answer {
        let mut copy = Command::new(cmd.get_program());
        copy.args(cmd.get_args()).stderr(std::process::Stdio::null());
        if let Some(dir) = cmd.get_current_dir() {
            copy.current_dir(dir);
        }
        for (key, value) in cmd.get_envs() {
            match value {
                Some(value) => copy.env(key, value),
                None => copy.env_remove(key),
            };
        }
        let out = copy.output().expect("the program starts");
        (
            out.status.code().unwrap_or(1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }

    /// `answer` stands in for each program and may leave the files behind the real program would.
    pub(crate) struct Fake<F> {
        pub(crate) commands: Vec<Call>,
        answer: F,
    }

    impl<F: FnMut(&Command, &Call) -> Answer> Fake<F> {
        pub(crate) fn new(answer: F) -> Self {
            Fake {
                commands: Vec::new(),
                answer,
            }
        }

        fn answer(&mut self, cmd: &Command) -> Answer {
            let call = Call::of(cmd);
            let answer = (self.answer)(cmd, &call);
            self.commands.push(call);
            answer
        }

        pub(crate) fn of(&self, program: &str) -> Vec<String> {
            self.commands
                .iter()
                .filter(|call| call.runs(program))
                .map(Call::line)
                .collect()
        }

        pub(crate) fn position(&self, wanted: impl Fn(&Call) -> bool) -> Option<usize> {
            self.commands.iter().position(wanted)
        }

        pub(crate) fn count(&self, wanted: impl Fn(&Call) -> bool) -> usize {
            self.commands.iter().filter(|call| wanted(call)).count()
        }
    }

    fn exit(code: i32) -> ExitStatus {
        ExitStatus::from_raw(code << 8)
    }

    impl<F: FnMut(&Command, &Call) -> Answer> Shell for Fake<F> {
        fn status(&mut self, cmd: &mut Command) -> std::io::Result<ExitStatus> {
            Ok(exit(self.answer(cmd).0))
        }

        fn output(&mut self, cmd: &mut Command) -> std::io::Result<Output> {
            let (code, printed) = self.answer(cmd);
            Ok(Output {
                status: exit(code),
                stdout: printed.into_bytes(),
                stderr: Vec::new(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::*;
    use super::*;

    #[test]
    fn a_failing_program_is_an_error_naming_the_command_and_its_status() {
        let mut sh = Fake::new(|_: &Command, call: &Call| {
            if call.is("true", &[]) {
                (0, "printed\n".into())
            } else {
                (3, String::new())
            }
        });
        sh.run(&mut Command::new("true")).unwrap();
        assert_eq!(sh.stdout(&mut Command::new("true")).unwrap(), "printed\n");
        let failed = sh.run(Command::new("false").arg("-x")).unwrap_err().to_string();
        assert!(
            failed.contains("\"false\" \"-x\"") && failed.ends_with("exit status: 3"),
            "{failed}"
        );
        assert!(
            sh.stdout(&mut Command::new("false"))
                .unwrap_err()
                .to_string()
                .contains("exit status: 3")
        );
        assert_eq!(sh.commands, ["true", "true", "false -x", "false"]);
        assert_eq!(sh.of("false"), ["false -x", "false"]);
    }

    #[test]
    fn the_system_runs_programs_and_reports_those_that_cannot_start() {
        assert_eq!(System.stdout(Command::new("/bin/echo").arg("hi")).unwrap(), "hi\n");
        assert!(
            System
                .run(&mut Command::new("/usr/bin/false"))
                .unwrap_err()
                .to_string()
                .contains("failed with")
        );
        let missing = System.run(&mut Command::new("/nonexistent/program")).unwrap_err();
        assert!(matches!(missing, Error::Spawn { .. }), "{missing}");
        assert!(
            missing.to_string().starts_with("\"/nonexistent/program\": "),
            "{missing}"
        );
        assert!(System.stdout(&mut Command::new("/nonexistent/program")).is_err());
    }

    #[test]
    fn a_line_shows_the_program_its_arguments_and_reads_its_environment() {
        let mut cmd = Command::new("cargo");
        cmd.args(["build", "--release"])
            .env("GGML_NATIVE", "OFF")
            .env_remove("RUSTC");
        let call = Call::of(&cmd);
        assert_eq!(call, "cargo build --release");
        assert!(call.is("cargo", &["build"]) && call.has(&["--release"]) && !call.is("cargo", &["--release"]));
        assert_eq!(call.after("build"), Some("--release"));
        let git = Call::of(Command::new("/usr/bin/git").args(["-C", "/repo", "push", "--atomic"]));
        assert!(git.git(&["push"]) && !git.git(&["/repo"]) && git.runs("git"));
        assert_eq!(env(&cmd, "GGML_NATIVE").as_deref(), Some("OFF"));
        assert_eq!(env(&cmd, "RUSTC"), None);
        assert_eq!(env(&cmd, "PATH"), None);
    }
}
