//! Client-facing error text, and the server-side log that keeps the detail.
//!
//! Anything an upstream, the mediator or the HTTP stack says about a failure
//! can carry internal addresses, file paths or credentials, so clients get a
//! fixed phrase and operators get the detail on stderr.

#![forbid(unsafe_code)]

use std::fmt::Display;

/// Governance never initialized (the cause was logged at startup).
pub(crate) const GOVERNANCE_UNAVAILABLE: &str = "governance unavailable";
/// The mediator returned an error instead of a decision.
pub(crate) const MEDIATOR_ERROR: &str = "mediator error";
/// The upstream could not be reached.
pub(crate) const UPSTREAM_UNREACHABLE: &str = "upstream unreachable";
/// The upstream response body could not be read.
pub(crate) const UPSTREAM_READ_FAILED: &str = "upstream read failed";
/// The upstream answered a JSON-RPC request with an error.
#[cfg(feature = "mcp-surface")]
pub(crate) const UPSTREAM_ERROR: &str = "upstream error";
/// The upstream replied without answering the request that was sent.
#[cfg(feature = "mcp-surface")]
pub(crate) const UPSTREAM_REPLY_MISMATCH: &str = "upstream reply does not answer this request";
/// An internal step failed (serialization, malformed upstream result).
#[cfg(feature = "mcp-surface")]
pub(crate) const INTERNAL_ERROR: &str = "internal error";

/// Formats the operator log line.
///
/// The detail is escaped so an upstream-controlled message cannot forge extra
/// log lines with embedded newlines or control characters.
fn log_line(what: &str, detail: impl Display) -> String {
    format!(
        "guardian-proxy: {what}: {}",
        detail.to_string().escape_debug()
    )
}

/// Logs `detail` for operators on stderr.
pub(crate) fn log_detail(what: &str, detail: impl Display) {
    eprintln!("{}", log_line(what, detail));
}

/// Renders a transport error with its cause chain and without its URL.
///
/// `reqwest` embeds the request URL in its message, and a configured upstream
/// may carry credentials in it, so the URL is dropped before anything is logged.
pub(crate) fn transport_detail(error: reqwest::Error) -> String {
    let error = error.without_url();
    let mut text = error.to_string();
    let mut source = std::error::Error::source(&error);
    while let Some(next) = source {
        text.push_str(": ");
        text.push_str(&next.to_string());
        source = next.source();
    }
    text
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::{log_line, transport_detail};

    #[test]
    fn log_line_escapes_newlines_and_control_characters() {
        let line = log_line(
            "upstream error",
            "boom\nguardian-proxy: ALERT: forged\u{1b}[31m",
        );
        assert!(!line.contains('\n'), "{line}");
        assert!(!line.contains('\u{1b}'), "{line}");
        assert!(
            line.starts_with("guardian-proxy: upstream error: boom"),
            "{line}"
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn transport_detail_drops_the_url_and_keeps_the_cause() {
        // Port 1 on loopback refuses without a privileged listener, and unlike
        // a released ephemeral port (`bind("127.0.0.1:0")` then drop) it cannot
        // be reclaimed by any process or sibling test between the release and
        // the connect — a race that made this assertion a coin flip under two
        // concurrent verifies (measured 2026-12-05).
        //
        // The scheme is irrelevant here because the connection is refused
        // before any handshake, and `https` keeps the fixture honest: a
        // cleartext URL literal is what `rust/non-https-url` reports, and the
        // test is about error rendering, not about choosing a transport.
        let url = "https://user:s3cret@127.0.0.1:1/private/path".to_owned();
        let error = reqwest::Client::new()
            .get(url)
            .send()
            .await
            .expect_err("loopback port 1 must refuse the connection");
        let text = transport_detail(error);
        assert!(!text.contains("s3cret"), "{text}");
        assert!(!text.contains("/private/path"), "{text}");
        assert!(text.to_lowercase().contains("connect"), "{text}");
    }
}
