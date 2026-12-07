//! Running one fixture: prepared environment, commands, assertions.
//!
//! Port of `run_setup_steps`, the command loop, and `assert_file_state` in
//! `scripts/doc_tools/examples.py`. Every fixture runs in its own temporary
//! directory with its own `HOME`, so a documented `do-harness init` or
//! `task add` can never touch the checkout it is being verified from, and the
//! commands run through the binary under test — the one executing this check —
//! rather than whatever `do-harness` happens to be on `PATH`.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::manifest::{CommandSpec, Fixture};

/// Runs a fixture's commands and assertions in `work`, with `home` as `HOME`.
///
/// # Errors
///
/// The first failing step, command, exit code, JSON payload, or assertion, as
/// the message a maintainer needs to see.
pub fn run_fixture(
    binary: &Path,
    fixture: &Fixture,
    work: &Path,
    home: &Path,
) -> Result<(), String> {
    for step in &fixture.setup_steps {
        apply_setup(step, binary, work)?;
    }
    for command in &fixture.commands {
        run_command(binary, command, work, home)?;
    }
    for (rel_path, assertion) in &fixture.file_assertions {
        let path = work.join(rel_path);
        if assertion.exists && !path.exists() {
            return Err(format!(
                "Expected file '{rel_path}' to be created by example"
            ));
        }
        if !assertion.exists && path.exists() {
            return Err(format!("Expected file '{rel_path}' to not exist"));
        }
        if let (true, Some(needle)) = (assertion.exists, &assertion.contains) {
            let body = std::fs::read_to_string(&path)
                .map_err(|error| format!("Cannot read '{rel_path}': {error}"))?;
            if !body.contains(needle.as_str()) {
                return Err(format!(
                    "File '{rel_path}' content missing expected substring '{needle}'"
                ));
            }
        }
    }
    Ok(())
}

fn apply_setup(step: &str, binary: &Path, work: &Path) -> Result<(), String> {
    match step {
        "git_init" => {
            git(work, &["init", "-q"])?;
            git(work, &["config", "user.name", "Test User"])?;
            git(work, &["config", "user.email", "test@example.com"])
        }
        "cargo_toml_scaffold" => {
            // rustfmt-clean on purpose: `init` runs an initial verification and
            // exits 1 when `fmt` is RED, which `rust_init_detected` (exit 0)
            // requires of this scaffold.
            write(
                work,
                "Cargo.toml",
                "[package]\nname = \"test-crate\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
            )?;
            std::fs::create_dir_all(work.join("src"))
                .map_err(|error| format!("Cannot create src/: {error}"))?;
            write(
                work,
                "src/lib.rs",
                "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n",
            )
        }
        "generic_init" => {
            let output = Command::new(binary)
                .args(["init", "--language", "generic"])
                .current_dir(work)
                .output()
                .map_err(|error| format!("Cannot run the binary under test: {error}"))?;
            if output.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "`init --language generic` failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ))
            }
        }
        "custom_sensor_config" => write(
            work,
            "do-harness.toml",
            "language = \"generic\"\n\n\
             [[sensors]]\nname = \"pass_sensor\"\nargv = [\"echo\", \"ok\"]\n\n\
             [[sensors]]\nname = \"fail_sensor\"\nargv = [\"bash\", \"-c\", \"exit 1\"]\n",
        ),
        // The installer fixture is staged by the caller, which owns the script.
        "installer_local" => Ok(()),
        other => Err(format!("Unknown setup step '{other}'")),
    }
}

fn git(work: &Path, args: &[&str]) -> Result<(), String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(work)
        .output()
        .map_err(|error| format!("git {args:?} could not run: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}

fn write(work: &Path, rel_path: &str, body: &str) -> Result<(), String> {
    let path: PathBuf = work.join(rel_path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    }
    std::fs::write(&path, body).map_err(|error| format!("Cannot write {rel_path}: {error}"))
}

fn run_command(
    binary: &Path,
    command: &CommandSpec,
    work: &Path,
    home: &Path,
) -> Result<(), String> {
    let output = Command::new(binary)
        .args(&command.argv)
        .current_dir(work)
        .env("HOME", home)
        .env("DO_HARNESS_BIN", binary)
        .env("CI", "false")
        .output()
        .map_err(|error| {
            format!(
                "Cannot run {} {:?}: {error}",
                binary.display(),
                command.argv
            )
        })?;
    let code = output.status.code().unwrap_or(-1);
    if code != command.expected_exit {
        return Err(format!(
            "command {:?} returned exit code {code} (expected {}).\n  stdout: {}\n  stderr: {}",
            command.argv,
            command.expected_exit,
            String::from_utf8_lossy(&output.stdout).trim(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    // A command documented as producing JSON must produce JSON. The reference
    // implementation also normalized variable fields; normalization exists to
    // compare snapshots, which this gate does not do, so validity is the claim.
    let wants_json = command
        .argv
        .windows(2)
        .any(|pair| pair[0] == "--format" && pair[1] == "json");
    let stdout = String::from_utf8_lossy(&output.stdout);
    if wants_json && !stdout.trim().is_empty() {
        serde_json::from_str::<serde_json::Value>(stdout.trim()).map_err(|error| {
            format!(
                "command {:?} stdout was not valid JSON: {error}",
                command.argv
            )
        })?;
    }
    Ok(())
}

/// Runs the local installer fixture, which owns its own platform gate.
///
/// # Errors
///
/// A missing script or a non-zero exit — the script's own `SKIP:` line is
/// reported by the manifest's `platforms` declaration, never silently absorbed.
pub fn run_installer(root: &Path, binary: &Path) -> Result<(), String> {
    let script = root.join("scripts").join("test-install.sh");
    if !script.is_file() {
        return Err(format!(
            "Installer test script not found at {}",
            script.display()
        ));
    }
    let output = Command::new("bash")
        .arg(&script)
        .arg("--bin")
        .arg(binary)
        .current_dir(root)
        .output()
        .map_err(|error| format!("Cannot run {}: {error}", script.display()))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "Local installer fixture failed (exit {}):\n{}\n{}",
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stderr).trim(),
        String::from_utf8_lossy(&output.stdout).trim()
    ))
}
