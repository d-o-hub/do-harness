//! What each `[release]` kind reads and writes.
//!
//! The kinds are a closed set, so every rewrite is a named transform with a
//! parser rather than an expression in a config file. Each one edits text in
//! place, line by line, and preserves everything it does not own — the reference
//! is a set of `sed` expressions, and matching them byte for byte is the point.

use crate::config::release::{ReleaseTarget, ReleaseTargetKind};
use anyhow::{Context, Result};
use globset::{GlobBuilder, GlobMatcher};

/// The workspace-level version table of a Cargo manifest.
const WORKSPACE_TABLE: &str = "[workspace.package]";
/// The package-level version table of a single-crate Cargo manifest.
const PACKAGE_TABLE: &str = "[package]";

/// The version a version-bearing kind carries, if the body holds one.
pub(super) fn declare_version(kind: ReleaseTargetKind, body: &str) -> Option<String> {
    match kind {
        ReleaseTargetKind::CargoWorkspace => workspace_version(body),
        ReleaseTargetKind::CargoPackage => package_version(body),
        ReleaseTargetKind::FileVersion => file_version(body),
        ReleaseTargetKind::JsonField => json_version(body),
        ReleaseTargetKind::PythonDunder => python_version(body),
        ReleaseTargetKind::CargoDependencyPin | ReleaseTargetKind::TextPin => None,
    }
}

/// Rewrites one body for its target kind.
pub(super) fn rewrite(target: &ReleaseTarget, body: &str, version_text: &str) -> Result<String> {
    if target.kind == ReleaseTargetKind::FileVersion {
        return Ok(rewrite_whole_file(body, version_text));
    }
    let mut out = String::with_capacity(body.len());
    let trailing = body.ends_with('\n');
    let mut inside_table = false;
    let tracked = tracked_table(target.kind);
    let keys = compile_keys(&target.keys)?;
    let mut lines = body.lines().peekable();
    while let Some(line) = lines.next() {
        let rendered = if let Some(wanted) = tracked {
            track_named_table(line, wanted, &mut inside_table);
            if inside_table {
                replace_value(line, "version", version_text)
            } else {
                line.to_owned()
            }
        } else {
            match target.kind {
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
                // Every whole-table kind is handled above, and a whole-file
                // kind returns before the loop.
                ReleaseTargetKind::CargoWorkspace
                | ReleaseTargetKind::CargoPackage
                | ReleaseTargetKind::FileVersion => line.to_owned(),
            }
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

/// Tracks whether the reader is inside `wanted`, the table a kind owns.
///
/// Equality rather than `starts_with`: `[package.metadata]` and
/// `[workspace.package.metadata]` are other tables, and a version inside them is
/// not the manifest's.
pub(super) fn track_named_table(line: &str, wanted: &str, inside: &mut bool) {
    let trimmed = line.trim();
    if trimmed.starts_with('[') {
        *inside = trimmed == wanted;
    }
}

/// The table whose `version` key a kind owns, if it has one.
fn tracked_table(kind: ReleaseTargetKind) -> Option<&'static str> {
    match kind {
        ReleaseTargetKind::CargoWorkspace => Some(WORKSPACE_TABLE),
        ReleaseTargetKind::CargoPackage => Some(PACKAGE_TABLE),
        _ => None,
    }
}

/// The version a `VERSION` file carries: the whole body, trimmed.
fn file_version(body: &str) -> Option<String> {
    let trimmed = body.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// Replaces a whole-file body, keeping the line ending it arrived with.
fn rewrite_whole_file(body: &str, value: &str) -> String {
    if body.ends_with("\r\n") {
        format!("{value}\r\n")
    } else if body.ends_with('\n') {
        format!("{value}\n")
    } else {
        value.to_owned()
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
    table_version(body, WORKSPACE_TABLE)
}

/// The `[package].version` of a single-crate manifest body.
pub(super) fn package_version(body: &str) -> Option<String> {
    table_version(body, PACKAGE_TABLE)
}

/// The `version` key inside one table of a TOML body.
fn table_version(body: &str, wanted: &str) -> Option<String> {
    let mut inside = false;
    for line in body.lines() {
        track_named_table(line, wanted, &mut inside);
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

#[cfg(test)]
mod tests {
    use crate::config::release::{PathList, ReleaseTarget, ReleaseTargetKind};

    use super::{declare_version, rewrite};

    /// A target of `kind` over `VERSION`, with no keys or match prefix.
    fn target(kind: ReleaseTargetKind) -> ReleaseTarget {
        ReleaseTarget {
            path: PathList::One("VERSION".to_owned()),
            kind,
            keys: Vec::new(),
            match_prefix: None,
        }
    }

    /// The rewritten body, or a panic naming the failure.
    fn rewritten(kind: ReleaseTargetKind, body: &str, value: &str) -> String {
        match rewrite(&target(kind), body, value) {
            Ok(text) => text,
            Err(error) => panic!("{kind:?} must rewrite: {error}"),
        }
    }

    #[test]
    fn a_single_crate_manifest_is_read_from_its_package_table() {
        let body = "[package]\nname = \"acme\"\nversion = \"0.3.1\"\n\
                    rust-version = \"1.85\"\n\n[dependencies]\nserde = { version = \"1\" }\n";
        assert_eq!(
            declare_version(ReleaseTargetKind::CargoPackage, body).as_deref(),
            Some("0.3.1")
        );
        let body = rewritten(ReleaseTargetKind::CargoPackage, body, "0.3.2");
        assert!(body.contains("version = \"0.3.2\""));
        assert!(
            body.contains("rust-version = \"1.85\""),
            "the toolchain floor is not the package version: {body}"
        );
        assert!(
            body.contains("serde = { version = \"1\" }"),
            "a dependency pin is not the package version: {body}"
        );
    }

    #[test]
    fn a_workspace_manifest_is_not_read_as_a_package_manifest() {
        let body = "[workspace.package]\nversion = \"1.4.2\"\n";
        assert_eq!(
            declare_version(ReleaseTargetKind::CargoWorkspace, body).as_deref(),
            Some("1.4.2")
        );
        assert_eq!(
            declare_version(ReleaseTargetKind::CargoPackage, body),
            None,
            "the workspace table is not the package table"
        );
    }

    #[test]
    fn a_version_file_is_the_whole_body() {
        assert_eq!(
            declare_version(ReleaseTargetKind::FileVersion, "1.2.3\n").as_deref(),
            Some("1.2.3")
        );
        assert_eq!(
            declare_version(ReleaseTargetKind::FileVersion, "  \n"),
            None,
            "an empty VERSION file declares nothing"
        );
        assert_eq!(
            rewritten(ReleaseTargetKind::FileVersion, "1.2.3\n", "1.2.4"),
            "1.2.4\n",
            "the trailing newline a VERSION file carries is preserved"
        );
        assert_eq!(
            rewritten(ReleaseTargetKind::FileVersion, "1.2.3", "1.2.4"),
            "1.2.4",
            "a file without a trailing newline keeps having none"
        );
    }
}
