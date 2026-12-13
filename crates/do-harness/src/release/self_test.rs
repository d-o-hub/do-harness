//! Hermetic can-fail proofs for the release policy (#679).
//!
//! The port of the retired `scripts/release-manager.sh --self-test`, and the
//! reason it is shipped rather than kept in this repository's test suite: an
//! adopter runs `do-harness release self-test` in *their* repository to prove
//! the policy this binary ships still answers their history. Nothing here touches
//! the network, the caller's checkout, or a real manifest — every repository is a
//! scratch one under the system temporary directory.
//!
//! Each proof asserts both directions: the answer the policy must give, and the
//! refusal it must give when the facts do not support one. A control that only
//! asserts acceptance cannot fail when the rule disappears.

use std::path::Path;
use std::process::Stdio;

use anyhow::{Context, Result, bail, ensure};
use tempfile::TempDir;

use crate::changes::git_command;

use super::derive::derive;
use super::eligible::eligible;
use super::prepare;
use super::version::require_version;

/// Runs every proof, printing one line per rule it pins.
///
/// # Errors
///
/// Returns an error naming the proof that failed. A proof that cannot run — git
/// missing, a scratch repository that will not initialize — is also an error:
/// this control never reports green for work it did not do.
pub fn run() -> Result<usize> {
    let mut passed = 0;
    for (label, result) in proofs()? {
        result.with_context(|| format!("self-test: {label}"))?;
        println!("ok   {label}");
        passed += 1;
    }
    println!("release self-test OK: {passed} proofs");
    Ok(passed)
}

/// One proof per documented rule, in the order `docs/releasing.md` states them.
type Proof = (&'static str, Result<()>);

fn proofs() -> Result<Vec<Proof>> {
    let mut proofs = Vec::new();

    let repo = Repository::new("0.3.0")?;
    repo.commit("docs: explain the release gate")?;
    repo.commit("test(cli): cover the new flag")?;
    repo.commit("refactor(core): simplify the payload decoder")?;
    proofs.push((
        "docs, tests and refactors alone cut no release",
        repo.expect(None, "none", "0.3.0"),
    ));

    repo.commit("fix(db): close the write lock")?;
    proofs.push(("a fix cuts a patch", repo.expect(None, "patch", "0.3.1")));
    proofs.push((
        "a merge commit releases nothing on its own",
        repo.merge_releases_nothing(),
    ));
    proofs.push((
        "a basis whose release has not published proposes no version",
        repo.expect(Some("v0.2.1"), "pending-release", "0.3.0"),
    ));
    proofs.push((
        "an empty published list is a fact: nothing has published",
        repo.expect(Some(""), "pending-release", "0.3.0"),
    ));
    proofs.push((
        "absent --published means \"not told\", so the gate stays inert",
        repo.expect(None, "patch", "0.3.1"),
    ));

    repo.release("0.3.1")?;
    repo.commit("feat(api): add the export command")?;
    proofs.push((
        "a feature cuts the minor",
        repo.expect(None, "minor", "0.4.0"),
    ));

    let renamed = Repository::new("1.0.0")?;
    renamed.write("crates/types/src/lib.rs", "pub fn model() {}\n")?;
    renamed.commit("chore(types): seed the model module")?;
    renamed.git(&["mv", "crates/types/src/lib.rs", "crates/types/src/model.rs"])?;
    renamed.commit("refactor(types): rename the model module")?;
    proofs.push((
        "an unconfirmed shipped-surface rename holds the release",
        renamed.expect(None, "held-rename", "1.0.0"),
    ));
    renamed.commit(
        "chore(types): confirm the rename\n\nRename-Confirmed: reviewed in the release pull request",
    )?;
    proofs.push((
        "a Rename-Confirmed trailer turns the hold into a breaking bump",
        renamed.expect(None, "major", "2.0.0"),
    ));

    proofs.push((
        "a version that is not plain MAJOR.MINOR.PATCH is refused",
        version_guard_refuses(),
    ));
    proofs.push((
        "the batch threshold gates every bump class",
        threshold_gates(),
    ));
    proofs.push(("force bypasses the threshold", force_bypasses_threshold()));
    proofs.push((
        "the gate refuses a count or a bump it cannot answer",
        gate_refuses_unanswerable(),
    ));
    proofs.push((
        "the derivation fails closed on a bad ref",
        repo.bad_ref_fails(),
    ));
    proofs.push((
        "the derivation refuses a manifest behind the newest tag",
        behind_tag_fails(),
    ));
    proofs.push((
        "a prepared tree keeps every unowned file",
        scratch_prepare(),
    ));
    Ok(proofs)
}

/// A scratch repository with one committed workspace manifest.
struct Repository {
    dir: TempDir,
}

impl Repository {
    fn new(version: &str) -> Result<Self> {
        let dir = tempfile::tempdir().context("cannot create a scratch repository")?;
        let repository = Self { dir };
        repository.git(&["init", "-q", "-b", "main"])?;
        repository.write("Cargo.toml", &manifest(version))?;
        repository.commit("chore: seed")?;
        repository.tag(&format!("v{version}"))?;
        Ok(repository)
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, path: &str, body: &str) -> Result<()> {
        let target = self.root().join(path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("cannot create {}", parent.display()))?;
        }
        std::fs::write(&target, body).with_context(|| format!("cannot write {}", target.display()))
    }

    fn git(&self, args: &[&str]) -> Result<String> {
        let output = git_command(self.root())
            .args(args)
            .env("GIT_CONFIG_GLOBAL", null_config())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "self-test")
            .env("GIT_AUTHOR_EMAIL", "self-test@example.invalid")
            .env("GIT_COMMITTER_NAME", "self-test")
            .env("GIT_COMMITTER_EMAIL", "self-test@example.invalid")
            .stdin(Stdio::null())
            .output()
            .with_context(|| format!("cannot run git {}", args.join(" ")))?;
        ensure!(
            output.status.success(),
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn commit(&self, message: &str) -> Result<()> {
        self.git(&["add", "-A"])?;
        self.git(&["commit", "-q", "--allow-empty", "-m", message])?;
        Ok(())
    }

    fn tag(&self, tag: &str) -> Result<()> {
        self.git(&["tag", tag])?;
        Ok(())
    }

    /// Applies `version` the way a release pull request would, then tags it.
    fn release(&self, version: &str) -> Result<()> {
        self.write("Cargo.toml", &manifest(version))?;
        self.commit(&format!("chore(release): v{version}"))?;
        self.tag(&format!("v{version}"))
    }

    /// Asserts the derived bump and version.
    fn expect(&self, published: Option<&str>, bump: &str, next: &str) -> Result<()> {
        let derivation = derive(self.root(), "HEAD", published)?;
        ensure!(
            derivation.bump == bump,
            "expected bump={bump}, derived bump={} (next={})",
            derivation.bump,
            derivation.next
        );
        ensure!(
            derivation.next == next,
            "expected next={next}, derived next={} (bump={})",
            derivation.next,
            derivation.bump
        );
        Ok(())
    }

    /// A merge commit carries no subject of its own, so it releases nothing.
    fn merge_releases_nothing(&self) -> Result<()> {
        let before = derive(self.root(), "HEAD", None)?;
        self.git(&["checkout", "-q", "-b", "side"])?;
        self.write("notes/side.md", "side\n")?;
        self.commit("fix(side): land on a branch")?;
        self.git(&["checkout", "-q", "main"])?;
        self.git(&[
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "merge branch 'side'",
            "side",
        ])?;
        let after = derive(self.root(), "HEAD", None)?;
        ensure!(
            after.commits == before.commits + 2,
            "the range must carry the branch commit and the merge: {} -> {}",
            before.commits,
            after.commits
        );
        ensure!(
            after.release_worthy == before.release_worthy + 1,
            "only the branch commit is release-worthy, so the merge subject is \
             not classified: {} -> {}",
            before.release_worthy,
            after.release_worthy
        );
        ensure!(
            !after.nonconventional,
            "the merge subject 'merge branch \'side\'' was classified as a commit"
        );
        Ok(())
    }

    /// An unresolvable ref is a failure, never a `bump=none` answer.
    fn bad_ref_fails(&self) -> Result<()> {
        match derive(self.root(), "no-such-ref", None) {
            Ok(derivation) => bail!(
                "an unresolvable ref derived bump={} instead of failing",
                derivation.bump
            ),
            Err(error) => ensure!(
                format!("{error:#}").contains("cannot resolve ref"),
                "the refusal must name the ref: {error:#}"
            ),
        }
        Ok(())
    }
}

/// A manifest that carries this workspace's shape at `version`.
fn manifest(version: &str) -> String {
    format!(
        "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"{version}\"\nedition = \"2024\"\n"
    )
}

/// `/dev/null`, or the Windows equivalent.
fn null_config() -> &'static str {
    #[cfg(windows)]
    {
        "NUL"
    }
    #[cfg(not(windows))]
    {
        "/dev/null"
    }
}

/// The version guard refuses everything that is not plain `MAJOR.MINOR.PATCH`.
fn version_guard_refuses() -> Result<()> {
    for refused in [
        "1.0.0-rc.1",
        "1.0.0+meta",
        "01.2.3",
        "1.2",
        "",
        "abc",
        "1.2.3.4",
    ] {
        if require_version(refused, "the self-test").is_ok() {
            bail!("'{refused}' passed the version guard");
        }
    }
    for accepted in ["0.0.0", "1.2.3", "10.20.30"] {
        require_version(accepted, "the self-test")?;
    }
    Ok(())
}

/// The batch threshold answers per bump class, and the count is the only input.
fn threshold_gates() -> Result<()> {
    for bump in ["major", "minor", "patch"] {
        ensure!(
            !eligible("2", bump, false)?,
            "two release-worthy commits must not satisfy the threshold for {bump}"
        );
        ensure!(
            eligible("3", bump, false)?,
            "three release-worthy commits must satisfy the threshold for {bump}"
        );
    }
    ensure!(
        !eligible("0", "patch", false)?,
        "an empty batch must not be eligible"
    );
    Ok(())
}

/// `--force` is the documented override, and it does not skip validation.
fn force_bypasses_threshold() -> Result<()> {
    ensure!(
        eligible("1", "patch", true)?,
        "--force must release a one-commit batch"
    );
    match eligible("1", "none", true) {
        Ok(_) => bail!("--force bypassed the bump validation"),
        Err(error) => ensure!(
            format!("{error:#}").contains("must be major, minor, or patch"),
            "the refusal must name the bump: {error:#}"
        ),
    }
    Ok(())
}

/// A count or a bump the gate cannot answer is a failure, not a `false`.
fn gate_refuses_unanswerable() -> Result<()> {
    for count in ["", "abc", "3a", "-1"] {
        match eligible(count, "patch", false) {
            Ok(verdict) => bail!("count '{count}' answered {verdict} instead of refusing"),
            Err(error) => ensure!(
                format!("{error:#}").contains("count"),
                "the refusal must name the count: {error:#}"
            ),
        }
    }
    for bump in ["none", "pending", "", "patchy"] {
        match eligible("9", bump, false) {
            Ok(verdict) => bail!("bump '{bump}' answered {verdict} instead of refusing"),
            Err(error) => ensure!(
                format!("{error:#}").contains("must be major, minor, or patch"),
                "the refusal must name the bump: {error:#}"
            ),
        }
    }
    Ok(())
}

/// A manifest behind the newest tag is a contradiction, not a proposal.
fn behind_tag_fails() -> Result<()> {
    let repo = Repository::new("1.0.0")?;
    repo.write("Cargo.toml", &manifest("0.9.0"))?;
    repo.commit("chore: roll the manifest back")?;
    match derive(repo.root(), "HEAD", None) {
        Ok(derivation) => bail!(
            "a manifest behind the newest tag derived bump={} instead of failing",
            derivation.bump
        ),
        Err(error) => ensure!(
            format!("{error:#}").contains("behind the newest release tag"),
            "the refusal must name the tag: {error:#}"
        ),
    }
    Ok(())
}

/// `release prepare` rewrites its targets and nothing else.
fn scratch_prepare() -> Result<()> {
    let repo = Repository::new("1.2.3")?;
    repo.write(
        "do-harness.toml",
        "schema-version = 1\n\n[[release.targets]]\npath = \"Cargo.toml\"\nkind = \"cargo-workspace-version\"\n",
    )?;
    repo.write("docs/notes.md", "unowned\n")?;
    repo.commit("chore: configure the release sweep")?;
    let config = crate::config::load_sync(repo.root())?.release;
    let outcome = prepare::prepare(
        repo.root(),
        "1.2.4",
        &config,
        prepare::PrepareOptions {
            dry_run: false,
            no_lock: true,
            no_man: true,
        },
    )?;
    ensure!(
        outcome.changed.len() == 1,
        "the sweep touched {:?}",
        outcome.changed
    );
    let manifest = std::fs::read_to_string(repo.root().join("Cargo.toml"))?;
    ensure!(
        manifest.contains("version = \"1.2.4\""),
        "the workspace manifest was not rewritten: {manifest}"
    );
    ensure!(
        std::fs::read_to_string(repo.root().join("docs/notes.md"))? == "unowned\n",
        "an unowned file was rewritten"
    );
    Ok(())
}
