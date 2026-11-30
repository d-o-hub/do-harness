//! Installed `python.ruff` sensor command for do-harness.
//!
//! With no arguments, runs `ruff check .` in the current working directory,
//! inheriting the parent streams and exit status. With `--manifest`, prints a
//! valid root `sensor-plugin.toml` registering this command.

#![forbid(unsafe_code)]

use std::process::{Command, ExitCode};

/// Root `sensor-plugin.toml` content registering this command.
const MANIFEST: &str = r#"schema-version = 1

[[plugins]]
name = "python.ruff"
argv = ["ruff", "check", "."]
"#;

fn main() -> ExitCode {
    // Only the literal `--manifest` flag is accepted; no argument feeds a
    // security decision, and `args_os` keeps a non-UTF-8 argument a usage error
    // rather than a panic.
    // nosemgrep: rust.lang.security.args-os.args-os
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => run_ruff(),
        [flag] if flag.to_str() == Some("--manifest") => {
            print!("{MANIFEST}");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: do-harness-sensor-ruff [--manifest]");
            ExitCode::FAILURE
        }
    }
}

/// Runs `ruff check .` in the current working directory.
///
/// Streams are inherited and the exit status is propagated; a missing `ruff`
/// and other spawn failures are clear errors with a non-zero exit.
fn run_ruff() -> ExitCode {
    let mut child = match Command::new("ruff").args(["check", "."]).spawn() {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("error: 'ruff' was not found on PATH; install it and retry");
            return ExitCode::FAILURE;
        }
        Err(error) => {
            eprintln!("error: failed to start 'ruff': {error}");
            return ExitCode::FAILURE;
        }
    };
    match child.wait() {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(status) => status.code().map_or(ExitCode::FAILURE, |code| {
            ExitCode::from(u8::try_from(code).unwrap_or(1))
        }),
        Err(error) => {
            eprintln!("error: failed to wait for 'ruff': {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::MANIFEST;
    use do_harness_sensor::{Manifest, SCHEMA_VERSION};

    #[test]
    fn manifest_registers_python_ruff_at_schema_v1() {
        let entries = Manifest::parse(MANIFEST).unwrap().into_entries();
        assert_eq!(entries["python.ruff"].as_slice(), ["ruff", "check", "."]);
        assert!(MANIFEST.contains(&format!("schema-version = {SCHEMA_VERSION}")));
    }
}
