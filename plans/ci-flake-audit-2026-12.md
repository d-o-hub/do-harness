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
  (`msrv`, Nov 24: attempt 1 failed on this test; attempt 2 was green but the
  run itself stayed red on `verify`, so the failure clears only at job level),
  run
  [46617845062](https://github.com/d-o-hub/do-harness/actions/runs/46617845062)
  (`msrv`, Dec 2, commit `d3f01084`: attempt 1 failed, attempt 2 green), and
  run
  [46173498442](https://github.com/d-o-hub/do-harness/actions/runs/46173498442)
  (Nov 28).
- **Symptom:** the child's stderr is `.../bin/dirname: Text file busy`,
  followed by `cd: null directory` and `/lib.sh: No such file or directory`;
  the assertion reports `DO_HARNESS_REQUIRE_TOOLS=1 run must explain the
  missing parser`.
- **Root cause:** the test copied `dirname` into a private `bin/` and ran it
  immediately, then did so again for each of its three scenarios. Executing a
  just-written executable races the kernel's release of that file's write-deny
  bit, and a fork in another test thread can hold the copy's write descriptor,
  so `execve` returns `ETXTBSY`. The same class is documented in the sibling
  helper `ci_parity.rs::assert_missing_tool_policy`.
- **Fix:** link the stub with `std::os::unix::fs::symlink` instead of copying
  it, once before the scenarios. A symlink opens no write descriptor to the
  target inode, so no sibling fork can inherit one: the window is removed, not
  narrowed, and the fix contains no retry. The `python3` shim is still written
  once at setup and no CI failure names it.
- **Not claimed:** the race itself was not forced locally on this 2-vCPU
  sandbox. The evidence is the CI logs above plus the mechanism.
- **Regression evidence:** `cargo test -p do-harness --test ci_parity
  action_pins` passes 3/3; `clippy -D warnings` and `fmt --check` are clean.

### 2. `no_profraw_litter_beside_sources`

- **File:** `crates/do-harness/tests/profraw_litter.rs` (the guard); the cause
  is in the fixtures that spawn the built binary.
- **Observed on:** runs
  [46149184486](https://github.com/d-o-hub/do-harness/actions/runs/46149184486)
  (scheduled, Nov 28),
  [46268453894](https://github.com/d-o-hub/do-harness/actions/runs/46268453894)
  (Nov 29) and
  [46379007922](https://github.com/d-o-hub/do-harness/actions/runs/46379007922)
  (release preflight, Nov 30, commit `606df20`, which lists 11
  `default_4422640835342509158_*` files at the repository root). Each failed
  the `coverage` sensor because this guard fired.
- **Reproduction (independent):** on the pre-fix tree, an instrumented binary
  (`RUSTFLAGS=-Cinstrument-coverage`) running the `compliance` fixture exits 0
  but leaves `default_11089589771721676267_0_36956.profraw` and a sibling at
  the repository root, and the guard exits 101. At the fixed head the same run
  leaves nothing and the guard exits 0.
- **Root cause:** fixtures spawn the built binary directly. An instrumented
  child that starts without `LLVM_PROFILE_FILE` writes
  `default_<signature>_<pid>.profraw` into its working directory, which for
  these fixtures is the repository root. The first attempt at this fix covered
  six files and was incomplete: at that head `version.rs`,
  `loc_sensor_gate.rs` and `provenance_sensor.rs` still left 12 files behind.
- **Fix:** a new `crates/do-harness/tests/support/bin.rs` applies the redirect
  unconditionally (`NUL` on Windows, `/dev/null` elsewhere) and every direct
  spawn, plus the shell and `git` handoffs that run the binary, goes through
  it — 41 files touched.
- **Why unconditional:** a redirect gated on the variable already being present
  cannot help a child whose parent scrubbed it, which is why a plain
  `cargo llvm-cov nextest` run inherits the path and does not litter while the
  CI coverage sensor does. LLVM ignores the variable in a non-instrumented
  binary, so the plain suite is unaffected.
- **Remaining limit:** the end-to-end proof is the `coverage` sensor, which
  runs in the `scheduled` and `release` gates but not on a pull request. The
  guard and focused instrumented runs pass locally; the scheduled gate is the
  final confirmation.

## Already fixed upstream (no action needed)

### 3. `audit_recovery` tests on Windows

- `a_failing_audit_is_retried_and_then_reported_clean` and
  `a_persistently_failing_audit_stays_bounded`
  (`crates/do-harness/tests/audit_recovery.rs`) failed on the `windows-tests`
  shard across runs 45463456769, 45599975829, 45611091143, 45618603826,
  45626797358, 45634502022 (Nov 24–25).
- All of these runs predate commit `ba9380f` (merged **2026-11-25T18:27:10Z**,
  PR #623), which added `#![cfg(unix)]` to the whole file. The module's own
  doc comment already attributes the failure to the Windows runner sharing
  one `CARGO_HOME` advisory database across concurrent dogfood sandboxes.
  There is no post-`ba9380f` occurrence anywhere in the Nov 25–Dec 4 dataset.
  No fix needed; the exclusion already landed.

### 4. `status_is_deterministic`

- `crates/do-harness/tests/status.rs:410` failed 7 times across Nov 26–28
  (runs including 46073796931, 46145480353, 46146009562,
  46147466272, 46147473512, 46147571164, 46147621142), always the same
  assertion.
- All predate commit `516ecc7` (merged **2026-11-30T20:48:16Z**, PR #685),
  which rewrote `status.rs` / `evidence/mod.rs` / `status/scenarios.rs` /
  `verify/evidence_write.rs` for deterministic evidence references. Run
  locally 8 consecutive times on current `main` (`6c3e576`): 8/8 green. No
  occurrence after Nov 28 in the dataset. No fix needed.

## Coverage gate deficit on `main` (not a test flake)

- Run
  [47273622527](https://github.com/d-o-hub/do-harness/actions/runs/47273622527)
  (scheduled, Dec 4, commit `eb18e004`) failed with no failing test:
  `2138 tests run: 2138 passed (1 leaky), 3 skipped` and
  `Line coverage is 69.59% (target 70%, deficit 1%)`. The Nov 28–29 scheduled
  failures were the profraw guard above, a different cause.
- Recorded as its own finding; this PR does not change the gate, its threshold,
  or what it counts.

## Checked and not confirmed

An earlier review suggested runs 45789218085 and 45463456769 hid
`loc_sensor_gate` and `commitlint` test failures. Reading both logs, they do
not: in 45789218085 every `loc_sensor_gate` case and
`hook_script::tests::commitlint_message_mode_accepts_single_word_subject`
passed, and the run failed on `pr-triage` skill evals (11 of 143 cases missing
their expected output) plus runner install steps. In 45463456769 the failing
test was `audit_recovery::a_failing_audit_is_retried_and_then_reported_clean`
on Windows, the signature covered by the audit-recovery section.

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

- `cargo check -p do-harness --tests` — clean.
- `cargo clippy -p do-harness --tests -- -D warnings` — clean.
- `cargo fmt --check` — clean.
- `cargo test -p do-harness --test ci_parity action_pins` — 3/3 pass with the
  symlinked stub.
- `cargo test -p do-harness --tests --no-fail-fast` — every failing target was
  a missing Python module in this sandbox, not a source failure:
  `ModuleNotFoundError: No module named 'yaml'` in the `eval::*` unit tests and
  `'markdown_it'` in `ci_parity::docs_sync_fails_closed_without_cargo`. After
  `pip install pyyaml markdown-it-py`, `--test ci_parity` is 12/12 and
  `--test action_pins` is 63/63, with no source change.
- The same targets under `RUSTFLAGS=-Cinstrument-coverage` with a profile path
  in `/tmp` leave no `*.profraw` beside sources, and the guard passes.
- Focused instrumented runs of the fixtures that spawn the binary leave no
  `.profraw` beside sources; the `coverage` sensor itself only runs in the
  scheduled and release gates.
