//! Cross-process migration lock.
//!
//! The pre-migration backup is only valid if no other process migrates between
//! the skew check and the snapshot, so backup and migration run under this
//! lock. It is a write transaction on a sibling `SQLite` file: the engine
//! releases it when the holder crashes, and no filesystem-lock API newer than
//! this crate's MSRV is needed.

use std::path::Path;

use libsql::{Builder, Transaction, params::Params};

use crate::error::{DbError, Result};

/// How long a waiting process blocks on the lock before reporting busy.
const LOCK_BUSY_TIMEOUT_MS: u32 = 10_000;

pub(super) struct MigrationLock {
    tx: Transaction,
}

impl MigrationLock {
    /// Waits for and takes the lock guarding the state database at `db_path`.
    pub(super) async fn acquire(db_path: &Path) -> Result<Self> {
        let lock_path = db_path.with_extension("db.lock");
        let db = Builder::new_local(&lock_path)
            .build()
            .await
            .map_err(|source| DbError::Connect {
                path: lock_path.clone(),
                source,
            })?;
        let conn = db.connect().map_err(|source| DbError::Connect {
            path: lock_path,
            source,
        })?;
        let mut rows = conn
            .query(
                &format!("PRAGMA busy_timeout = {LOCK_BUSY_TIMEOUT_MS}"),
                Params::None,
            )
            .await?;
        while rows.next().await?.is_some() {}
        drop(rows);
        let tx = crate::tx::begin_immediate(&conn).await?;
        Ok(Self { tx })
    }

    /// Releases the lock; the transaction never wrote, so rollback is a no-op.
    pub(super) async fn release(self) {
        // Dropping would roll back too; a failure here cannot affect the data.
        let _ = self.tx.rollback().await;
    }
}
