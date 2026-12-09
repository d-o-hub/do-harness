//! Unit tests for the `sensor_inputs` module.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

fn spec(inputs: &[&str]) -> SensorSpec {
    SensorSpec {
        kind: None,
        fix: None,
        name: "probe".to_owned(),
        argv: vec!["true".to_owned()],
        retry: None,
        timeout_justification: None,
        max_output_bytes: None,
        environment_allowlist: None,
        redact_env: Vec::new(),
        timeout: None,
        severity: None,
        allow_failure: false,
        transient_exit_codes: Vec::new(),
        when_changed: Vec::new(),
        artifacts: Vec::new(),
        environment_inputs: Vec::new(),
        coverage_inputs: Vec::new(),
        inputs: inputs.iter().map(|i| (*i).to_owned()).collect(),
    }
}

fn git(root: &Path, args: &[&str]) {
    let status = crate::changes::git_command(root)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .status()
        .expect("spawn git");
    assert!(status.success(), "git {args:?} failed");
}

/// Content edits, additions, and deletions of declared inputs change the
/// identity; unrelated edits and edits to gitignored outputs do not.
#[test]
fn identity_tracks_declared_inputs_only() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("input.txt"), "v1\n").unwrap();
    std::fs::write(root.join("other.txt"), "v1\n").unwrap();
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "base"]);

    let probe = spec(&["input.txt"]);
    let first = digest(root, &probe, None).expect("git repo with a match");
    assert_eq!(digest(root, &probe, None).as_deref(), Some(first.as_str()));

    // Uncommitted, nonmatching edit: same identity.
    std::fs::write(root.join("other.txt"), "v2\n").unwrap();
    assert_eq!(digest(root, &probe, None).as_deref(), Some(first.as_str()));

    // Ignored untracked file matching the glob: same identity.
    std::fs::write(root.join(".gitignore"), "input-*.tmp\n").unwrap();
    std::fs::write(root.join("input-ignored.tmp"), "x\n").unwrap();
    let ignored_spec = spec(&["input*.txt", "input-*.tmp"]);
    let with_ignored = digest(root, &ignored_spec, None).unwrap();
    std::fs::write(root.join("input-ignored.tmp"), "y\n").unwrap();
    assert_eq!(
        digest(root, &ignored_spec, None).as_deref(),
        Some(with_ignored.as_str())
    );

    // Matching content edit changes the identity.
    std::fs::write(root.join("input.txt"), "v2\n").unwrap();
    assert_ne!(digest(root, &probe, None).as_deref(), Some(first.as_str()));

    // Deleting a tracked input makes the identity unavailable (`None`):
    // the declared input set is no longer complete, so the sensor runs.
    std::fs::remove_file(root.join("input.txt")).unwrap();
    assert!(digest(root, &probe, None).is_none());
}

/// A new file matching the glob changes the identity (addition).
#[test]
fn added_matching_file_changes_identity() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("a.txt"), "a\n").unwrap();
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "base"]);
    let spec = spec(&["*.txt"]);
    let before = digest(root, &spec, None).unwrap();
    std::fs::write(root.join("b.txt"), "b\n").unwrap();
    assert_ne!(digest(root, &spec, None).as_deref(), Some(before.as_str()));
}

/// A new commit alone changes the identity: history-dependent outcomes
/// must not be reused across commits.
#[test]
fn new_commit_changes_identity() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("input.txt"), "v1\n").unwrap();
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "base"]);
    let spec = spec(&["input.txt"]);
    let before = digest(root, &spec, None).unwrap();
    git(root, &["commit", "--allow-empty", "-qm", "empty"]);
    assert_ne!(digest(root, &spec, None).as_deref(), Some(before.as_str()));
}

/// Uncertainty is never a reuse: no declaration, no git repository, and no
/// match all yield `None`.
#[test]
fn uncertainty_yields_none() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("input.txt"), "v1\n").unwrap();

    assert!(digest(root, &spec(&[]), None).is_none(), "no declaration");
    assert!(
        digest(root, &spec(&["input.txt"]), None).is_none(),
        "not a git repository"
    );

    git(root, &["init", "-q"]);
    assert!(
        digest(root, &spec(&["missing.txt"]), None).is_none(),
        "unmatched input set"
    );
}

/// A declared pattern that matches a tracked symlink keeps a digest, and that
/// digest follows the target's content: a null here made `status` report
/// `stale (inputs_changed_or_unknown)` on every run, clean tree included.
#[cfg(unix)]
#[test]
fn symlink_matches_keep_an_identity() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("a.json"), "{\"a\":1}\n").unwrap();
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "base"]);

    let probe = spec(&["*.json"]);
    let before = digest(root, &probe, None).expect("regular match");

    std::os::unix::fs::symlink("a.json", root.join("b.json")).unwrap();
    git(root, &["add", "b.json"]);
    let linked = digest(root, &probe, None).expect("tracked symlink keeps the identity");
    assert_ne!(linked, before, "the link joins the input set");

    // The sensor reads through the link, so editing the target must move it.
    std::fs::write(root.join("a.json"), "{\"a\":2}\n").unwrap();
    let edited = digest(root, &probe, None).expect("still available");
    assert_ne!(edited, linked, "target content is part of the identity");

    // A target outside the repository is named by the link text git records.
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("x.json"), "x\n").unwrap();
    std::os::unix::fs::symlink(outside.path().join("x.json"), root.join("c.json")).unwrap();
    let external = digest(root, &probe, None).expect("external symlink keeps the identity");
    assert_ne!(external, edited);

    // A dangling link is described too, never nulled.
    std::os::unix::fs::symlink("missing.json", root.join("d.json")).unwrap();
    let broken = digest(root, &probe, None).expect("dangling symlink keeps the identity");
    assert_ne!(broken, external);

    // Changing the link text changes the identity even with the same target.
    std::fs::remove_file(root.join("d.json")).unwrap();
    std::os::unix::fs::symlink("absent.json", root.join("d.json")).unwrap();
    assert_ne!(digest(root, &probe, None), Some(broken));
}

/// The undeclared-inputs identity covers every repository path, so a single
/// symlink pointing outside the repository used to null it for every sensor
/// without an `inputs` declaration.
#[cfg(unix)]
#[test]
fn workspace_identity_survives_external_symlinks() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("a.txt"), "a\n").unwrap();
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "base"]);
    let probe = spec(&[]);

    let before = workspace_source_digest(root, &probe, None).expect("plain repository");
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("x.txt"), "x\n").unwrap();
    std::os::unix::fs::symlink(outside.path().join("x.txt"), root.join("link.txt")).unwrap();
    let with_link =
        workspace_source_digest(root, &probe, None).expect("a symlink never nulls the identity");
    assert_ne!(with_link, before);
}
