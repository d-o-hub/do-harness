//! `do-harness helpers privacy`: shipped templates and skills must not carry a
//! real contact address, natively.
//!
//! Port of `scripts/check-privacy.sh` (#684). The shipped surface — the
//! `init` templates, the skills tree, and `AGENTS.md` — reaches every adopter
//! verbatim, so an email address in it would republish somebody's contact
//! details. RFC 2606 reserves the example and local domains, and a bracketed
//! placeholder (`<domain>`, `{domain}`) is a fill-me-in marker, so neither is a
//! finding.
//!
//! Exit contract, identical to the script: a finding prints
//! `path:line: real or non-example email address '<address>' found`, the run
//! ends with a `FINDINGS: <n>` marker, and findings exit 1. A root that cannot
//! be walked exits 2 and prints no marker, so a discovery failure can never
//! read as a clean scan.

use std::path::{Path, PathBuf};

use crate::helpers::HelperError;

/// Shipped paths that reach an adopter verbatim.
const SCANNED: [&str; 3] = ["crates/do-harness/templates", ".agents/skills", "AGENTS.md"];

/// Domains RFC 2606 reserves for documentation and testing, plus the local
/// names the context allows.
const ALLOWED_DOMAINS: [&str; 6] = [
    "example.com",
    "example.net",
    "example.org",
    "example.test",
    "invalid",
    "localhost",
];

/// Bytes the local part of an address may use.
fn is_local(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'%' | b'+' | b'-')
}

/// Bytes the domain part of an address may use.
fn is_domain(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-')
}

/// The address that starts at the `@` in `line`, if the text there is one.
///
/// Mirrors the reference pattern `([a-zA-Z0-9._%+-]+)@([a-zA-Z0-9.-]+\.[a-zA-Z]{2,})`:
/// the domain run is taken maximally and then trimmed back to its last dot that
/// leaves at least two letters, so `a.b1.c` — where no dot leaves a top-level
/// label of letters — is not an address.
fn address_at(line: &[u8], at: usize) -> Option<String> {
    let mut start = at;
    while start > 0 && is_local(line[start - 1]) {
        start -= 1;
    }
    if start == at {
        return None;
    }
    let mut end = at + 1;
    while end < line.len() && is_domain(line[end]) {
        end += 1;
    }
    let domain = &line[at + 1..end];
    let last = domain.iter().rposition(|byte| *byte == b'.')?;
    let suffix = &domain[last + 1..];
    if suffix.len() < 2 || !suffix.iter().all(u8::is_ascii_alphabetic) {
        return None;
    }
    let address = std::str::from_utf8(&line[start..end]).ok()?;
    Some(address.to_string())
}

/// Whether `domain` is a documented placeholder rather than a real host.
fn is_placeholder(domain: &str, address: &str) -> bool {
    let domain = domain.to_ascii_lowercase();
    if ALLOWED_DOMAINS.contains(&domain.as_str()) {
        return true;
    }
    if ALLOWED_DOMAINS
        .iter()
        .any(|allowed| domain.ends_with(&format!(".{allowed}")))
    {
        return true;
    }
    address.contains(['<', '>', '{', '}'])
}

/// Every non-placeholder address on `line`, with its domain.
fn addresses_in(line: &str) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut found = Vec::new();
    for at in 0..bytes.len() {
        if bytes[at] != b'@' {
            continue;
        }
        let Some(address) = address_at(bytes, at) else {
            continue;
        };
        let domain = address.split_once('@').map_or("", |(_, domain)| domain);
        if !is_placeholder(domain, &address) && !found.contains(&address) {
            found.push(address);
        }
    }
    found
}

/// Files under `root` in a deterministic order, following the script's walk.
fn shipped_files(root: &Path) -> Result<Vec<PathBuf>, HelperError> {
    let mut files = Vec::new();
    for relative in SCANNED {
        let target = root.join(relative);
        if target.is_file() {
            files.push(target);
        } else if target.is_dir() {
            let mut stack = vec![target];
            while let Some(directory) = stack.pop() {
                let entries = std::fs::read_dir(&directory).map_err(|error| {
                    HelperError::Usage(format!(
                        "error: cannot read {}: {error}",
                        directory.display()
                    ))
                })?;
                for entry in entries {
                    let path = entry
                        .map_err(|error| {
                            HelperError::Usage(format!(
                                "error: cannot read {}: {error}",
                                directory.display()
                            ))
                        })?
                        .path();
                    if path.is_dir() {
                        stack.push(path);
                    } else {
                        files.push(path);
                    }
                }
            }
        }
    }
    files.sort();
    Ok(files)
}

/// Scans the shipped paths under `root` and prints findings plus the
/// `FINDINGS:` marker.
///
/// # Errors
///
/// `HelperError::Violation` when an address is found, and `HelperError::Usage`
/// when the root cannot be walked or a shipped file cannot be read.
pub fn run(root: &Path) -> Result<(), HelperError> {
    if !root.is_dir() {
        return Err(HelperError::Usage(format!(
            "error: {} is not a directory",
            root.display()
        )));
    }

    let mut findings = 0usize;
    for path in shipped_files(root)? {
        let bytes = std::fs::read(&path).map_err(|error| {
            HelperError::Usage(format!("error: cannot read {}: {error}", path.display()))
        })?;
        let content = String::from_utf8_lossy(&bytes);
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .display()
            .to_string();
        for (index, line) in content.lines().enumerate() {
            for address in addresses_in(line) {
                println!(
                    "{}:{}: real or non-example email address '{address}' found",
                    relative.replace('\\', "/"),
                    index + 1
                );
                findings += 1;
            }
        }
    }

    println!("FINDINGS: {findings}");
    if findings == 0 {
        return Ok(());
    }
    Err(HelperError::Violation(format!(
        "{findings} non-placeholder email address(es) in the shipped templates, skills, or AGENTS.md"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_real_address_is_a_finding() {
        assert_eq!(
            addresses_in("author: john.doe@realcompany.com"),
            vec!["john.doe@realcompany.com".to_string()]
        );
    }

    #[test]
    fn reserved_domains_and_placeholders_are_allowed() {
        for line in [
            "ops@example.com",
            "ops@sub.example.org",
            "noreply@invalid",
            "dev@localhost",
            "ops@<domain>",
            "ops@{domain}",
            "no address here",
        ] {
            assert!(addresses_in(line).is_empty(), "{line}");
        }
    }

    #[test]
    fn a_bare_at_sign_or_a_short_suffix_is_not_an_address() {
        for line in ["@", "user@", "user@host", "user@host.c", "user@1.2.3com"] {
            assert!(addresses_in(line).is_empty(), "{line}");
        }
    }

    #[test]
    fn two_addresses_on_one_line_are_both_reported() {
        assert_eq!(
            addresses_in("a@one.test b@two.test").len(),
            2,
            "example.test is reserved, so neither is a finding"
        );
        let found = addresses_in("a@one.dev b@two.dev");
        assert_eq!(
            found,
            vec!["a@one.dev".to_string(), "b@two.dev".to_string()]
        );
    }
}
