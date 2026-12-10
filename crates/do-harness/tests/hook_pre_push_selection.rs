//! Pre-push range selection is opt-in, and the installed hook proves it twice:
//! the default body runs the full suite, and the opted-in body derives the
//! pushed base from git's stdin and passes it as `--since`.
//!
//! The hook is executed against a stub `DO_HARNESS_BIN` that records its
//! arguments, so the assertion is about what the gate really runs — not about
//! the text of a generated file.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::path::Path;

use support::git;

/// The built binary under test.
fn harness() -> std::process::Command {
    std::process::Command::new(env!("CARGO_BIN_EXE_do-harness"))
}

/// Installs the hooks in `root`, returning the pre-push script.
fn install(root: &Path) -> String {
    let output = harness()
        .current_dir(root)
        .arg("--root")
        .arg(root)
        .arg("hook")
        .arg("install")
        .arg("--force")
        .output()
        .expect("spawn hook install");
    assert!(
        output.status.success(),
        "hook install failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    std::fs::read_to_string(root.join(".git/hooks/pre-push")).expect("read pre-push")
}

/// Creates a committed repository with a minimal generic policy.
fn fixture() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().to_path_buf();
    std::fs::write(
        root.join("do-harness.toml"),
        "language = \"generic\"\n\n[signal-sets]\nverification = [\"probe\"]\n\n[[sensors]]\nname = \"probe\"\nargv = [\"true\"]\n",
    )
    .expect("write config");
    std::fs::write(root.join(".gitignore"), ".do-harness/\n").expect("write gitignore");
    std::fs::write(root.join("README.md"), "x\n").expect("write readme");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-qm", "test: base"]);
    (dir, root)
}

/// Writes an executable stub that records its argv, returning its path.
fn stub_bin(root: &Path) -> std::path::PathBuf {
    let path = root.join("stub-bin.sh");
    std::fs::write(&path, "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$STUB_ARGS\"\n")
        .expect("write stub");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&path).expect("stat stub").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod stub");
    }
    path
}

/// Runs the pre-push hook with `stdin` and returns the argv the stub received.
fn run_hook(root: &Path, stub: &Path, args_file: &Path, stdin: &str) -> Vec<String> {
    use std::io::Write as _;
    let mut child = std::process::Command::new("sh")
        .current_dir(root)
        .arg(root.join(".git/hooks/pre-push"))
        .env("DO_HARNESS_BIN", stub)
        .env("STUB_ARGS", args_file)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("spawn hook");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(stdin.as_bytes())
        .expect("write stdin");
    let status = child.wait().expect("wait hook");
    assert!(status.success(), "hook must exit 0 with a stub binary");
    std::fs::read_to_string(args_file)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Without the opt-in, the hook runs the full suite even when git supplies a
/// published base — the default gate never narrows itself.
#[test]
fn default_pre_push_runs_the_full_suite() {
    let (_dir, root) = fixture();
    let body = install(&root);
    assert!(
        !body.contains("--since"),
        "default body must not select: {body}"
    );

    let stub = stub_bin(&root);
    let args_file = root.join("args.txt");
    let args = run_hook(
        &root,
        &stub,
        &args_file,
        "refs/heads/main abc123 refs/heads/main 0000000000000000000000000000000000000000\n",
    );
    assert!(args.iter().any(|a| a == "verify"), "argv: {args:?}");
    assert!(!args.iter().any(|a| a == "--since"), "argv: {args:?}");
}

/// With `do-harness.pre-push-selection=range`, a push from a published base
/// becomes `verify --since <remote sha>`.
#[test]
fn opted_in_pre_push_passes_the_pushed_base() {
    let (_dir, root) = fixture();
    git(&root, &["config", "do-harness.pre-push-selection", "range"]);
    let body = install(&root);
    assert!(
        body.contains(r#"verify --since "$BASE""#),
        "opted-in body must pass the base: {body}"
    );

    let stub = stub_bin(&root);
    let args_file = root.join("args.txt");
    let base = "1111111111111111111111111111111111111111";
    let args = run_hook(
        &root,
        &stub,
        &args_file,
        &format!("refs/heads/f abc123 refs/heads/f {base}\n"),
    );
    let since = args.iter().position(|a| a == "--since");
    assert_eq!(
        since.map(|i| args[i + 1].as_str()),
        Some(base),
        "the remote sha is the range base: {args:?}"
    );
}

/// A new ref (all-zero remote sha) has no published base, and two different
/// bases cannot be one range: both run the full suite.
#[test]
fn unresolvable_ranges_fall_back_to_the_full_suite() {
    let (_dir, root) = fixture();
    git(&root, &["config", "do-harness.pre-push-selection", "range"]);
    install(&root);
    let stub = stub_bin(&root);

    for stdin in [
        "refs/heads/new abc123 refs/heads/new 0000000000000000000000000000000000000000\n",
        "refs/heads/a aaa refs/heads/a 1111111111111111111111111111111111111111\nrefs/heads/b bbb refs/heads/b 2222222222222222222222222222222222222222\n",
        "",
    ] {
        let args_file = root.join("args.txt");
        std::fs::remove_file(&args_file).ok();
        let args = run_hook(&root, &stub, &args_file, stdin);
        assert!(
            !args.iter().any(|a| a == "--since"),
            "stdin {stdin:?} must fall back to the full suite: {args:?}"
        );
    }
}
