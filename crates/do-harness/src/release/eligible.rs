//! The batch threshold: `release eligible <release_worthy> <bump> [--force]`.
//!
//! The batch threshold (#679), ported from the retired shell reference. The
//! release workflow derives a bump, then asks this question before it opens a
//! proposal, so the threshold lives in the binary rather than in YAML shell
//! interpolation: a rule the gate enforces cannot be edited by a reviewer who
//! is only reading a workflow.

use anyhow::{Result, bail};
use serde::Serialize;

use crate::report::Format;

/// Release-worthy commits a batch needs before it opens a proposal.
///
/// Matches `MIN_RELEASE_COMMITS` in the reference script: two fixes are not a
/// release, three commits that a reader would call a change are.
pub const MIN_RELEASE_COMMITS: u64 = 3;

/// The answer, in the shape the two output formats need.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
struct Verdict {
    eligible: bool,
}

/// Decides whether `count` release-worthy commits at `bump` open a proposal.
///
/// # Errors
///
/// Refuses a count that is not a plain decimal and a bump outside
/// `major`/`minor`/`patch` — the `die` classes of the reference, which must not
/// read as "not eligible": `none`, `pending`, `pending-release`, and
/// `held-rename` propose nothing at any count, and a caller that asked anyway
/// has a bug worth surfacing.
pub fn eligible(count: &str, bump: &str, force: bool) -> Result<bool> {
    let count = parse_count(count)?;
    ensure_a_bump(bump)?;
    Ok(force || count >= MIN_RELEASE_COMMITS)
}

/// Renders the verdict: `true`/`false`, or one JSON object.
#[must_use]
pub fn render(verdict: bool, format: Format) -> String {
    match format {
        Format::Text => format!("{verdict}\n"),
        Format::Json => {
            serde_json::to_string(&Verdict { eligible: verdict }).unwrap_or_default() + "\n"
        }
    }
}

/// Parses the count, refusing anything that is not decimal digits.
fn parse_count(count: &str) -> Result<u64> {
    if count.is_empty() {
        bail!("eligible requires a commit count");
    }
    if !count.bytes().all(|byte| byte.is_ascii_digit()) {
        bail!("eligible commit count must be numeric");
    }
    count.parse::<u64>().map_err(|error| {
        anyhow::anyhow!("eligible commit count '{count}' is out of range: {error}")
    })
}

/// Refuses a bump that proposes nothing.
fn ensure_a_bump(bump: &str) -> Result<()> {
    match bump {
        "major" | "minor" | "patch" => Ok(()),
        _ => bail!("eligible bump must be major, minor, or patch"),
    }
}

#[cfg(test)]
mod tests {
    use super::{MIN_RELEASE_COMMITS, eligible, render};
    use crate::report::Format;

    /// The refusal message, or a panic naming the input that was answered.
    fn refusal(count: &str, bump: &str, force: bool) -> String {
        match eligible(count, bump, force) {
            Err(error) => format!("{error}"),
            Ok(verdict) => panic!("{count}/{bump}/{force} was answered '{verdict}', not refused"),
        }
    }

    #[test]
    fn the_threshold_is_inclusive_and_bump_agnostic() {
        for bump in ["major", "minor", "patch"] {
            assert!(
                matches!(eligible("0", bump, false), Ok(false)),
                "{bump} at 0"
            );
            assert!(
                matches!(eligible("2", bump, false), Ok(false)),
                "{bump} at 2"
            );
            assert!(
                matches!(eligible("3", bump, false), Ok(true)),
                "{bump} at 3"
            );
            assert!(
                matches!(eligible("9", bump, false), Ok(true)),
                "{bump} at 9"
            );
        }
        assert_eq!(MIN_RELEASE_COMMITS, 3);
    }

    #[test]
    fn force_bypasses_the_threshold_but_not_the_bump_check() {
        assert!(matches!(eligible("0", "patch", true), Ok(true)));
        assert!(matches!(eligible("1", "minor", true), Ok(true)));
        assert!(eligible("1", "none", true).is_err());
    }

    #[test]
    fn a_bump_that_proposes_nothing_is_refused_rather_than_answered() {
        for bump in ["none", "pending", "pending-release", "held-rename", ""] {
            let message = refusal("9", bump, false);
            assert!(
                message.contains("must be major, minor, or patch"),
                "{bump}: {message}"
            );
        }
    }

    #[test]
    fn a_count_that_is_not_a_number_is_refused() {
        for count in [
            "",
            "abc",
            "3a",
            "-1",
            "1.5",
            " 3",
            "99999999999999999999999",
        ] {
            let message = refusal(count, "patch", false);
            assert!(
                message.contains("commit count"),
                "{count}: expected a count refusal, got {message}"
            );
        }
    }

    #[test]
    fn renders_the_word_or_one_json_object() {
        assert_eq!(render(true, Format::Text), "true\n");
        assert_eq!(render(false, Format::Text), "false\n");
        assert_eq!(render(true, Format::Json), "{\"eligible\":true}\n");
        assert_eq!(render(false, Format::Json), "{\"eligible\":false}\n");
    }
}
