#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Read as _, Write as _};
use std::net::{IpAddr, SocketAddr, TcpListener};

use super::{address_violation, vet_addresses};
use crate::state::upstream_client;

fn ip(text: &str) -> IpAddr {
    text.parse().unwrap()
}

fn socket(text: &str) -> SocketAddr {
    SocketAddr::new(ip(text), 80)
}

#[test]
fn metadata_and_shared_ranges_are_denied_even_with_the_private_opt_in() {
    for text in [
        "169.254.169.254",
        "::ffff:169.254.169.254",
        "100.100.100.200",
        "fe80::1",
    ] {
        for allow_private in [false, true] {
            assert!(
                address_violation(ip(text), allow_private).is_some(),
                "{text} (allow_private={allow_private})"
            );
        }
    }
}

#[test]
fn private_ranges_need_the_opt_in() {
    for text in [
        "127.0.0.1",
        "::1",
        "10.0.0.5",
        "172.16.9.9",
        "192.168.1.1",
        "fd00::1",
        "0.0.0.0",
        "::",
        "::ffff:10.0.0.1",
    ] {
        assert!(address_violation(ip(text), false).is_some(), "{text}");
        assert!(address_violation(ip(text), true).is_none(), "{text}");
    }
}

#[test]
fn public_addresses_pass() {
    for text in ["93.184.216.34", "2606:4700::1111"] {
        assert!(address_violation(ip(text), false).is_none(), "{text}");
    }
}

#[test]
fn one_bad_address_rejects_the_whole_answer() {
    let mixed = vec![socket("93.184.216.34"), socket("169.254.169.254")];
    let error = vet_addresses("rebind.example", mixed, true).unwrap_err();
    assert!(error.contains("169.254.169.254"), "{error}");
    assert!(error.contains("refusing to connect"), "{error}");
}

#[test]
fn an_empty_answer_is_rejected() {
    let error = vet_addresses("gone.example", Vec::new(), true).unwrap_err();
    assert!(error.contains("no addresses"), "{error}");
}

/// Serves one canned response; the handle reports whether anyone connected.
fn spawn_listener() -> (u16, TcpListener) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    (listener.local_addr().unwrap().port(), listener)
}

fn chain(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(next) = source {
        text.push_str(": ");
        text.push_str(&next.to_string());
        source = next.source();
    }
    text
}

/// `localhost` is a name, so it goes through the resolver rather than the
/// literal-IP path: the guard has to refuse it on what it resolves to.
#[tokio::test(flavor = "current_thread")]
async fn client_refuses_a_name_that_resolves_to_loopback_and_never_connects() {
    let (port, listener) = spawn_listener();
    let client = upstream_client(false).unwrap();
    let error = client
        .get(format!("http://localhost:{port}/"))
        .send()
        .await
        .unwrap_err();
    let text = chain(&error);
    assert!(text.contains("refusing to connect"), "{text}");
    let accepted = listener.accept();
    assert!(
        matches!(&accepted, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock),
        "the guard must refuse before any connection is made: {accepted:?}"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn client_dials_a_private_name_when_the_opt_in_is_set() {
    let (port, listener) = spawn_listener();
    listener.set_nonblocking(false).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 1024];
        let _ = stream.read(&mut request);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok")
            .unwrap();
    });
    let client = upstream_client(true).unwrap();
    let body = client
        .get(format!("http://localhost:{port}/"))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert_eq!(body, "ok");
    server.join().unwrap();
}
