//! Embedded migration catalog for the agent-state store.

/// A single versioned schema migration.
pub struct Migration {
    /// Schema version for ordering.
    pub version: i64,
    /// Human-readable migration name.
    pub name: &'static str,
    /// SQL executed for this migration.
    pub sql: &'static str,
}

impl Migration {
    /// SHA-256 hex digest of this migration's embedded SQL.
    ///
    /// Recorded in `schema_migrations.checksum` at apply time so a migration
    /// file edited after release is detected on startup instead of silently
    /// diverging existing versus fresh databases.
    #[must_use]
    pub fn checksum(&self) -> String {
        use sha2::Digest as _;
        hex::encode(sha2::Sha256::digest(self.sql.as_bytes()))
    }
}

/// Embedded migration catalog, ordered by ascending version.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "init",
        sql: include_str!("../migrations/0001_init.sql"),
    },
    Migration {
        version: 2,
        name: "invariants",
        sql: include_str!("../migrations/0002_invariants.sql"),
    },
    Migration {
        version: 3,
        name: "persist",
        sql: include_str!("../migrations/0003_persist.sql"),
    },
    Migration {
        version: 4,
        name: "scope",
        sql: include_str!("../migrations/0004_scope.sql"),
    },
    Migration {
        version: 5,
        name: "beat_sensor",
        sql: include_str!("../migrations/0005_beat_sensor.sql"),
    },
    Migration {
        version: 6,
        name: "eval_latest",
        sql: include_str!("../migrations/0006_eval_latest.sql"),
    },
    Migration {
        version: 7,
        name: "fk_strike_index",
        sql: include_str!("../migrations/0007_fk_strike_index.sql"),
    },
    Migration {
        version: 8,
        name: "eval_history_and_baselines",
        sql: include_str!("../migrations/0008_eval_history_and_baselines.sql"),
    },
    Migration {
        version: 9,
        name: "workflow_events",
        sql: include_str!("../migrations/0009_workflow_events.sql"),
    },
    Migration {
        version: 10,
        name: "workflow_event_chain",
        sql: include_str!("../migrations/0010_workflow_event_chain.sql"),
    },
    Migration {
        version: 11,
        name: "schema_hardening",
        sql: include_str!("../migrations/0011_schema_hardening.sql"),
    },
    Migration {
        version: 12,
        name: "bless_history",
        sql: include_str!("../migrations/0012_bless_history.sql"),
    },
    Migration {
        version: 13,
        name: "eval_lift_and_dims",
        sql: include_str!("../migrations/0013_eval_lift_and_dims.sql"),
    },
    Migration {
        version: 14,
        name: "lift_floors",
        sql: include_str!("../migrations/0014_lift_floors.sql"),
    },
    Migration {
        version: 15,
        name: "eval_mode",
        sql: include_str!("../migrations/0015_eval_mode.sql"),
    },
    Migration {
        version: 16,
        name: "mode_scoped_floors",
        sql: include_str!("../migrations/0016_mode_scoped_floors.sql"),
    },
    Migration {
        version: 17,
        name: "sensor_baselines",
        sql: include_str!("../migrations/0017_sensor_baselines.sql"),
    },
    Migration {
        version: 18,
        name: "dora_snapshots",
        sql: include_str!("../migrations/0018_dora_snapshots.sql"),
    },
    Migration {
        version: 19,
        name: "beat_scope",
        sql: include_str!("../migrations/0019_beat_scope.sql"),
    },
    Migration {
        version: 20,
        name: "beat_input_digest",
        sql: include_str!("../migrations/0020_beat_input_digest.sql"),
    },
    Migration {
        version: 21,
        name: "error_signature_scope",
        sql: include_str!("../migrations/0021_error_signature_scope.sql"),
    },
    Migration {
        version: 22,
        name: "dora_rework",
        sql: include_str!("../migrations/0022_dora_rework.sql"),
    },
    Migration {
        version: 23,
        name: "heuristics_skill_index",
        sql: include_str!("../migrations/0023_heuristics_skill_index.sql"),
    },
    Migration {
        version: 24,
        name: "beat_duration",
        sql: include_str!("../migrations/0024_beat_duration.sql"),
    },
    Migration {
        version: 25,
        name: "task_coordination",
        sql: include_str!("../migrations/0025_task_coordination.sql"),
    },
    Migration {
        version: 26,
        name: "eval_run_identity",
        sql: include_str!("../migrations/0026_eval_run_identity.sql"),
    },
];
