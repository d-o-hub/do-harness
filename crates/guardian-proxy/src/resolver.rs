//! Connect-time SSRF guard: vets every address a hostname resolves to.
//!
//! `validate_upstream` only sees the configured text, so a hostname that
//! resolves to a metadata or private address would pass it. This resolver runs
//! on every connection the upstream client makes, and the addresses it returns
//! are the ones dialled, so a later re-resolution cannot swap in a different
//! answer. IP-literal upstreams skip DNS and stay covered by the startup check.

#![forbid(unsafe_code)]

use std::net::{IpAddr, SocketAddr};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

use crate::proxy::{is_always_denied, is_private_or_loopback, normalize_host_literal};

/// Resolver that refuses to hand out addresses the proxy must never dial.
pub(crate) struct GuardedResolver {
    allow_private: bool,
}

impl GuardedResolver {
    pub(crate) fn new(allow_private: bool) -> Self {
        Self { allow_private }
    }
}

/// Why `ip` may not be dialled, or `None` when it may.
///
/// Uses the same range predicates as the startup check, on the normalized
/// address, so an IPv4-mapped IPv6 answer is judged as the IPv4 it dials.
pub(crate) fn address_violation(ip: IpAddr, allow_private: bool) -> Option<&'static str> {
    let host = normalize_host_literal(&ip.to_string());
    if is_always_denied(&host) {
        return Some("link-local/metadata/shared-address");
    }
    if !allow_private && is_private_or_loopback(&host) {
        return Some("private/loopback");
    }
    None
}

/// Accepts `addrs` only when every one of them may be dialled.
///
/// One bad address rejects the whole answer: picking around it would let an
/// attacker-controlled name choose which address the client ends up using.
pub(crate) fn vet_addresses(
    host: &str,
    addrs: Vec<SocketAddr>,
    allow_private: bool,
) -> Result<Vec<SocketAddr>, String> {
    if addrs.is_empty() {
        return Err(format!("upstream host '{host}' resolved to no addresses"));
    }
    for addr in &addrs {
        if let Some(kind) = address_violation(addr.ip(), allow_private) {
            return Err(format!(
                "upstream host '{host}' resolved to {} ({kind}); refusing to connect",
                addr.ip()
            ));
        }
    }
    Ok(addrs)
}

impl Resolve for GuardedResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let allow_private = self.allow_private;
        let host = name.as_str().to_owned();
        Box::pin(async move {
            let addrs: Vec<SocketAddr> =
                tokio::net::lookup_host((host.as_str(), 0)).await?.collect();
            let vetted = vet_addresses(&host, addrs, allow_private)?;
            Ok(Box::new(vetted.into_iter()) as Addrs)
        })
    }
}

#[cfg(test)]
#[path = "resolver_tests.rs"]
mod tests;
