//! SSRF guard for the configured upstream.
//!
//! The checks run twice on purpose: at startup on the text, and at connect time
//! on the addresses a hostname resolves to (see
//! [`crate::resolver::GuardedResolver`]), because a name that merely *resolves*
//! to a metadata address must be refused before a connection is made.

#![forbid(unsafe_code)]

use crate::ProxyConfig;
use crate::error::Result;

/// SSRF guard: `Ok` only when the configured upstream is safe to call.
///
/// Rules (checked at construction, fail-closed):
/// - link-local/metadata addresses (`169.254.0.0/16`, `metadata.google.internal`,
///   `IPv6` `fe80::/10`) are always rejected;
/// - loopback/private hosts require `allow_private_upstreams = true`;
/// - when `upstream_allowlist` is non-empty the host must match exactly.
///
/// # Errors
///
/// Returns `GuardianError::Config` when the upstream is missing, is not an
/// http(s) URL, or is denied by a rule.
pub fn validate_upstream(config: &ProxyConfig) -> Result<()> {
    let host = upstream_host(&config.upstream).ok_or_else(|| {
        crate::error::GuardianError::Config(format!(
            "upstream '{}' is not an http(s) URL",
            config.upstream
        ))
    })?;
    let host_lower = normalize_host_literal(&host.to_ascii_lowercase());
    if is_always_denied(&host_lower) {
        return Err(crate::error::GuardianError::Config(format!(
            "upstream host '{host}' is link-local/metadata/shared-address and always denied"
        )));
    }
    if !config.allow_private_upstreams && is_private_or_loopback(&host_lower) {
        return Err(crate::error::GuardianError::Config(format!(
            "upstream host '{host}' is private/loopback; set allow_private_upstreams=true to permit it"
        )));
    }
    if !config.upstream_allowlist.is_empty()
        && !config
            .upstream_allowlist
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(&host_lower))
    {
        return Err(crate::error::GuardianError::Config(format!(
            "upstream host '{host}' is not in upstream_allowlist"
        )));
    }
    Ok(())
}

/// Extracts the host the HTTP client will actually dial.
///
/// Parsed with the same WHATWG parser `reqwest` uses, so separators the client
/// honours (`\`, stripped tabs/newlines, percent-encoded hosts, userinfo) can
/// never make the guard and the connection disagree about the host.
pub(crate) fn upstream_host(upstream: &str) -> Option<String> {
    let url = reqwest::Url::parse(upstream).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?;
    Some(
        host.trim_start_matches('[')
            .trim_end_matches(']')
            .to_owned(),
    )
}

/// Rewrites a host literal to the address that will actually be dialled so the
/// range checks cannot be bypassed by alternate spellings: an IPv4-mapped IPv6
/// host (`::ffff:169.254.169.254`) becomes its embedded dotted IPv4 form, the
/// unspecified address (`::`) becomes `0.0.0.0`, any other IPv6 host becomes its
/// own canonical text (`0:0:0:0:0:0:0:1` → `::1`), and a WHATWG-style IPv4
/// literal (`0x7f000001`, `2130706433`, `017700000001`, each with or without one
/// trailing dot) becomes a dotted quad. Non-literals pass through unchanged, so
/// hostnames keep the textual checks.
pub(crate) fn normalize_host_literal(host: &str) -> String {
    if let Ok(v6) = host.parse::<std::net::Ipv6Addr>() {
        if let Some(v4) = v6.to_ipv4_mapped() {
            return v4.to_string();
        }
        if v6.is_unspecified() {
            return "0.0.0.0".to_string();
        }
        // Canonical text, not the caller's spelling: the range checks compare
        // `::1` and `fc00::`/`fe80::` prefixes as strings, so an expanded or
        // zero-padded IPv6 would slip past a check it satisfies.
        return v6.to_string();
    }
    match parse_ipv4_literal(host) {
        Some(octets) => std::net::Ipv4Addr::from(octets).to_string(),
        None => host.to_string(),
    }
}

/// Parses a WHATWG-style IPv4 literal — decimal, octal (`0NNN`), or hex
/// (`0xNN`) with one to four dot-separated parts — into its four octets.
///
/// The URL stack folds these alternate spellings to a dotted quad at connect
/// time, so the range checks must see the same value; otherwise
/// `http://0x7f000001/` would reach loopback while the guard saw a hostname.
/// Returns `None` when the input is not an IPv4 literal.
pub(crate) fn parse_ipv4_literal(host: &str) -> Option<[u8; 4]> {
    if host.is_empty() {
        return None;
    }
    // WHATWG "is an IPv4 address" drops exactly one trailing dot before it
    // splits on `.`, so `0x7f000001.` dials 127.0.0.1 and must parse as it.
    // Interior empty parts (`1..2`) are still rejected below.
    let host = host.strip_suffix('.').unwrap_or(host);
    if host.is_empty() {
        return None;
    }
    let mut numbers: Vec<u64> = Vec::new();
    for part in host.split('.') {
        let (radix, digits) =
            if part.len() > 2 && (part.starts_with("0x") || part.starts_with("0X")) {
                (16u32, &part[2..])
            } else if part.len() > 1 && part.starts_with('0') {
                (8u32, &part[1..])
            } else {
                (10u32, part)
            };
        if digits.is_empty() {
            return None;
        }
        numbers.push(u64::from_str_radix(digits, radix).ok()?);
    }
    if numbers.len() > 4 {
        return None;
    }
    let last = numbers.pop()?;
    // Every leading part is one octet; the final part fills the remainder.
    if numbers.iter().any(|&n| n > 255) || last >= 1u64 << (8 * (4 - numbers.len())) {
        return None;
    }
    let mut ipv4 = last;
    for (i, &n) in numbers.iter().enumerate() {
        ipv4 += n << (8 * (3 - i));
    }
    Some([
        ((ipv4 >> 24) & 0xff) as u8,
        ((ipv4 >> 16) & 0xff) as u8,
        ((ipv4 >> 8) & 0xff) as u8,
        (ipv4 & 0xff) as u8,
    ])
}

/// Ranges that are never valid upstreams, whatever the private opt-in says:
/// IPv4/IPv6 link-local, the cloud metadata aliases, and IPv4 shared-address
/// space.
pub(crate) fn is_always_denied(host: &str) -> bool {
    // IPv4 link-local (169.254.0.0/16), the cloud metadata aliases, and the
    // IPv4 shared-address space (100.64.0.0/10, RFC 6598). The shared range is
    // not publicly routable and Alibaba Cloud serves instance metadata at
    // 100.100.100.200 inside it, so it belongs with the metadata ranges rather
    // than behind `allow_private_upstreams` — that flag exists for legitimate
    // private upstreams, and granting it must not re-open metadata.
    if host.starts_with("169.254.")
        || host == "metadata.google.internal"
        || is_ipv4_shared_address(host)
    {
        return true;
    }
    // Typed /10 check first: it covers every spelling of a link-local address
    // (`fe80:0:0:0:0:0:0:1` as much as `fe80::1`) instead of trusting how the
    // caller wrote it.
    if host
        .parse::<std::net::Ipv6Addr>()
        .is_ok_and(|v6| v6.is_unicast_link_local())
    {
        return true;
    }
    // IPv6 link-local (fe80::/10), decided on the parsed address so an
    // uncompressed spelling of the same address is judged as the range it is
    // in, and the deprecated site-local prefixes (fec0:/fed0:), which have no
    // `std` predicate. The host is lowercased before this check.
    host.starts_with("fe80:") || host.starts_with("fec0:") || host.starts_with("fed0:")
}

/// IPv4 shared-address space, `100.64.0.0/10` (RFC 6598): first octet 100,
/// second octet 64–127.
///
/// Decided on the normalized dotted quad, so the alternate spellings that fold
/// to one (`0x64400001`) are judged as the range they are actually in.
fn is_ipv4_shared_address(host: &str) -> bool {
    let Some(rest) = host.strip_prefix("100.") else {
        return false;
    };
    rest.split('.')
        .next()
        .and_then(|second| second.parse::<u8>().ok())
        .is_some_and(|second| (64..=127).contains(&second))
}

/// Loopback, private, and unique-local ranges; allowed only with an opt-in.
pub(crate) fn is_private_or_loopback(host: &str) -> bool {
    if host == "localhost" || host == "::1" || host == "0.0.0.0" {
        return true;
    }
    if host.starts_with("127.") || host.starts_with("10.") || host.starts_with("192.168.") {
        return true;
    }
    if let Some(second) = host
        .strip_prefix("172.")
        .and_then(|rest| rest.split('.').next())
        .and_then(|octet| octet.parse::<u8>().ok())
    {
        return (16..=31).contains(&second);
    }
    // IPv6 unique-local (fc00::/7) and loopback, decided on the parsed address
    // for the same reason `is_always_denied` gives: a prefix match on text only
    // sees the one spelling the caller happened to write.
    if let Ok(v6) = host.parse::<std::net::Ipv6Addr>() {
        return v6.is_loopback() || v6.is_unique_local();
    }
    host.starts_with("fc") || host.starts_with("fd")
}
