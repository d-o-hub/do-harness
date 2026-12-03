//! Classification and rename-scan proofs, mirroring the `--self-test` commit
//! classes in `scripts/release-manager.sh` (lines ~990–1160) and the rename
//! policy of issue #606.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

/// Builds one `git log --format='%s%x1f%b%x1e'` stream, record by record.
///
/// The record separator is followed by the newline `git log` appends, which is
/// what the reader has to strip.
fn log(records: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (subject, body) in records {
        out.push_str(subject);
        out.push('\u{1f}');
        out.push_str(body);
        out.push_str("\u{1e}\n");
    }
    out
}

fn subject(records: &[&str]) -> String {
    log(&records.iter().map(|s| (*s, "")).collect::<Vec<_>>())
}

#[test]
fn docs_test_and_refactor_cut_nothing() {
    let out = classify(&subject(&[
        "docs: explain the release gate",
        "test(cli): cover the new flag",
        "refactor(core): simplify the payload decoder",
    ]));
    assert_eq!(out, Classification::default());
    assert_eq!(out.release_worthy, 0);
}

#[test]
fn fix_and_perf_mark_the_range() {
    for kind in [
        "fix(db): close the write lock",
        "perf(core): drop a full-tree scan",
    ] {
        let out = classify(&subject(&[kind]));
        assert!(out.fix, "{kind} counts as a fix");
        assert_eq!(out.release_worthy, 1);
    }
}

#[test]
fn feat_marks_the_range_without_being_a_fix() {
    let out = classify(&subject(&["feat(cli): add a status command"]));
    assert!(out.feature);
    assert!(!out.fix && !out.breaking && !out.nonconventional);
    assert_eq!(out.release_worthy, 1);
}

#[test]
fn a_breaking_subject_wins_and_leaves_feature_false() {
    // The elif chain: `feat(core)!:` matches the breaking pattern first, so
    // `FEATURE` is deliberately left false.
    let out = classify(&subject(&["feat(core)!: replace the payload format"]));
    assert!(out.breaking);
    assert!(!out.feature && !out.fix && !out.nonconventional);
    assert_eq!(out.release_worthy, 1);
}

#[test]
fn breaking_footers_count_as_breaking() {
    for footer in [
        "BREAKING CHANGE: the decoder rejects truncated payloads",
        "BREAKING-CHANGE: same",
    ] {
        let out = classify(&log(&[("fix(core): tighten the decoder", footer)]));
        assert!(out.breaking, "{footer} must be breaking");
        assert_eq!(
            out.release_worthy, 1,
            "the footer makes the fix release-worthy"
        );
    }
}

#[test]
fn the_type_is_case_insensitive_and_the_footer_is_not() {
    let out = classify(&subject(&["FIX(core): mixed-case types still count"]));
    assert!(out.fix, "the subject is lowercased before matching");
    assert!(
        !classify(&log(&[(
            "fix(core): x",
            "breaking change: lowercase is not the token"
        )]))
        .breaking,
        "the footer token is matched on its exact spelling"
    );
}

#[test]
fn nonconventional_subjects_count() {
    let out = classify(&subject(&["Revert \"feat(cli): add a status command\""]));
    assert!(out.nonconventional);
    assert_eq!(out.release_worthy, 1);
}

#[test]
fn unconventional_types_still_classify() {
    // `[a-zA-Z]+` is the conventional type class, so an unknown type is
    // conventional but releases nothing on its own.
    let out = classify(&subject(&["zap(core): not a known type"]));
    assert!(!out.nonconventional && !out.breaking && !out.feature && !out.fix);
    assert_eq!(out.release_worthy, 0);
}

#[test]
fn a_commit_counts_once_even_when_two_rules_hit_it() {
    let out = classify(&log(&[("update the thing", "BREAKING CHANGE: yes")]));
    assert!(out.breaking && out.nonconventional);
    assert_eq!(out.release_worthy, 1);
}

#[test]
fn rename_confirmation_trailers_do_not_break_a_release_by_themselves() {
    let out = classify(&log(&[(
        "chore(ci): confirm the rename",
        "Rename-Confirmed: reviewed by a maintainer",
    )]));
    assert!(out.rename_trailer);
    assert!(!out.breaking && out.release_worthy == 0);
}

#[test]
fn merge_commits_never_reach_the_reader() {
    // The log is read with `--no-merges`, so this only proves the reader would
    // classify a merge subject as non-conventional if it ever saw one.
    let out = classify(&subject(&["Merge branch 'side'"]));
    assert!(out.nonconventional);
}

#[test]
fn internal_paths_are_invisible_to_consumers() {
    for path in [
        "README.md",
        "docs/releases/v0.7.0.md",
        "tests/sample.rs",
        "plans/epic.md",
        ".agents/skills/harness/SKILL.md",
        ".github/workflows/verify.yml",
        "scripts/release-manager.sh",
        "examples/demo.rs",
        "vendor/lib.rs",
    ] {
        assert!(is_internal_path(path), "{path} is internal");
    }
    for path in ["crates/do-harness/src/main.rs", "man/do-harness.1"] {
        assert!(!is_internal_path(path), "{path} is not internal");
    }
}

#[test]
fn shipped_surfaces_carry_consumer_contracts() {
    for path in [
        "Cargo.toml",
        "crates/do-harness/Cargo.toml",
        "do-harness.toml",
        "man/do-harness.1",
        "crates/do-harness/src/commands/status.rs",
        "crates/do-harness/src/cli/command.rs",
        "crates/types/src/lib.rs",
        "integrations/npm/package.json",
        "completions/do-harness.bash",
    ] {
        assert!(shipped_surface_path(path), "{path} is shipped surface");
    }
    for path in [
        "crates/db/src/lib.rs",
        "Cargo.lock",
        "rust-toolchain.toml",
        "crates/Cargo.toml",
    ] {
        assert!(!shipped_surface_path(path), "{path} is not shipped surface");
    }
}

#[test]
fn a_rename_scan_reports_the_first_unconfirmed_move() {
    let status = "\
a1b2c3d4
R100\tcrates/do-harness/src/commands/status.rs\tcrates/do-harness/src/commands/info.rs
A\tcrates/do-harness/src/commands/extra.rs
";
    let scan = detect_renames(status);
    assert!(scan.unconfirmed);
    assert_eq!(
        scan.path,
        "crates/do-harness/src/commands/status.rs -> crates/do-harness/src/commands/info.rs"
    );
}

#[test]
fn an_internal_rename_never_registers() {
    let status = "a1b2c3d4\nR100\ttests/sample.rs\ttests/case.rs\n";
    assert_eq!(detect_renames(status), RenameScan::default());
}

#[test]
fn a_rename_into_a_shipped_surface_registers_too() {
    let status = "a1b2c3d4\nR100\told.rs\tcompletions/do-harness.zsh\n";
    let scan = detect_renames(status);
    assert!(scan.unconfirmed);
    assert_eq!(scan.path, "old.rs -> completions/do-harness.zsh");
}

#[test]
fn ordinary_status_lines_do_not_read_as_renames() {
    let status = "a1b2c3d4\nM\tcrates/do-harness/src/main.rs\nA\tCargo.lock\nD\told.rs\n";
    assert_eq!(detect_renames(status), RenameScan::default());
}
