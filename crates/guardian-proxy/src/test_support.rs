//! Shared fixtures for transport tests.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Read as _, Write as _};

const CHUNK_BYTES: usize = 64 * 1024;
const REQUEST_PEEK_BYTES: usize = 4096;

/// Serves one chunked response that never ends and has no `Content-Length`.
///
/// Returns the upstream URL and a handle yielding how many body bytes were
/// written before the peer hung up, so a test can tell a capped read from one
/// that drains the stream.
pub(crate) fn spawn_endless_upstream() -> (String, std::thread::JoinHandle<usize>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut request = [0u8; REQUEST_PEEK_BYTES];
        let _ = stream.read(&mut request);
        let head = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ntransfer-encoding: chunked\r\n\r\n";
        if stream.write_all(head.as_bytes()).is_err() {
            return 0;
        }
        let chunk = vec![b'a'; CHUNK_BYTES];
        let size_line = format!("{CHUNK_BYTES:x}\r\n");
        let mut written = 0;
        while stream
            .write_all(size_line.as_bytes())
            .and_then(|()| stream.write_all(&chunk))
            .and_then(|()| stream.write_all(b"\r\n"))
            .is_ok()
        {
            written += CHUNK_BYTES;
        }
        written
    });
    (url, handle)
}
