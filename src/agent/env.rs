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
        let helper = ide_process::tool::Helper {
            supervisor: ide_process::Supervisor::global(),
            env: &env,
            timeout: deadline.saturating_duration_since(std::time::Instant::now()),
            cancel: None,
        };
        let output = helper.run(program, args, folder, &mut |_| {}).ok()?;
        output.succeeded().then_some(output.stdout)
    }
}
