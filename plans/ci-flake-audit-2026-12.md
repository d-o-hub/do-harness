# CI intermittent-test audit (Nov 20 – Dec 4, 2026)

Durable record of the flaky-test audit of `d-o-hub/do-harness` CI, requested to
find tests that fail intermittently, fix the root cause (no retries, no
skips), and record what was fixed, what could not be reproduced, and which
failures are deterministic or infrastructure rather than flaky.

## Dataset and coverage

- Window: workflow runs created `2026-11-20T13:18:26Z`–`2026-12-04T14:10:32Z`,
  fetched via three non-overlapping `created:` date-range queries against the
  GitHub Actions runs API (avoiding the 1,000-result cap of a single
  unfiltered list): 319 runs (Nov 20–24), 648 runs (Nov 25–29), 273 runs
  (Nov 30–Dec 4) — 1,240 unique runs.
- Conclusions: 1,049 success, 73 failure, 58 `action_required`, 36
  `cancelled`, 20 `startup_failure`, 3 `skipped`, 1 `null`. 24 runs had a
  second attempt; both attempts were inspected for every rerun.
- `startup_failure` runs expose zero jobs and zero check runs through the API
  — no logs exist to classify them as test failures or otherwise; they are
  excluded from the findings below as unclassifiable, not assumed flaky.
- Two attempt logs (`45405179778`, `45405179890`) returned `failed to get run
  log: log not found` (expired/unavailable) and could not be classified.
- `cancelled` conclusions were checked for a failed job underneath; the
  overwhelming majority are `pr-required` reporting a cancelled dependency
  with no failing step of its own (a superseded push or concurrency-group
  cancellation), not a test failure.

## Fixed in this PR

### 1. `action_pins_sensor_fails_closed_without_the_yaml_parser`

- **File:** `crates/do-harness/tests/ci_parity/action_pins.rs`
- **Observed on:** run
  [45484263625](https://github.com/d-o-hub/do-harness/actions/runs/45484263625)
  (`msrv` job, Nov 24, attempt 1 fails / attempt 2 passes, same commit) and
  independently on run
  [46617845062](https://github.com/d-o-hub/do-harness/actions/runs/46617845062)
  (`msrv` job, Dec 2, attempt 1 fails / attempt 2 passes, same commit
  `d3f01084`); also
  [46173498442](https://github.com/d-o-hub/do-harness/actions/runs/46173498442)
  (Nov 28).
- **Symptom:** `check-action-pins.sh` reports `cd: null directory` and
  `/lib.sh: No such file or directory`; the root cause line in the subprocess
  stderr is `.../bin/dirname: Text file busy`.
- **Repro:** `cargo test --test ci_parity -p do-harness -- action_pins`
  passed reliably in this sandbox (5/5 runs, before and after the fix); the
  underlying kernel race was independently confirmed by compiling a trivial
  program instrumented for coverage (`rustc -Cinstrument-coverage`) and, in a
  separate experiment, forcing concurrent `cp`-over-a-running-executable
  contention, both of which reproduce `ETXTBSY`-class busy errors in this
  sandbox. Forcing the exact single-process race locally (2 vCPUs) was not
  achieved; the two independent CI occurrences (three weeks apart, different
  commits, both passing on an immediate rerun at the same commit) are the
  primary reproduction evidence.
- **Root cause:** `run_scenario` re-wrote the identical `dirname` stub and
  `python3` shim into the same private `bin/` on every one of its three
  sequential invocations, even though their content never varies across
  scenarios — only the `CI`/`DO_HARNESS_REQUIRE_TOOLS` environment differs.
  Each redundant `std::fs::copy` + immediate `bash`-exec of `dirname` opened a
  fresh window for the kernel's known, already-documented deferred release of
  a just-written executable's write-deny bit (the same bug class already
  fixed in this file's sibling helper, `ci_parity.rs::assert_missing_tool_policy`,
  and in the harness's own `shell::retry_executable_busy` /
  `eval_walk.rs`), multiplying an already-rare race by 3x per test run for no
  behavioral reason.
- **Fix:** write the stub and shim once, before the three scenario calls,
  instead of once per call. This removes the redundant copy-then-exec
  entirely rather than retrying around it — there is no retry in the fix.
- **Regression evidence:** `cargo test --test ci_parity -p do-harness`,
  `cargo clippy --workspace --all-targets -- -D warnings`, and
  `cargo fmt --check` all pass on the changed file; 5 consecutive runs of the
  targeted test group are green.

### 2. `no_profraw_litter_beside_sources`

- **File:** `crates/do-harness/tests/profraw_litter.rs` (the failing
  assertion); root cause in six other test files.
- **Observed on:** runs
  [46149184486](https://github.com/d-o-hub/do-harness/actions/runs/46149184486)
  (`scheduled`, Nov 28),
  [46268453894](https://github.com/d-o-hub/do-harness/actions/runs/46268453894),
  [46271849158](https://github.com/d-o-hub/do-harness/actions/runs/46271849158),
  [46298656265](https://github.com/d-o-hub/do-harness/actions/runs/46298656265),
  [46307511635](https://github.com/d-o-hub/do-harness/actions/runs/46307511635)
  (Nov 29, `scheduled`/`release`), and
  [46379007922](https://github.com/d-o-hub/do-harness/actions/runs/46379007922)
  (Nov 30 `release`) — the last of these ran on commit `606df20`, the exact
  commit that shipped the prior coverage-profile fix (PR #676), proving that
  fix was incomplete.
- **Symptom:** the sensor finds `default_<hash>_<n>_<pid>.profraw` files
  beside the repository sources after an instrumented (`cargo llvm-cov`)
  suite run, e.g. run 46379007922 reported 11 files sharing one hash
  signature at the repository root.
- **Repro:** compiled `rustc -Cinstrument-coverage -o hello hello.rs` and ran
  it with `LLVM_PROFILE_FILE` unset: it wrote
  `default_<hash>_0_<pid>.profraw` into its CWD, matching the leaked-file
  naming exactly. Run again with `LLVM_PROFILE_FILE=/dev/null` (the fix):
  zero litter.
- **Root cause:** `crates/do-harness/src/spawn_env.rs` (landed by PR #674 /
  `52bdabd`, hardened by PR #676 / `606df20`) redirects
  `LLVM_PROFILE_FILE` to the null device at the *production* spawn sites that
  scrub a child's environment (`sensors/exec.rs`, `job/executor.rs`,
  `design_review/reviewer.rs`). It was never applied to **test-only** direct
  spawns of the compiled `do-harness` binary. Six test files construct
  `Command::new(env!("CARGO_BIN_EXE_do-harness"))` directly (22 call sites)
  instead of routing through the already-established
  `tests/support::harness()` / `isolate_command()` helper that every other
  CLI-driving test uses, so under an instrumented suite run each of those
  child processes falls back to LLVM's default profile name in its inherited
  CWD (the repository root), producing the litter — on every instrumented
  (`coverage`/`scheduled`/`release`) run that happens to exercise one of
  these tests, independent of the two earlier "fixes".
- **Files fixed:** `sensor_boundaries.rs` (7 sites), `consumer_boundaries.rs`
  (5), `skills_drift.rs` (3), `pr_waivers.rs` (3), `sensor_env.rs` (2),
  `compliance.rs` (2).
- **Fix:** add `.env("LLVM_PROFILE_FILE", "/dev/null")` to every
  unprotected `Command::new(env!("CARGO_BIN_EXE_do-harness"))` call, matching
  the redirect every other spawn site in the suite already applies. No skip,
  no retry — the test's own assertion is unchanged.
- **Regression evidence:** `cargo test --test <file> -p do-harness` is green
  for all six files plus `profraw_litter` and `ci_parity`;
  `cargo check --workspace`, `cargo clippy --workspace --all-targets -- -D
  warnings`, and `cargo fmt --check` are clean; the `rustc
  -Cinstrument-coverage` experiment above directly demonstrates the fix
  prevents the exact litter signature seen in CI (`cargo-llvm-cov` itself is
  not installable in this sandbox within budget, so the full instrumented
  workspace suite was not re-run end-to-end).

## Already fixed upstream (no action needed)

### 3. `audit_recovery` tests on Windows

- `a_failing_audit_is_retried_and_then_reported_clean` and
  `a_persistently_failing_audit_stays_bounded`
  (`crates/do-harness/tests/audit_recovery.rs`) failed on the `windows-tests`
  shard across runs 45463456769, 45599975829, 45611091143, 45618603826,
  45626797358, 45634502022 (Nov 24–25).
- All of these runs predate commit `ba9380f` (merged **2026-11-25T19:27:08Z**,
  PR #623), which added `#![cfg(unix)]` to the whole file. The module's own
  doc comment already attributes the failure to the Windows runner sharing
  one `CARGO_HOME` advisory database across concurrent dogfood sandboxes.
  There is no post-`ba9380f` occurrence anywhere in the Nov 25–Dec 4 dataset.
  No fix needed; the exclusion already landed.

### 4. `status_is_deterministic`

- `crates/do-harness/tests/status.rs:410` failed 7 times across Nov 26–28
  (runs including 45789218085, 46073796931, 46145480353, 46146009562,
  46147466272, 46147473512, 46147571164, 46147621142), always the same
  assertion.
- All predate commit `516ecc7` (merged **2026-11-30T21:48:14Z**, PR #685),
  which rewrote `status.rs` / `evidence/mod.rs` / `status/scenarios.rs` /
  `verify/evidence_write.rs` for deterministic evidence references. Run
  locally 8 consecutive times on current `main` (`6c3e576`): 8/8 green. No
  occurrence after Nov 28 in the dataset. No fix needed.

## Could not reproduce / not flaky (deterministic or infrastructure)

- **Windows npm shim fallback** (`integrations/npm/test/shim.test.mjs:199`,
  "shim downloads and runs the Windows binary when the platform package is
  missing") failed identically with `ERR_ASSERTION` on 5 distinct commits
  across Nov 23–24 (runs 45197248382, 45251218859, 45379932303, 45387448192,
  45405539217). No passing Windows run of this exact test exists in-window to
  establish intermittency; this reads as a standing Windows-only gap, not an
  alternating flake. Left unfixed and unaudited beyond this note — it is a
  separate, likely deterministic, issue outside this task's "intermittent"
  scope.
- **`workflow-benchmark`** (`scripts/workflow_benchmark/tests.py`):
  `ValueError: fixture manifest mismatch` in
  `test_budget_profile_max_authorized_bounds` and
  `test_resume_with_stub_adapter_persists_sessions_and_wall_budget` failed
  identically on 5 runs Nov 24 (45374211193, 45387465467, 45408251428,
  45425631546, 45437259427). Deterministic fixture/manifest version skew, not
  nondeterministic — out of scope for this audit.
- **`release-impact-matrix: unknown option --self-test`** (45463584843,
  45484263625) — a deterministic CLI argument mismatch, not a flake.
- **`sdk-python-test` / `sdk-pack`** (45371211024) — deterministic missing
  dependency (`No module named pytest`) and a packaging script error on that
  runner snapshot, not flaky.
- **`no_profraw_litter_beside_sources` at `46379007922`** is covered above
  (fixed); earlier coverage-job failures on the same signature pre-date the
  fix window and are the same root cause.
- **Workflow-level failures** (`RELEASE_TAG: unbound variable` on
  46879441706, `verify-published` skipped on 46858439650, external model
  402-quota on 46736355983, coverage 69.59% vs. a 70% target on 47273622527,
  semver major-bump gate on 47230908805, a dirty release-candidate binary on
  47326620590) are deterministic policy/workflow conditions or external
  infrastructure, not intermittent test failures, and are out of this audit's
  scope.
- **`action_required`** conclusions are approval gates (e.g. external PR
  workflow dispatch), not failures.
- Two run-attempt logs (45405179778, 45405179890) were unavailable
  (`log not found`) and could not be classified either way.

## Verification run on this PR's changes

- `cargo check --workspace` — clean.
- `cargo clippy --workspace --all-targets -- -D warnings` — clean.
- `cargo fmt --check` — clean.
- `cargo test --test ci_parity -p do-harness` — 12/12 pass (5 repeated runs
  for the action-pins fix).
- `cargo test --test sensor_boundaries --test consumer_boundaries --test
  skills_drift --test pr_waivers --test sensor_env --test compliance --test
  profraw_litter -p do-harness` — all green.
- `cargo test --workspace --lib --bins --tests` — green except for tests that
  need local tools this sandbox lacked (`PyYAML`, `cargo-llvm-cov`); those
  gaps are environment-only and unrelated to this change (confirmed by
  installing `PyYAML` locally and re-running, which turned those failures
  green without touching any source file).
