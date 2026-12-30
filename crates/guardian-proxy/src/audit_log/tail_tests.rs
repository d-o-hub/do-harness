#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::Cell;
use std::io::{Read, Seek, SeekFrom};
use std::rc::Rc;

use super::tail::{TAIL_BLOCK, Tail, read_tail};
use super::*;
use crate::{ForwardDecision, McpLikeToolCall};
use serde_json::json;

/// The whole-file parser the tail read replaced, kept as the reference the
/// backwards scan must agree with on every fixture.
fn reference_tail(content: &str) -> (u64, String) {
    match content.lines().rev().find(|line| !line.trim().is_empty()) {
        Some(line) => {
            let record: AuditRecord = serde_json::from_str(line).expect("reference parse");
            (record.seq + 1, record.chain_hash)
        }
        None => (1, "GENESIS".to_string()),
    }
}

/// Appends `count` records to a fresh log and returns its lines.
fn record_lines(count: usize) -> Vec<String> {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let mut log = AuditLog::open(&path).expect("open");
    for index in 0..count {
        let call = McpLikeToolCall::new("data.read", Some(json!({"index": index})));
        log.append(&call, &ForwardDecision::Allow, None, None)
            .expect("append");
    }
    std::fs::read_to_string(&path)
        .expect("read")
        .lines()
        .map(str::to_string)
        .collect()
}

fn scan(content: &str) -> Tail {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    std::fs::write(&path, content).expect("write");
    let mut file = std::fs::File::open(&path).expect("open");
    read_tail(&mut file, &path).expect("scan")
}

/// The scan agrees with the whole-file parser on every shape the log has.
#[test]
fn test_tail_matches_reference_parser() {
    let first = record_lines(1);
    let several = record_lines(4);
    let unicode = {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("audit.jsonl");
        let mut log = AuditLog::open(&path).expect("open");
        let call = McpLikeToolCall::new(
            "\u{5de5}\u{5177}.\u{8bfb}\u{53d6}",
            Some(json!({"p\u{e4}d": "stra\u{df}e"})),
        );
        log.append(&call, &ForwardDecision::Allow, None, None)
            .expect("append");
        std::fs::read_to_string(&path).expect("read")
    };
    let large = {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("audit.jsonl");
        let mut log = AuditLog::open(&path).expect("open");
        let padding = "x".repeat(TAIL_BLOCK * 2);
        let call = McpLikeToolCall::new("data.read", Some(json!({ "pad": padding })));
        log.append(&call, &ForwardDecision::Allow, None, None)
            .expect("append");
        std::fs::read_to_string(&path).expect("read")
    };

    let fixtures: Vec<String> = vec![
        String::new(),
        "\n".to_string(),
        "\n\n\n".to_string(),
        "\r\n \t\n".to_string(),
        format!("{}\n", first[0]),
        several.join("\n") + "\n",
        several.join("\n"),
        format!("{}\n\n  \n", several.join("\n")),
        format!("{}\n  ", several.join("\n")),
        several.join("\r\n") + "\r\n",
        unicode,
        large,
    ];

    for content in fixtures {
        let recovered = scan(&content);
        let (next_seq, prev_hash) = reference_tail(&content);
        assert_eq!(recovered.next_seq, next_seq, "next_seq: {content:?}");
        assert_eq!(recovered.prev_hash, prev_hash, "prev_hash: {content:?}");
    }
}

/// A malformed, truncated or incomplete final record is an error; the scan
/// never falls back to the older valid record above it.
#[test]
fn test_tail_rejects_malformed_tail() {
    let several = record_lines(3);
    let prefix = several.join("\n");
    let truncated = several[2][..several[2].len() / 2].to_string();
    let fixtures = vec![
        format!("{prefix}\n{{}}"),
        format!("{prefix}\n{truncated}"),
        format!("{prefix}\nnot json"),
        format!("{prefix}\n{{\"seq\":4,"),
        "{}".to_string(),
    ];

    for content in fixtures {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("audit.jsonl");
        std::fs::write(&path, &content).expect("write");
        let mut file = std::fs::File::open(&path).expect("open");
        assert!(
            read_tail(&mut file, &path).is_err(),
            "malformed tail accepted: {content:?}"
        );
    }
}

/// A record whose UTF-8 bytes straddle a block boundary decodes only after the
/// bytes are reassembled.
#[test]
fn test_tail_reassembles_split_multibyte_boundary() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let mut log = AuditLog::open(&path).expect("open");
    let call = McpLikeToolCall::new("工具.读取", Some(json!({"k": "v"})));
    log.append(&call, &ForwardDecision::Allow, None, None)
        .expect("append");
    let line = std::fs::read_to_string(&path).expect("read");
    let line = line.trim_end_matches('\n');
    let offset = line.find('工').expect("multibyte marker");
    let marker = '工'.len_utf8();

    for shift in 0..marker {
        let split = TAIL_BLOCK - shift;
        let padding = split.saturating_sub(offset);
        let content = format!("{}{}\n", " ".repeat(padding), line);
        let recovered = scan(&content);
        let expected: AuditRecord = serde_json::from_str(line).expect("record");
        assert_eq!(recovered.next_seq, expected.seq + 1, "shift {shift}");
        assert_eq!(recovered.prev_hash, expected.chain_hash, "shift {shift}");
    }
}

/// The separator flag follows the file's last byte, whatever the whitespace.
#[test]
fn test_tail_reports_missing_line_terminator() {
    let lines = record_lines(2);
    let with_newline = format!("{}\n", lines.join("\n"));
    assert!(!scan(&with_newline).needs_separator);

    let without_newline = lines.join("\n");
    assert!(scan(&without_newline).needs_separator);

    let blanks_after = format!("{}\n  ", lines.join("\n"));
    assert!(scan(&blanks_after).needs_separator);

    assert!(!scan("").needs_separator);
}

/// An append onto a record with no terminator writes the separator first, so
/// two JSON objects never share a line and the chain still verifies.
#[test]
fn test_append_terminates_unterminated_tail() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let mut log = AuditLog::open(&path).expect("open");
    let call = McpLikeToolCall::new("data.read", None);
    log.append(&call, &ForwardDecision::Allow, None, None)
        .expect("append");
    let trimmed = std::fs::read_to_string(&path)
        .expect("read")
        .trim_end_matches('\n')
        .to_string();
    std::fs::write(&path, &trimmed).expect("write");

    let mut log = AuditLog::open(&path).expect("reopen");
    let second = log
        .append(&call, &ForwardDecision::Allow, None, None)
        .expect("append");
    assert_eq!(second.seq, 2);
    let content = std::fs::read_to_string(&path).expect("read");
    assert_eq!(content.lines().filter(|l| !l.trim().is_empty()).count(), 2);
    AuditLog::verify(&path).expect("chain verifies");
}

/// A truncated or malformed final record fails the append and leaves the file
/// byte-identical: the scan never appends past an older valid record.
#[test]
fn test_failed_tail_read_leaves_file_unchanged() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let mut log = AuditLog::open(&path).expect("open");
    let call = McpLikeToolCall::new("data.read", None);
    log.append(&call, &ForwardDecision::Allow, None, None)
        .expect("append");

    let mut corruptions = vec![
        std::fs::read_to_string(&path)
            .expect("read")
            .trim_end()
            .to_string(),
        format!(
            "{}\n{{\"seq\":2,\"prev_hash\":\"GENESIS\"",
            std::fs::read_to_string(&path).expect("read").trim_end()
        ),
        format!(
            "{}\nnot json",
            std::fs::read_to_string(&path).expect("read").trim_end()
        ),
    ];
    corruptions[0] = corruptions[0].trim_end_matches('}').to_string();

    for corruption in corruptions {
        std::fs::write(&path, &corruption).expect("write");
        let before = std::fs::read(&path).expect("read");
        let err = log
            .append(&call, &ForwardDecision::Allow, None, None)
            .expect_err("malformed tail must fail the append");
        assert!(
            err.to_string().contains("serialization"),
            "unexpected error: {err}"
        );
        assert_eq!(std::fs::read(&path).expect("read"), before);
    }
}

/// Two independent handles share the chain when records straddle block
/// boundaries: the second re-reads the tail rather than trusting its cache.
#[test]
fn test_two_writers_across_block_boundaries() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let mut first = AuditLog::open(&path).expect("first");
    let mut second = AuditLog::open(&path).expect("second");
    let padding = "y".repeat(TAIL_BLOCK / 3);

    for index in 0..8u64 {
        let call = McpLikeToolCall::new("data.read", Some(json!({ "pad": padding })));
        let log = if index % 2 == 0 {
            &mut first
        } else {
            &mut second
        };
        let record = log
            .append(&call, &ForwardDecision::Allow, None, None)
            .expect("append");
        assert_eq!(record.seq, index + 1);
    }

    AuditLog::verify(&path).expect("chain intact");
    let content = std::fs::read_to_string(&path).expect("read");
    let records: Vec<AuditRecord> = content
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("record"))
        .collect();
    assert_eq!(records.len(), 8);
    for (index, pair) in records.windows(2).enumerate() {
        assert_eq!(pair[1].seq, pair[0].seq + 1);
        assert_eq!(pair[1].prev_hash, pair[0].chain_hash);
        assert_eq!(pair[1].seq, index as u64 + 2);
    }
    assert_eq!(AuditLog::open(&path).expect("reopen").next_seq(), 9);
}

struct Counting<R> {
    inner: R,
    bytes: Rc<Cell<usize>>,
}

impl<R: Read> Read for Counting<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.inner.read(buf)?;
        self.bytes.set(self.bytes.get() + read);
        Ok(read)
    }
}

impl<R: Seek> Seek for Counting<R> {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(pos)
    }
}

fn counted_scan(path: &Path) -> usize {
    let counter = Rc::new(Cell::new(0));
    let mut reader = Counting {
        inner: std::fs::File::open(path).expect("open"),
        bytes: Rc::clone(&counter),
    };
    read_tail(&mut reader, path).expect("scan");
    counter.get()
}

/// Reads stay proportional to the final record and one block; the prefix grows
/// hundredfold without changing them, which the previous full scan — the
/// control below — could not do.
#[test]
fn test_tail_reads_do_not_grow_with_the_prefix() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let mut log = AuditLog::open(&path).expect("open");
    let call = McpLikeToolCall::new("data.read", Some(json!({"final": true})));
    log.append(&call, &ForwardDecision::Allow, None, None)
        .expect("append");
    let record = std::fs::read_to_string(&path).expect("read");
    let bound = record.len() + TAIL_BLOCK;

    let filler_line = "{\"filler\":\"0000000000000000000000000000000000\"}\n";
    let grow = |repeats: usize| {
        let mut content = filler_line.repeat(repeats);
        content.push_str(&record);
        std::fs::write(&path, &content).expect("write");
        content.len()
    };

    grow(4);
    let small = counted_scan(&path);
    assert!(small <= bound, "read {small} bytes over bound {bound}");

    let medium_len = grow(40_000);
    let medium = counted_scan(&path);
    let large_len = grow(4_000_000 / filler_line.len());
    let large = counted_scan(&path);

    assert!(medium <= bound, "read {medium} bytes over bound {bound}");
    assert!(large <= bound, "read {large} bytes over bound {bound}");
    assert_eq!(medium, large, "bytes read scaled with the prefix");
    assert!(
        large_len > bound && medium_len > small,
        "control: a whole-file scan would read {large_len} bytes"
    );
}

/// The tail decode cannot see an invalid UTF-8 byte in an earlier prefix; the
/// whole-file decode in `open`/`verify` still can, and stays the authority.
#[test]
fn test_whole_file_verify_detects_prefix_that_tail_read_cannot() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("audit.jsonl");
    let mut log = AuditLog::open(&path).expect("open");
    let call = McpLikeToolCall::new("data.read", None);
    log.append(&call, &ForwardDecision::Allow, None, None)
        .expect("append");
    let record = std::fs::read_to_string(&path).expect("read");

    let mut content = std::fs::read(&path).expect("read");
    content.splice(0..0, [0xFFu8, 0xFE, b'\n']);
    content.extend_from_slice(record.as_bytes());
    std::fs::write(&path, &content).expect("write");

    let mut file = std::fs::File::open(&path).expect("open");
    read_tail(&mut file, &path).expect("tail read stops before the bad prefix");
    assert!(
        AuditLog::verify(&path).is_err(),
        "invalid UTF-8 before the final record verified"
    );
}

/// A whitespace-only file is an empty log, not a parse failure.
#[test]
fn test_tail_treats_whitespace_only_file_as_genesis() {
    for content in ["", "\n", "\r\n \t\n  "] {
        let recovered = scan(content);
        assert_eq!(recovered.next_seq, 1);
        assert_eq!(recovered.prev_hash, "GENESIS");
    }
}
