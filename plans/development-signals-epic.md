# Epic: Development Signals and the Completion Contract

> **Status:** implementation complete (Issues 1–8)
> **Related:** runtime-neutral signal sets, change-aware applicability,
> evidence freshness, lean adoption contract, DeepSeek Harness bundle
> **Created:** 2026-09-11

## Why

`do-harness` had strong primitives (sensors, JSON reports, retries, evidence,
Git SHA, hash chains) but no answer to: which checks apply to the current
change, whether previous evidence is still valid, and how another runtime
cheaply distinguishes green/red/stale/missing. This epic makes development
signals a first-class, runtime-neutral completion contract.

## Slices

| Slice | Exit criteria | Task |
|-------|---------------|------|
| Signal sets | `[signal-sets]` parsed/validated, `verify --set` runs a set, JSON exposes `signal_set`, legacy configs unchanged | 31 |
| Change-aware applicability | `when-changed` globs, untracked/renamed/deleted discovery, fail-closed on discovery failure, `explain` reasons | 32 |
| Fingerprints + status | workspace/policy fingerprints, evidence schema v3, `status` green/red/stale/missing without running sensors | 33 |
| Lean AGENTS.md | ~50-line routing/completion contract, no mandatory HTN/event/ATDD, non-destructive, development-methodology skills not scaffolded | 34 |
| Evidence-driven init | detects repository, probes tooling, includes only proven signals, executes the baseline, JSON report, red exits non-zero | 35 |
| DSH development_signals | out-of-tree plain-JS bundle, raw typed tool over fixed argv via `ctx.subprocess`, JSON validated, missing binary actionable | 36 |
| DSH completion gate | `agent/turn-stopping` checks cheap `status` only, steers specific reasons, bounded loop safety, fiber-scoped disposal | 37 |
| E2E dogfood + CI | real-binary green→edit→stale→verify→green, red blocking, docs-only selection, CI bundle job | 38 |

## Boundaries

- **do-harness owns:** sensor execution, signal sets, changed-file
  applicability, fingerprints, evidence, freshness, explanations, status.
- **Agent runtime owns:** context injection, sandboxing, process lifecycle,
  permissions, continuation, UI.
- **DSH adapter owns:** the typed tool, `ctx.subprocess` invocation, optional
  completion interception. It contains no verification policy.

## Evidence

- Rust acceptance suites: `tests/signals.rs` (8), `tests/changes.rs` (6),
  `tests/status.rs` (8), `tests/init_bootstrap.rs` (4), dogfood (7).
- JS bundle tests: unit (21) + real-binary e2e (3) under
  `integrations/deepseek-harness/test/`.
- CI: `verify.yml` runs `verify --set verification` + `status` green + a
  separate `dsh-bundle` job.
- Central contract: `green -> edit -> stale -> verify -> green`, proven with
  the real binary (Rust `status.rs` and JS `e2e.test.mjs`).

## Follow-up

- DORA fifth metric (2026-10-14, #309): `deployment rework rate` derived per
  deploy range with `max_rework_rate` policy (migration `0022`,
  `plans/dora.json` plus `plans/baselines.json` 2→3 by reviewed file edit
  since bless only lowers).
  Landed outside the original 8 slices; the `dora` sensor stays warn/report-only.
- Skill-eval health as of 2026-10-14: `do-harness eval --strict-fixtures` 13/13
  skills green, all pass_rate 1.00; `overlap` WARN pairs unchanged and recorded
  in `plans/invariants.json`; `learn --draft` reports no sensor at ≥3 fires.
- Evidence invalidation (2026-10-12, #294): verification rejects green when
  inputs change mid-run, so the `green -> edit -> stale -> verify -> green`
  contract holds even under concurrent edits.
- Task fix (2026-10-14, #306/#310): methodless tasks can reach done through
  empty sensor gates; PR triaged and squash-reworded locally, merged 2026-10-15
  (`9dbf2eb`, 12/12 checks). Tasks 1–3 (landed #292/#293/#294) marked done;
  board 5/5 done.
- Ops (2026-10-14): an uncapped full local verify invoked the host OOM killer
  (`opencode` shot twice); local verify/push now requires `CARGO_BUILD_JOBS=2`
  plus `CARGO_INCREMENTAL=0`, see `AGENTS.md` hooks. The 13:40 round killed
  `node` (60MB victim) mid-push while the heavier no-`--set` hook ran as the
  hog; host fix chosen: swap 4G→12G plus earlyoom; agent-side: wrap heavy runs
  in `systemd-run --user` memory caps.
- Root cause (2026-10-14): the coverage OOM is one test —
  `concurrency::concurrent_verify_record_and_advance_keep_chain_intact` passes
  in ~3s normally but balloons past 11GB anon under llvm-cov (timing-sensitive
  retry storm under instrumentation slowdown), killing every pre-push hook.
  Fixed 2026-10-15 in `f7a6cff` (wave sizes shrink when `LLVM_PROFILE_FILE` is
  set, nextest threads bounded, dev `opt-level 3` dropped); verified the same
  day: 1 passed in ~46s under `cargo llvm-cov nextest` inside an 8G
  `systemd-run` cap, lcov.info fresh.
- Pre-push hook sensor selection (2026-10-15): an empty `pre-push` list
  (`do-harness.toml`) means the **full** suite runs on every push — including
  `coverage` (the OOM amplifier above), `powerset`, `machete`, and the network
  `audit` — contradicting the "kept out of fast-loop hooks" comments on those
  sensors. Recommended: enumerate the push-gate sensors explicitly, or support a
  `@set` reference in the hook schema. See `plans/archive/analysis-followups.md` (A10).
- Coverage as a PR signal (2026-10-15): the `coverage` sensor runs only in the
  `release` set, so regressions land silently on `main`; and
  `scripts/check-coverage.sh` measures with no test-code exclusion, so the 70%
  figure includes ~20k lines of self-covering test code. Recommended: a
  `--ignore-filename-regex` for tests plus a PR/scheduled coverage run and a
  minimum-test-count guard. See `plans/archive/analysis-followups.md` (T1/T2/T7).
- Coverage surface (2026-12-12, #804): `scripts/check-coverage.sh` now excludes
  test-only and vendored rows (tests, fixtures, vendor, target, node_modules,
  `*_tests` modules, cargo registry) from the percentage by default, with
  `--ignore-filename-regex`/`DO_HARNESS_COVERAGE_IGNORE` replacing the surface;
  reads the executed-test count from the run's own `N tests run` summary and
  fails closed when it is unreadable or below `--min-tests` (default 1); fails
  closed on a zero-line surface; prints the measured/excluded file and test
  counts; and proves every rule with `--self-test`, which turns red when a rule
  is removed. The PR-signal half (coverage on every pull request) stays open:
  the sensor remains in the `scheduled`/`release` sets.

- Committed-range selection benchmark (2026-11-05, #441): `scripts/benchmark-selection-range.py`
  times read-only `explain --set all` with and without `--since origin/main`
  (median of 5) on two synthetic fixtures it creates (Rust `Cargo.toml` +
  `src/main.rs`; Node `package.json` + `index.js`; both with a bare
  `origin/main` and a committed change), then runs one real verify pair.
  Observed: rust-fixture explain 0.0203 s with `--since` vs 0.0048 s
  without (selected/total 1/2 vs 2/2); node-fixture 0.0299 s vs 0.0071 s
  (1/2 vs 2/2). Verify with `--since` executed 1 sensor, unfiltered 2
  (0 reused/0 skipped; no recorded beats). Observation only — no timing
  improvement is claimed; the range path resolves refs and diffs, so its raw
  wall time is higher than unfiltered selection.

## Non-goals

- No DeepSeek-specific logic in the Rust core.
- No reimplementation of DSH instructions, skills, sandboxing, or lifecycle.
- No LLM-decided required checks and no full suite on every agent turn.
