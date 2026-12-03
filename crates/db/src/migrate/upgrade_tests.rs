#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

/// `journal_mode` answers other than WAL are only tolerated for in-memory
/// databases; everything else is flagged (case-insensitively accepted).
#[test]
fn journal_mode_acceptance() {
    assert!(journal_mode_is_accepted("wal"));
    assert!(journal_mode_is_accepted("WAL"));
    assert!(journal_mode_is_accepted("memory"));
    assert!(!journal_mode_is_accepted("delete"));
    assert!(!journal_mode_is_accepted(""));
}

/// A tempdir-backed database really does switch to WAL, and `:memory:` reports
/// `memory`; both are accepted.
#[tokio::test(flavor = "current_thread")]
async fn connect_reports_accepted_journal_modes() {
    let dir = tempfile::tempdir().unwrap();
    let conn = connect(dir.path().join("state.db")).await.unwrap();
    assert!(journal_mode_is_accepted(&journal_mode(&conn).await));
    let memory = connect(":memory:").await.unwrap();
    assert!(journal_mode_is_accepted(&journal_mode(&memory).await));
}

/// Two first-run processes after an upgrade must both succeed, and the single
/// backup must hold the pre-migration state rather than a migrated snapshot.
#[test]
fn concurrent_upgrades_keep_a_pre_migration_backup() {
    const STARTING_VERSION: i64 = 1;
    let root = tempfile::tempdir().unwrap();
    let path = crate::root::db_path(root.path());
    let runtime = || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    };
    runtime().block_on(async {
        let conn = connect(&path).await.unwrap();
        conn.execute(
            "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, \
             name TEXT NOT NULL, applied_at INTEGER NOT NULL, checksum TEXT)",
            Params::None,
        )
        .await
        .unwrap();
        apply_migration(&conn, &MIGRATIONS[0]).await.unwrap();
        assert_eq!(MIGRATIONS[0].version, STARTING_VERSION);
    });

    let handles: Vec<_> = (0..4)
        .map(|_| {
            let root = root.path().to_path_buf();
            std::thread::spawn(move || {
                runtime().block_on(async { connect_and_migrate(&root).await.map(|_| ()) })
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap().unwrap();
    }

    runtime().block_on(async {
        let backup = path.with_extension("db.bak");
        let snapshot = connect_read_only(&backup).await.unwrap();
        let skew = inspect_migrations(&snapshot).await.unwrap();
        assert_eq!(skew.applied_max, Some(STARTING_VERSION));
        let live = connect_read_only(&path).await.unwrap();
        let skew = inspect_migrations(&live).await.unwrap();
        assert_eq!(skew.applied_max, Some(skew.known_max));
    });
    let leftovers = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| {
            name.rsplit('.')
                .next()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("tmp"))
        })
        .count();
    assert_eq!(leftovers, 0, "staging files must not be left behind");
}

async fn journal_mode(conn: &Connection) -> String {
    let mut rows = conn
        .query("PRAGMA journal_mode", Params::None)
        .await
        .unwrap();
    rows.next()
        .await
        .unwrap()
        .unwrap()
        .get::<String>(0)
        .unwrap()
}
