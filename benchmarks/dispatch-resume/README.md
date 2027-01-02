# Dispatch and resume pilot (#744, #890)

Run at the repository root in a full SHA-1 clone with Python 3.11+ and Git.
The measurement used do-harness 0.13.0 built at 6e5702f.

<!-- example: id=dispatch_resume_replay classification=illustrative reason="Local replay requires full pinned history and a built CLI" -->
```sh
cargo build --locked -p do-harness
p=benchmarks/dispatch-resume
python3 "$p/replay.py" --advisory "$p/advice.json" > /tmp/replay.json
diff -u "$p/results.json" /tmp/replay.json
python3 "$p/replay.py"
```

The last invocation excludes advice. The replay uses only local objects.
A missing pinned prerequisite prevents reproducing the whole study. The
missing-history case exercises the classifier separately. All fixture writes,
including a synthetic revert commit, go into a temporary directory.
No dispatch, claims, completion, GitHub actions or production changes follow.

## Dispatch

[Results](results.json) include full object IDs, paths, expectations, actual
decisions and supporting objects. Expectations are separate from detection.
Planning points reconstruct the stale assignments from [#692](https://github.com/d-o-hub/do-harness/issues/692)
and [#699](https://github.com/d-o-hub/do-harness/issues/699). The common
historical target is the parent of the status correction c5ae9fc.

| Assignment | Planning point | Target evidence | Recommendation |
| --- | --- | --- | --- |
| Receipt schema and lifetime | d7d9d0d named by plans/merge-receipt-latency.md | Both implementation blobs match the reviewed v2 implementation in e9dbd23 | Skip |
| Distribution version | 82505da before the version bump | plans/distribution-epic.md still says 0.3.0 while Cargo.toml declares 0.7.0 | Replan |
| Published sync | d1cb508 introduced plans/sync-adopter-validation.md | Tagged implementation and dispatch arm still match | Skip |

The [v0.7.0 release](https://github.com/d-o-hub/do-harness/releases/tag/v0.7.0)
was published on 2026-11-30 at 09:08:58 UTC (release 463125950).
Its tag resolved to 606df20. This is a frozen observation, not a live check.
Withholding publication evidence yields unknown. Receipt proof covers the
two named source blobs only. No broad sensor establishes completion.

A to B reproduces concurrent completion. C is a child of B with A's tree.
The revert and AGENTS-only change both recommend starting. A related edit,
missing object, checkout mismatch, missing path and missing release proof
all return unknown. Checkout identity here is a supplied revision pair.

The unmodified pending task projection has no obsolete-work verdict.
Assuming a caller starts every assignment, four starts need reconsideration.
The enriched simulation identifies three skips and one replan with zero false
skips and five unknowns requiring inspection. No worker starts were observed.
Context bytes increase from 22,756 to 26,212 including compact evidence JSON.

## Resume

The current eval planner widens A to B to the full suite. From that selection
the review fixture uses pr-triage and its linked review contract at 8f8de47.
Each dispatch case substitutes the helper from fc28271 at fixed task ID 1.
The review rubric tests for the newly required caller check. The release
fixture uses the release command excerpt from d-o-hub/rust-self-learning-memory
AGENTS.md at dd809bc. A direct-tag suggestion conflicts with that instruction.

Both arms pay for the same CLI JSON and dispatch evidence. The full arm
reads every required file. The incremental arm charges compact manifest bytes
and downstream reads, falling back when no cheaper or over budget. The tiny
budget preserves the CLI identity and next-action floor. Reads count caller
file loads, excluding internal digest computation and setup. Prior contents
are assumed resident. These are simulated transfers, not token measurements.

| Arm | Bytes | Reads | Missed references | Correct rubric actions |
| --- | ---: | ---: | ---: | ---: |
| Full | 466705 | 38 | 0 | 20/20 |
| Incremental | 262987 | 25 | 0 | 20/20 |

The optional release input costs another 119 bytes and changes no action.
Missing or malformed metadata is unknown. No advisory text is executed.
Keep defaults unchanged. The small rubric does not establish worker success
or justify a production cache. Peer detail retrieval remains untested.

## Recovery limits

One disposable probe runs once. Three read-only status calls reuse the
receipt with zero sensor reruns. Unchanged inputs are green. Source and
policy changes both report stale. The task projection separately retains
configure_method with no command for an unconfigured task. Task, checkout
and predecessor mismatches invalidate the simulated instruction cache.
This does not exercise live predecessor coordination or task-scoped guard
revalidation. No comparison of worker reruns is inferred.

Snapshots check file contents and mtimes outside .git. The disposable task
database uses DELETE journaling because the default SQLite WAL mode created
sidecars on first read.

### Evidence-aware recovery paired controls (verified in `recovery_tests.rs`)

Ten paired controls distinguish an interrupted valid assignment whose
evidence is still current from one whose evidence must be invalidated:

| Pair | Scenario | Expected outcome |
| --- | --- | --- |
| 1 | Unchanged inputs after interruption | `green` / `advance` |
| 2 | Relevant source change | `stale` / `verify` |
| 3 | Policy (do-harness.toml) change | `stale` / `verify` |
| 4 | Evidence from another task | `missing` / `verify` |
| 5 | Evidence from another checkout (branch scope) | `missing` / `verify` |
| 6 | Missing worktree/history | explicit `unknown` |
| 7 | Task marked done | `none` / `task_closed` (never skips checks) |
| 8 | Dispatch check with missing history | `unknown` (never `skip`) |
| 9 | Dispatch check with wrong worktree | `start` (never `skip`) |
| 10 | Interrupted task with stale evidence | `verify` (never `advance`) |

### WAL sidecar finding (verified in `recovery_tests.rs`)

Reading a WAL-mode database with `SQLITE_OPEN_READ_ONLY` still creates
`-wal`/`-shm` sidecar files on first read when they do not already exist.
This is SQLite's WAL recovery behavior, not a harness write: the database
file content is byte-identical before and after the read. Callers requiring
zero filesystem writes must use DELETE journaling or pre-create the sidecars.
The harness itself writes no evidence or cache files during `task context`.

## CLI implementation

The pilot above is a Python simulation. The opt-in CLI flags below implement
the same experiments natively in `do-harness task context`, gated behind
explicit caller opt-in. Default output is byte-identical to schema version 1.

### `--dispatch-check <PLAN:TARGET:PATHS>` (#744)

Compares Git objects at the planning revision against the target revision for
the comma-separated paths. Returns `skip`, `replan`, `start`, or `unknown`
with a fixed reason code. Only exact evidence still valid at the target
justifies a `skip`; a related edit without proof, missing history, or a
checkout mismatch yields `unknown`. Read-only: no writes, no sensor runs, no
task advancement.

<!-- example: id=dispatch_check_arm classification=illustrative reason="Task id, revisions and input files are supplied by the caller." -->
```sh
do-harness task context 1 --dispatch-check "d7d9d0d:8f8de47:crates/do-harness/src/pr/readiness/reason.rs,crates/do-harness/src/pr/readiness/receipt.rs"
```

### `--prior-context <REPO:TASK:WORKTREE:POLICY>` (#890)

Projects skill references with SHA-256 content digests and inclusion reasons.
When the caller identifies a matching prior context, unchanged references are
omitted; changed, new, or unknown references are always included with
`must_read: true`. Cold starts and malformed scopes fall back to full
inclusion (`baseline_unknown: true`). Deleted references are retired.

<!-- example: id=prior_context_arm classification=illustrative reason="Task id, revisions and input files are supplied by the caller." -->
```sh
do-harness task context 1 --prior-context "do-harness:1:abc123:policy-v1"
```

### `--advisory-file <FILE>` (#890)

Loads a local JSON fixture with `scope` and `hint` fields. Classifies as
`advisory` (compatible), `ignored` (scope mismatch or incompatible hint), or
`unknown` (missing/malformed). Advisory provenance is shown separately;
suggestions are never executed and never count as approval, sensor evidence,
or task progress.

<!-- example: id=advisory_file_arm classification=illustrative reason="Task id, revisions and input files are supplied by the caller." -->
```sh
do-harness task context 1 --advisory-file benchmarks/dispatch-resume/advice.json
```

### `--peer-summary <FILE>` (#890 optional)

Loads a local JSON array of peer findings with `summary`, `scope`, and
optional `detail_available` fields. Classifies each as `useful`, `superseded`,
`wrong_worktree`, `contradicts_policy`, or `unknown`. Peer text is advisory
only: a summary never satisfies a sensor or triggers a command.

<!-- example: id=peer_summary_arm classification=illustrative reason="Task id, revisions and input files are supplied by the caller." -->
```sh
do-harness task context 1 --peer-summary peers.json
```

All four flags are additive: the fields appear in the JSON document only when
the corresponding flag is passed. The byte budget shrink order places these
opt-in sections below identity, next action, and required guidance.

### Native CLI arm measurements

Measured with `measure_native.sh` on a minimal fixture repository (one task,
one skill, one source file). Default context is 2,071 bytes; each opt-in arm
adds its section only when requested:

| Arm | Bytes | Delta |
| --- | ---: | ---: |
| Default (no flags) | 2,071 | — |
| `--dispatch-check` | 2,330 | +259 |
| `--prior-context` | 2,529 | +458 |
| `--advisory-file` | 2,390 | +319 |
| `--peer-summary` | 2,499 | +428 |
| All combined | 3,445 | +1,374 |

These are wire-format bytes, not token counts. The incremental arm's saving
comes from omitting unchanged file *content* on resume (the caller reads only
changed references), not from a smaller context projection — the manifest
itself costs bytes. The Python simulation measured end-to-end read costs
(466,705 → 262,987 bytes across 20 scenarios); the native flags provide the
mechanism, and callers measure their own savings.
