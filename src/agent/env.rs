//! The login shell's environment, which agents start with, read once in the home folder since nothing from a project folder may run (E16).

use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

type Shared = (Mutex<Option<Vec<(String, String)>>>, Condvar);

/// How long the login shell may take before the app's own environment stands in.
const CAPTURE_LIMIT: Duration = Duration::from_secs(10);

fn shared() -> &'static Shared {
    static SHARED: OnceLock<Shared> = OnceLock::new();
    SHARED.get_or_init(|| (Mutex::new(None), Condvar::new()))
}

pub(crate) fn start() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    ide_core::thread::detach_or_run("login environment", || {
        let env = if own_environment() {
            std::env::vars().collect()
        } else {
            let shell = ide_core::shell_env::user_shell();
            ide_core::shell_env::capture(&shell, &ide_core::home(), CAPTURE_LIMIT).unwrap_or_else(|error| {
                ide_core::diag::report("reading the login shell's environment", format!("{error:?}"));
                std::env::vars().collect()
            })
        };
        let (lock, ready) = shared();
        *lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(env);
        ready.notify_all();
        ide_core::main_soon(crate::window::follow_agent_buttons);
    });
}

pub(crate) fn environment(wait: Duration) -> Option<Vec<(String, String)>> {
    let (lock, ready) = shared();
    let guard = lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (guard, _) = ready
        .wait_timeout_while(guard, wait, |env| env.is_none())
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.clone()
}

/// Whether the app's own environment counts: in a self-test, whose runner puts the stand-ins on its PATH.
fn own_environment() -> bool {
    cfg!(feature = "selftest") && std::env::var_os("TAPA_SELFTEST").is_some()
}

/// The programs of the terminal's suggestions, such as `docker ps`: run in the supervisor with the login shell's
/// environment, which they wait for no longer than the shell itself does.
pub(crate) struct Programs;

impl ide_suggest::Programs for Programs {
    fn path(&self) -> Option<std::ffi::OsString> {
        let env = environment(Duration::ZERO)?;
        ide_process::tool::var(&env, "PATH").map(std::ffi::OsString::from)
    }

    fn output(
        &self,
        program: &std::path::Path,
        args: &[&str],
        folder: &std::path::Path,
        deadline: std::time::Instant,
    ) -> Option<String> {
        let env = environment(deadline.saturating_duration_since(std::time::Instant::now()))?;
        output_in(&env, program, args, folder, deadline)
    }
}

/// The most a program may print for the suggestions; a longer list is no list of them.
const OUTPUT: usize = 1024 * 1024;

/// What `program args` prints in `folder` with the environment `env`, if it succeeds by `deadline` within [`OUTPUT`].
pub(crate) fn output_in(
    env: &[(String, String)],
    program: &std::path::Path,
    args: &[&str],
    folder: &std::path::Path,
    deadline: std::time::Instant,
) -> Option<String> {
    let mut command = std::process::Command::new(program);
    command
        .args(args)
        .current_dir(folder)
        .env_clear()
        .envs(env.iter().map(|(k, v)| (k, v)));
    let run = ide_process::complete::Run {
        supervisor: ide_process::Supervisor::global(),
        limits: ide_process::complete::Limits {
            stdout: OUTPUT,
            ..ide_process::complete::Limits::new(deadline.saturating_duration_since(std::time::Instant::now()))
        },
        cancel: None,
    };
    let label = program
        .file_name()
        .map_or_else(|| program.display().to_string(), |n| n.to_string_lossy().into_owned());
    let finished = run.command(command, ide_process::Kind::Tool, label, None).ok()?;
    finished
        .succeeded()
        .then(|| String::from_utf8_lossy(&finished.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use super::output_in;

    fn env() -> Vec<(String, String)> {
        vec![("PATH".into(), "/usr/bin:/bin".into())]
    }

    #[test]
    fn a_program_that_succeeds_answers_what_it_printed() {
        let later = Instant::now() + Duration::from_secs(20);
        let printed = output_in(&env(), Path::new("/bin/echo"), &["name"], &std::env::temp_dir(), later);
        assert_eq!(printed.as_deref(), Some("name\n"));
    }

    #[test]
    fn a_list_longer_than_the_limit_answers_nothing_rather_than_a_part() {
        let later = Instant::now() + Duration::from_secs(20);
        assert_eq!(
            output_in(
                &env(),
                Path::new("/usr/bin/yes"),
                &["name"],
                &std::env::temp_dir(),
                later
            ),
            None
        );
    }
}
