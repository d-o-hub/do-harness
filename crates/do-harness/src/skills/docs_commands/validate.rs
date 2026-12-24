//! Invocation validation against the CLI contract for `skills docs --commands`.
//!
//! Builds a flat lookup index from the [`CliContract`] and validates tokenized
//! invocations against it: subcommand names (including aliases), global and
//! local flags, flag ownership, and value arity.

use std::collections::BTreeSet;

use crate::docs_generation::{ArgContract, CliContract, CommandContract};

use super::CommandFinding;
use super::extract::is_placeholder;

/// A flat lookup table built from the contract for O(1) validation.
pub(crate) struct ValidationIndex {
    /// Command path (space-separated) to its contract.
    commands: std::collections::HashMap<String, CommandContract>,
    /// Alias (single segment) to the canonical path it resolves to.
    alias_to_path: std::collections::HashMap<String, String>,
    /// Global argument long names (without `--`).
    global_long: BTreeSet<String>,
    /// Global argument short characters.
    global_short: BTreeSet<char>,
    /// Global arguments that take a value (long names).
    global_takes_value: BTreeSet<String>,
}

/// Builds the validation index from the CLI contract.
pub(crate) fn build_index(contract: &CliContract) -> ValidationIndex {
    let mut commands = std::collections::HashMap::new();
    let mut alias_to_path = std::collections::HashMap::new();

    for cmd in &contract.commands {
        commands.insert(cmd.path.clone(), cmd.clone());
        for alias in &cmd.aliases {
            let alias_path = replace_last_segment(&cmd.path, alias);
            alias_to_path.insert(alias_path, cmd.path.clone());
            if !cmd.path.contains(' ') {
                alias_to_path.insert(alias.clone(), cmd.path.clone());
            }
        }
    }

    let mut global_long = BTreeSet::new();
    let mut global_short = BTreeSet::new();
    let mut global_takes_value = BTreeSet::new();

    for arg in &contract.root.args {
        if let Some(long) = &arg.long {
            global_long.insert(long.clone());
            if arg.takes_value {
                global_takes_value.insert(long.clone());
            }
        }
        if let Some(short) = arg.short {
            global_short.insert(short);
        }
    }

    ValidationIndex {
        commands,
        alias_to_path,
        global_long,
        global_short,
        global_takes_value,
    }
}

/// Replaces the last segment of a space-separated path.
pub(crate) fn replace_last_segment(path: &str, new_name: &str) -> String {
    match path.rfind(' ') {
        Some(at) => format!("{} {new_name}", &path[..at]),
        None => new_name.to_string(),
    }
}

/// Resolves a command path, following aliases, to a canonical path.
fn resolve_path<'a>(
    index: &'a ValidationIndex,
    segments: &[String],
) -> Option<&'a CommandContract> {
    if segments.is_empty() {
        return None;
    }

    let direct = segments.join(" ");
    if let Some(cmd) = index.commands.get(&direct) {
        return Some(cmd);
    }

    let mut resolved = Vec::new();
    for segment in segments {
        let prefix = resolved.join(" ");
        let candidate = if prefix.is_empty() {
            segment.clone()
        } else {
            format!("{prefix} {segment}")
        };

        if let Some(canonical) = index.alias_to_path.get(&candidate) {
            let canonical_last = canonical.rsplit(' ').next().unwrap_or(canonical);
            resolved.push(canonical_last.to_string());
        } else {
            resolved.push(segment.clone());
        }
    }

    let resolved_path = resolved.join(" ");
    index.commands.get(&resolved_path)
}

/// Finds the longest matching command path prefix for the given tokens.
/// Returns (`command_contract`, `consumed_token_count`).
fn match_command_path<'a>(
    index: &'a ValidationIndex,
    tokens: &[String],
    start: usize,
) -> Option<(&'a CommandContract, usize)> {
    let mut best: Option<(&CommandContract, usize)> = None;
    for end in (start + 1..=tokens.len()).rev() {
        let segments: Vec<String> = tokens[start..end].to_vec();
        if segments.iter().any(|s| s.starts_with('-')) {
            continue;
        }
        if let Some(cmd) = resolve_path(index, &segments) {
            best = Some((cmd, end - start));
            break;
        }
    }
    best
}

/// Validates one tokenized invocation against the command index.
pub(crate) fn validate_invocation(
    file: &str,
    line: usize,
    tokens: &[String],
    index: &ValidationIndex,
) -> Vec<CommandFinding> {
    let mut findings = Vec::new();

    if tokens.is_empty() || tokens[0] != "do-harness" {
        return findings;
    }

    let Some((cmd, consumed)) = match_command_path(index, tokens, 1) else {
        if tokens.len() > 1 && !tokens[1].starts_with('-') && !is_placeholder(&tokens[1]) {
            findings.push(CommandFinding {
                file: file.to_string(),
                line,
                token: tokens[1].clone(),
                reason: "unknown subcommand".to_string(),
            });
        }
        return findings;
    };

    let mut seen_flags: BTreeSet<String> = BTreeSet::new();
    let mut index_pos = 1 + consumed;
    let mut pending_value_for: Option<String> = None;

    while index_pos < tokens.len() {
        let token = &tokens[index_pos];

        if let Some(flag) = pending_value_for.take() {
            if !is_placeholder(token) && token.starts_with("--") {
                findings.push(CommandFinding {
                    file: file.to_string(),
                    line,
                    token: token.clone(),
                    reason: format!("expected a value for --{flag}, found another flag"),
                });
            }
            index_pos += 1;
            continue;
        }

        // Long flag.
        if let Some(flag_part) = token.strip_prefix("--") {
            let flag_name = flag_part.split('=').next().unwrap_or(flag_part);
            let has_inline_value = flag_part.contains('=');

            if flag_name == "help" || flag_name == "version" {
                index_pos += 1;
                continue;
            }

            if index.global_long.contains(flag_name) {
                if index.global_takes_value.contains(flag_name) && !has_inline_value {
                    pending_value_for = Some(flag_name.to_string());
                }
                seen_flags.insert(flag_name.to_string());
                index_pos += 1;
                continue;
            }

            if let Some(arg) = find_arg_by_long(&cmd.args, flag_name) {
                if arg.takes_value && !has_inline_value {
                    pending_value_for = Some(flag_name.to_string());
                }
                seen_flags.insert(flag_name.to_string());
                index_pos += 1;
                continue;
            }

            findings.push(CommandFinding {
                file: file.to_string(),
                line,
                token: token.clone(),
                reason: format!("unknown flag --{flag_name} on 'do-harness {}'", cmd.path),
            });
            index_pos += 1;
            continue;
        }

        // Short flag.
        if token.starts_with('-') && !token.starts_with("--") && token.len() == 2 {
            let short = token.chars().nth(1).unwrap_or('?');
            if short == 'h' || short == 'V' {
                index_pos += 1;
                continue;
            }
            if index.global_short.contains(&short) {
                index_pos += 1;
                continue;
            }
            if find_arg_by_short(&cmd.args, short).is_some() {
                index_pos += 1;
                continue;
            }
            findings.push(CommandFinding {
                file: file.to_string(),
                line,
                token: token.clone(),
                reason: format!("unknown short flag -{short} on 'do-harness {}'", cmd.path),
            });
            index_pos += 1;
            continue;
        }

        index_pos += 1;
    }

    if let Some(flag) = pending_value_for {
        findings.push(CommandFinding {
            file: file.to_string(),
            line,
            token: format!("--{flag}"),
            reason: "flag requires a value but none was provided".to_string(),
        });
    }

    findings
}

/// Finds an argument by its long name.
fn find_arg_by_long<'a>(args: &'a [ArgContract], long: &str) -> Option<&'a ArgContract> {
    args.iter().find(|arg| arg.long.as_deref() == Some(long))
}

/// Finds an argument by its short character.
fn find_arg_by_short(args: &[ArgContract], short: char) -> Option<&ArgContract> {
    args.iter().find(|arg| arg.short == Some(short))
}
