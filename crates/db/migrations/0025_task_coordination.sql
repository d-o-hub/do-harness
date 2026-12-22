-- Opt-in local coordination for parallel coding agents: dependency edges,
-- worker claims with fencing, and integration barrier receipts (#753).
--
-- The extension is additive: `tasks`, `TaskRecord`, and the published
-- `WorkflowEvent` vocabulary are untouched, and legacy uncoordinated flows
-- never read or write these tables. Coordination state changes are recorded
-- in these dedicated rows inside the same immediate transactions the
-- workflow writers use, because `workflow_events` payloads must deserialize
-- as the published `WorkflowEvent` enum.

-- Directed dependency edge: `task_id` must not start before `depends_on` is
-- done. A parent relationship is not an execution dependency; only rows here
-- gate readiness.
CREATE TABLE IF NOT EXISTS task_dependencies (
    task_id INTEGER NOT NULL REFERENCES tasks(id),
    depends_on INTEGER NOT NULL REFERENCES tasks(id),
    barrier INTEGER NOT NULL DEFAULT 0 CHECK (barrier IN (0, 1)),
    created_at INTEGER NOT NULL,
    PRIMARY KEY (task_id, depends_on),
    CHECK (task_id != depends_on)
);

CREATE INDEX IF NOT EXISTS idx_task_dependencies_predicates
    ON task_dependencies(depends_on);

-- At most one active claim per task. The row persists after release so the
-- fencing generation survives recovery: each claim (including the first
-- claim after an explicit recovery) stores `fence = previous fence + 1`, and
-- a release or completion must present the token bound to the *current*
-- fence, which rejects stale writes from a worker whose claim was recovered.
-- `write_scope` is an optional conservative coordination hint: `NULL` means
-- the worker did not declare a scope, which other claims must refuse to
-- overlap rather than assume safe.
CREATE TABLE IF NOT EXISTS task_claims (
    task_id INTEGER PRIMARY KEY REFERENCES tasks(id),
    owner TEXT NOT NULL,
    claim_token TEXT NOT NULL UNIQUE,
    fence INTEGER NOT NULL CHECK (fence > 0),
    write_scope TEXT,
    claimed_at INTEGER NOT NULL,
    released_at INTEGER,
    CHECK (released_at IS NULL OR released_at >= claimed_at)
);

-- Integration barrier receipt for one task (#753 item 4): proof that the
-- combined predecessor changes were verified in the designated integration
-- checkout by the configured strict signal set. Bound to the exact
-- integrated revision, the policy fingerprint, the input fingerprint over
-- the predecessor identities and their accepted revisions. No worker's
-- individual green result is stored here or accepted.
CREATE TABLE IF NOT EXISTS task_barrier_receipts (
    task_id INTEGER PRIMARY KEY REFERENCES tasks(id),
    revision TEXT NOT NULL,
    policy_fingerprint TEXT NOT NULL,
    input_fingerprint TEXT NOT NULL,
    predecessors TEXT NOT NULL,
    verified_at INTEGER NOT NULL
);
