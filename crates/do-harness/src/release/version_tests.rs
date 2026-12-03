//! The version validator, arithmetic, ordering, and the batch threshold.
//!
//! Mirrors the `--self-test` cases in `scripts/release-manager.sh`: the bad
//! value list (lines ~1255–1273), `version_lt`'s component ordering (lines
//! ~1289–1297) and `release_eligible`'s four controls (lines ~845–853).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

#[test]
fn rejects_every_shape_the_script_refuses() {
    // `1.2.3; rm -rf /` is in the list because the accepted value used to
    // travel into the `sed` expression that rewrites a manifest; `01.2.3` and
    // `1.2.08` are the leading-zero shapes bash would later read as octal; and
    // `١.٢.٣` is the Arabic-Indic shape a UTF-8 locale's `[0-9]` used to accept.
    for bad in [
        "1.2",
        "1.2.3.4",
        "1.2.x",
        "1.2.3-rc1",
        "1.2.3+build",
        "1.2.3; rm -rf /",
        "2.2.0-rc1",
        "2.1.2; rm -rf /",
        "$(echo hi).2.3",
        "01.2.3",
        "1.2.08",
        "١.٢.٣",
        "",
        ".1.2",
        "1..2",
    ] {
        assert!(
            Version::parse(bad).is_none(),
            "'{bad}' must not parse as a MAJOR.MINOR.PATCH version"
        );
    }
}

#[test]
fn parses_plain_components() {
    let version = Version::parse("2.10.0").expect("plain version");
    assert_eq!((version.major, version.minor, version.patch), (2, 10, 0));
    assert_eq!(version.to_string(), "2.10.0");
    assert!(Version::parse("0.0.0").is_some());
    assert!(Version::parse("0.0.1").is_some());
}

#[test]
fn require_names_the_offending_value_and_origin() {
    let error = Version::require("3.0.0-beta", "[workspace.package].version in the fixture")
        .expect_err("a pre-release version must be refused");
    assert_eq!(
        error.to_string(),
        "'3.0.0-beta' is not a MAJOR.MINOR.PATCH version (from [workspace.package].version in \
         the fixture)"
    );
}

#[test]
fn advance_follows_the_next_version_table() {
    let at = |raw: &str| Version::parse(raw).unwrap();
    assert_eq!(at("1.2.3").advance(Bump::Major).to_string(), "2.0.0");
    assert_eq!(at("0.7.0").advance(Bump::Minor).to_string(), "0.8.0");
    assert_eq!(at("0.7.0").advance(Bump::Patch).to_string(), "0.7.1");
    // The four non-arithmetic outcomes keep the version they were given.
    for bump in [
        Bump::None,
        Bump::Pending,
        Bump::HeldRename,
        Bump::PendingRelease,
    ] {
        assert_eq!(at("2.1.0").advance(bump).to_string(), "2.1.0");
    }
}

#[test]
fn version_lt_orders_by_component_not_lexically() {
    // 0.9.0 < 0.10.0 by component and 0.9.0 > 0.10.0 lexically, so this pins
    // the comparison to the former, exactly as the script's control does.
    assert!(version_lt("0.9.0", "0.10.0"));
    assert!(!version_lt("0.10.0", "0.9.0"));
    assert!(!version_lt("1.2.3", "1.2.3"));
    assert!(version_lt("1.2.3", "1.2.4"));
    assert!(!version_lt("1.3.0", "1.2.99"));
    // A missing component reads as zero, the script's `${ap[i]:-0}`.
    assert!(version_lt("1.2", "1.2.1"));
}

#[test]
fn release_tags_are_the_one_spelling() {
    for tag in ["v0.3.0", "v10.20.30", "v0.0.1"] {
        assert!(is_release_tag(tag), "{tag} is a release tag");
    }
    for not in [
        "0.3.0",
        "v0.3",
        "v0.3.0.1",
        "v0.3.0-rc1",
        "v0.3.x",
        "v 0.3.0",
        "release-0.3.0",
    ] {
        assert!(!is_release_tag(not), "{not} is not a release tag");
    }
}

#[test]
fn batch_threshold_is_three_release_worthy_commits() {
    // `expect_eligible` (script lines 845–853): a two-commit batch waits, a
    // three-commit batch is eligible, force bypasses the threshold, and a
    // non-release bump is never eligible.
    assert!(!release_eligible(2, Bump::Patch, false));
    assert!(release_eligible(3, Bump::Patch, false));
    assert!(release_eligible(1, Bump::Minor, true));
    assert!(!release_eligible(4, Bump::None, false));
    assert!(!release_eligible(9, Bump::Pending, true));
    assert!(!release_eligible(9, Bump::HeldRename, true));
    assert!(!release_eligible(9, Bump::PendingRelease, true));
}
