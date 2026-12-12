//! Commit classification and the rename scan.
//!
//! Both readers share one discipline: the whole `git log` output is read before
//! anything is classified, so a range git rejects fails the run instead of
//! classifying as "nothing landed" — the false `bump=none` that made a broken
//! range indistinguishable from an empty history.

use std::path::Path;

use anyhow::Result;

use super::git;

/// Record separator `git log --format` appends after every commit.
const RECORD: char = '\u{1e}';

/// Field separator between subject and body inside one record.
const FIELD: char = '\u{1f}';

/// Internal directories whose renames never affect consumers.
const INTERNAL_ROOTS: [&str; 9] = [
    "tests", "docs", "plans", ".agents", ".claude", ".github", "scripts", "examples", "vendor",
];

/// Shipped-surface prefixes whose renames are a consumer contract break.
const SHIPPED_PREFIXES: [&str; 5] = [
    "crates/do-harness/src/commands",
    "crates/do-harness/src/cli",
    "crates/types",
    "integrations/npm",
    "completions",
];

/// What the commits in the range carry.
///
/// One field per fact the report publishes, because the report is the contract
/// `release-manager.sh` already ships: collapsing the booleans into an enum
/// would have to unfold again at the wire.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Flags {
    /// A `!` subject or a `BREAKING CHANGE:` footer landed.
    pub(super) breaking: bool,
    /// A `feat:` subject landed.
    pub(super) feature: bool,
    /// A `fix:` or `perf:` subject landed.
    pub(super) fix: bool,
    /// A subject with no conventional prefix landed.
    pub(super) nonconventional: bool,
    /// A `Rename-Confirmed:` trailer landed anywhere in the range.
    pub(super) rename_trailer: bool,
    /// Commits that count toward the batch threshold.
    pub(super) release_worthy: u64,
}

/// Sets the flags from the subjects and bodies in `range`.
///
/// The conventional type is case-insensitive; the footer tokens are not.
pub(super) fn classify(root: &Path, range: &str) -> Result<Flags> {
    let log = git(
        root,
        &["log", "--no-merges", "--format=%s%x1f%b%x1e", range],
    )?;
    let mut flags = Flags::default();
    for record in log.split(RECORD) {
        let record = record.strip_prefix('\n').unwrap_or(record);
        if record.is_empty() {
            continue;
        }
        let (subject, body) = record.split_once(FIELD).unwrap_or((record, ""));
        let lowered = subject.to_ascii_lowercase();
        let mut worthy = false;
        match conventional(&lowered) {
            None => {
                flags.nonconventional = true;
                worthy = true;
            }
            Some((_, true)) => {
                flags.breaking = true;
                worthy = true;
            }
            Some((kind, false)) => match kind {
                "feat" => {
                    flags.feature = true;
                    worthy = true;
                }
                "fix" | "perf" => {
                    flags.fix = true;
                    worthy = true;
                }
                _ => {}
            },
        }
        for line in body.lines() {
            if line.starts_with("BREAKING CHANGE:") || line.starts_with("BREAKING-CHANGE:") {
                flags.breaking = true;
                worthy = true;
            } else if line.starts_with("Rename-Confirmed:") {
                flags.rename_trailer = true;
            }
        }
        if worthy {
            flags.release_worthy += 1;
        }
    }
    Ok(flags)
}

/// Parses `^[a-zA-Z]+(\([^)]*\))?!?:` into `(type, has_bang)`.
///
/// The type comes back exactly as matched; the caller lowercases the subject
/// first, and the scope is accepted verbatim.
fn conventional(subject: &str) -> Option<(&str, bool)> {
    let bytes = subject.as_bytes();
    let type_end = bytes
        .iter()
        .position(|byte| !byte.is_ascii_alphabetic())
        .unwrap_or(bytes.len());
    if type_end == 0 {
        return None;
    }
    let mut cursor = type_end;
    if bytes.get(cursor) == Some(&b'(') {
        let close = subject[cursor..].find(')')?;
        cursor += close + 1;
    }
    let has_bang = bytes.get(cursor) == Some(&b'!');
    if has_bang {
        cursor += 1;
    }
    if bytes.get(cursor) != Some(&b':') {
        return None;
    }
    Some((&subject[..type_end], has_bang))
}

/// Records the first unconfirmed rename of shipped surface in `range`.
///
/// Internal-file renames never register, and the confirmation marker is
/// range-level on purpose: a `Rename-Confirmed:` trailer in a follow-up review
/// commit is the natural way a human approves a rename.
pub(super) fn detect_renames(root: &Path, range: &str) -> Result<(bool, String)> {
    let log = git(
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
    let mut unconfirmed = false;
    let mut path = String::new();
    for line in log.lines() {
        let Some(rest) = line.strip_prefix('R') else {
            continue;
        };
        let Some((_score, tail)) = rest.split_once('\t') else {
            continue;
        };
        let mut fields = tail.split('\t');
        let (Some(old), Some(new)) = (fields.next(), fields.next_back()) else {
            continue;
        };
        if is_internal_path(old) && is_internal_path(new) {
            continue;
        }
        if shipped_surface_path(old) || shipped_surface_path(new) {
            unconfirmed = true;
            if path.is_empty() {
                path = format!("{old} -> {new}");
            }
        }
    }
    Ok((unconfirmed, path))
}

/// True for a path that can never carry shipped surface.
///
/// The `.md` test stays case-sensitive on purpose: it ports `case "$path" in
/// *.md)`, and a `docs/NOTES.MD` rename is a shipped-surface question, not an
/// internal one, unless the reference agrees.
#[allow(clippy::case_sensitive_file_extension_comparisons)]
fn is_internal_path(path: &str) -> bool {
    path.ends_with(".md")
        || INTERNAL_ROOTS.iter().any(|root| {
            path.strip_prefix(root)
                .is_some_and(|rest| rest.starts_with('/'))
        })
}

/// True for a path whose rename can break a consumer contract.
///
/// Exported commands live in `crates/do-harness/src/{commands,cli}`; sensor
/// names and config keys live in `do-harness.toml` and the schema crate
/// `crates/types`; published artifacts are the workspace and member manifests,
/// the npm integration tree, the man page, and the installed completions.
/// Everything else — library internals, db code, build configuration — is not a
/// consumer contract, so its renames do not hold a release.
fn shipped_surface_path(path: &str) -> bool {
    if matches!(path, "Cargo.toml" | "do-harness.toml" | "man/do-harness.1") {
        return true;
    }
    if let Some(rest) = path.strip_prefix("crates/") {
        if rest.ends_with("/Cargo.toml") {
            return true;
        }
    }
    SHIPPED_PREFIXES.iter().any(|prefix| {
        path.strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
    })
}

#[cfg(test)]
mod tests {
    use super::{conventional, is_internal_path, shipped_surface_path};

    #[test]
    fn conventional_subjects_parse_type_scope_and_bang() {
        assert_eq!(conventional("feat(cli): add x"), Some(("feat", false)));
        assert_eq!(conventional("fix: y"), Some(("fix", false)));
        assert_eq!(conventional("feat(api)!: z"), Some(("feat", true)));
        assert_eq!(conventional("perf!: w"), Some(("perf", true)));
        assert_eq!(conventional("merge branch 'main'"), None);
        assert_eq!(conventional("feat(cli) add"), None);
        assert_eq!(conventional("feat(a)(b): x"), None);
        assert_eq!(conventional(": nothing"), None);
    }

    #[test]
    fn internal_paths_are_invisible_to_the_hold() {
        assert!(is_internal_path("docs/releasing.md"));
        assert!(is_internal_path("README.md"));
        assert!(is_internal_path("tests/fixtures/a.json"));
        assert!(is_internal_path("scripts/lib.sh"));
        assert!(!is_internal_path("crates/do-harness/src/cli/actions.rs"));
        assert!(!is_internal_path("src/main.rs"));
    }

    #[test]
    fn shipped_surface_covers_manifests_commands_and_artifacts() {
        assert!(shipped_surface_path("Cargo.toml"));
        assert!(shipped_surface_path("crates/types/Cargo.toml"));
        assert!(shipped_surface_path("crates/do-harness/Cargo.toml"));
        assert!(shipped_surface_path("do-harness.toml"));
        assert!(shipped_surface_path("man/do-harness.1"));
        assert!(shipped_surface_path("crates/do-harness/src/cli/actions.rs"));
        assert!(shipped_surface_path("crates/types/lib.rs"));
        assert!(shipped_surface_path("integrations/npm/package.json"));
        assert!(shipped_surface_path("completions/do-harness.bash"));
        assert!(!shipped_surface_path("crates/do-harness/src/changes.rs"));
        assert!(!shipped_surface_path("Cargo.toml.bak"));
        assert!(!shipped_surface_path("cratesx/Cargo.toml"));
    }
}
