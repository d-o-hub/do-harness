//! Output that survives a sink which refuses a write.
//!
//! `println!` and `eprintln!` panic when the write fails, and a write can fail
//! for reasons that are not this tool's fault: the reader went away (`EPIPE`),
//! or the sink is a pipe opened non-blocking whose reader is momentarily behind,
//! so the write returns `EAGAIN` — "Resource temporarily unavailable", os error
//! 11 (issue #899: a verification report aborted with exit 101 and a backtrace
//! because stderr was not writable at that instant, and the panic hook then filed
//! the abort as an internal defect).
//!
//! `EAGAIN` is transient: the reader drains and the next write succeeds. The
//! honest response is therefore a bounded retry, and after that silence. A
//! report that cannot be delivered must not change the command's own verdict, and
//! it is never an internal defect to be filed.

use std::io::{ErrorKind, Write};

/// Write attempts one line gets before the sink is treated as gone.
///
/// A reader that is merely behind drains within microseconds, so a small bound
/// covers the transient case; a sink that is still refusing after it is not
/// coming back, and blocking the command on it would be worse than losing a line.
const ATTEMPTS: usize = 8;

/// Delay between attempts, in milliseconds.
const BACKOFF_MS: u64 = 2;

/// Writes a line to stdout, retrying a transient refusal and never panicking.
///
/// The parameter is generic so a caller passes a `String` or a `&str` without
/// choosing a borrow, which is what keeps the call sites free of per-type noise.
pub fn out(text: impl AsRef<str>) {
    let mut sink = std::io::stdout().lock();
    let _ = write_line(&mut sink, text.as_ref());
}

/// Writes a line to stderr, retrying a transient refusal and never panicking.
pub fn err(text: impl AsRef<str>) {
    let mut sink = std::io::stderr().lock();
    let _ = write_line(&mut sink, text.as_ref());
}

/// Writes `text` plus a newline, retrying while the sink is momentarily full.
fn write_line(sink: &mut dyn Write, text: &str) -> std::io::Result<()> {
    let mut attempt = 0;
    loop {
        let result = sink
            .write_all(text.as_bytes())
            .and_then(|()| sink.write_all(b"\n"));
        let error = match result {
            Ok(()) => return Ok(()),
            Err(error) => error,
        };
        if !is_transient(&error) || attempt + 1 >= ATTEMPTS {
            return Err(error);
        }
        attempt += 1;
        std::thread::sleep(std::time::Duration::from_millis(BACKOFF_MS));
    }
}

/// Whether a write error is worth retrying rather than treating the sink as gone.
fn is_transient(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock)
}

/// Whether a panic message is a write the sink refused.
///
/// Two causes reach the panic boundary. The reader went away —
/// `failed printing to stdout: Broken pipe (os error 32)` — or the sink is
/// non-blocking and full: `failed printing to stderr: Resource temporarily
/// unavailable (os error 11)`, the shape in #899. Both describe the sink's
/// state, not a defect in the command that was run, so neither earns a backtrace
/// and neither is filed as an internal failure.
///
/// The match is positive on both parts: a message that merely mentions a pipe,
/// or a write that fails for another reason (a full disk, say), keeps its normal
/// abort behaviour and its report.
#[must_use]
pub fn is_refusing_sink_message(message: &str) -> bool {
    let refused = message.contains("Broken pipe")
        || message.contains("Resource temporarily unavailable")
        || message.contains("os error 11");
    refused && (message.contains("failed printing to") || message.contains("failed to write"))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    /// A sink that refuses the first `refusals` writes, then accepts them.
    struct Refusing {
        refusals: usize,
        written: Vec<u8>,
    }

    impl Write for Refusing {
        fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
            if self.refusals > 0 {
                self.refusals -= 1;
                return Err(std::io::Error::from(ErrorKind::WouldBlock));
            }
            self.written.extend_from_slice(buffer);
            Ok(buffer.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_momentarily_full_sink_still_receives_the_line() {
        let mut sink = Refusing {
            refusals: 3,
            written: Vec::new(),
        };
        write_line(&mut sink, "PASS  fmt").unwrap();
        assert_eq!(sink.written, b"PASS  fmt\n");
    }

    #[test]
    fn an_interrupted_write_is_retried_too() {
        struct InterruptedOnce(bool, Vec<u8>);
        impl Write for InterruptedOnce {
            fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
                if self.0 {
                    self.0 = false;
                    return Err(std::io::Error::from(ErrorKind::Interrupted));
                }
                self.1.extend_from_slice(buffer);
                Ok(buffer.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut sink = InterruptedOnce(true, Vec::new());
        write_line(&mut sink, "FAIL  clippy").unwrap();
        assert_eq!(sink.1, b"FAIL  clippy\n");
    }

    #[test]
    fn a_sink_that_never_accepts_gives_up_without_panicking() {
        let mut sink = Refusing {
            refusals: usize::MAX,
            written: Vec::new(),
        };
        let error = write_line(&mut sink, "unwritable").expect_err("must report the refusal");
        assert_eq!(error.kind(), ErrorKind::WouldBlock);
    }

    #[test]
    fn a_failed_write_for_another_reason_is_not_retried() {
        struct Broken(bool);
        impl Write for Broken {
            fn write(&mut self, _buffer: &[u8]) -> std::io::Result<usize> {
                assert!(!self.0, "a non-transient error must not be retried");
                self.0 = true;
                Err(std::io::Error::from(ErrorKind::StorageFull))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut sink = Broken(false);
        let error = write_line(&mut sink, "full disk").expect_err("must surface the failure");
        assert_eq!(error.kind(), ErrorKind::StorageFull);
    }

    #[test]
    fn both_refusals_are_recognised_as_the_sink_state() {
        assert!(is_refusing_sink_message(
            "failed printing to stderr: Broken pipe (os error 32)"
        ));
        assert!(is_refusing_sink_message(
            "failed printing to stderr: Resource temporarily unavailable (os error 11)"
        ));
        // The clap_complete shape carries the message, and that message is what
        // names the cause: `Os { code: 11 }` alone says nothing about the sink.
        assert!(is_refusing_sink_message(
            "failed to write completion file: Os { code: 11, kind: WouldBlock, \
             message: \"Resource temporarily unavailable\" }"
        ));
        assert!(is_refusing_sink_message(
            "failed to write completion file: Os { code: 32, kind: BrokenPipe, \
             message: \"Broken pipe\" }"
        ));
        assert!(!is_refusing_sink_message(
            "failed printing to stdout: No space left on device (os error 28)"
        ));
        assert!(!is_refusing_sink_message(
            "assertion failed: something else"
        ));
    }
}
