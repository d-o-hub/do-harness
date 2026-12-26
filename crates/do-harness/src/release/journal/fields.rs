//! Field grammars, bounds, and redaction for the release journal (#881).
//!
//! The journal is written by the run that attempted the work, so every field is
//! a claim. These helpers are what keep a claim bounded and reviewable: the
//! commit, tag, repository and digest grammars, the `KEY=VALUE` entry parser,
//! the RFC 3339 timestamps, and the redaction that removes a credential before a
//! failure reason is written.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};

use super::super::version::{TAG_PREFIX, is_version};
use super::{MAX_FIELDS, MAX_TEXT, REDACTED, SECRET_MARKERS};

/// Removes secret-like values from a recorded reason.
///
/// A reason is recorded as one line: whitespace is normalized, and every token
/// that carries a credential prefix or looks like an unbroken credential body
/// is replaced. A commit or digest is not a credential and survives, which is
/// what keeps a reason able to name the SHA it is about.
#[must_use]
pub fn redact(text: &str) -> String {
    text.split_whitespace()
        .map(|token| {
            let body = token.trim_end_matches([',', ';', '.']);
            if SECRET_MARKERS.iter().any(|marker| token.contains(marker)) || is_long_token(body) {
                REDACTED
            } else {
                token
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// True when `text` carries something shaped like a credential.
#[must_use]
pub fn contains_secret(text: &str) -> bool {
    SECRET_MARKERS.iter().any(|marker| text.contains(marker))
        || text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(is_long_token)
}

/// A long unbroken alphanumeric run that is neither a commit nor a digest.
fn is_long_token(token: &str) -> bool {
    token.len() >= 32
        && token.chars().all(|c| c.is_ascii_alphanumeric())
        && !is_sha(token)
        && !(token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Parses repeatable `KEY=VALUE` arguments into a bounded evidence map.
///
/// # Errors
///
/// Refuses an entry without `=`, an empty key or value, a key that is not a
/// lowercase word, a duplicate key, a value past [`MAX_TEXT`], and more than
/// [`MAX_FIELDS`] entries.
pub fn parse_fields(values: &[String], what: &str) -> Result<BTreeMap<String, String>> {
    ensure!(
        values.len() <= MAX_FIELDS,
        "at most {MAX_FIELDS} {what} entries are kept per stage, {} were given",
        values.len()
    );
    let mut fields = BTreeMap::new();
    for value in values {
        let (key, entry) = value
            .split_once('=')
            .with_context(|| format!("`{value}` is not a `KEY=VALUE` {what} entry"))?;
        ensure!(
            is_field_key(key),
            "`{key}` is not a lowercase `KEY=VALUE` {what} name"
        );
        ensure!(!entry.is_empty(), "`{key}` has an empty {what} value");
        ensure!(
            entry.chars().count() <= MAX_TEXT,
            "`{key}` has a {what} value longer than {MAX_TEXT} characters"
        );
        ensure!(
            fields.insert(key.to_owned(), entry.to_owned()).is_none(),
            "`{key}` is given twice in the {what} entries"
        );
    }
    Ok(fields)
}

/// True for a 40-character lowercase hexadecimal commit.
#[must_use]
pub fn is_sha(value: &str) -> bool {
    value.len() == 40 && value.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

/// True for `sha256:<64 hex>` and for a bare 64-character SHA-256 digest.
#[must_use]
pub fn is_digest(value: &str) -> bool {
    let body = value.strip_prefix("sha256:").unwrap_or(value);
    if value.starts_with("sha256:") {
        body.len() == 64 && body.chars().all(|c| c.is_ascii_hexdigit())
    } else {
        value.len() == 64 && value.chars().all(|c| c.is_ascii_hexdigit())
    }
}

/// True for a `vMAJOR.MINOR.PATCH` release tag.
#[must_use]
pub fn is_tag(value: &str) -> bool {
    value.strip_prefix(TAG_PREFIX).is_some_and(is_version)
}

/// True for a `owner/repo` repository identity.
#[must_use]
pub fn is_repository(value: &str) -> bool {
    let mut parts = value.split('/');
    matches!(
        (parts.next(), parts.next(), parts.next()),
        (Some(owner), Some(name), None)
            if !owner.is_empty()
                && !name.is_empty()
                && owner
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    )
}

pub(super) fn is_field_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.'))
}

pub(super) fn validate_time(stage: &str, field: &str, value: Option<&str>) -> Result<()> {
    if let Some(value) = value {
        ensure!(
            is_timestamp(value),
            "stage `{stage}` records {field}={value}, which is not an RFC 3339 UTC timestamp"
        );
    }
    Ok(())
}

/// True for `YYYY-MM-DDTHH:MM:SSZ`, with an optional fractional part.
pub(super) fn is_timestamp(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 20 {
        return false;
    }
    let digits = |range: std::ops::Range<usize>| {
        bytes
            .get(range)
            .is_some_and(|slice| slice.iter().all(u8::is_ascii_digit))
    };
    let endings = value.ends_with('Z')
        && bytes.get(10) == Some(&b'T')
        && bytes.get(13) == Some(&b':')
        && bytes.get(16) == Some(&b':')
        && bytes.get(4) == Some(&b'-')
        && bytes.get(7) == Some(&b'-');
    if !(endings
        && digits(0..4)
        && digits(5..7)
        && digits(8..10)
        && digits(11..13)
        && digits(14..16)
        && digits(17..19))
    {
        return false;
    }
    let tail = &value[19..value.len() - 1];
    tail.is_empty()
        || tail.strip_prefix('.').is_some_and(|fraction| {
            !fraction.is_empty() && fraction.bytes().all(|b| b.is_ascii_digit())
        })
}
