//! The build tool: `cargo xtask <task>`. `make help` lists what the tasks are for.

mod bundle;
mod callbacks;
mod cask;
mod coverage;
mod delta;
mod deploy;
mod deps;
mod detached;
mod error;
mod esctest;
mod file_writes;
mod host_duties;
mod icloud;
mod icon;
mod job_build;
mod mac_programs;
mod notary;
mod packing;
mod perf;
mod perf_probe;
mod perf_suite;
mod perf_terminal;
mod processor;
#[cfg(test)]
mod readme;
mod release;
mod render_page;
mod screen;
mod seed;
mod selftest;
mod selftest_docs;
mod services;
mod shape;
mod shared;
mod shell;
mod size;
mod source;
mod strings;
mod structure;
mod sweep;
mod tap;
mod themes;
mod toolchain;
mod updates;
mod version;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

pub(crate) use error::{Context, Error};
pub(crate) use processor::Processor;
pub(crate) use selftest::selftest;
pub(crate) use shell::{Shell, System};

pub(crate) const PACKAGE: &str = "tapa";
pub(crate) const PROGRAM: &str = "tapa";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().any(|arg| arg == name);
    let result = match args.first().map(String::as_str) {
        Some("bundle") => bundle::bundle(flag("--release"))
            .map(|app| println!("{}", app.display())),
        Some("run") => bundle::bundle(flag("--release"))
            .and_then(|app| run(Command::new("open").arg("-n").arg(app))),
        Some("size") => size::size(&args[1..]),
        Some("size-accept") => size::accept(),
        Some("selftest") => selftest::main(&args[1..]),
        Some("selftest-suite") => selftest::suite(&args[1..]),
        Some("selftest-docs") => selftest_docs::main(&args[1..]),
        Some("esctest") => esctest::main(&args[1..]),
        Some("icon") => icon::build(),
        Some("structure") => structure::check(),
        Some("toolchain") => toolchain::check(),
        Some("coverage") => coverage::main(&args[1..]),
        Some("strings") if args.get(1).is_some_and(|arg| arg == "alike") => strings::print_alike(),
        Some("strings") => strings::check(),
        Some("themes") => match args.get(1) {
            Some(source) => themes::import(Path::new(source)),
            None => Err("usage: cargo xtask themes <iTerm2-Color-Schemes/ghostty folder>".into()),
        },
        Some("perf") => perf::main(&args[1..]),
        Some("release") => flags(&args[1..], ["--notarize", "--layout"]).and_then(|[notarize, layout]| {
            let out = release::release(release::Options {
                notarize,
                layout: layout || notarize,
            })?;
            println!("{}", out.display());
            Ok(())
        }),
        Some("deploy") => deploy::deploy(&args[1..]),
        Some("tap") => tap::main(),
        Some("seed") => seed::seed(&args[1..]),
        Some("sweep") => sweep::sweep(&args[1..]),
        _ => Err("usage: cargo xtask bundle|run [--release] | selftest <steps>|--list | selftest-suite [<name>] | selftest-docs [--check] | esctest … | icon | structure | toolchain | coverage [--check] [--raise] | strings [alike] | themes <folder> | perf … | release [--notarize] [--layout] | deploy [--minor|--major|--again] [--skip-checks] [--background] | tap | seed <worktree>|--hook | size [--app <bundle>] [--dsyms <folder>] | size-accept | sweep [--dry-run]".into()),
    };
    // Notify a local cache manager without making the build depend on it.
    if matches!(
        args.first().map(String::as_str),
        Some("coverage" | "deploy" | "release" | "ci" | "dmg" | "appstore")
    ) && let Some(home) = std::env::home_dir()
        && home.join(".cargo/svenos/cargo_build_gc.py").is_file()
    {
        let _ = std::fs::File::create(home.join("Library/Caches/svenos-cargo/request"));
    }
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask: {error}");
            ExitCode::FAILURE
        }
    }
}

pub(crate) fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

pub(crate) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

pub(crate) fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root().join("target"), PathBuf::from)
}

pub(crate) fn run(command: &mut Command) -> Result<(), Error> {
    let status = command.status().map_err(|source| shell::spawn(command, source))?;
    if status.success() {
        Ok(())
    } else {
        Err(shell::failed(command, status))
    }
}

pub(crate) fn flags<const N: usize>(args: &[String], known: [&str; N]) -> Result<[bool; N], Error> {
    if let Some(unknown) = args.iter().find(|a| !known.contains(&a.as_str())) {
        return Err(format!("unknown argument {unknown}; this task knows {}", known.join(", ")).into());
    }
    Ok(known.map(|flag| args.iter().any(|a| a == flag)))
}

/// Major, minor and build number, digits only.
pub(crate) fn is_version(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Only deploy changes it.
pub(crate) fn version() -> Result<String, Error> {
    version::current(&root())
}

pub(crate) fn following(version: &str) -> Result<String, Error> {
    if !is_version(version) {
        return Err(format!("{version:?} is not major.minor.build").into());
    }
    let (head, build) = version.rsplit_once('.').ok_or("no build number")?;
    let build: u64 = build.parse().map_err(|e| format!("build number {build}: {e}"))?;
    let next = build.checked_add(1).ok_or("the build number is at its maximum")?;
    Ok(format!("{head}.{next}"))
}

pub(crate) fn following_minor(version: &str) -> Result<String, Error> {
    if !is_version(version) {
        return Err(format!("{version:?} is not major.minor.build").into());
    }
    let mut parts = version.split('.');
    let (major, minor) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    let minor: u64 = minor.parse().map_err(|e| format!("minor number {minor}: {e}"))?;
    let next = minor.checked_add(1).ok_or("the minor number is at its maximum")?;
    Ok(format!("{major}.{next}.0"))
}

pub(crate) fn following_major(version: &str) -> Result<String, Error> {
    if !is_version(version) {
        return Err(format!("{version:?} is not major.minor.build").into());
    }
    let major = version.split('.').next().unwrap_or_default();
    let major: u64 = major.parse().map_err(|e| format!("major number {major}: {e}"))?;
    let next = major.checked_add(1).ok_or("the major number is at its maximum")?;
    Ok(format!("{next}.0.0"))
}

/// `std::fs` with the path in every error.
pub(crate) mod files {
    use std::fs;
    use std::path::Path;

    use crate::Error;

    fn at<T>(path: &Path, result: std::io::Result<T>) -> Result<T, Error> {
        result.map_err(|source| Error::Io {
            path: path.to_path_buf(),
            source,
        })
    }

    pub(crate) fn write(path: impl AsRef<Path>, content: impl AsRef<[u8]>) -> Result<(), Error> {
        at(path.as_ref(), fs::write(path.as_ref(), content))
    }

    pub(crate) fn read(path: impl AsRef<Path>) -> Result<Vec<u8>, Error> {
        at(path.as_ref(), fs::read(path.as_ref()))
    }

    pub(crate) fn read_to_string(path: impl AsRef<Path>) -> Result<String, Error> {
        at(path.as_ref(), fs::read_to_string(path.as_ref()))
    }

    pub(crate) fn create_dir_all(path: impl AsRef<Path>) -> Result<(), Error> {
        at(path.as_ref(), fs::create_dir_all(path.as_ref()))
    }

    pub(crate) fn remove_dir_all(path: impl AsRef<Path>) -> Result<(), Error> {
        at(path.as_ref(), fs::remove_dir_all(path.as_ref()))
    }

    pub(crate) fn remove_file(path: impl AsRef<Path>) -> Result<(), Error> {
        at(path.as_ref(), fs::remove_file(path.as_ref()))
    }

    pub(crate) fn remove_if_present(path: impl AsRef<Path>) -> Result<(), Error> {
        match fs::remove_file(path.as_ref()) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            removed => at(path.as_ref(), removed),
        }
    }

    pub(crate) fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<(), Error> {
        at(from.as_ref(), fs::rename(from.as_ref(), to.as_ref()))
    }

    pub(crate) fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<u64, Error> {
        at(from.as_ref(), fs::copy(from.as_ref(), to.as_ref()))
    }

    pub(crate) fn read_dir(path: impl AsRef<Path>) -> Result<fs::ReadDir, Error> {
        at(path.as_ref(), fs::read_dir(path.as_ref()))
    }

    pub(crate) fn metadata(path: impl AsRef<Path>) -> Result<fs::Metadata, Error> {
        at(path.as_ref(), fs::metadata(path.as_ref()))
    }

    pub(crate) fn read_link(path: impl AsRef<Path>) -> Result<std::path::PathBuf, Error> {
        at(path.as_ref(), fs::read_link(path.as_ref()))
    }

    /// A symbolic link at `link` that leads to `to`.
    pub(crate) fn symlink(to: impl AsRef<Path>, link: impl AsRef<Path>) -> Result<(), Error> {
        at(link.as_ref(), std::os::unix::fs::symlink(to.as_ref(), link.as_ref()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_have_three_numbers() {
        assert!(is_version("0.1.0") && is_version("12.3.456"));
        assert!(!is_version("1.0") && !is_version("1.0.x") && !is_version("1..1") && !is_version("1.0.1.2"));
        assert!(!is_version("") && !is_version("1.0.-1") && !is_version(" 1.0.1"));
    }

    #[test]
    fn a_deploy_raises_only_the_build_number() {
        assert_eq!(following("0.1.0").unwrap(), "0.1.1");
        assert_eq!(following("2.3.99").unwrap(), "2.3.100");
        assert!(following("1.0").is_err() && following("1.0.x").is_err());
        assert!(following(&format!("1.0.{}", u64::MAX)).is_err());
        assert_eq!(following_minor("0.2.9").unwrap(), "0.3.0");
        assert_eq!(following_minor("1.9.0").unwrap(), "1.10.0");
        assert!(following_minor("1.0").is_err());
        assert_eq!(following_major("0.1.0").unwrap(), "1.0.0");
        assert_eq!(following_major("1.9.4").unwrap(), "2.0.0");
        assert!(following_major("1.0").is_err());
    }

    #[test]
    fn the_version_of_the_workspace_is_valid() {
        assert!(version().is_ok());
    }

    #[test]
    fn a_task_takes_only_the_options_it_knows() {
        let strings = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        assert_eq!(flags(&[], ["--notarize", "--layout"]).unwrap(), [false, false]);
        assert_eq!(
            flags(&strings(&["--layout"]), ["--notarize", "--layout"]).unwrap(),
            [false, true]
        );
        assert!(flags(&strings(&["--unnotarized"]), ["--notarize"]).is_err());
    }
}
