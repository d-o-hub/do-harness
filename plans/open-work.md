# Open work: issues and plan residuals

> **Status:** live — the single queue for "what is left, who can move it, and what proves it".
> **Maintained:** update on every merge, close, or new blocker. Recorded 2026-12-04.

This file exists so the backlog is one list rather than a directory of epics plus a
GitHub issue tracker. Each row names the evidence that it is still open and the
smallest next action. A row whose next action needs a human is marked so: the
harness can write code, but it cannot grant a registry publisher, approve a spend,
or decide a design.

## Queue

| Item | What remains | Blocked by | Next action |
| --- | --- | --- | --- |
| #684 | 25 shell-routed sensors; `docs sync`/`docs links`/`docs examples`/`docs pins`, `metrics tokens`, `magic-numbers`, `check-invariants` and `ci-workflow-costs` are native, and every remaining entry has a recorded `wontfix` (external tool or CI-only job) in `plans/invariants.json` | each port needs its own push/PR/merge cycle | port `docs impact` next (the review packet and acknowledgment digests), then re-argue a `wontfix` with the tool's own portability surface |
| #679 | all four subcommands are native and `auto-release.yml` runs them (#825); `scripts/release-manager.sh` is retired and `release self-test` is the shipped control | **#682** (`release scaffold`), which is unblocked by this | write the scaffold against the shipped gate |
| #682 | `do-harness release scaffold` emitting a release workflow | #679 first; boundary decision in `distribution-epic.md` | after #679 lands, write the scaffold against the shipped gate |
| #583 | both SDK packages are implemented; neither is on a registry | **human**: PyPI trusted publisher, npm bootstrap publish, `sdk-pypi`/`sdk-npm` environments + variables | create the grants, then enable `PUBLISH_SDK_*`; `release-complete` stays red if a channel is enabled without its grant |
| #575 | main ships the feature in a different shape than the branch; the cutover was deliberately deferred | **human**: design decision — adopt the branch's protocol-crate design or keep `config/plugins.rs` | decide, then either re-apply the richer design on main or close the branch as superseded |
| #499 | protocol and machinery landed; thresholds are placeholders | **human**: held-out evaluation runs and a GO/NO_GO verdict | run the protocol, fill the four `null` thresholds, record the verdict |
| #458 | adopter benchmark mechanics landed | **human**: spend authorization and a pinned model/adapter | authorize the run, then record provenance-labelled usage |
| #648 | timeline exists; no timed observations | **human**: reviewers and sessions | run protocol v1 (12 cases, 6 reviewers) and record the decision |
| `development-signals-epic.md` | implemented in PR #819: `check-coverage.sh` excludes test-only/vendored rows by default, reads the executed-test count and fails closed below the minimum, fails closed on a zero-line surface, and proves every rule with `--self-test` | **merge**: PR #819 | review and merge the PR; the PR-signal half (coverage on every pull request) stays open |
| `libsql-distribution.md` | the 0.10.0 rebase decision is due | **human**: rebase or formally re-defer against the tracked upstream issues | decide and record |
| `actions-lockfile-evaluation.md` | verdict is Defer, with four preconditions recorded | **human**: policy decision | leave deferred until a precondition changes |
| guardian-proxy residuals | a failed audit write still lets an allowed call through; caller identity comes from a client-supplied header; client errors echo upstream detail; the audit log has no rotation and records parameters unredacted | **human**: each changes the documented fail-open/audit contract, so it needs a design decision | decide per item, then implement against `.agents/skills/fail-closed-proxy/SKILL.md` |
| `dependency-checkpoints.md` | next checkpoint 2027-02-15 | calendar | nothing until then; a *yank* is not covered by a dated checkpoint (see #696) |

## Recently closed by this queue

- #691 — release gate could not post a receipt. Two causes: a skipped `tag-candidate` disabled the publish chain (#690), and the release-notes step read an undeclared `RELEASE_TAG` (#694). v0.7.0's receipt now exists and `release next` derives `0.8.0`.
- #692 — `plans/` index omitted eight live records and three status lines were stale (#693).
- #696 — `pin-project-lite 0.2.17` was yanked, so `audit` failed every push (#697).
- #695 — the `dora_sensor` fixture no longer inherits `CARGO_TARGET_DIR` (#701).
- #702, #703, #704 — guardian-proxy and persistence hardening from a workspace review: unmediated MCP methods are denied by default, audit records bind `seq` and `created_at`, upstream bodies are capped while streaming, the upstream host is parsed with the client's own URL parser, hostnames are vetted at connect time, and concurrent first-run migrations keep the pre-migration backup. Docs-only pull requests now skip the MSRV, Windows and macOS jobs.

## How to use this file

1. Pick the highest row whose blocker is empty.
2. Implement it in its own worktree; verification is the repository's sensors, not this table.
3. When it merges, move the row to "Recently closed" with the PR number; when it gains a blocker, name the blocker exactly — "needs design", not "blocked".
