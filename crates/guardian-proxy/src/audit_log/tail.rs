//! Backwards tail read over the audit log's final record.
//!
//! [`super::AuditLog::append`] needs only the last record's `seq` and
//! `chain_hash` to extend the chain, and reading the whole file to reach them
//! costs bytes proportional to the log on every write. The scan below reads
//! fixed-size blocks backwards from end-of-file and stops at the record
//! boundary, so the bytes it reads stay proportional to the last record plus
//! one block instead of to the file.
//!
//! Three properties are deliberate:
//!
//! - A malformed or truncated final record is an error. The scan never falls
//!   back to an older, still-valid record, because appending past corruption
//!   would extend a chain whose final record is unreadable.
//! - A final record that no newline terminates is reported through
//!   [`Tail::needs_separator`], so the append writes a separator first and two
//!   JSON objects can never concatenate on one line.
//! - The scan decodes only the bytes it reads, so it cannot detect invalid
//!   UTF-8 in an earlier prefix the way the whole-file decode in
//!   [`super::AuditLog::open`] does. That decode stays the authority for chain
//!   verification; the tail read only positions the next append.
//!
//! Worst case: a tail made of a long whitespace run, or one record larger than
//! a block, is read up to its own size, because the boundary the scan looks for
//! lies that far back.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use super::AuditRecord;
use crate::error::{GuardianError, Result};

/// Bytes per backwards block read.
pub(super) const TAIL_BLOCK: usize = 4096;

/// The chain position the next append continues from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Tail {
    /// Sequence number the next record takes.
    pub(super) next_seq: u64,
    /// Chain hash the next record binds as its predecessor.
    pub(super) prev_hash: String,
    /// Whether a newline must precede the next record because the file's last
    /// byte does not end a line.
    pub(super) needs_separator: bool,
}

impl Tail {
    /// The position of an empty log.
    fn genesis() -> Self {
        Self {
            next_seq: 1,
            prev_hash: "GENESIS".to_string(),
            needs_separator: false,
        }
    }
}

/// Whether `byte` is insignificant between JSONL records.
fn is_blank(byte: u8) -> bool {
    matches!(byte, b'\n' | b'\r' | b' ' | b'\t')
}

/// Reports an exhausted sequence counter as a failed append.
fn exhausted(path: &Path) -> GuardianError {
    GuardianError::AuditIo {
        path: path.display().to_string(),
        io: std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "audit sequence exhausted at u64::MAX",
        ),
    }
}

/// Collects `reader`'s final record from end-of-file backwards.
///
/// Returns the raw bytes of the last non-blank line and whether the file's
/// last byte ends a line. The caller holds the append lock across this read
/// and the write that follows it.
fn last_record<R: Read + Seek>(reader: &mut R, path: &Path) -> Result<(Vec<u8>, bool)> {
    let io_err = |io: std::io::Error| GuardianError::AuditIo {
        path: path.display().to_string(),
        io,
    };
    let len = reader.seek(SeekFrom::End(0)).map_err(io_err)?;
    if len == 0 {
        return Ok((Vec::new(), false));
    }

    let block = u64::try_from(TAIL_BLOCK).map_err(|err| GuardianError::AuditIo {
        path: path.display().to_string(),
        io: std::io::Error::other(err.to_string()),
    })?;
    let mut buffer = Vec::new();
    let mut collected: Vec<u8> = Vec::new();
    let mut line_ended = false;
    let mut scanning = false;
    let mut boundary = None;
    let mut chunk_end = len;
    while chunk_end > 0 && boundary.is_none() {
        let chunk_start = chunk_end.saturating_sub(block);
        let width = usize::try_from(chunk_end - chunk_start)
            .map_err(|err| io_err(std::io::Error::other(err.to_string())))?;
        buffer.clear();
        buffer.resize(width, 0);
        reader.seek(SeekFrom::Start(chunk_start)).map_err(io_err)?;
        reader.read_exact(&mut buffer).map_err(io_err)?;
        if chunk_end == len {
            line_ended = buffer[width - 1] == b'\n';
        }

        for index in (0..width).rev() {
            let byte = buffer[index];
            if !scanning {
                if is_blank(byte) {
                    continue;
                }
                scanning = true;
            }
            if byte == b'\n' {
                boundary = Some(byte);
                break;
            }
            collected.push(byte);
        }
        chunk_end = chunk_start;
    }

    collected.reverse();
    Ok((collected, !line_ended))
}

/// Recovers `(next_seq, prev_hash, needs_separator)` from the final record.
///
/// `reader` must be positioned anywhere in a file the caller has opened for
/// reading and appending; the read leaves no bytes consumed for the writer
/// because appends land at end-of-file.
///
/// # Errors
///
/// Returns [`GuardianError::AuditIo`] for a read or seek failure, including a
/// sequence counter already at `u64::MAX`, and
/// [`GuardianError::Serialization`] when the final record does not parse —
/// including a truncated one, which is never skipped in favour of an older
/// record.
pub(super) fn read_tail<R: Read + Seek>(reader: &mut R, path: &Path) -> Result<Tail> {
    let (bytes, needs_separator) = last_record(reader, path)?;
    if bytes.is_empty() {
        return Ok(Tail {
            needs_separator,
            ..Tail::genesis()
        });
    }
    let record: AuditRecord = serde_json::from_slice(&bytes)?;
    let next_seq = record.seq.checked_add(1).ok_or_else(|| exhausted(path))?;
    Ok(Tail {
        next_seq,
        prev_hash: record.chain_hash,
        needs_separator,
    })
}
