//! The hermetic release derivation: `release-manager.sh`'s `derive`.
//!
//! Port of `scripts/release-manager.sh`'s `derive` (lines 441–529),
//! `decide_bump` (365–394), `latest_tag` (200–204), `range_for` (205–216),
//! `commit_count` (217–239) and `workspace_version` (190–199). The derivation
//! is a pure function of git history, the workspace manifest, and one input the
//! command cannot compute for itself: the tags that have a *published* release.
//! It never reads the network.

use std::path::Path;
use std::process::Output;

use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::release::classify::{Classification, RenameScan, classify, detect_renames};
use crate::release::version::{Bump, Version, is_release_tag, version_lt};

/// The complete derivation report: the script's `print_plain`/`print_json`
/// field for field, in the same order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derivation {
    /// `[workspace.package].version` from the working tree's `Cargo.toml`.
    pub current: Version,
    /// The newest release tag reachable from the revision, when there is one.
    pub basis: Option<String>,
    /// Commits in `basis..revision` (or the whole history without a basis).
    pub commits: u32,
    /// What those commits classify as.
    pub classification: Classification,
    /// The shipped-surface rename scan.
    pub rename: RenameScan,
    /// The derived bump, after every gate.
    pub bump: Bump,
    /// The version `bump` advances to, or `current` under a hold.
    pub next: Version,
}

/// Machine-readable form of [`Derivation`], serialized in the script's key
/// order so the two outputs are comparable byte for byte.
#[allow(clippy::struct_excessive_bools)] // one flag per report field, the script's key order
#[derive(Debug, Serialize)]
struct Report<'a> {
    current: String,
    basis: String,
    commits: u32,
    release_worthy: u32,
    breaking: bool,
    feature: bool,
    fix: bool,
    nonconventional: bool,
    rename_unconfirmed: bool,
    rename_path: &'a str,
    bump: &'a str,
    next: String,
}

impl Derivation {
    /// The `basis` as the report spells it: the tag, or `none`.
    fn basis_label(&self) -> &str {
        self.basis.as_deref().unwrap_or("none")
    }

    /// `print_plain` (script lines 530–535): `key=value` lines, in order.
    #[must_use]
    pub fn render_text(&self) -> String {
        let class = &self.classification;
        format!(
            "current={}\nbasis={}\ncommits={}\nrelease_worthy={}\nbreaking={}\nfeature={}\nfix={}\n\
             nonconventional={}\nrename_unconfirmed={}\nrename_path={}\nbump={}\nnext={}\n",
            self.current,
            self.basis_label(),
            self.commits,
            class.release_worthy,
            class.breaking,
            class.feature,
            class.fix,
            class.nonconventional,
            self.rename.unconfirmed,
            self.rename.path,
            self.bump.as_str(),
            self.next,
        )
    }

    /// `print_json` (script lines 536–546): one line, no spaces.
    ///
    /// # Errors
    ///
    /// Returns a serialization failure, which an in-memory report cannot
    /// produce in practice.
    pub fn render_json(&self) -> Result<String> {
        let report = Report {
            current: self.current.to_string(),
            basis: self.basis_label().to_owned(),
            commits: self.commits,
            release_worthy: self.classification.release_worthy,
            breaking: self.classification.breaking,
            feature: self.classification.feature,
            fix: self.classification.fix,
            nonconventional: self.classification.nonconventional,
            rename_unconfirmed: self.rename.unconfirmed,
            rename_path: &self.rename.path,
            bump: self.bump.as_str(),
            next: self.next.to_string(),
        };
        serde_json::to_string(&report).context("failed to serialize the derivation report")
    }
}

/// Runs the derivation for `revision` in `root`.
///
/// `published` is the `--published` fact: `None` means the caller did not say,
/// which leaves the publication gate inert; `Some("")` means *nothing has
/// published*, which blocks every bump. The two are different facts and stay
/// apart (script lines 96–105, 490–505).
///
/// # Errors
///
/// Fails closed, in the script's order: an unresolvable ref, a missing or
/// malformed workspace version, a range git cannot walk, a manifest behind the
/// newest tag, or a derived `next` that is not a version.
pub fn derive(root: &Path, revision: &str, published: Option<&str>) -> Result<Derivation> {
    ensure_commit(root, revision)?;
    let origin = format!(
        "[workspace.package].version in {}/Cargo.toml",
        root.display()
    );
    let current = Version::require(&workspace_version(root)?, &origin)?;
    let basis = latest_tag(root, revision);
    let range = match &basis {
        Some(basis) => format!("{basis}..{revision}"),
        None => revision.to_owned(),
    };
    let commits = commit_count(root, &range)?;
    let mut classification = classify(&commit_log(root, &range)?);
    let rename = detect_renames(&rename_log(root, &range)?);
    // A manifest behind the newest release tag derives a bump from the wrong
    // baseline, so refuse the inconsistency instead of reporting a plausible
    // number: the version has to be applied before the tag, never after.
    if let Some(basis) = &basis {
        let basis_version = basis.trim_start_matches('v');
        if basis_version != current.to_string() && version_lt(&current.to_string(), basis_version) {
            bail!(
                "workspace version {current} is behind the newest release tag {basis}; apply the \
                 bump first"
            );
        }
    }
    // An untagged workspace version is a release waiting for its tag. Deriving
    // a bump here would double-bump a version a merged release PR applied.
    let mut bump = if tag_exists(root, current)? {
        decide_bump(current, &classification)
    } else {
        Bump::Pending
    };
    let mut next = current.advance(bump);
    // The rename confirmation trailer (issue #606) turns an ambiguous rename
    // into a deliberate breaking change and re-derives the bump; `pending`
    // keeps its meaning, because the missing step there is a tag.
    if rename.unconfirmed && classification.rename_trailer {
        classification.breaking = true;
        classification.release_worthy += 1;
        if bump != Bump::Pending {
            bump = decide_bump(current, &classification);
            next = current.advance(bump);
        }
    }
    // An unconfirmed rename of a shipped surface is a contract break nobody has
    // signed off on: hold the release instead of letting it slip out as a
    // patch. A range that already derives as breaking ships it under that bump.
    if rename.unconfirmed && !classification.breaking {
        bump = Bump::HeldRename;
        next = current;
    }
    // A tag is not a finished release: `ship` creates it, and crates.io, npm
    // and the GitHub Release follow. A basis missing from `--published` means
    // the next step is to finish that release, so nothing is proposed. `none`
    // proposes nothing either way and `held-rename` is its own hold; both are
    // left alone, exactly as the script leaves them.
    if let Some(basis) = &basis
        && let Some(list) = published
        && !list_has(list, basis)
        && matches!(
            bump,
            Bump::Major | Bump::Minor | Bump::Patch | Bump::Pending
        )
    {
        bump = Bump::PendingRelease;
        next = current;
    }
    // `next` is arithmetic on a validated `current`, or `current` itself under a
    // gate, so this cannot fire today; it keeps it true if the rules change.
    Version::require(
        &next.to_string(),
        &format!(
            "the derived next version (current={current} bump={})",
            bump.as_str()
        ),
    )?;
    Ok(Derivation {
        current,
        basis,
        commits,
        classification,
        rename,
        bump,
        next,
    })
}

/// The bump a classified range implies for `current` (`decide_bump`).
fn decide_bump(current: Version, class: &Classification) -> Bump {
    let (major, minor) = current.phase();
    // `0.0.x` is the pre-API phase: keep it on patches so the step to 0.1.0
    // stays a decision rather than an automatic side effect (script 370–374).
    if major == 0 && minor == 0 {
        return Bump::Patch;
    }
    if class.breaking {
        return if major >= 1 { Bump::Major } else { Bump::Minor };
    }
    if class.feature {
        return Bump::Minor;
    }
    if class.fix || class.nonconventional {
        return Bump::Patch;
    }
    Bump::None
}

/// Whether the comma-separated `list` contains the exact tag `want`.
///
/// Port of `list_has` (script lines 431–440): spaces are dropped first so a
/// caller that wrote `a, b` is not silently told its tag is unpublished; the
/// comparison itself is exact, because a release tag is.
fn list_has(list: &str, want: &str) -> bool {
    list.replace(' ', "")
        .split(',')
        .any(|item| item == want && !item.is_empty())
}

/// The `[workspace.package].version` value from `<root>/Cargo.toml`.
///
/// The whole quoted value is read, not a numeric prefix: a stale `2.1.0-beta`
/// has to reach the validator and fail there. Read from the *working tree*, as
/// the script does (`dh_workspace_version`, `scripts/lib.sh` lines 68–81).
fn workspace_version(root: &Path) -> Result<String> {
    let manifest = root.join("Cargo.toml");
    let text = std::fs::read_to_string(&manifest)
        .with_context(|| format!("failed to read {}", manifest.display()))?;
    let parsed: toml::Value = toml::from_str(&text)
        .with_context(|| format!("{} is not valid TOML", manifest.display()))?;
    let version = parsed
        .get("workspace")
        .and_then(|workspace| workspace.get("package"))
        .and_then(|package| package.get("version"))
        .and_then(toml::Value::as_str)
        .unwrap_or_default();
    if version.is_empty() {
        bail!(
            "cannot read [workspace.package].version from {}",
            manifest.display()
        );
    }
    Ok(version.to_owned())
}

/// The highest release tag reachable from `revision`, by version order.
///
/// Port of `latest_tag` (script lines 200–204), git's own `-v:refname` sort
/// included, so `v0.10.0` outranks `v0.9.0`. A git failure is deliberately the
/// same fact as "no tags", matching the script's `2>/dev/null … || true`: the
/// basis is an input to the range, and the range read fails closed below.
fn latest_tag(root: &Path, revision: &str) -> Option<String> {
    let output = crate::changes::git_command(root)
        .args(["tag", "--merged", revision, "--list", "v[0-9]*"])
        .args(["--sort=-v:refname"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find(|line| is_release_tag(line))
        .map(str::to_owned)
}

/// Fails unless `revision` resolves to a commit (`derive`, script lines 443–446).
fn ensure_commit(root: &Path, revision: &str) -> Result<()> {
    let spec = format!("{revision}^{{commit}}");
    let output = crate::changes::git_command(root)
        .args(["rev-parse", "--verify", "--quiet", &spec])
        .output()
        .with_context(|| format!("failed to run git rev-parse in {}", root.display()))?;
    if !output.status.success() {
        bail!(
            "cannot resolve ref '{revision}' as a commit in {}",
            root.display()
        );
    }
    Ok(())
}

/// Whether `refs/tags/v<current>` exists, so the version is already tagged.
fn tag_exists(root: &Path, current: Version) -> Result<bool> {
    let tag = format!("refs/tags/v{current}");
    let output = crate::changes::git_command(root)
        .args(["rev-parse", "-q", "--verify", &tag])
        .output()
        .with_context(|| format!("failed to run git rev-parse in {}", root.display()))?;
    Ok(output.status.success())
}

/// The number of commits in `range`, or a hard failure.
///
/// Port of `commit_count` (script lines 217–239). The `|| printf '0'` this
/// replaced made a revision git cannot walk indistinguishable from an empty
/// history: the run then reported a plausible `bump=none` instead of the broken
/// range that caused it.
fn commit_count(root: &Path, range: &str) -> Result<u32> {
    let output = run_git(root, &["rev-list", "--count", range])?;
    if !output.status.success() {
        bail!(
            "cannot count commits in range '{range}' in {}",
            root.display()
        );
    }
    let count = String::from_utf8_lossy(&output.stdout);
    count
        .trim()
        .parse()
        .with_context(|| format!("git printed an implausible commit count: {count:?}"))
}

/// The commit subjects and bodies in `range` (`classify`, script lines 228–298).
fn commit_log(root: &Path, range: &str) -> Result<String> {
    let output = run_git(
        root,
        &["log", "--no-merges", "--format=%s%x1f%b%x1e", range],
    )?;
    if !output.status.success() {
        bail!(
            "cannot read commit subjects and bodies in range '{range}' in {}",
            root.display()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The rename status lines in `range` (`detect_renames`, script lines 340–364).
fn rename_log(root: &Path, range: &str) -> Result<String> {
    let output = run_git(
        root,
        &[
            "log",
            "--no-merges",
            "--format=%H",
            "--name-status",
            "-M",
            range,
        ],
    )?;
    if !output.status.success() {
        bail!(
            "cannot read rename status in range '{range}' in {}",
            root.display()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Spawns `git <args>` in `root`, keeping the exit status for the caller.
fn run_git(root: &Path, args: &[&str]) -> Result<Output> {
    crate::changes::git_command(root)
        .args(args)
        .output()
        .with_context(|| format!("failed to run git {} in {}", args.join(" "), root.display()))
}

#[cfg(test)]
#[path = "derive_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "derive_guards_tests.rs"]
mod guards;
