//! CLI coverage for installed sensor manifests.

#![allow(clippy::unwrap_used)]

use std::path::Path;

mod support;

use support::{git, harness, run};

const PLUGIN_CONFIG: &str = r#"
language = "generic"
[signal-sets]
verification = ["lint"]
[[sensors]]
name = "lint"
plugin = "example.lint"
"#;

const PYTHON_RUFF_CONFIG: &str = r#"
language = "generic"
[signal-sets]
verification = ["lint"]
[[sensors]]
name = "lint"
plugin = "python.ruff"
"#;

fn manifest(root: &Path, program: &str) {
    std::fs::write(
        root.join("sensor-plugin.toml"),
        format!("schema-version = 1\n[[plugins]]\nname = 'example.lint'\nargv = ['{program}']\n"),
    )
    .unwrap();
}

/// The checked-in raw Ruff manifest, read from the repository.
fn ruff_manifest_content() -> String {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("integrations/sensor-plugins/ruff/sensor-plugin.toml");
    std::fs::read_to_string(fixture).unwrap()
}

#[test]
fn plugin_runs_via_the_normal_sensor_gate() {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    std::fs::write(root.join("do-harness.toml"), PLUGIN_CONFIG).unwrap();
    manifest(root, "true");
    git(root, &["init", "-q"]);
    git(root, &["add", "--all"]);
    git(root, &["commit", "-qm", "test: installed sensor"]);

    let (code, stdout, stderr) = run(harness(root).arg("list"));
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(stdout.trim(), "lint");

    let (code, stdout, stderr) =
        run(harness(root).args(["verify", "--set", "verification", "--strict"]));
    assert_eq!(code, Some(0), "{stdout}\n{stderr}");

    manifest(root, "false");
    let (code, stdout, stderr) =
        run(harness(root).args(["status", "--set", "verification", "--format", "json"]));
    assert_eq!(code, Some(1), "{stdout}\n{stderr}");
    let status: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(status["state"], "stale");

    let (code, stdout, stderr) =
        run(harness(root).args(["verify", "--set", "verification", "--strict"]));
    assert_eq!(code, Some(1), "{stdout}\n{stderr}");
}

#[test]
fn an_uninstalled_or_conflicting_plugin_is_a_config_error() {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    let config = root.join("do-harness.toml");
    std::fs::write(&config, PLUGIN_CONFIG).unwrap();
    let (code, _, stderr) = run(harness(root).arg("list"));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("cannot find installed sensor manifest"),
        "{stderr}"
    );

    manifest(root, "true");
    std::fs::write(&config, format!("{PLUGIN_CONFIG}argv = ['true']\n")).unwrap();
    let (code, _, stderr) = run(harness(root).arg("list"));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(stderr.contains("mutually exclusive"), "{stderr}");
}

#[test]
fn an_unknown_manifest_field_is_rejected() {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    std::fs::write(root.join("do-harness.toml"), PLUGIN_CONFIG).unwrap();
    std::fs::write(
        root.join("sensor-plugin.toml"),
        "schema-version = 1\n[[plugins]]\nname = 'example.lint'\nargv = ['true']\nunknown = 1\n",
    )
    .unwrap();
    let (code, _, stderr) = run(harness(root).arg("list"));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("invalid sensor plugin manifest"),
        "{stderr}"
    );
}

#[test]
fn an_unsupported_schema_version_is_rejected() {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    std::fs::write(root.join("do-harness.toml"), PLUGIN_CONFIG).unwrap();
    std::fs::write(
        root.join("sensor-plugin.toml"),
        "schema-version = 2\n[[plugins]]\nname = 'example.lint'\nargv = ['true']\n",
    )
    .unwrap();
    let (code, _, stderr) = run(harness(root).arg("list"));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("unsupported sensor plugin schema version 2"),
        "{stderr}"
    );
}

#[test]
fn duplicate_sensor_names_are_rejected() {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    std::fs::write(root.join("do-harness.toml"), PLUGIN_CONFIG).unwrap();
    std::fs::write(
        root.join("sensor-plugin.toml"),
        "schema-version = 1\n[[plugins]]\nname = 'example.lint'\nargv = ['true']\n[[plugins]]\nname = 'example.lint'\nargv = ['false']\n",
    )
    .unwrap();
    let (code, _, stderr) = run(harness(root).arg("list"));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("duplicate sensor plugin 'example.lint'"),
        "{stderr}"
    );
}

#[test]
fn the_root_manifest_resolves_a_python_ruff_plugin() {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    std::fs::write(root.join("do-harness.toml"), PYTHON_RUFF_CONFIG).unwrap();
    std::fs::write(root.join("sensor-plugin.toml"), ruff_manifest_content()).unwrap();
    let (code, stdout, stderr) = run(harness(root).arg("list"));
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(stdout.trim(), "lint");
}

/// The CLI's own parser must resolve the checked-in manifest to the documented
/// argv.
///
/// The protocol crate asserts the same expectation against the same fixture in
/// `crates/sensor/tests/`; the two are separate on purpose. A dev-dependency on
/// an unpublished crate is either a cargo-deny wildcard (path only) or a
/// publish-time failure (path + version), so the CLI cannot import the parser
/// until the approved bootstrap publishes it.
#[test]
fn the_cli_resolves_the_checked_in_ruff_manifest_to_the_documented_argv() {
    // The CLI must feed exactly that argv to the spawned program, so a `ruff`
    // shim records what it receives. The shim is POSIX-only; the expectation
    // above is platform-independent.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let repo = tempfile::tempdir().unwrap();
        let root = repo.path();
        let content = ruff_manifest_content();
        let entries = ["ruff".to_owned(), "check".to_owned(), ".".to_owned()];

        std::fs::write(root.join("sensor-plugin.toml"), &content).unwrap();
        std::fs::write(root.join("do-harness.toml"), PYTHON_RUFF_CONFIG).unwrap();
        git(root, &["init", "-q"]);
        git(root, &["add", "--all"]);
        git(root, &["commit", "-qm", "test: installed ruff sensor"]);

        // Keep the shim and its argv log outside the repo tree: writing a
        // file under `root` during the run would invalidate the evidence the
        // verify command itself just produced.
        let scratch = tempfile::tempdir().unwrap();
        let shim = scratch.path().join("shim");
        std::fs::create_dir(&shim).unwrap();
        let log = scratch.path().join("ruff-argv.log");
        std::fs::write(
            shim.join("ruff"),
            format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n", log.display()),
        )
        .unwrap();
        std::fs::set_permissions(shim.join("ruff"), std::fs::Permissions::from_mode(0o755))
            .unwrap();

        let path = format!("{}:{}", shim.display(), std::env::var("PATH").unwrap());
        let (code, stdout, stderr) = run(harness(root)
            .args(["verify", "--set", "verification"])
            .env("PATH", path));
        assert_eq!(code, Some(0), "{stdout}\n{stderr}");
        let recorded: Vec<String> = std::fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(recorded, entries[1..]);
    }
}

/// A manifest that names a tool nobody installed must fail the run, never report
/// a green sensor that measured nothing (#575).
#[test]
fn a_missing_plugin_executable_never_yields_a_pass() {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    std::fs::write(root.join("do-harness.toml"), PLUGIN_CONFIG).unwrap();
    manifest(root, "do-harness-tool-that-is-not-installed-9f2c");
    git(root, &["init", "-q"]);
    git(root, &["add", "--all"]);
    git(root, &["commit", "-qm", "test: uninstalled sensor"]);

    let (code, stdout, stderr) =
        run(harness(root).args(["verify", "--set", "verification", "--strict"]));
    assert_ne!(
        code,
        Some(0),
        "an unrunnable sensor must not pass: {stdout}\n{stderr}"
    );
    assert!(
        stderr.contains("do-harness-tool-that-is-not-installed-9f2c"),
        "the failure names the missing program: {stdout}\n{stderr}"
    );
}

/// The sensor's identity is its resolved `argv`, so editing the manifest
/// invalidates saved evidence while replacing the program at the same path does
/// not. The second half is the documented limitation, pinned here so a future
/// change to it is a deliberate decision rather than a surprise (#575).
#[cfg(unix)]
#[test]
fn replacing_the_program_at_the_same_path_invalidates_evidence() {
    use std::os::unix::fs::PermissionsExt;

    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    let tools = tempfile::tempdir().unwrap();
    let tool = tools.path().join("lint-tool");
    std::fs::write(&tool, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(root.join("do-harness.toml"), PLUGIN_CONFIG).unwrap();
    std::fs::write(
        root.join("sensor-plugin.toml"),
        format!(
            "schema-version = 1\n[[plugins]]\nname = 'example.lint'\nargv = ['{}']\n",
            tool.display()
        ),
    )
    .unwrap();
    git(root, &["init", "-q"]);
    git(root, &["add", "--all"]);
    git(root, &["commit", "-qm", "test: installed sensor"]);

    let (code, stdout, stderr) =
        run(harness(root).args(["verify", "--set", "verification", "--strict"]));
    assert_eq!(code, Some(0), "{stdout}\n{stderr}");

    let status = |_label: &str| {
        let (code, stdout, stderr) =
            run(harness(root).args(["status", "--set", "verification", "--format", "json"]));
        let value: serde_json::Value =
            serde_json::from_str(&stdout).unwrap_or(serde_json::Value::Null);
        (
            code,
            value["state"].as_str().unwrap_or_default().to_owned(),
            stderr,
        )
    };
    let (code, state, stderr) = status("after the run");
    assert_eq!((code, state.as_str()), (Some(0), "green"), "{stderr}");

    std::fs::write(&tool, "#!/bin/sh\nexit 1\n").unwrap();
    let (code, state, _) = status("after replacing the program in place");
    assert_eq!(
        state, "stale",
        "the program's bytes are part of the input manifest, so a same-path replacement is caught"
    );
    assert_eq!(code, Some(1), "stale evidence is not a pass");

    let (code, stdout, stderr) =
        run(harness(root).args(["verify", "--set", "verification", "--strict"]));
    assert_eq!(
        code,
        Some(1),
        "the replaced program now fails: {stdout}\n{stderr}"
    );
}

/// A program resolved through `PATH` is fingerprinted too: the sensor records
/// the resolved executable's bytes, so an upgrade in place cannot silently reuse
/// evidence (#575).
#[cfg(unix)]
#[test]
fn replacing_a_path_resolved_program_invalidates_evidence() {
    use std::os::unix::fs::PermissionsExt;

    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    let tools = tempfile::tempdir().unwrap();
    let tool = tools.path().join("lint-tool-on-path");
    std::fs::write(&tool, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(root.join("do-harness.toml"), PLUGIN_CONFIG).unwrap();
    manifest(root, "lint-tool-on-path");
    git(root, &["init", "-q"]);
    git(root, &["add", "--all"]);
    git(root, &["commit", "-qm", "test: installed sensor"]);

    let mut search = std::ffi::OsString::from(tools.path());
    search.push(":");
    search.push(std::env::var_os("PATH").unwrap_or_default());

    let mut verify = harness(root);
    verify.env("PATH", &search);
    let (code, stdout, stderr) = run(verify.args(["verify", "--set", "verification", "--strict"]));
    assert_eq!(
        code,
        Some(0),
        "the PATH-resolved program runs: {stdout}\n{stderr}"
    );

    std::fs::write(&tool, "#!/bin/sh\nexit 1\n").unwrap();
    let mut status = harness(root);
    status.env("PATH", &search);
    let (code, stdout, stderr) =
        run(status.args(["status", "--set", "verification", "--format", "json"]));
    let value: serde_json::Value = serde_json::from_str(&stdout).unwrap_or(serde_json::Value::Null);
    assert_eq!(value["state"], "stale", "{stdout}\n{stderr}");
    assert_eq!(code, Some(1), "stale evidence is not a pass");
}
