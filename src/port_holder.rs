//! The program that listens on a port of this Mac, which the suggestion after a command found the port taken names and
//! offers to end (E348).

use std::path::Path;
use std::time::{Duration, Instant};

use ide_ui_terminal::PortHolder;

/// lsof answers within milliseconds; a hung one leaves the suggestion with the lsof command it offers anyway.
const LSOF_TIME: Duration = Duration::from_secs(2);

/// Hands the holder of `port` to `answer` on the main thread.
pub(crate) fn find(port: u16, answer: Box<dyn FnOnce(Option<PortHolder>)>) {
    let Some(mtm) = objc2::MainThreadMarker::new() else {
        return answer(None);
    };
    let answer = dispatch2::MainThreadBound::new(answer, mtm);
    let queued = ide_core::lane::WORK.ask(
        move || holder_on(port),
        move |holder: Option<Option<PortHolder>>| {
            ide_core::main_soon(move || {
                if let Some(mtm) = objc2::MainThreadMarker::new() {
                    (answer.into_inner(mtm))(holder.flatten());
                }
            });
        },
    );
    if queued.is_err() {
        ide_core::diag::report(
            "looking for the program that holds a port",
            "the work lane took no more work",
        );
    }
}

fn holder_on(port: u16) -> Option<PortHolder> {
    let filter = format!("-iTCP:{port}");
    let env = [("PATH".to_string(), "/usr/bin:/bin:/usr/sbin:/sbin".to_string())];
    let printed = crate::agent::env::output_in(
        &env,
        Path::new("/usr/sbin/lsof"),
        &["-nP", filter.as_str(), "-sTCP:LISTEN", "-Fpc"],
        Path::new("/"),
        Instant::now() + LSOF_TIME,
    )?;
    holder_of(&printed)
}

/// The first process of lsof's `-Fpc` lines.
fn holder_of(printed: &str) -> Option<PortHolder> {
    let mut pid = None;
    for line in printed.lines() {
        if let Some(number) = line.strip_prefix('p') {
            pid = number.parse().ok();
        } else if let (Some(name), Some(pid)) = (line.strip_prefix('c'), pid) {
            return Some(PortHolder {
                pid,
                name: name.to_string(),
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_process_of_lsofs_lines_holds_the_port() {
        let holder = holder_of("p4242\ncnode\np17\ncpython3\n").unwrap();
        assert_eq!((holder.pid, holder.name.as_str()), (4242, "node"));
        assert!(holder_of("").is_none());
        assert!(holder_of("cnode\n").is_none());
    }

    #[test]
    fn lsof_names_a_listener_and_nothing_once_it_closed() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let holder = holder_on(port).expect("lsof names the test's own listener");
        assert_eq!(holder.pid, std::process::id());
        drop(listener);
        assert!(holder_on(port).is_none());
    }
}
