//! Finding the example blocks in a document, and the ones that forgot to
//! declare themselves.
//!
//! Port of `extract_example_blocks` in `scripts/doc_tools/examples.py`. A
//! fenced block is an example only when an `<!-- example: … -->` marker sits
//! directly above it — but a CLI command or a config payload shown without a
//! marker is a defect, not an omission to ignore, so those are reported as
//! unclassified. The predicate that decides "this fence is a CLI command or a
//! config payload" is the reference implementation's, kept verbatim: it is what
//! keeps a Rust snippet or a directory tree from having to carry a marker.

use super::marker::{self, Marker};

/// One marker plus the fenced block below it.
#[derive(Debug, Clone)]
pub struct Block {
    /// Document path, repository-relative.
    pub file: String,
    /// The marker above the fence.
    pub marker: Marker,
    /// The fence's language tag, lowercased at use.
    pub lang: String,
    /// The fence body, without the fences.
    pub code: String,
    /// 1-based line of the opening fence.
    pub line: usize,
}

/// Extracts classified blocks and reports unmarked CLI/config fences.
#[must_use]
pub fn extract(file: &str, content: &str) -> (Vec<Block>, Vec<String>) {
    let lines: Vec<&str> = content.lines().collect();
    let mut blocks = Vec::new();
    let mut errors = Vec::new();
    let mut pending: Option<Marker> = None;
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        let line_number = index + 1;
        if let Some(result) = marker::parse(line) {
            match result {
                Ok(found) => pending = Some(found),
                Err(message) => errors.push(format!("{file}:{line_number}: {message}")),
            }
            index += 1;
            continue;
        }
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            let language = trimmed.trim_start_matches('`');
            let lang = language
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_lowercase();
            let mut body = Vec::new();
            index += 1;
            while index < lines.len() && !lines[index].trim().starts_with("```") {
                body.push(lines[index]);
                index += 1;
            }
            let code = body.join("\n");
            match pending.take() {
                Some(found) => blocks.push(Block {
                    file: file.to_owned(),
                    marker: found,
                    lang,
                    code,
                    line: line_number,
                }),
                None => {
                    if is_cli_or_config_fence(&lang, &code)
                        && !code.contains("<!-- BEGIN GENERATED")
                        && !code.contains("<!-- END GENERATED")
                    {
                        errors.push(format!(
                            "{file}:{line_number}: Unclassified CLI/config example block without \
                             adjacent <!-- example: ... --> marker"
                        ));
                    }
                }
            }
            index += 1;
            continue;
        }
        // A marker binds to the fence directly below it: any other content line
        // in between cancels it.
        if !trimmed.is_empty() && !trimmed.starts_with("<!--") {
            pending = None;
        }
        index += 1;
    }
    (blocks, errors)
}

/// True when an unmarked fence would be a CLI command or a config payload.
///
/// The heuristics are deliberately narrow — a shell fence, a `do-harness.toml`
/// fragment, a JSON envelope with an `ok`/`schema_version`/`sensors` field, or a
/// fence that mentions the binary at all. Anything else (Rust, a tree, prose in
/// a fence) needs no marker.
#[must_use]
pub fn is_cli_or_config_fence(lang: &str, code: &str) -> bool {
    if matches!(lang, "bash" | "sh" | "zsh" | "shell" | "console") {
        return true;
    }
    if lang == "toml"
        && (code.contains("language")
            || code.contains("[[sensors]]")
            || code.contains("[signal-sets]"))
    {
        return true;
    }
    if lang == "json"
        && (code.contains("\"ok\":")
            || code.contains("\"schema_version\":")
            || code.contains("\"sensors\":"))
    {
        return true;
    }
    code.contains("do-harness")
}
