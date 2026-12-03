//! Conventional-commit classification and the shipped-surface rename scan.
//!
//! Port of `scripts/release-manager.sh`'s `classify` (lines 228–298),
//! `is_internal_path` (299–317), `shipped_surface_path` (318–339) and
//! `detect_renames` (340–364). Both readers take git's raw output as a string
//! so the rules are pure and testable without a repository; the git
//! invocations, and their fail-closed diagnostics, live in [`super::derive`].

/// What one commit range says about the release.
#[allow(clippy::struct_excessive_bools)] // one independent fact per report field
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Classification {
    /// A `!` subject marker or a `BREAKING CHANGE:`/`BREAKING-CHANGE:` footer.
    pub breaking: bool,
    /// A `feat` subject outside the breaking arm.
    pub feature: bool,
    /// A `fix` or `perf` subject outside the arms above.
    pub fix: bool,
    /// A subject that is not a conventional commit at all.
    pub nonconventional: bool,
    /// Commits that warrant a release, counted once each.
    pub release_worthy: u32,
    /// A `Rename-Confirmed:` trailer anywhere in the range (issue #606).
    pub rename_trailer: bool,
}

/// A rename scan over `git log --name-status -M`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenameScan {
    /// A shipped surface moved without a confirmation marker.
    pub unconfirmed: bool,
    /// The first such move, `old -> new`, for the report.
    pub path: String,
}

/// A conventional subject split into the pieces the policy tests.
struct Conventional<'a> {
    kind: &'a str,
    /// `!` before the colon: the declared breaking marker.
    bang: bool,
    /// The colon that makes the subject conventional at all.
    colon: bool,
}

/// Splits `^[a-zA-Z]+(\([^)]*\))?!?:` off a (lowercased) subject.
///
/// The script matches four bash EREs (`RE_BREAKING`, `RE_FEAT`, `RE_FIX`,
/// `RE_CONVENTIONAL`, lines 222–225); they all share the type/scope/bang/colon
/// skeleton, so one parser answers all four without a regex dependency. A
/// scope is unclosed when a `)` is missing, which is what `[^)]*\)` means.
fn conventional(subject: &str) -> Option<Conventional<'_>> {
    let kind_len = subject.bytes().take_while(u8::is_ascii_alphabetic).count();
    if kind_len == 0 {
        return None;
    }
    let kind = &subject[..kind_len];
    let mut rest = &subject[kind_len..];
    if let Some(after_open) = rest.strip_prefix('(') {
        let close = after_open.find(')')?;
        rest = &after_open[close + 1..];
    }
    let bang = rest.starts_with('!');
    if bang {
        rest = &rest[1..];
    }
    Some(Conventional {
        kind,
        bang,
        colon: rest.starts_with(':'),
    })
}

/// Classifies one commit range from `git log --format='%s%x1f%b%x1e'`.
///
/// The rules are the script's elif chain verbatim (lines 255–272): a declared
/// breaking change wins over `feat`, `feat` wins over `fix`/`perf`, so a
/// `feat(cli)!:` subject sets `breaking` and deliberately leaves `feature`
/// false. A non-conventional subject additionally counts as release-worthy.
/// The type is case-insensitive (spec §15); the footer tokens are not, and are
/// matched on their exact spelling.
#[must_use]
pub fn classify(log: &str) -> Classification {
    let mut out = Classification::default();
    for record in log.split('\u{1e}') {
        // `git log --format` appends its normal newline after the record
        // separator; it becomes the first byte of every record after the first.
        let record = record.strip_prefix('\n').unwrap_or(record);
        if record.is_empty() {
            continue;
        }
        let (subject, body) = record.split_once('\u{1f}').unwrap_or((record, ""));
        // §15: the type is case-insensitive (the footer token below is not).
        let lowered = subject.to_ascii_lowercase();
        let parsed = conventional(&lowered);
        let mut release_worthy = false;
        let bang_breaking = parsed.as_ref().is_some_and(|c| c.bang && c.colon);
        if bang_breaking {
            out.breaking = true;
            release_worthy = true;
        } else if parsed
            .as_ref()
            .is_some_and(|c| c.colon && !c.bang && c.kind == "feat")
        {
            out.feature = true;
            release_worthy = true;
        } else if parsed
            .as_ref()
            .is_some_and(|c| c.colon && !c.bang && (c.kind == "fix" || c.kind == "perf"))
        {
            out.fix = true;
            release_worthy = true;
        }
        if !parsed.is_some_and(|c| c.colon) {
            out.nonconventional = true;
            release_worthy = true;
        }
        for line in body.lines() {
            if line.starts_with("BREAKING CHANGE:") || line.starts_with("BREAKING-CHANGE:") {
                out.breaking = true;
                release_worthy = true;
            } else if line.starts_with("Rename-Confirmed:") {
                out.rename_trailer = true;
            }
        }
        if release_worthy {
            out.release_worthy += 1;
        }
    }
    out
}

/// Roots that can never carry shipped surface: docs, plans, tests, fixtures,
/// skill/tooling files, or vendored code (`is_internal_path`, script lines
/// 299–317).
const INTERNAL_ROOTS: [&str; 9] = [
    "tests", "docs", "plans", ".agents", ".claude", ".github", "scripts", "examples", "vendor",
];

/// Roots whose paths carry a consumer contract (`shipped_surface_path`, script
/// lines 318–339, issue #606).
const SURFACE_ROOTS: [&str; 5] = [
    "crates/do-harness/src/commands",
    "crates/do-harness/src/cli",
    "crates/types",
    "integrations/npm",
    "completions",
];

/// A path that can never carry shipped surface: docs, plans, tests, fixtures,
/// skill/tooling files, or vendored code.
///
/// Port of `is_internal_path` (script lines 299–317); renames of these are
/// invisible to consumers and never trigger the rename hold. The `*.md` case
/// glob is byte-sensitive, and so is the extension test here.
#[must_use]
pub fn is_internal_path(path: &str) -> bool {
    if std::path::Path::new(path)
        .extension()
        .is_some_and(|ext| ext == "md")
    {
        return true;
    }
    INTERNAL_ROOTS.iter().any(|root| {
        path.strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
    })
}

/// A path whose rename can silently break a consumer contract.
///
/// Port of `shipped_surface_path` (script lines 318–339, issue #606): exported
/// CLI commands, sensor names and config keys, published manifests, the man
/// page and the installed completions. Everything else (library internals, db
/// code, build configuration) is not a consumer contract.
#[must_use]
pub fn shipped_surface_path(path: &str) -> bool {
    if matches!(path, "Cargo.toml" | "do-harness.toml" | "man/do-harness.1") {
        return true;
    }
    // `crates/*/Cargo.toml`: a shell `case` glob, so `*` spans separators too.
    if let Some(rest) = path.strip_prefix("crates/")
        && rest.ends_with("/Cargo.toml")
        && rest.len() > "/Cargo.toml".len()
    {
        return true;
    }
    SURFACE_ROOTS.iter().any(|root| {
        path.strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
    })
}

/// Scans `git log --no-merges --format='%H' --name-status -M` for renames.
///
/// Port of `detect_renames` (script lines 340–364). Internal-file renames never
/// register; a rename is only recorded when at least one side is a shipped
/// surface, and both sides must not be internal.
#[must_use]
pub fn detect_renames(name_status: &str) -> RenameScan {
    let mut scan = RenameScan::default();
    for line in name_status.lines() {
        // The script's `case "$line" in R*$'\t'*`: a rename status line carries
        // a similarity score (`R100`), then the old and the new path.
        if !line.starts_with('R') || !line.contains('\t') {
            continue;
        }
        let after_first = line.split_once('\t').map_or(line, |(_, tail)| tail);
        let old = after_first
            .split_once('\t')
            .map_or(after_first, |(old, _)| old);
        let new = line.rsplit_once('\t').map_or(after_first, |(_, new)| new);
        if is_internal_path(old) && is_internal_path(new) {
            continue;
        }
        if shipped_surface_path(old) || shipped_surface_path(new) {
            scan.unconfirmed = true;
            if scan.path.is_empty() {
                scan.path = format!("{old} -> {new}");
            }
        }
    }
    scan
}

#[cfg(test)]
#[path = "classify_tests.rs"]
mod tests;
