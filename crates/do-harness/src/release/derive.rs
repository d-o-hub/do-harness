//! Native release derivation: `release status` and `release next` (#679).
//!
//! The release derivation (#679), ported from the retired shell reference: the workspace
//! version, the basis tag, commit classification, the bump policy table, the
//! rename hold, and the pending-release gate. It is hermetic — every fact comes
//! from `git` and the workspace manifest, and the published-tag list is an
//! input the caller reads, never a network call.
//!
//! The script remains the reference while `prepare` is unported;
//! `tests/release_derive.rs` pins both implementations to identical output on the
//! same fixtures.

mod scan;

use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Result, bail, ensure};
use serde::Serialize;

use crate::changes::git_command;
use crate::report::Format;

use super::prepare::declared_version_at;
use super::version::{self, Bump, TAG_PREFIX};
use scan::Flags;

/// One derivation, rendered in the shape the shell reference established.
///
/// The booleans are the wire contract, not a state machine: the report is
/// published as one `key=value` line or one JSON field per fact, and reviewers
/// read the flags separately (a breaking change under a minor bump is the case
/// the pair exists for).
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Derivation {
    /// The current version: the `[release]` table's declaring target when the
    /// adopter configured one, otherwise `[workspace.package].version`.
    pub current: String,
    /// Newest release tag reachable from the ref, or `none`.
    pub basis: String,
    /// Commits in the derivation range, merges excluded.
    pub commits: u64,
    /// Commits that count toward the batch threshold.
    pub release_worthy: u64,
    /// A `!` subject or a `BREAKING CHANGE:` footer landed.
    pub breaking: bool,
    /// A `feat:` subject landed.
    pub feature: bool,
    /// A `fix:` or `perf:` subject landed.
    pub fix: bool,
    /// A subject with no conventional prefix landed.
    pub nonconventional: bool,
    /// A shipped-surface rename has no `Rename-Confirmed:` trailer.
    pub rename_unconfirmed: bool,
    /// The first unconfirmed rename, `old -> new`, when any.
    pub rename_path: String,
    /// The derived bump class.
    pub bump: String,
    /// The version the next release would cut, or `current` when held.
    pub next: String,
}

impl Derivation {
    /// Renders the report: `key=value` lines, or one JSON object.
    #[must_use]
    pub fn render(&self, format: Format) -> String {
        match format {
            Format::Text => {
                let mut out = String::new();
                let _ = writeln!(
                    out,
                    "current={}\nbasis={}\ncommits={}\nrelease_worthy={}\nbreaking={}\n\
                     feature={}\nfix={}\nnonconventional={}\nrename_unconfirmed={}\n\
                     rename_path={}\nbump={}\nnext={}",
                    self.current,
                    self.basis,
                    self.commits,
                    self.release_worthy,
                    self.breaking,
                    self.feature,
                    self.fix,
                    self.nonconventional,
                    self.rename_unconfirmed,
                    self.rename_path,
                    self.bump,
                    self.next
                );
                out
            }
            Format::Json => {
                let mut out = serde_json::to_string(self).unwrap_or_default();
                out.push('\n');
                out
            }
        }
    }
}

/// Derives the release `reference` proposes.
///
/// # Errors
///
/// Fails closed on an unresolvable ref, an unreadable or malformed workspace
/// version, a git query that cannot walk the range, a manifest behind the
/// newest tag, and a derived version that does not pass the version guard —
/// the script's `die` classes, which must never read as `bump=none`.
pub fn derive(root: &Path, reference: &str, published: Option<&str>) -> Result<Derivation> {
    ensure!(
        resolves(root, reference)?,
        "cannot resolve ref '{reference}' as a commit in {}",
        root.display()
    );

    let (current, source) = match declared_version_at(root)? {
        Some(declared) => (declared.version, declared.path),
        None => (workspace_version(root)?, "Cargo.toml".to_owned()),
    };
    version::require_version(&current, &format!("the release version in {source}"))?;

    let basis = latest_tag(root, reference)?;
    let range = basis
        .as_ref()
        .map_or_else(|| reference.to_owned(), |tag| format!("{tag}..{reference}"));
    let commits = commit_count(root, &range)?;
    let mut flags = scan::classify(root, &range)?;
    let (rename_unconfirmed, rename_path) = scan::detect_renames(root, &range)?;

    if let Some(tag) = &basis {
        let tagged = tag.strip_prefix(TAG_PREFIX).unwrap_or(tag);
        if tagged != current && version::less(&current, tagged) {
            bail!(
                "the declared version {current} is behind the newest release tag {tag}; apply the bump first"
            );
        }
    }

    let mut bump = if tag_exists(root, &format!("{TAG_PREFIX}{current}"))? {
        decide_bump(&current, &flags)
    } else {
        Bump::Pending
    };
    let mut next = version::next_version(&current, bump);

    if rename_unconfirmed && flags.rename_trailer {
        flags.breaking = true;
        flags.release_worthy += 1;
        if bump != Bump::Pending {
            bump = decide_bump(&current, &flags);
            next = version::next_version(&current, bump);
        }
    }

    if rename_unconfirmed && !flags.breaking {
        bump = Bump::HeldRename;
        next.clone_from(&current);
    }

    if let (Some(tag), Some(published)) = (basis.as_ref(), published) {
        if bump.proposes_a_version() && !version::list_has(published, tag) {
            bump = Bump::PendingRelease;
            next.clone_from(&current);
        }
    }

    version::require_version(
        &next,
        &format!(
            "the derived next version (current={current} bump={})",
            bump.as_str()
        ),
    )?;

    Ok(Derivation {
        current,
        basis: basis.unwrap_or_else(|| "none".to_owned()),
        commits,
        release_worthy: flags.release_worthy,
        breaking: flags.breaking,
        feature: flags.feature,
        fix: flags.fix,
        nonconventional: flags.nonconventional,
        rename_unconfirmed,
        rename_path,
        bump: bump.as_str().to_owned(),
        next,
    })
}

/// The bump `current` earns from `flags`, per the documented policy table.
fn decide_bump(current: &str, flags: &Flags) -> Bump {
    let (major, minor, _patch) = version::parts(current);
    if major == 0 && minor == 0 {
        return Bump::Patch;
    }
    if flags.breaking {
        return if major >= 1 { Bump::Major } else { Bump::Minor };
    }
    if flags.feature {
        return Bump::Minor;
    }
    if flags.fix || flags.nonconventional {
        return Bump::Patch;
    }
    Bump::None
}

/// The `[workspace.package].version` of `root/Cargo.toml`.
fn workspace_version(root: &Path) -> Result<String> {
    let manifest = root.join("Cargo.toml");
    let body = std::fs::read_to_string(&manifest)
        .map_err(|error| anyhow::anyhow!("cannot read {}: {error}", manifest.display()))?;
    let parsed: toml::Value = toml::from_str(&body)
        .map_err(|error| anyhow::anyhow!("cannot parse {}: {error}", manifest.display()))?;
    let version = parsed
        .get("workspace")
        .and_then(|workspace| workspace.get("package"))
        .and_then(|package| package.get("version"))
        .and_then(toml::Value::as_str)
        .unwrap_or("")
        .to_owned();
    ensure!(
        !version.is_empty(),
        "cannot read [workspace.package].version from {}",
        manifest.display()
    );
    Ok(version)
}

/// Runs `git` in `root`, returning stdout or a fail-closed diagnostic.
fn git(root: &Path, args: &[&str]) -> Result<String> {
    let output = git_command(root)
        .args(args)
        .output()
        .map_err(|error| anyhow::anyhow!("cannot run `git {}`: {error}", args.join(" ")))?;
    ensure!(
        output.status.success(),
        "`git {}` failed in {}: {}",
        args.join(" "),
        root.display(),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// True when `reference` names a commit.
fn resolves(root: &Path, reference: &str) -> Result<bool> {
    let target = format!("{reference}^{{commit}}");
    let output = git_command(root)
        .args(["rev-parse", "--verify", "--quiet", &target])
        .output()
        .map_err(|error| anyhow::anyhow!("cannot run git rev-parse: {error}"))?;
    Ok(output.status.success())
}

/// True when the tag exists.
fn tag_exists(root: &Path, tag: &str) -> Result<bool> {
    let output = git_command(root)
        .args(["rev-parse", "-q", "--verify", &format!("refs/tags/{tag}")])
        .output()
        .map_err(|error| anyhow::anyhow!("cannot run git rev-parse: {error}"))?;
    Ok(output.status.success())
}

/// The highest `vX.Y.Z` release tag reachable from `reference`.
fn latest_tag(root: &Path, reference: &str) -> Result<Option<String>> {
    let tags = git(root, &["tag", "--merged", reference, "--list", "v[0-9]*"])?;
    Ok(tags
        .lines()
        .map(str::trim)
        .filter(|line| version::is_tag(line))
        .max_by_key(|line| version::parts(line.strip_prefix(TAG_PREFIX).unwrap_or(line)))
        .map(ToOwned::to_owned))
}

/// The number of commits in `range`, or a hard failure.
fn commit_count(root: &Path, range: &str) -> Result<u64> {
    let count = git(root, &["rev-list", "--count", range])?;
    count
        .trim()
        .parse::<u64>()
        .map_err(|error| anyhow::anyhow!("cannot read a commit count from `{count}`: {error}"))
}
