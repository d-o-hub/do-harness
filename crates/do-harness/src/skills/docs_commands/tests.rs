//! Tests for `skills docs --commands` (#879).
//!
//! The acceptance criteria from the issue:
//! - Removing a documented command or flag, moving a flag to another
//!   subcommand, and using conflicting options all fail with exact locations.
//! - Valid multiline examples, documented aliases, and unrelated shell
//!   commands produce no false positives. A sentinel command in example text
//!   never executes.
//! - A newly added command triggers missing coverage only for a designated
//!   complete reference.
//! - No LLM or network dependency.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use super::check_commands;
use super::extract::{extract_invocations, tokenize};

/// Writes one catalogued skill under `.agents/skills/<name>/SKILL.md`.
fn skill(root: &Path, name: &str, body: &str) {
    let dir = root.join(".agents/skills").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: the {name} skill\n---\n\n{body}\n"),
    )
    .unwrap();
}

/// A minimal workspace with one skill.
fn workspace(dir: &Path, skill_body: &str) {
    skill(dir, "test-skill", skill_body);
}

#[test]
fn valid_simple_command_passes() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path(), "Run `do-harness verify` to check.");
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 1);
}

#[test]
fn valid_command_with_flags_passes() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "Run `do-harness verify --set feedback --format json` to check.",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 1);
}

#[test]
fn valid_nested_subcommand_passes() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "Run `do-harness task list --format json` to see tasks.",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 1);
}

#[test]
fn valid_alias_passes() {
    let dir = tempfile::tempdir().unwrap();
    // `check` is a visible alias for `verify`.
    workspace(
        dir.path(),
        "Run `do-harness check --format json` to verify.",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 1);
}

#[test]
fn valid_global_flag_passes() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "Run `do-harness --root /tmp verify --format json` to check.",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 1);
}

#[test]
fn valid_placeholder_value_passes() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "Run `do-harness task show <ID> --format json` to see a task.",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 1);
}

#[test]
fn unknown_subcommand_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path(), "Run `do-harness nonexistent` to check.");
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings.len(), 1);
    assert!(report.findings[0].token.contains("nonexistent"));
    assert!(report.findings[0].reason.contains("unknown subcommand"));
}

#[test]
fn unknown_flag_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "Run `do-harness verify --nonexistent-flag` to check.",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings.len(), 1);
    assert!(report.findings[0].token.contains("--nonexistent-flag"));
    assert!(report.findings[0].reason.contains("unknown flag"));
}

#[test]
fn flag_on_wrong_command_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    // --sets is valid on `list` but not on `verify`.
    workspace(dir.path(), "Run `do-harness verify --sets` to check.");
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings.len(), 1);
    assert!(report.findings[0].token.contains("--sets"));
    assert!(report.findings[0].reason.contains("unknown flag"));
    assert!(report.findings[0].reason.contains("verify"));
}

#[test]
fn removed_command_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    // `old-command` does not exist in the Clap tree.
    workspace(dir.path(), "Run `do-harness old-command --force` to check.");
    let report = check_commands(dir.path(), false).unwrap();
    assert_ne!(report.findings.len(), 0);
    assert!(report.findings[0].reason.contains("unknown subcommand"));
}

#[test]
fn finding_reports_file_and_line() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "Line one.\nLine two.\nRun `do-harness bad-command` here.",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings.len(), 1);
    assert!(report.findings[0].file.contains("SKILL.md"));
    // SKILL.md has 5 lines of frontmatter + blank line, so body line 3 is line 8.
    assert_eq!(report.findings[0].line, 8);
}

#[test]
fn code_block_invocations_are_validated() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path(), "```bash\ndo-harness verify --format json\n```");
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 1);
}

#[test]
fn code_block_with_bad_command_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path(), "```bash\ndo-harness bad-command\n```");
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings.len(), 1);
    assert!(report.findings[0].reason.contains("unknown subcommand"));
}

#[test]
fn dynamic_shell_is_skipped_not_validated() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "Run `do-harness verify --set $(cat set.txt)` to check.",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 0);
    assert_eq!(report.skipped.len(), 1);
    assert!(report.skipped[0].reason.contains("command substitution"));
}

#[test]
fn shell_pipe_is_skipped_not_validated() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path(), "Run `do-harness verify | jq .` to check.");
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 0);
    assert_eq!(report.skipped.len(), 1);
    assert!(report.skipped[0].reason.contains("pipe"));
}

#[test]
fn illustrative_syntax_is_skipped() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path(), "Usage: `do-harness [OPTIONS] <SUBCOMMAND>`");
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 0);
    assert_eq!(report.skipped.len(), 1);
    assert!(report.skipped[0].reason.contains("illustrative"));
}

#[test]
fn illustrative_example_marker_skips_block() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "<!-- example: id=test classification=illustrative reason=\"test\" -->\n```bash\ndo-harness [OPTIONS] <COMMAND>\n```",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 0);
}

#[test]
fn sentinel_command_in_example_never_executes() {
    // A sentinel that would cause harm if executed; it must be skipped.
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "<!-- example: id=sentinel classification=illustrative reason=\"sentinel\" -->\n```bash\ndo-harness verify --format json && touch /tmp/SENTINEL_PWNED\n```",
    );
    let report = check_commands(dir.path(), false).unwrap();
    // The && chain is detected as dynamic shell and skipped.
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 0);
    assert!(!std::path::Path::new("/tmp/SENTINEL_PWNED").exists());
}

#[test]
fn unrelated_shell_commands_are_ignored() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "Run `cargo build` and `npm test` and `git status` too.",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 0);
    assert_eq!(report.skipped.len(), 0);
}

#[test]
fn multiline_code_block_with_multiple_commands() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "```bash\ndo-harness verify --format json\ndo-harness status --set verification\n```",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 2);
}

#[test]
fn multiline_with_one_bad_command() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "```bash\ndo-harness verify --format json\ndo-harness bad-command\n```",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.checked, 1);
}

#[test]
fn flag_with_inline_value_passes() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "Run `do-harness verify --format=json` to check.",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 1);
}

#[test]
fn flag_requiring_value_without_value_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    // --format requires a value.
    workspace(dir.path(), "Run `do-harness verify --format` to check.");
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings.len(), 1);
    assert!(report.findings[0].reason.contains("requires a value"));
}

#[test]
fn short_flag_passes() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path(), "Run `do-harness -q verify` to check quietly.");
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 1);
}

#[test]
fn tokenize_respects_quotes() {
    let tokens = tokenize("do-harness task add \"my title\" --method foo");
    assert_eq!(
        tokens,
        vec!["do-harness", "task", "add", "my title", "--method", "foo"]
    );
}

#[test]
fn tokenize_handles_line_continuation() {
    let tokens = tokenize("do-harness verify \\\n  --format json");
    assert_eq!(tokens, vec!["do-harness", "verify", "--format", "json"]);
}

#[test]
fn extract_invocations_finds_inline_code() {
    let body = "Run `do-harness verify` and `do-harness status` too.";
    let (invocations, skipped) = extract_invocations("test.md", body);
    assert_eq!(invocations.len(), 2);
    assert_eq!(skipped.len(), 0);
}

#[test]
fn extract_invocations_finds_code_blocks() {
    let body = "```bash\ndo-harness verify\ndo-harness status\n```";
    let (invocations, skipped) = extract_invocations("test.md", body);
    assert_eq!(invocations.len(), 2);
    assert_eq!(skipped.len(), 0);
}

#[test]
fn extract_invocations_skips_dynamic_shell() {
    let body = "Run `do-harness verify --set $(cat f)` now.";
    let (invocations, skipped) = extract_invocations("test.md", body);
    assert_eq!(invocations.len(), 0);
    assert_eq!(skipped.len(), 1);
}

#[test]
fn references_directory_is_scanned() {
    let dir = tempfile::tempdir().unwrap();
    skill(
        dir.path(),
        "test-skill",
        "See references/more.md for details.",
    );
    let refs_dir = dir.path().join(".agents/skills/test-skill/references");
    std::fs::create_dir_all(&refs_dir).unwrap();
    std::fs::write(
        refs_dir.join("more.md"),
        "# More\n\nRun `do-harness bad-command` here.\n",
    )
    .unwrap();
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings.len(), 1);
    assert!(report.findings[0].file.contains("references/more.md"));
}

#[test]
fn cli_reference_reverse_completeness() {
    let dir = tempfile::tempdir().unwrap();
    skill(dir.path(), "test-skill", "A skill.");
    // Create a docs/cli.md that documents nothing.
    std::fs::create_dir_all(dir.path().join("docs")).unwrap();
    std::fs::write(dir.path().join("docs/cli.md"), "# CLI Reference\n").unwrap();

    let report = check_commands(dir.path(), true).unwrap();
    // Many commands should be reported as undocumented.
    assert_ne!(report.findings.len(), 0);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.reason.contains("not documented"))
    );
}

#[test]
fn cli_reference_with_documented_commands_passes() {
    let dir = tempfile::tempdir().unwrap();
    skill(dir.path(), "test-skill", "A skill.");
    std::fs::create_dir_all(dir.path().join("docs")).unwrap();

    // Build a cli.md that documents all commands.
    let contract = crate::docs_generation::build();
    let mut body = String::from("# CLI Reference\n\n");
    for cmd in &contract.commands {
        if !cmd.path.is_empty() {
            use std::fmt::Write;
            let _ = write!(body, "### `{}`\n\n", cmd.path);
        }
    }
    std::fs::write(dir.path().join("docs/cli.md"), body).unwrap();

    let report = check_commands(dir.path(), true).unwrap();
    let undocumented: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.reason.contains("not documented"))
        .collect();
    assert!(undocumented.is_empty(), "undocumented: {undocumented:?}");
}

#[test]
fn default_behavior_without_commands_flag_is_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path(), "Run `do-harness bad-command` to check.");
    // Without include_cli_reference, only skill files are scanned.
    let report = check_commands(dir.path(), false).unwrap();
    // The bad command in the skill IS caught.
    assert_eq!(report.findings.len(), 1);
}

#[test]
fn comment_trailing_command_is_stripped() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "```bash\ndo-harness verify --format json  # run the sensors\n```",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 1);
}

#[test]
fn deep_nested_subcommand_passes() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "Run `do-harness task dep add <ID> --on <ID>` to add a dependency.",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings, vec![]);
    assert_eq!(report.checked, 1);
}

#[test]
fn deep_nested_with_bad_flag_is_a_finding() {
    let dir = tempfile::tempdir().unwrap();
    workspace(
        dir.path(),
        "Run `do-harness task dep add --nonexistent <ID>` to add.",
    );
    let report = check_commands(dir.path(), false).unwrap();
    assert_eq!(report.findings.len(), 1);
    assert!(report.findings[0].reason.contains("unknown flag"));
}
