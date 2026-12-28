//! Durable, per-invocation publication of a task snapshot file.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result};

/// Distinguishes concurrent publications inside one process, the way the
/// process id distinguishes concurrent processes.
static PUBLICATION_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Sibling path only this invocation can pick.
///
/// The target's whole file name is kept, so a `tasks.json` and a `tasks.txt`
/// target never share a sibling (replacing the extension with `tmp` gave both
/// the same `tasks.tmp`), and the appended suffix carries the process id plus a
/// per-process counter, so two writers publishing the same target cannot
/// collide either. The sibling is created exclusively, so even a leftover file
/// from an earlier process id is never adopted.
fn sibling_path(target: &Path) -> PathBuf {
    let sequence = PUBLICATION_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}-{sequence}.tmp", std::process::id()));
    target.with_file_name(name)
}

/// Publishes `content` at `target` through this invocation's own sibling and a
/// rename, so a reader never observes a truncated snapshot.
///
/// # Errors
///
/// Returns an error when the sibling cannot be created or written, or when it
/// cannot be renamed into place. Only this invocation's sibling is removed
/// before the error is returned; nothing else in the directory is touched.
pub(crate) async fn publish(target: &Path, content: &str) -> Result<()> {
    let target_path = target.to_path_buf();
    let payload = content.to_owned();
    tokio::task::spawn_blocking(move || publish_blocking(&target_path, &payload))
        .await
        .context("failed to join the snapshot publication task")?
}

/// Blocking body of [`publish`]: the write, the flush, the close and the
/// replacement are disk work, so they run off the reactor.
fn publish_blocking(target: &Path, content: &str) -> Result<()> {
    let sibling = sibling_path(target);
    if let Err(error) = write_sibling(&sibling, content) {
        discard(&sibling);
        return Err(error);
    }
    if let Err(error) = std::fs::rename(&sibling, target) {
        discard(&sibling);
        return Err(anyhow::Error::from(error))
            .with_context(|| format!("failed to replace {}", target.display()));
    }
    Ok(())
}

/// Creates `sibling` exclusively, writes the payload and closes it again before
/// the caller replaces the target: a Windows rename refuses a destination a
/// live handle still refers to, and the bytes must be complete on disk first.
fn write_sibling(sibling: &Path, content: &str) -> Result<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(sibling)
        .with_context(|| format!("failed to create {}", sibling.display()))?;
    file.write_all(content.as_bytes())
        .with_context(|| format!("failed to write {}", sibling.display()))?;
    file.sync_all()
        .with_context(|| format!("failed to flush {}", sibling.display()))
}

/// Removes this invocation's sibling after a failure. The removal is best
/// effort: a failure here cannot change the verdict the caller reports.
fn discard(sibling: &Path) {
    let _ = std::fs::remove_file(sibling);
}
