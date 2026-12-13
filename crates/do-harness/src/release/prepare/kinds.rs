//! What each `[release]` kind reads and writes.
//!
//! The kinds are a closed set, so every rewrite is a named transform with a
//! parser rather than an expression in a config file. Each one edits text in
//! place, line by line, and preserves everything it does not own — the reference
//! is a set of `sed` expressions, and matching them byte for byte is the point.

use crate::config::release::{ReleaseTarget, ReleaseTargetKind};
use anyhow::{Context, Result};
use globset::{GlobBuilder, GlobMatcher};

/// The version a version-bearing kind carries, if the body holds one.
pub(super) fn declare_version(kind: ReleaseTargetKind, body: &str) -> Option<String> {
    match kind {
        ReleaseTargetKind::CargoWorkspace => workspace_version(body),
        ReleaseTargetKind::JsonField => json_version(body),
        ReleaseTargetKind::PythonDunder => python_version(body),
        ReleaseTargetKind::CargoDependencyPin | ReleaseTargetKind::TextPin => None,
    }
}

/// Rewrites one body for its target kind.
pub(super) fn rewrite(target: &ReleaseTarget, body: &str, version_text: &str) -> Result<String> {
    let mut out = String::with_capacity(body.len());
    let trailing = body.ends_with('\n');
    let mut in_workspace_package = false;
    let keys = compile_keys(&target.keys)?;
    let mut lines = body.lines().peekable();
    while let Some(line) = lines.next() {
        let rendered = match target.kind {
            ReleaseTargetKind::CargoWorkspace => {
                track_table(line, &mut in_workspace_package);
                if in_workspace_package {
                    replace_value(line, "version", version_text)
                } else {
                    line.to_owned()
                }
            }
            ReleaseTargetKind::CargoDependencyPin => match cargo_pin_key(line) {
                Some(key) if keys.iter().any(|matcher| matcher.is_match(key)) => {
                    replace_value(line, "version", version_text)
                }
                _ => line.to_owned(),
            },
            ReleaseTargetKind::JsonField => match json_key_of(line) {
                Some("version") => replace_value(line, "\"version\"", version_text),
                Some(key) if keys.iter().any(|matcher| matcher.is_match(key)) => {
                    replace_value(line, &format!("\"{key}\""), version_text)
                }
                _ => line.to_owned(),
            },
            ReleaseTargetKind::PythonDunder => replace_value(line, "__version__", version_text),
            ReleaseTargetKind::TextPin => match target.match_prefix.as_deref() {
                Some(prefix) => rewrite_pins(line, prefix, version_text),
                None => line.to_owned(),
            },
        };
        out.push_str(&rendered);
        if lines.peek().is_some() || trailing {
            out.push('\n');
        }
    }
    Ok(out)
}

/// Compiles the key globs of one target.
pub(super) fn compile_keys(keys: &[String]) -> Result<Vec<GlobMatcher>> {
    keys.iter()
        .map(|key| {
            GlobBuilder::new(key)
                .literal_separator(true)
                .build()
                .with_context(|| format!("[release] key glob '{key}' is not valid"))
                .map(|glob| glob.compile_matcher())
        })
        .collect()
}

/// Tracks whether the reader is inside `[workspace.package]`.
pub(super) fn track_table(line: &str, inside: &mut bool) {
    let trimmed = line.trim();
    if trimmed.starts_with('[') {
        *inside = trimmed == "[workspace.package]";
    }
}

/// The byte range of `key`'s quoted value, where `key` is followed by `=` or `:`.
///
/// One helper reads and writes every kind. The separator is required so a
/// dependency whose name merely contains `version` cannot be mistaken for the
/// keyword, and only the bytes between the quotes are ever replaced — a JSON key
/// is never rewritten in place of its value.
pub(super) fn value_span(line: &str, key: &str) -> Option<(usize, usize)> {
    let mut from = 0;
    while let Some(offset) = line[from..].find(key) {
        let key_end = from + offset + key.len();
        let after = &line[key_end..];
        let trimmed = after.trim_start();
        if standalone_key(line, from + offset) && trimmed.starts_with(['=', ':']) {
            let tail = &trimmed[1..];
            let open = tail.find('"')?;
            let close = tail[open + 1..].find('"')?;
            let start = line.len() - tail.len() + open + 1;
            return Some((start, start + close));
        }
        from = key_end;
    }
    None
}

/// True when the match starts a key rather than continuing a longer one.
///
/// Without this, `version` matches inside `rust-version` and a workspace bump
/// rewrites the toolchain requirement.
pub(super) fn standalone_key(line: &str, offset: usize) -> bool {
    if offset == 0 {
        return true;
    }
    matches!(
        line.as_bytes()[offset - 1],
        b' ' | b'\t' | b'{' | b',' | b'"' | b'\n'
    )
}

/// Replaces `key`'s quoted value, leaving the rest of the line untouched.
pub(super) fn replace_value(line: &str, key: &str, value: &str) -> String {
    match value_span(line, key) {
        Some((start, end)) => format!("{}{value}{}", &line[..start], &line[end..]),
        None => line.to_owned(),
    }
}

/// The key of a `"key": …` JSON line, without its quotes.
pub(super) fn json_key_of(line: &str) -> Option<&str> {
    let trimmed = line.trim_start().strip_prefix('"')?;
    let (key, rest) = trimmed.split_once('"')?;
    rest.trim_start().starts_with(':').then_some(key)
}

/// The key of a `key = { … }` Cargo line, when the line has an inline table.
pub(super) fn cargo_pin_key(line: &str) -> Option<&str> {
    let (key, rest) = line.split_once('=')?;
    rest.contains('{').then(|| key.trim())
}

/// Replaces every `<prefix>vX.Y.Z` occurrence, the shape an install snippet has.
pub(super) fn rewrite_pins(line: &str, prefix: &str, value: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    loop {
        let Some(offset) = rest.find(prefix) else {
            out.push_str(rest);
            return out;
        };
        let (head, tail) = rest.split_at(offset + prefix.len());
        out.push_str(head);
        let bytes = tail.as_bytes();
        // The prefix carries the `v` (`--version v`), so a version starts at a
        // digit; any other tail is copied through unchanged.
        if !bytes.first().is_some_and(u8::is_ascii_digit) {
            let step = tail.chars().next().map_or(0, char::len_utf8);
            if step == 0 {
                return out;
            }
            out.push_str(&tail[..step]);
            rest = &tail[step..];
            continue;
        }
        let mut end = 0;
        while let Some(byte) = bytes.get(end) {
            if byte.is_ascii_digit() || *byte == b'.' {
                end += 1;
            } else {
                break;
            }
        }
        out.push_str(value);
        rest = &tail[end..];
    }
}

/// The `[workspace.package].version` of a manifest body.
pub(super) fn workspace_version(body: &str) -> Option<String> {
    let mut inside = false;
    for line in body.lines() {
        track_table(line, &mut inside);
        if inside {
            if let Some(value) = read_value(line, "version") {
                return Some(value);
            }
        }
    }
    None
}

/// The top-level `"version": "…"` of a JSON body.
pub(super) fn json_version(body: &str) -> Option<String> {
    body.lines()
        .find_map(|line| read_value(line, "\"version\""))
}

/// The `__version__ = "…"` of a Python module.
pub(super) fn python_version(body: &str) -> Option<String> {
    body.lines()
        .find_map(|line| read_value(line, "__version__"))
}

/// `key`'s quoted value on one line.
pub(super) fn read_value(line: &str, key: &str) -> Option<String> {
    let (start, end) = value_span(line, key)?;
    Some(line[start..end].to_owned())
}
