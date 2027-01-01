# Dispatch and resume pilot (#744, #890)

Run at the repository root in a full SHA-1 clone with Python 3.11+ and Git.
The measurement used do-harness 0.13.0 built at 6e5702f. Keep Python assertions enabled.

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
sidecars on first read. This pilot does not establish zero filesystem writes
for default WAL mode.
