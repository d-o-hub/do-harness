//! `do-harness helpers promotions`: a recorded `*-promotion` verdict and the
//! shipped Cargo defaults must agree, natively.
//!
//! Port of `scripts/check-promotion-decisions.sh` (#684). A long-lived epic
//! records whether a feature stays off by default, and `Cargo.toml` ships
//! whether it actually is; the two artifacts can drift apart silently, and
//! nothing else reads both. This gate is hermetic — no network, no registry, no
//! clock — and deliberately does not re-derive GA: that verdict needs crates.io
//! and the upstream release feed, and the GA watch exits 0 on every verdict, so
//! a sensor wrapping it would always pass. The dated live verdict stays recorded
//! epic evidence; this gate catches drift only.
//!
//! Exit contract, identical to the script: each decision prints
//! `OK: <name> -> <verdict>; '<feature>' default=<yes|no> (coherent)`, a
//! disagreement prints `FAIL: …` on stderr, a failing run ends with
//! `check-promotion-decisions: FAILED (…)` and exit 1, and a coherent run ends
//! with `check-promotion-decisions OK.` and exit 0.

use std::path::Path;

use crate::helpers::HelperError;

/// Crate whose default features the decisions are checked against.
const MANIFEST: &str = "crates/guardian-proxy/Cargo.toml";

/// File that mirrors the AGT decision, so the policy has one machine-readable
/// home rather than two.
const MIRROR: &str = "plans/invariants.json";

/// Token the mirror lookup greps for: the only promotion decision the
/// invariants file records by name.
const MIRROR_TOKEN: &str = "chore-agt-promotion";

/// The epic status lines a verdict may be read from, matching the reference's
/// `sed -n '1,5p'`.
const STATUS_LINES: usize = 5;

/// One recorded promotion decision and the feature it governs.
struct Decision {
    /// Decision-row identifier, e.g. `chore-agt-promotion`.
    name: &'static str,
    /// Cargo feature the decision governs.
    feature: &'static str,
    /// Epic that records the decision.
    epic: &'static str,
}

/// The recorded decisions, in the reference script's order.
const DECISIONS: [Decision; 2] = [
    Decision {
        name: "chore-agt-promotion",
        feature: "agt-governance",
        epic: "plans/agt-governance-epic.md",
    },
    Decision {
        name: "chore-mcp-promotion",
        feature: "mcp-surface",
        epic: "plans/mcp-conformance-epic.md",
    },
];

/// A recorded verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// Keep the feature off by default.
    Hold,
    /// Ship the feature on by default.
    Promote,
}

impl Verdict {
    /// The word the report prints, exactly as the script spells it.
    fn as_str(self) -> &'static str {
        match self {
            Self::Hold => "hold",
            Self::Promote => "promote",
        }
    }
}

/// Lowercase copy of `text` for the case-insensitive comparisons the reference
/// made with `grep -i`.
fn lowered(text: &str) -> String {
    text.to_lowercase()
}

/// The first line of `content` holding `name`'s decision row.
fn decision_row<'a>(content: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("| `{name}` |");
    content.lines().find(|line| line.contains(&needle))
}

/// The bold verdict marker the reference matched with `\*\*(hold|promote)\*\*`.
fn bold_verdict(haystack: &str) -> Option<Verdict> {
    let haystack = lowered(haystack);
    let hold = haystack.find("**hold**");
    let promote = haystack.find("**promote**");
    match (hold, promote) {
        (Some(hold_at), Some(promote_at)) if promote_at < hold_at => Some(Verdict::Promote),
        (Some(_), _) => Some(Verdict::Hold),
        (None, Some(_)) => Some(Verdict::Promote),
        (None, None) => None,
    }
}

/// The verdict a decision records, from its row or the epic's status lines.
///
/// The order mirrors the reference: a bold marker anywhere in the haystack
/// wins, then an off-by-default phrase, then a `decided <date> (promote`
/// phrasing. A decision recorded before the table convention settled states its
/// verdict in the status line and leaves the row descriptive, so both are read
/// rather than reshaping another epic's prose to suit this parser.
fn verdict_in(row: &str, status: &str) -> Option<Verdict> {
    let haystack = format!("{row}\n{status}");
    let lowered = lowered(&haystack);
    if let Some(verdict) = bold_verdict(&haystack) {
        return Some(verdict);
    }
    if lowered.contains("keep off-by-default") || lowered.contains("off-by-default") {
        return Some(Verdict::Hold);
    }
    if decided_promote(&lowered) {
        return Some(Verdict::Promote);
    }
    None
}

/// Whether `text` (already lowercased) holds `decided <date> (promote`.
fn decided_promote(text: &str) -> bool {
    const MARKER: &str = "decided ";
    let mut rest = text;
    while let Some(at) = rest.find(MARKER) {
        let after = &rest[at + MARKER.len()..];
        let digits = after.find(|c: char| !(c.is_ascii_digit() || c == '-'));
        if let Some(digits) = digits {
            if digits > 0 && after[digits..].starts_with(" (promote") {
                return true;
            }
        }
        rest = &rest[at + MARKER.len()..];
    }
    false
}

/// The `default = […]` list of a crate manifest's `[features]` section.
///
/// Mirrors the reference's single-line read: `default` must start its own line,
/// and a multi-line list is read up to its closing bracket on the same line, as
/// `sed`'s `s///p` did. An absent or empty list yields no features.
fn default_features(manifest: &str) -> Vec<String> {
    let mut inside = false;
    let mut features = Vec::new();
    for line in manifest.lines() {
        if !inside {
            inside = line.trim_end() == "[features]";
            continue;
        }
        if line.starts_with('[') {
            break;
        }
        let Some(rest) = line.strip_prefix("default") else {
            continue;
        };
        let Some(open) = rest.find('[') else {
            continue;
        };
        let Some(close) = rest.rfind(']') else {
            continue;
        };
        if close > open {
            features.extend(
                rest[open + 1..close]
                    .split(',')
                    .map(|item| item.trim().trim_matches('"').trim().to_string())
                    .filter(|item| !item.is_empty()),
            );
        }
    }
    features
}

/// The `FAIL:` text a verdict and the shipped defaults produce, or [`None`]
/// when the two are coherent.
fn disagreement(decision: &Decision, verdict: Verdict, on_default: bool) -> Option<String> {
    match (verdict, on_default) {
        (Verdict::Hold, true) => Some(format!(
            "{}: recorded a hold but '{}' is in guardian-proxy default features",
            decision.name, decision.feature
        )),
        (Verdict::Promote, false) => Some(format!(
            "{}: recorded a promote but '{}' is absent from guardian-proxy defaults",
            decision.name, decision.feature
        )),
        _ => None,
    }
}

/// Reports one decision, returning whether it agrees with the manifest.
fn check_decision(root: &Path, decision: &Decision, defaults: &[String]) -> bool {
    let epic_path = root.join(decision.epic);
    let epic = std::fs::read_to_string(&epic_path).unwrap_or_default();
    let Some(row) = decision_row(&epic, decision.name) else {
        eprintln!(
            "FAIL: {}: no decision row found in {}",
            decision.name, decision.epic
        );
        return false;
    };
    let status = epic
        .lines()
        .take(STATUS_LINES)
        .collect::<Vec<_>>()
        .join("\n");
    let Some(verdict) = verdict_in(row, &status) else {
        eprintln!(
            "FAIL: {}: no 'hold' or 'promote' verdict found in the row or epic status",
            decision.name
        );
        return false;
    };
    let on_default = defaults.iter().any(|feature| feature == decision.feature);
    if let Some(failure) = disagreement(decision, verdict, on_default) {
        eprintln!("FAIL: {failure}");
        return false;
    }
    println!(
        "OK: {} -> {}; '{}' default={} (coherent)",
        decision.name,
        verdict.as_str(),
        decision.feature,
        if on_default { "yes" } else { "no" }
    );
    true
}

/// Checks every recorded decision and the invariants mirror under `root`.
///
/// # Errors
///
/// `HelperError::Usage` when `root` is not a directory, and
/// `HelperError::Violation` when a recorded verdict disagrees with the shipped
/// defaults or the mirror is missing — the conditions the reference reported as
/// `FAIL:` lines before exiting 1.
pub fn run(root: &Path) -> Result<(), HelperError> {
    if !root.is_dir() {
        return Err(HelperError::Usage(format!(
            "error: {} is not a directory",
            root.display()
        )));
    }
    let manifest = std::fs::read_to_string(root.join(MANIFEST)).unwrap_or_default();
    let defaults = default_features(&manifest);

    let mut coherent = true;
    for decision in &DECISIONS {
        coherent = check_decision(root, decision, &defaults) && coherent;
    }

    let mirror = std::fs::read_to_string(root.join(MIRROR)).unwrap_or_default();
    if mirror.contains(MIRROR_TOKEN) {
        println!("OK: AGT decision is mirrored in {MIRROR}");
    } else {
        eprintln!("FAIL: AGT: the AGT decision is not mirrored in {MIRROR}");
        coherent = false;
    }

    if coherent {
        println!("check-promotion-decisions OK.");
        return Ok(());
    }
    Err(HelperError::Violation(
        "check-promotion-decisions: FAILED (a recorded decision disagrees with shipped defaults)."
            .to_string(),
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    const STATUS_HOLD: &str = "> **Status:** decided via spike (2026-09-12); `chore-mcp-promotion` decided off-by-default";
    const ROW_BOLD_HOLD: &str =
        "| `chore-agt-promotion` | decision | memo — **hold** (2026-09-15) |";

    #[test]
    fn a_bold_marker_wins_over_the_phrase() {
        assert_eq!(verdict_in(ROW_BOLD_HOLD, STATUS_HOLD), Some(Verdict::Hold));
    }

    #[test]
    fn a_status_line_records_the_verdict_the_row_leaves_descriptive() {
        let row = "| `chore-mcp-promotion` | decision | mcp-surface default-on |";
        assert_eq!(verdict_in(row, STATUS_HOLD), Some(Verdict::Hold));
    }

    #[test]
    fn a_decided_promote_phrasing_is_promote() {
        let row = "| `x-promotion` | decision | later |";
        assert_eq!(
            verdict_in(row, "> decided 2026-09-13 (promote the feature)"),
            Some(Verdict::Promote)
        );
    }

    #[test]
    fn an_unrecorded_decision_has_no_verdict() {
        assert_eq!(verdict_in("| `x` | decision | nothing |", "> plain"), None);
        // A date without the promote phrasing is not a verdict.
        assert_eq!(verdict_in("| `x` |", "> decided 2026-09-13"), None);
    }

    #[test]
    fn the_first_bold_marker_in_the_haystack_wins() {
        assert_eq!(
            verdict_in("row **promote**", "status **hold**"),
            Some(Verdict::Promote)
        );
    }

    #[test]
    fn default_features_reads_the_one_line_list() {
        let manifest = "[features]\ndefault = []\nagt-governance = [\"dep:agent-governance\"]\n";
        assert_eq!(default_features(manifest), Vec::<String>::new());

        let on = "[features]\ndefault = [\"agt-governance\", \"mcp-surface\"]\n";
        assert_eq!(
            default_features(on),
            vec!["agt-governance".to_string(), "mcp-surface".to_string()]
        );

        // A later section ends the read, as the reference's `sed` range did.
        let other = "[features]\nx = [\"a\"]\n[dependencies]\ndefault = [\"b\"]\n";
        assert_eq!(default_features(other), Vec::<String>::new());
    }

    #[test]
    fn a_verdict_disagrees_with_the_defaults_in_both_directions() {
        let decision = &DECISIONS[0];
        assert_eq!(disagreement(decision, Verdict::Hold, false), None);
        assert_eq!(disagreement(decision, Verdict::Promote, true), None);
        assert_eq!(
            disagreement(decision, Verdict::Hold, true).as_deref(),
            Some(
                "chore-agt-promotion: recorded a hold but 'agt-governance' is in guardian-proxy default features"
            )
        );
        assert_eq!(
            disagreement(decision, Verdict::Promote, false).as_deref(),
            Some(
                "chore-agt-promotion: recorded a promote but 'agt-governance' is absent from guardian-proxy defaults"
            )
        );
    }

    #[test]
    fn a_recorded_hold_over_an_enabled_feature_fails() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(dir.path().join("plans")).expect("plans");
        std::fs::create_dir_all(dir.path().join("crates/guardian-proxy")).expect("crate");
        std::fs::write(
            dir.path().join(MANIFEST),
            "[features]\ndefault = [\"agt-governance\"]\n",
        )
        .expect("manifest");
        std::fs::write(
            dir.path().join("plans/agt-governance-epic.md"),
            format!("# Epic\n\n{ROW_BOLD_HOLD}\n"),
        )
        .expect("epic");
        std::fs::write(
            dir.path().join("plans/mcp-conformance-epic.md"),
            "| `chore-mcp-promotion` | decision | off-by-default |\n",
        )
        .expect("epic");
        std::fs::write(dir.path().join(MIRROR), format!("[\"{MIRROR_TOKEN}\"]")).expect("mirror");

        let error = run(dir.path()).expect_err("a hold over an enabled feature must fail");
        assert!(error.to_string().contains("FAILED"), "{error}");
    }

    #[test]
    fn a_coherent_tree_passes_and_a_missing_mirror_fails() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(dir.path().join("plans")).expect("plans");
        std::fs::create_dir_all(dir.path().join("crates/guardian-proxy")).expect("crate");
        std::fs::write(dir.path().join(MANIFEST), "[features]\ndefault = []\n").expect("manifest");
        std::fs::write(
            dir.path().join("plans/agt-governance-epic.md"),
            format!("# Epic\n\n{ROW_BOLD_HOLD}\n"),
        )
        .expect("epic");
        std::fs::write(
            dir.path().join("plans/mcp-conformance-epic.md"),
            "| `chore-mcp-promotion` | decision | keep off-by-default |\n",
        )
        .expect("epic");
        std::fs::write(dir.path().join(MIRROR), format!("\"{MIRROR_TOKEN}\"")).expect("mirror");
        run(dir.path()).expect("coherent tree passes");

        std::fs::write(dir.path().join(MIRROR), "[]").expect("mirror");
        let error = run(dir.path()).expect_err("a missing mirror must fail");
        assert!(error.to_string().contains("FAILED"), "{error}");
    }

    #[test]
    fn a_missing_decision_row_fails_closed() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(dir.path().join("plans")).expect("plans");
        std::fs::write(dir.path().join("plans/agt-governance-epic.md"), "# Epic\n").expect("epic");
        std::fs::write(dir.path().join("plans/mcp-conformance-epic.md"), "# Epic\n").expect("epic");
        std::fs::write(dir.path().join(MIRROR), format!("\"{MIRROR_TOKEN}\"")).expect("mirror");
        let error = run(dir.path()).expect_err("missing rows must fail");
        assert!(error.to_string().contains("FAILED"), "{error}");
    }
}
