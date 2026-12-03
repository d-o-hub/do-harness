//! Pre-migration snapshot of the agent-state database (FU-01).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use libsql::Connection;

use crate::error::{DbError, Result};

/// Distinguishes staging files created by concurrent callers in one process.
static STAGING_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Snapshots the state database beside itself as `<file>.db.bak`.
///
/// The connection runs in WAL mode (see [`crate::migrate::connect`]), so
/// committed pages can still live in the `-wal` sidecar. Copying the main file
/// then yields either an image that silently predates the last commits or a
/// torn one — reproduced as `database disk image is malformed`. A
/// `wal_checkpoint(TRUNCATE)` cannot repair that: a concurrent reader pins the
/// WAL and its failure is easy to miss.
///
/// `VACUUM INTO` copies through `SQLite` itself, producing a transactionally
/// consistent snapshot that includes WAL content without disturbing the live
/// database. The snapshot is staged under a name unique to this call and
/// renamed into place only once it exists, so a failed snapshot leaves the
/// previous backup intact: that file is the recovery path for the destructive
/// migrations (`0006` deletes rows, `0011` rebuilds tables).
///
/// Callers must hold the migration lock so the snapshot is pre-migration.
pub(super) async fn backup_state_file(conn: &Connection, path: &Path) -> Result<()> {
    let backup = path.with_extension("db.bak");
    snapshot_via_staging(conn, &backup, unique_staging_path(path)).await
}

/// Staging path no other process or concurrent caller will use.
fn unique_staging_path(path: &Path) -> PathBuf {
    let sequence = STAGING_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    path.with_extension(format!("db.bak.{}-{sequence}.tmp", std::process::id()))
}

/// Snapshots into `staging`, then renames it over `backup`.
pub(super) async fn snapshot_via_staging(
    conn: &Connection,
    backup: &Path,
    staging: PathBuf,
) -> Result<()> {
    let staging_arg = staging
        .to_str()
        .ok_or_else(|| DbError::Backup {
            path: staging.clone(),
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "state database path is not valid UTF-8",
            ),
        })?
        .to_owned();
    if let Err(err) = conn
        .execute("VACUUM INTO ?1", libsql::params!(staging_arg))
        .await
    {
        remove_staging(staging).await;
        return Err(err.into());
    }
    let (from, to) = (staging.clone(), backup.to_path_buf());
    let renamed = tokio::task::spawn_blocking(move || std::fs::rename(&from, &to))
        .await
        .map_err(std::io::Error::other)
        .and_then(|result| result);
    if let Err(source) = renamed {
        remove_staging(staging).await;
        return Err(DbError::Backup {
            path: backup.to_path_buf(),
            source,
        });
    }
    Ok(())
}

/// Best-effort removal of an abandoned staging file.
async fn remove_staging(staging: PathBuf) {
    let _ = tokio::fs::remove_file(staging).await;
}
