//! Snippet extraction and classification for `skills docs --commands`.
//!
//! Separated from validation so the markdown-scanning logic can be tested and
//! maintained independently of the Clap-tree validation.

use super::SkippedSnippet;

/// Whether a token looks like a placeholder rather than a literal value.
pub(crate) fn is_placeholder(token: &str) -> bool {
    (token.starts_with('<') && token.ends_with('>'))
        || (token.starts_with('[') && token.ends_with(']'))
        || (token.len() > 1
            && token
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
}

/// Whether a line contains dynamic shell that must not be validated.
fn dynamic_shell_reason(line: &str) -> Option<&'static str> {
    if line.contains("$(") {
        return Some("command substitution $(...)");
    }
    if line.contains("${") {
        return Some("variable reference ${...}");
    }
    if line.contains(" | ") || line.contains("|&") {
        return Some("shell pipe");
    }
    if line.contains(" > ") || line.contains(" >> ") || line.contains(" 2>") {
        return Some("shell redirect");
    }
    if line.contains(" && ") || line.contains(" || ") {
        return Some("shell chain operator");
    }
    if line.contains("$*") || line.contains("$?") || line.contains("$@") {
        return Some("shell special variable");
    }
    None
}

/// Whether a line is an illustrative syntax snippet rather than a runnable
/// invocation.
fn is_illustrative(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.contains("[OPTIONS]")
        || trimmed.contains("<SUBCOMMAND>")
        || trimmed.contains("[GLOBAL OPTIONS]")
        || trimmed.starts_with("do-harness [")
        || trimmed.contains("<COMMAND>")
}

/// Extracts `do-harness` invocations from a markdown document.
///
/// Returns (invocations, skipped) where each invocation is (`line_number`, text).
pub(crate) fn extract_invocations(
    file: &str,
    body: &str,
) -> (Vec<(usize, String)>, Vec<SkippedSnippet>) {
    let mut invocations = Vec::new();
    let mut skipped = Vec::new();
    let mut in_code_block = false;
    let mut code_block_language = String::new();
    let mut illustrative_next_block = false;

    for (index, line) in body.lines().enumerate() {
        let line_number = index + 1;
        let trimmed = line.trim();

        // Track illustrative example markers.
        if trimmed.starts_with("<!-- example:") {
            illustrative_next_block = trimmed.contains("classification=illustrative");
            continue;
        }

        // Track code fences.
        if trimmed.starts_with("```") {
            if in_code_block {
                in_code_block = false;
                code_block_language.clear();
            } else {
                in_code_block = true;
                code_block_language = trimmed.trim_start_matches('`').trim().to_string();
            }
            continue;
        }

        // Extract inline backticked invocations (outside code blocks).
        if !in_code_block {
            let mut rest = line;
            while let Some(tick) = rest.find('`') {
                let after = &rest[tick + 1..];
                if let Some(end) = after.find('`') {
                    let content = &after[..end];
                    if content.starts_with("do-harness ") || content == "do-harness" {
                        classify_snippet(
                            file,
                            line_number,
                            content,
                            false,
                            &mut invocations,
                            &mut skipped,
                        );
                    }
                    rest = &after[end + 1..];
                } else {
                    break;
                }
            }
        }

        // Extract code-block invocations (bash/sh/console blocks).
        if in_code_block
            && (code_block_language.is_empty()
                || code_block_language == "bash"
                || code_block_language == "sh"
                || code_block_language == "shell"
                || code_block_language == "console")
        {
            let content = trimmed;
            if content.starts_with("do-harness ") || content == "do-harness" {
                // Strip trailing comments.
                let without_comment = content
                    .find("  #")
                    .map_or(content, |at| content[..at].trim_end());
                classify_snippet(
                    file,
                    line_number,
                    without_comment,
                    illustrative_next_block,
                    &mut invocations,
                    &mut skipped,
                );
            }
        }
    }

    (invocations, skipped)
}

/// Classifies one snippet as literal (validate), illustrative (skip), or
/// dynamic (skip).
fn classify_snippet(
    file: &str,
    line: usize,
    content: &str,
    illustrative_marker: bool,
    invocations: &mut Vec<(usize, String)>,
    skipped: &mut Vec<SkippedSnippet>,
) {
    if let Some(reason) = dynamic_shell_reason(content) {
        skipped.push(SkippedSnippet {
            file: file.to_string(),
            line,
            reason: reason.to_string(),
        });
    } else if illustrative_marker || is_illustrative(content) {
        skipped.push(SkippedSnippet {
            file: file.to_string(),
            line,
            reason: "illustrative syntax".to_string(),
        });
    } else {
        invocations.push((line, content.to_string()));
    }
}

/// Tokenizes an invocation line into words, respecting simple quoting.
pub(crate) fn tokenize(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quote = false;
    let mut quote_char = '"';
    let mut chars = line.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quote {
            if ch == quote_char {
                in_quote = false;
            } else {
                current.push(ch);
            }
        } else {
            match ch {
                '"' | '\'' => {
                    in_quote = true;
                    quote_char = ch;
                }
                ' ' | '\t' | '\n' | '\r' => {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                }
                '\\' => {
                    // Line continuation: skip the backslash and a following
                    // newline.
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                }
                _ => current.push(ch),
            }
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}
