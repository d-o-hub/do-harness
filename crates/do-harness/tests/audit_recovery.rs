//! The audit sensor's recovery path: a failing `cargo audit` must be retried, the
//! retry budget must stay bounded, and the cleanup that precedes the last retry
//! must never abort the sensor.
//!
//! Measured twice in CI (PR #211 and PR #213): on the Windows runner the
//! advisory database under `$CARGO_HOME` is shared by every dogfood sandbox
//! running at that moment, so one sandbox saw
//! `rm: cannot remove '…/advisory-db/…': Permission denied` — and under
//! `set -euo pipefail` the failing `rm -rf` killed the sensor before the retry
//! its recovery branch exists to perform. The dogfood assertion then failed for
//! a reason unrelated to the code under test.
//!
//! `cargo` is faked on `PATH`, so the cases are deterministic and need no
//! network, no advisory database, and no real audit.

#![allow(clippy::unwrap_used, clippy::expect_used)]
// The fake `cargo` is a POSIX shell script on PATH. The native helper spawns
// `cargo` through CreateProcess on Windows, which only resolves `cargo.exe`,
// so a stub script cannot intercept the audit there. The retry and cleanup
// logic is platform-independent and stays covered on the unix runners.
#![cfg(unix)]
#[path = "support/bin.rs"]
mod bin;

use std::fs;
use std::path::{Path, PathBuf};

/// More failures than any retry budget; must fit a shell integer comparison.
const ALWAYS_FAILS: usize = 1_000_000;

/// Every copy of the sensor: the repository's own and the one `init` ships into
/// scaffolded workspaces (the copy that failed in the dogfood sandboxes).
fn sensor_scripts() -> Vec<PathBuf> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    [
        "../../scripts/check-audit.sh",
        "templates/scripts/check-audit.sh",
    ]
    .iter()
    .map(|relative| manifest.join(relative))
    .collect()
}

struct Run {
    success: bool,
    #[allow(dead_code)]
    stdout: String,
    stderr: String,
    calls: usize,
}

/// Runs `script` with a fake `cargo` on `PATH` that fails `fail_times` calls,
/// then succeeds.
///
/// `lock_cargo_home` makes the cleanup fail the way the Windows runner does:
/// the advisory-db directory cannot be removed because its parent denies writes.
fn run_sensor(script: &Path, fail_times: usize, lock_cargo_home: bool) -> Run {
    let sandbox = tempfile::tempdir().unwrap();
    let bin = sandbox.path().join("bin");
    let cargo_home = sandbox.path().join("cargo-home");
    let calls_log = sandbox.path().join("calls.log");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(cargo_home.join("advisory-db/crates")).unwrap();
    fs::write(
        cargo_home.join("advisory-db/crates/example.md"),
        b"advisory",
    )
    .unwrap();
    fs::write(&calls_log, b"").unwrap();

    let fake_cargo = bin.join("cargo");
    fs::write(
        &fake_cargo,
        format!(
            "#!/bin/sh\n\
             # The sensor probes `cargo audit --version` first; answer it without\n\
             # consuming an attempt.\n\
             if [ \"$1\" = \"audit\" ] && [ \"$2\" = \"--version\" ]; then\n  echo 'cargo-audit 0.0.0'\n  exit 0\nfi\n\
             echo \"$@\" >> \"{log}\"\n\
             calls=$(wc -l < \"{log}\" | tr -d ' ')\n\
             if [ \"$calls\" -le {fail_times} ]; then\n  echo 'error: fake audit failure' >&2\n  exit 1\nfi\nexit 0\n",
            log = calls_log.display(),
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&fake_cargo, fs::Permissions::from_mode(0o755)).unwrap();
    }

    if lock_cargo_home {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // A read-only parent makes `rm -rf …/advisory-db` fail, which is the
            // collision the Windows runner produced with a sibling sandbox.
            fs::set_permissions(&cargo_home, fs::Permissions::from_mode(0o500)).unwrap();
        }
    }

    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let output = bin::command("bash")
        .arg(script)
        .env("PATH", path)
        .env("LLVM_PROFILE_FILE", bin::NULL_DEVICE)
        .env("DO_HARNESS_BIN", env!("CARGO_BIN_EXE_do-harness"))
        .env("CARGO_HOME", &cargo_home)
        .env("AUDIT_RETRY_DELAY_SECONDS", "0")
        .env_remove("CI")
        .env_remove("DO_HARNESS_REQUIRE_TOOLS")
        .output()
        .expect("spawn the audit sensor");

    if lock_cargo_home {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&cargo_home, fs::Permissions::from_mode(0o700));
        }
    }

    Run {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        calls: fs::read_to_string(&calls_log).unwrap().lines().count(),
    }
}

#[test]
fn a_failing_audit_is_retried_and_then_reported_clean() {
    for script in sensor_scripts() {
        let run = run_sensor(&script, 1, false);
        assert!(
            run.success,
            "{}: one failed attempt must not fail the sensor (stderr: {})",
            script.display(),
            run.stderr
        );
        assert_eq!(
            run.calls,
            2,
            "{}: the sensor must retry a failed audit exactly once",
            script.display()
        );
    }
}

#[test]
fn a_persistently_failing_audit_stays_bounded() {
    for script in sensor_scripts() {
        let run = run_sensor(&script, ALWAYS_FAILS, false);
        assert!(
            !run.success,
            "{}: a persistent failure must surface as a sensor failure",
            script.display()
        );
        assert_eq!(
            run.calls,
            3,
            "{}: attempts must be bounded (first, retry, post-cleanup retry)",
            script.display()
        );
    }
}

#[cfg(unix)]
#[test]
fn a_failing_cleanup_does_not_abort_the_final_retry() {
    for script in sensor_scripts() {
        let run = run_sensor(&script, ALWAYS_FAILS, true);
        assert!(
            !run.success,
            "{}: a persistent failure must still fail the sensor",
            script.display()
        );
        assert_eq!(
            run.calls,
            3,
            "{}: an unremovable advisory-db must not skip the final retry",
            script.display()
        );
        assert!(
            run.stdout.contains("clearing advisory-db"),
            "{}: the cleanup must be attempted and reported (stdout: {})",
            script.display(),
            run.stdout
        );
    }
}

/// The advisory policy of this repository is a repository-local file, not a
/// flag list inside the shipped helper.
///
/// `cargo audit` reads `.cargo/audit.toml` from the directory it runs in, so the
/// two views below describe this repository only: an adopting project keeps its
/// own file (or none) and gets the plain verdict. `cargo-audit` reads every
/// entry in `Cargo.lock`, optional features included, so its list is the
/// superset; `cargo-deny` resolves a smaller graph and reports an unused ignore
/// as a warning, so `deny.toml` may hold fewer entries but never one that
/// `.cargo/audit.toml` does not also carry.
#[test]
fn the_repository_advisory_policy_lives_in_one_scoped_file() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let deny: toml::Value =
        toml::from_str(&fs::read_to_string(root.join("deny.toml")).expect("deny.toml is readable"))
            .expect("deny.toml parses");
    let audit: toml::Value = toml::from_str(
        &fs::read_to_string(root.join(".cargo/audit.toml")).expect(".cargo/audit.toml exists"),
    )
    .expect(".cargo/audit.toml parses");

    let mut deny_ids: Vec<String> = deny["advisories"]["ignore"]
        .as_array()
        .expect("deny.toml ignores are a table array")
        .iter()
        .map(|entry| {
            entry["id"]
                .as_str()
                .expect("every deny.toml ignore carries an id")
                .to_owned()
        })
        .collect();
    let mut audit_ids: Vec<String> = audit["advisories"]["ignore"]
        .as_array()
        .expect(".cargo/audit.toml ignores are a string array")
        .iter()
        .map(|entry| {
            entry
                .as_str()
                .expect("every .cargo/audit.toml ignore is a bare id")
                .to_owned()
        })
        .collect();
    deny_ids.sort();
    deny_ids.dedup();
    audit_ids.sort();
    audit_ids.dedup();
    for id in &deny_ids {
        assert!(
            audit_ids.contains(id),
            "deny.toml ignores {id} but .cargo/audit.toml does not, so `cargo audit` reports it"
        );
    }
    assert!(
        !audit_ids.is_empty(),
        "the repository's accepted advisories must be recorded, not dropped"
    );
}

/// A fake `cargo audit` that waives `RUSTSEC-2026-0620` only when the audited
/// directory opts in — either the helper passes `--ignore` (which would waive it
/// in every adopter) or the directory holds a `.cargo/audit.toml` naming it.
fn fake_audit_cargo(bin: &Path, calls: &Path) {
    fs::create_dir_all(bin).unwrap();
    let script = bin.join("cargo");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             if [ \"$1\" = \"audit\" ] && [ \"$2\" = \"--version\" ]; then\n  echo 'cargo-audit 0.0.0'\n  exit 0\nfi\n\
             echo \"$@\" >> \"{log}\"\n\
             case \"$*\" in\n  *--ignore*) echo 'waived by an inline flag'; exit 0 ;;\nesac\n\
             if grep -q 'RUSTSEC-2026-0620' ./.cargo/audit.toml 2>/dev/null; then\n  exit 0\nfi\n\
             echo 'Crate: curve25519-dalek'\necho 'ID: RUSTSEC-2026-0620'\nexit 1\n",
            log = calls.display(),
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// Runs the native helper with `--root <root>` against the fake `cargo`.
fn run_native_audit(root: &Path, cargo_home: &Path, bin: &Path) -> (bool, String) {
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let output = bin::harness()
        .arg("--root")
        .arg(root)
        .args(["helpers", "audit"])
        .env("PATH", path)
        .env("CARGO_HOME", cargo_home)
        .env_remove("CI")
        .env_remove("DO_HARNESS_REQUIRE_TOOLS")
        .output()
        .expect("spawn the native audit helper");
    let mut combined = String::from_utf8_lossy(&output.stdout).into_owned();
    combined.push_str(&String::from_utf8_lossy(&output.stderr));
    (output.status.success(), combined)
}

#[test]
fn an_adopting_project_is_never_waived_by_this_repositorys_policy() {
    let sandbox = tempfile::tempdir().unwrap();
    let bin = sandbox.path().join("bin");
    let calls = sandbox.path().join("calls.log");
    let cargo_home = sandbox.path().join("cargo-home");
    fs::create_dir_all(&cargo_home).unwrap();
    fake_audit_cargo(&bin, &calls);

    // The adopter fixture is a clean repository: a manifest, a lockfile, and no
    // `.cargo/audit.toml`. The same advisory the do-harness repo accepts must be
    // reported here, or a repository-specific exception escaped into the tool.
    let adopter = sandbox.path().join("adopter");
    fs::create_dir_all(adopter.join("src")).unwrap();
    fs::write(
        adopter.join("Cargo.toml"),
        "[package]\nname = \"adopter\"\nversion = \"0.0.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    fs::write(adopter.join("Cargo.lock"), "").unwrap();
    fs::write(adopter.join("src/lib.rs"), "").unwrap();

    let (adopter_ok, adopter_output) = run_native_audit(&adopter, &cargo_home, &bin);
    assert!(
        !adopter_ok,
        "an adopter without its own policy must not inherit this repository's ignores: {adopter_output}"
    );
    assert!(
        adopter_output.contains("RUSTSEC-2026-0620"),
        "the adopter's own verdict must surface the advisory: {adopter_output}"
    );

    let logged = fs::read_to_string(&calls).unwrap();
    assert!(
        !logged.contains("--ignore"),
        "the helper must pass no `--ignore` to any audited project, saw: {logged}"
    );
    assert!(
        logged.contains("--deny") && logged.contains("warnings"),
        "the helper keeps the strict `--deny warnings` verdict, saw: {logged}"
    );

    // The repository itself is green because its own file names the advisory.
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (repo_ok, repo_output) = run_native_audit(&repo, &cargo_home, &bin);
    assert!(
        repo_ok,
        "this repository's .cargo/audit.toml must apply to its own audits: {repo_output}"
    );
}
