# Open work: issues and plan residuals

> **Status:** live — the single queue for "what is left, who can move it, and what proves it".
> **Maintained:** update on every merge, close, or new blocker. Recorded 2026-12-29.

This file exists so the backlog is one list rather than a directory of epics plus a
GitHub issue tracker. Each row names the evidence that it is still open and the
smallest next action. A row whose next action needs a human is marked so: the
harness can write code, but it cannot grant a registry publisher, approve a spend,
or decide a design.

**Ordering.** Bugs land before a release proposal is cut or merged (AGENTS.md,
"Ordering the work"). No open bug holds a release now: #805 closed with #934 and
the held proposal merged as `chore(release): v0.13.0` (#906).

## Queue

| Item | What remains | Blocked by | Next action |
| --- | --- | --- | --- |
| **#891, #880** | policy resolution and revision-bound write checks. #948 shipped the offline merge explanation and #953 the unreadable-declaration fix. #891 still needs `load_sync` to fall back to the default only for a missing optional file, one snapshot for the declared and effective policy in `pr/explain.rs`, and the resolved rule handed to the write path. #880 then covers a changed head or relevant base, a wrong repository or ref, an expired decision, a changed policy and a failed lookup — each asserting zero writes | none | #891 first: the config fallback and the single-snapshot read are one file each and they unblock #880's preflights |
| **#884** | revision comparison over frozen cases with per-case regressions. Its #895 partner closed with #962, and per-case verdicts landed in `6a75ef3`; the shared checklist is unaudited — stable skill identity across root and nested discovery, and a mixed repository where equal aggregates hide a regression | none | audit the shared checklist against `6a75ef3` and #962, then either close #884 or list the exact gaps |
| #744, #890 | obsolete-assignment detection before dispatch; incremental skill context on resume | none | experiments: each needs a recorded measurement, not just code |
| #755, #754 | recurring review findings as executable checks; client-runtime-free sensors after edits | none | experiments, same rule as above |
| **#682, #919** | the shared adoption group. The generated chain is reviewed against #682's acceptance list (`docs/releasing.md#what-the-generated-chain-covers-and-what-stays-yours`), the boundary decision is recorded in `plans/distribution-epic.md` and `plans/invariants.json`, and the offline chain proves partial publication, a failed consumer installation and the skipping retry. #916 closed with #925 | the two recorded deviations need a maintainer decision: emitting action SHAs (needs the network) and making `--dry-run` the default (would invert the documented adoption sequence) | decide the deviations, then close both |
| #735 | retire the `serde_json` advisory waiver via the agentmesh migration | upstream migration | revisit when agentmesh publishes |
| #583 | both SDK packages implemented; neither is on a registry | **human**: PyPI trusted publisher, npm bootstrap publish, `sdk-pypi`/`sdk-npm` environments + variables | create the grants, then enable `PUBLISH_SDK_*` |
| #499, #458, #648 | fresh-context review verdict, adopter benchmark run, verification-timeline study | **human**: reviewers, spend authorization, sessions | run the recorded protocol for whichever gains capacity first |
| `libsql-distribution.md` | 0.10.0 rebase decision is due | **human**: rebase or re-defer | decide and record |
| `actions-lockfile-evaluation.md` | verdict Defer, four preconditions recorded | **human**: policy decision | leave deferred until a precondition changes |
| `dependency-checkpoints.md` | next checkpoint 2027-02-15 | calendar | nothing until then |
| guardian-proxy residuals | failed audit write still allows the call; caller identity from a client header; client errors echo upstream; no audit rotation and unredacted parameters | **human**: each changes the documented fail-open/audit contract | decide per item against `.agents/skills/fail-closed-proxy/SKILL.md` |

## Recently closed by this queue

- #805 — #934 closed the remaining slice: a declared isolation executor and the
  isolation policy it records.
- #906 — merged as `chore(release): v0.13.0`; the proposal is no longer held.
- #916 — #925: `release scaffold` ships with `--self-test`, detection overrides
  and a generated `[release]` table; #682 keeps the adopter review.
- #895 — #962: an explicit repository-root product skill; #884 keeps the
  revision comparison.
- #881 — #951: publication stages recorded per run and reconciled on recovery.
- #879 — #941: documented commands and flags validated against the Clap tree.
- #878 — #952: historical eval runs compared only when configurations match.
- #883 — #950: affected skill evals selected from a diff, coverage gaps
  explained.
- #885 — #939: portable eval maintenance with read-only drift checks.
- #863 — #935: the installer and its SHA-256 ship with each release.
- #807 — #942: task-level success and paired pass@k reported apart from
  assertion scores.
- #753 — #938: opt-in dependency readiness and fenced claims for parallel
  agents.
- #684 — #932, #872 and #817: the shell-routed sensor ratchet reached its
  recorded state, with a wontfix rationale per remaining entry.
- #899, #907, #908, #909 — a failing run could abort instead of reporting its verdict: `println!`/`eprintln!` panic when the sink refuses a write (`EPIPE`, `EAGAIN`, `ENOSPC`), and the panic hook then filed the abort as an internal defect, which is how the duplicates were generated. Fixed by #910: `output::out`/`output::err` retry a transient refusal and never panic, proved against the released `v0.12.0` binary (`/dev/full`: SIGABRT before, exit 1 after).
- #805 slice 1 — #911: the sandbox no longer mirrors `evals/`, and the deterministic and baseline arms grade from the controller copy instead of a directory the subject can write.
- #888 — #905: `lint` measures every guide in UTF-8 bytes against `[guides] budget-bytes`, and the entry point was cut from 47,749 to 31,627 bytes.
- #900, #892 — v0.12.0 was tagged but unpublished; the tagged recovery run published crates.io, npm, the immutable Release and the `release/verified/v0.12.0` receipt.
- #691 — release gate could not post a receipt (#690, #694); v0.7.0's receipt exists.
- #692 — this index omitted live records; #693 fixed it.
- #696 — `pin-project-lite 0.2.17` was yanked; #697 replaced it.
- #695 — the `dora_sensor` fixture inherited `CARGO_TARGET_DIR`; #701 fixed it.
- #702, #703, #704 — guardian-proxy and persistence hardening from a workspace review.

## How to use this file

1. Pick the highest row whose blocker is empty.
2. Implement it in its own worktree; verification is the repository's sensors, not this table.
3. When it merges, move the row to "Recently closed" with the PR number; when it gains a blocker, name the blocker exactly — "needs design", not "blocked".
