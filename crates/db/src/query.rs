//! Generic parameterized read-only query helpers.

use libsql::{Connection, params};

use crate::error::{DbError, Result};

/// Counts rows in `table` where `column` equals `value`.
///
/// `table` and `column` must be non-empty ASCII alphanumeric/`_` identifiers
/// (they are interpolated into the SQL text); `value` is always bound as a
/// query parameter.
///
/// # Errors
///
/// Returns [`DbError::Invariant`] for a malformed table or column
/// name, or an error when the query fails.
pub async fn count_where(conn: &Connection, table: &str, column: &str, value: &str) -> Result<i64> {
    for ident in [table, column] {
        if !is_plain_identifier(ident) {
            return Err(DbError::Invariant(format!(
                "invalid SQL identifier {ident:?}: expected non-empty ASCII letters, digits or _"
            )));
        }
    }
    let sql = format!("SELECT COUNT(*) FROM \"{table}\" WHERE \"{column}\" = ?1");
    let mut rows = conn.query(&sql, params!(value)).await?;
    match rows.next().await? {
        Some(row) => Ok(row.get(0)?),
        None => Ok(0),
    }
}

fn is_plain_identifier(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[tokio::test(flavor = "current_thread")]
    async fn count_where_rejects_unsafe_identifiers() {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::migrate::connect_and_migrate(dir.path())
            .await
            .unwrap();
        for (table, column) in [
            ("invariants\"", "invariant"),
            ("invariants", "inv ariant"),
            ("invariants; DROP TABLE invariants", "invariant"),
            ("", "invariant"),
            ("invariants", ""),
        ] {
            let err = count_where(&conn, table, column, "x").await.unwrap_err();
            assert!(
                matches!(&err, DbError::Invariant(m) if m.contains("invalid SQL identifier")),
                "{err}"
            );
        }
    }

    #[tokio::test(flavor = "current_thread")]
    async fn count_where_counts_matching_rows_only() {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::migrate::connect_and_migrate(dir.path())
            .await
            .unwrap();
        conn.execute(
            "INSERT INTO invariants (invariant, rationale, sensor, category, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params!("i1", "r", "test", "arch", crate::migrate::unix_now()),
        )
        .await
        .unwrap();

        assert_eq!(
            count_where(&conn, "invariants", "invariant", "i1")
                .await
                .unwrap(),
            1
        );
        assert_eq!(
            count_where(&conn, "invariants", "invariant", "missing")
                .await
                .unwrap(),
            0
        );
    }
}
