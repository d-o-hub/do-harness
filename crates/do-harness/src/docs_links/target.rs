//! Link-target resolution shared by every gate that resolves a Markdown link.
//!
//! `docs links` holds maintained documents to link correctness and the
//! `skills docs` entry-point rule holds `.agents/skills/*/SKILL.md` to it. Both
//! answer the same question about a destination — is this something outside the
//! checkout, what path does it name, does that path stay inside the repository —
//! so both ask it here. A second copy of this logic would be a second answer,
//! and the first divergence would be a link one gate reports and the other
//! passes.

/// Schemes and prefixes that name something outside the checkout.
const NETWORK_PREFIXES: [&str; 7] = [
    "http://", "https://", "mailto:", "tel:", "ftp://", "data:", "//",
];

/// Whether a destination names something outside this checkout.
///
/// A leading `/` is site-absolute on `GitHub`, not a repository path, so it is
/// skipped with the URL schemes instead of being resolved against the root.
pub fn is_external(url: &str) -> bool {
    NETWORK_PREFIXES
        .iter()
        .any(|prefix| url.to_lowercase().starts_with(prefix))
        || url.starts_with('/')
}

/// Splits a target into a percent-decoded path and fragment, dropping a query.
pub fn split_target(url: &str) -> (String, String) {
    let (before_fragment, fragment) = match url.split_once('#') {
        Some((path, fragment)) => (path, fragment),
        None => (url, ""),
    };
    let path = before_fragment.split('?').next().unwrap_or_default();
    (decode(path), decode(fragment))
}

pub fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok();
            if let Some(byte) = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| value.to_owned())
}

pub fn parent(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((directory, _)) => directory.to_owned(),
        None => String::new(),
    }
}

/// Lexical join plus `.`/`..` resolution, always with forward slashes.
pub fn normalize_join(base: &str, path: &str) -> String {
    let joined = if base.is_empty() {
        path.to_owned()
    } else {
        format!("{base}/{path}")
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            // A `..` that has nothing left to consume stays in the result: it
            // is a real escape, not something to drop silently.
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// True when a lexically normalized relative path leaves the root.
pub fn escapes_root(rel: &str) -> bool {
    rel == ".." || rel.starts_with("../")
}
