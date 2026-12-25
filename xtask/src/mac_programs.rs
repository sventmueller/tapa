//! The programs the disk images carry, built for each processor.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::bundle::executable;
use crate::services::SERVICES;
use crate::*;

const PROFILE: &str = "dist";

/// Through rustup with the toolchain rust-toolchain.toml names, since Homebrew's Rust ships the standard library for
/// the host processor alone.
pub(crate) fn build_mac_programs(sh: &mut dyn Shell, names: &[&str], features: &[&str]) -> Result<(), Error> {
    for processor in Processor::ALL {
        let mut build = cargo_for(sh, processor)?;
        build.args([
            "build",
            "--locked",
            "--profile",
            PROFILE,
            "--package",
            PACKAGE,
            "--target",
            processor.target(),
        ]);
        for name in names {
            build.args(["--bin", name]);
        }
        if !features.is_empty() {
            build.args(["--features", &features.join(",")]);
        }
        sh.run(&mut build)?;
    }
    Ok(())
}

/// Where `build_mac_programs` leaves the program.
pub(crate) fn mac_program(processor: Processor, name: &str) -> PathBuf {
    programs_dir().join(processor.target()).join(PROFILE).join(name)
}

/// Where `build_mac_programs` leaves the program's debug symbols.
pub(crate) fn mac_dsym(processor: Processor, name: &str) -> PathBuf {
    mac_program(processor, &format!("{name}.dSYM"))
}

/// The distributed programs build in a target folder of their own: whisper-rs-sys, under dictation, hands the `GGML_*`
/// settings to whisper.cpp but does not rebuild when they change, so other builds for these targets must not share
/// its output.
fn programs_dir() -> PathBuf {
    target_dir().join("mac-programs")
}

fn cargo_for(sh: &mut dyn Shell, processor: Processor) -> Result<Command, Error> {
    let mut cargo = rustup_cargo(sh)?;
    cargo
        .env("CARGO_TARGET_DIR", programs_dir())
        // whisper.cpp otherwise tunes itself for the processor it is built on, which other Macs may lack.
        .env("GGML_NATIVE", "OFF");
    if processor == Processor::Intel {
        // Every Intel Mac that runs macOS 14 has these.
        for flag in [
            "GGML_SSE42",
            "GGML_AVX",
            "GGML_AVX2",
            "GGML_BMI2",
            "GGML_FMA",
            "GGML_F16C",
        ] {
            cargo.env(flag, "ON");
        }
    }
    Ok(cargo)
}

fn rustup_cargo(sh: &mut dyn Shell) -> Result<Command, Error> {
    let root = root();
    let rustup = rustup(sh)?;
    sh.run(Command::new(&rustup).current_dir(&root).args(["toolchain", "install"]))?;
    let mut tool = |name: &str| {
        sh.stdout(Command::new(&rustup).current_dir(&root).args(["which", name]))
            .map(|path| path.trim().to_string())
    };
    let mut cargo = Command::new(tool("cargo")?);
    // Cargo would otherwise run the rustc first on the PATH, which may be Homebrew's.
    cargo.current_dir(&root).env("RUSTC", tool("rustc")?);
    Ok(cargo)
}

/// Homebrew keeps rustup off the PATH beside its own Rust.
fn rustup(sh: &mut dyn Shell) -> Result<PathBuf, Error> {
    let on_path = sh
        .output(Command::new("rustup").arg("--version"))
        .is_ok_and(|out| out.status.success());
    if on_path {
        return Ok("rustup".into());
    }
    sh.stdout(Command::new("brew").args(["--prefix", "rustup"]))
        .map(|prefix| Path::new(prefix.trim()).join("bin/rustup"))
        .ok()
        .filter(|path| path.exists())
        .ok_or_else(|| "this needs rustup; install it with `brew install rustup`".into())
}

/// A program for the other processor goes unnoticed on this Mac, where Rosetta may run it.
pub(crate) fn check_processor(sh: &mut dyn Shell, app: &Path, processor: Processor) -> Result<(), Error> {
    let mut programs = vec![executable(app)];
    programs.extend(SERVICES.iter().map(|service| service.executable(app)));
    if updates::framework(app).exists() {
        programs.extend(updates::sparkle_programs(app));
    }
    for program in programs {
        let listed = sh.stdout(Command::new("lipo").arg("-archs").arg(&program))?;
        if listed.trim() != processor.arch() {
            return Err(format!(
                "{} is built for {}, not for {} alone",
                program.display(),
                listed.trim(),
                processor.arch()
            )
            .into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::fake::{Call, Fake, env};

    fn rustup_answer(call: &Call) -> (i32, String) {
        if call.is("rustup", &["which", "cargo"]) {
            (0, "/tc/bin/cargo\n".into())
        } else if call.is("rustup", &["which", "rustc"]) {
            (0, "/tc/bin/rustc\n".into())
        } else {
            (0, String::new())
        }
    }

    #[test]
    fn each_processor_is_built_with_rustups_toolchain_into_a_folder_of_its_own() {
        let mut builds = Vec::new();
        let mut sh = Fake::new(|cmd: &Command, call: &Call| {
            if call.program == "/tc/bin/cargo" {
                let flags = ["GGML_NATIVE", "GGML_AVX2", "RUSTC", "CARGO_TARGET_DIR"].map(|key| env(cmd, key));
                builds.push(flags);
            }
            rustup_answer(call)
        });
        build_mac_programs(&mut sh, &["tapa", "term-decoder"], &["dictation"]).unwrap();
        let dir = programs_dir();
        let built = sh.of("/tc/bin/cargo");
        assert_eq!(built.len(), 2);
        assert_eq!(
            built[0],
            "/tc/bin/cargo build --locked --profile dist --package tapa --target aarch64-apple-darwin --bin tapa --bin \
             term-decoder --features dictation"
        );
        assert!(built[1].contains("--target x86_64-apple-darwin"));
        assert_eq!(sh.of("rustup")[..2], ["rustup --version", "rustup toolchain install"]);
        assert_eq!(
            mac_program(Processor::AppleSilicon, "tapa"),
            dir.join("aarch64-apple-darwin/dist/tapa")
        );
        assert_eq!(
            mac_dsym(Processor::Intel, "term-decoder"),
            dir.join("x86_64-apple-darwin/dist/term-decoder.dSYM")
        );
        drop(sh);
        let dir = Some(dir.display().to_string());
        let off = Some("OFF".to_string());
        let rustc = Some("/tc/bin/rustc".to_string());
        assert_eq!(builds[0], [off.clone(), None, rustc.clone(), dir.clone()]);
        assert_eq!(builds[1], [off, Some("ON".to_string()), rustc, dir]);
    }

    #[test]
    fn without_rustup_on_the_path_homebrews_is_looked_for() {
        let mut sh = Fake::new(|_: &Command, call: &Call| {
            if call.is("rustup", &["--version"]) {
                (127, String::new())
            } else if call.is("brew", &["--prefix", "rustup"]) {
                (0, "/nowhere/rustup\n".into())
            } else {
                (0, String::new())
            }
        });
        let missing = build_mac_programs(&mut sh, &["tapa"], &[]).unwrap_err().to_string();
        assert_eq!(missing, "this needs rustup; install it with `brew install rustup`");
        assert_eq!(sh.commands, ["rustup --version", "brew --prefix rustup"]);
    }

    #[test]
    fn a_program_for_another_or_both_processors_stops_the_release() {
        let app = Path::new("/r/T.app");
        let mut sh = Fake::new(|_: &Command, call: &Call| {
            let main = call.args.last().is_some_and(|program| program.ends_with("/MacOS/tapa"));
            (0, if main { "arm64\n" } else { "x86_64 arm64\n" }.into())
        });
        let failed = check_processor(&mut sh, app, Processor::AppleSilicon)
            .unwrap_err()
            .to_string();
        let service = SERVICES[0].executable(app);
        assert_eq!(
            failed,
            format!("{} is built for x86_64 arm64, not for arm64 alone", service.display())
        );
        assert_eq!(sh.commands[0], format!("lipo -archs {}", executable(app).display()));
        let other = check_processor(&mut sh, app, Processor::Intel).unwrap_err();
        assert!(other.contains("is built for arm64, not for x86_64 alone"), "{other}");
    }

    #[test]
    fn the_toolchain_file_names_both_processors() {
        let toolchain = files::read_to_string(root().join("rust-toolchain.toml")).unwrap();
        for target in Processor::ALL.map(Processor::target) {
            assert!(toolchain.contains(&format!("\"{target}\"")), "{target}");
        }
    }
}
