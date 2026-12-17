# Release reliability and the open-issue register

> **Status:** active register — append a row per incident or experiment, never
> rewrite history
> **Scope:** `plans/` (volatile status and project-specific evidence), not a
> shipped guide. Shipped rules distilled from this file live in
> `docs/releasing.md`, `.agents/skills/harness/references/heuristics.md`, and the
> two skill files named in "Verified lessons".

The release pipeline's failures are not one bug. They are a chain: a workflow fix
applied to a payload that cannot pass, a tag created before the proof, a policy
exception that leaked into every adopting repository, and a "published" verdict
that no consumer had checked. This file records each incident with the evidence
that identified it, the fix that removed the cause, and the receipt that proves
the fix.

## 1. v0.7.0 dispatch failures

| Run | Reported sensors | Checkout | Diagnosis |
| --- | --- | --- | --- |
| [46271849158](https://github.com/d-o-hub/do-harness/actions/runs/46271849158) | `coverage` | `fb476cc5` | `profraw_litter::no_profraw_litter_beside_sources`: scrubbed instrumented children wrote `default_*.profraw` beside the sources |
| [46298656265](https://github.com/d-o-hub/do-harness/actions/runs/46298656265) | `coverage`, `audit` | `fb476cc5` | same, plus `RUSTSEC-2026-0620` |
| [46307511635](https://github.com/d-o-hub/do-harness/actions/runs/46307511635) | `coverage`, `audit` | `fb476cc5` | same |
| [46379007922](https://github.com/d-o-hub/do-harness/actions/runs/46379007922) | `coverage`, `audit` | `fb476cc5` | same |
| [46379069436](https://github.com/d-o-hub/do-harness/actions/runs/46379069436) | none (green) | `606df20e` | re-cut tag `v0.7.0` after #674/#676 |

What the four red runs establish, and what they do not:

- **The dispatch workflow SHA and the payload SHA are different facts.** Every
  red run executed a newer `release.yml` against `fb476cc5`. Three of the four
  failed identically because the *payload* was unfixable by re-dispatch. A
  workflow-file fix cannot repair a deterministic payload failure, and a green
  re-run of the same payload is not possible at all.
- **First evidenced fix per sensor.** `coverage`: #674 redirected the profile at
  every scrubbed spawn site (`design_review` env_clear, `job` executor env_clear,
  `sensor` environment allowlist) instead of mutating the environment globally;
  #676 made the redirect test itself instrumentation-safe. `audit`:
  see §2.
- **The green run is not proof of the new behaviour.** `v0.7.0` was released from
  a re-cut tag that included the fixes, with the *old* pipeline shape (tag first,
  proof second). It proves the sources; it does not prove `resolve` /
  `tag-candidate` / `release-complete`, which need the live proof in §6.

Prohibited remedies, recorded because each was tempting: skipping
`profraw_litter`, deleting source-tree profiles to make the sensor green,
downgrading the audit gate, or treating a newer workflow file as a patch for an
older payload.

## 2. Advisory policy that applied to every adopter

The native `do-harness helpers audit` helper passed four hardcoded
`--ignore` flags (`RUSTSEC-2026-0097`, `RUSTSEC-2024-0449`,
`RUSTSEC-2026-0543`, `RUSTSEC-2026-0620`). Because the helper is shipped surface,
an adopting repository's audit silently waived those four advisories — a
repository-specific exception applied as a universal one.

Fix: the ignore list moved into this repository's `.cargo/audit.toml`
(`[advisories].ignore`, bare ids with the rationale in adjacent comments, since
cargo-audit 0.22 rejects the `{ id, reason }` table form cargo-deny accepts). The
helper now passes only `--deny warnings`; `deny.toml` keeps the parallel
cargo-deny list, which may be smaller because cargo-deny resolves a smaller graph
and reports an unused ignore as `advisory-not-detected`. Evidence:

- `cargo audit --deny warnings` is green at the repo root and red from
  `crates/do-harness`, proving cargo-audit reads the file from the directory it
  runs in and does not walk ancestors.
- `audit_recovery::the_repository_advisory_policy_lives_in_one_scoped_file`
  keeps the two policy views coherent (every `deny.toml` ignore is also in
  `.cargo/audit.toml`).
- `audit_recovery::an_adopting_project_is_never_waived_by_this_repositorys_policy`
  runs the real helper against a clean adopter fixture: the same advisory is
  reported, and the logged argv contains no `--ignore`.

`RUSTSEC-2026-0620` (`curve25519-dalek` 4.1.3, AVX-512 arithmetic bug) is
reachable only through guardian-proxy's optional `agt-governance` feature via the
pinned `agent-governance` 3.2.2, whose `ed25519-dalek` 2.x requires
curve25519-dalek ^4; the >= 5.1.0 fix is unreachable until the AGT migration. That
retirement stays the existing 2027-02-15 checkpoint in
`plans/dependency-checkpoints.md`, not a global `--ignore`.

## 3. Ordering: tag before proof, assets before npm

Two independent inversions, both fixed in `release.yml`:

| Inversion | Symptom | Fix |
| --- | --- | --- |
| the tag existed before preflight ran | a deterministic payload failure left a tag that could only be retried (four times for v0.7.0) | `tag-candidate` writes the tag after strict preflight and all five builds; `resolve` refuses a candidate that is not the current green `main` commit or whose tag exists |
| npm was published from same-run rebuilds, after the Release but from `dist/` artifacts | a wrapper could be visible before the versioned asset it downloads, and the packaged bytes were not the published ones | `npm-publish` runs after `release` and packages `gh release download <tag>` assets; the Release is created on a proved 404 or reused only when immutable with exactly five archives plus `checksums.txt` |

`resolve` also drives every checkout from `release_sha`, so a recovery dispatch
runs the new workflow logic against the old payload and the old payload keeps its
own policy. Preflight asserts `git rev-parse HEAD == release_sha`, a clean tree,
and `evidence.release.json.git_sha == release_sha` with `signal_set == "release"`.

A dry run must be able to prove it wrote nothing, so the signing credentials live
only in `attest`: the build matrix keeps `contents: read` and no
`id-token`/`attestations` write, and `attest` downloads the five named archives
and attests them only when `mode != 'dry-run'`. `release` requires `attest`
success, so an unattested Release cannot be published. The workflow linters
(`yamllint`, `actionlint`, `action-pins`, `workflow-shell`) prove the shape; the
no-write property is a workflow-order fact that only the authorized dry run can
prove (§6).

### The CodeQL cache-poisoning alerts are a model false positive

PR #685's first CodeQL analysis reported 14 `actions/cache-poisoning/poisonable-step`
alerts, all on `release.yml`'s payload checkouts. Two independent upstream
reports establish the cause, both fetched and read on 2026-11-30:

- [github/codeql#23176](https://github.com/github/codeql/issues/23176) is the
  same shape: a resolver proves a trusted `main` commit, and the checkout is
  reported anyway because `UntrustedCheckoutQuery.qll` classifies any
  `needs.*.outputs.*` field whose name matches `head|sha|commit` as a PR-head
  source, independently of the taint flow. A CodeQL maintainer replied that the
  report is acknowledged as a false positive and that fixing it "is not a
  current product priority".
- [github/codeql#23006](https://github.com/github/codeql/issues/23006) shows the
  query also ignores the backend-enforced `cache-mode` (fix in progress in
  [github/codeql#22613](https://github.com/github/codeql/pull/22613)).

What our own model proves, and what the query cannot see: candidate mode requires
the checkout to be the *current* green `main` commit with a successful
`verify.yml` push run; recovery resolves an existing tag's peeled commit and the
Release's immutable asset set; both paths require repository write access to
dispatch. The real capability the query is about — saving into the default-branch
cache scope — is removed by the workflow's new `cache-mode: read`
([GitHub: cache-mode](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching#controlling-cache-access-with-cache-mode)):
the scoped cache token refuses every save, and a skipped save only logs an
informational message. `actionlint` 1.7.7 predates the key, so its scoped ignore
lives in `.github/actionlint.yaml` beside the existing `queue` ignore.

Residual uncertainty, stated rather than hidden: the deployed query does not yet
credit `cache-mode`, so the pull-request check stays red until the alerts are
dismissed as false positives or the upstream fix ships. A dismissal records this
reasoning on the alert; it does not change what the workflow is allowed to do.

## 4. Completion is a receipt, not a tag or a Release

`auto-release` used to derive from `gh release list --exclude-drafts`. A Release
with an empty or halved asset set counted as finished. Now:

- `release-complete` requires `verify-published`, `verify-windows-npm`, and every
  *enabled* SDK channel to be proved from the consumer's side, then posts
  `release/verified/<tag>` on the release commit with its own run as the target.
  A skipped SDK channel is accepted only while its `PUBLISH_*` variable is off.
- `scripts/release_identity.py receipt` returns the tag only for an immutable,
  non-draft Release with exactly the expected assets, a success status from
  `github-actions[bot]`, and a successful `release.yml` run at that status's
  target in the same repository. It returns nothing when the facts are readable
  and something is missing, and exits 2 when they are unreadable — a 403 is not a
  404.
- `do-harness release next` also derives `pending-release` for a version that
  is on `main` and merely waiting for its tag when the previous basis has no
  receipt: tagging it would put a second unreleased version ahead of an
  unfinished one.

**Bootstrap (pending authorization).** `v0.7.0` predates the receipt, so the
first gate after this lands holds instead of proposing. The documented recovery
is one approved tagged dispatch — `gh workflow run release.yml -f tag=v0.7.0` —
which reuses the immutable v0.7.0 Release, re-verifies crates.io and npm from the
consumer side, and posts the receipt. It publishes nothing new and moves no tag.
SDK registry variables are enabled only after that receipt exists.

## 5. Consumer receipts and registry limits

- **Windows npm wrapper (#565).** Exercised by
  [45988734559](https://github.com/d-o-hub/do-harness/actions/runs/45988734559)
  at `do-harness 0.6.0` with an isolated npm cache and an isolated
  `DO_HARNESS_CACHE_DIR`. #613/#626 implemented the checksum-fail-closed Windows
  download with no install hook, and
  `node --test integrations/npm/test/win32-download.test.mjs` is the negative
  control. There is no `do-harness-win32-x64` platform package on npm; the meta
  package publishes anyway, and the wrapper downloads the ZIP from the Release.
- **v0.6.0 multi-artifact cycle (#607).** Re-verified directly rather than quoted:
  `gh release view v0.6.0 --json isImmutable,assets,body` reports `isImmutable:
  true`, exactly six assets (`checksums.txt` plus the five archives) and both
  `## Consumer Impact` and `## Artifacts` in the body. The notes are immutable and
  are not amended. All five children (#602/#603/#604/#605/#606) are CLOSED, each
  with its own landed proof.
- **The bootstrap receipt is genuinely missing.** `gh api
  repos/.../commits/v0.7.0/statuses` returns no `release/verified/v0.7.0`
  context, and the Release is immutable with six assets — so an approved tagged
  recovery has something real to add and nothing to republish.
- **SDKs (#583).** Neither registry has `do-harness-sdk`; the repository has no
  `PUBLISH_SDK_PYPI`/`PUBLISH_SDK_NPM` variables. A successful offline
  `scripts/check-sdk-pack.sh --dist` run is package-shape evidence, not
  publication. Publication needs a one-time npm bootstrap and trusted-publisher
  grants (human approval at the point of action), and a live install of the exact
  version from a fresh destination.

## 6. Live proof still required

The repository-local proof is hermetic (temporary Git refs, captured API shapes).
Covered by a test, one case per line:

| Fact | Case |
| --- | --- |
| an annotated tag and a same-name branch resolve to the tag's commit | `test_an_annotated_tag_resolves_to_its_commit`, `test_a_branch_sharing_a_tags_name_never_resolves_the_tag` |
| a candidate must be the current green `main` commit | `test_candidate_requires_the_green_current_main_commit`, `test_candidate_refuses_a_moved_main`, `test_candidate_refuses_an_ungated_commit` |
| a candidate never moves an existing tag | `test_candidate_refuses_an_existing_tag`, `test_candidate_refuses_a_guessed_tag_shape` |
| a dispatch must run on `main`; a tag push compares the tag with the committed SHA | `test_dispatch_must_run_on_main`, `test_a_tag_push_compares_the_tag_with_the_pushed_commit` |
| an unreadable remote or API is never a verdict, and 403 is not 404 | `test_an_unreadable_remote_is_not_a_verdict`, `test_a_403_is_not_read_as_an_absent_release`, `test_a_404_is_an_absent_release` |
| an existing Release must be immutable with exactly the expected assets | `test_existing_release_must_be_immutable_and_exactly_asseted` |
| a receipt needs the exact assets, a success status from the bot, and a successful `release.yml` run at that status's target | `test_receipt_requires_a_complete_verified_release`, `test_receipt_refuses_every_incomplete_shape`, `test_receipt_treats_a_malformed_target_as_unreadable` |
| a dispatched run reports the dispatched ref, not the release commit, so a receipt must not compare them | `test_receipt_accepts_a_dispatched_run_whose_head_is_the_dispatch_ref` |
| `auto-release.yml` cannot stand in for `release.yml` as a receipt's target | `test_receipt_refuses_every_incomplete_shape` (the file name is compared, not a substring) |
| the notes composer and the matrix run from the workflow ref against the payload root, so a composer fix reaches an already-pushed tag | `test_the_release_composes_from_the_control_plane`, `test_control_detects_a_payload_composer`, `test_control_detects_a_call_without_the_payload_root` |
| the receipt reads the jobs its probes are gated on before the probes, so a failure there names the cause instead of a skip | `test_the_completion_gate_names_the_failing_prerequisite`, `test_control_detects_the_probe_read_first` |

The same entry points were also exercised **live, read-only**, against this
repository's production state (`gh api` reads only; nothing was created):

| Command | Observed |
| --- | --- |
| `resolve ... --tag v9.9.9 --candidate-sha 606df20e` | `{"mode":"candidate","release_sha":"606df20e...","release_tag":"v9.9.9"}` — the SHA is current green `main`, and an unused tag is accepted |
| `existing-release --tag v0.6.0` | `reusable` — immutable, exactly six assets |
| `receipt --tag v0.7.0` | exit 0, **no output** — proved incomplete (the missing bootstrap receipt) |
| `require-main --sha 606df20e` | exit 0 — `main` is that commit and carries a successful `verify` push run |

That is the resolution half of the live proof, not the pipeline: no dispatch,
tag, publish, or status was performed.

Not expressible hermetically, because they are workflow ordering rather than
resolver facts — a failed or missing build, an untagged dry run writing nothing,
a skipped enabled SDK channel, and a second upload on reuse are decided by job
`needs`/`if` edges and by the shell steps that call the helper.

The two step contracts a red run did expose — which tree composes the body, and
the order the receipt reads its jobs — are the exception, because both are
visible in `release.yml` itself: `scripts/tests/test_release_tooling_parity.py`
reads them as text, so a regression fails on the pull request that makes it
rather than on the tag. v0.12.0 (run 50041664742) is the reason they exist. What only a real
run can prove, in this order, each needing authorization:

1. an untagged `release.yml` dry run: five builds, no tag, no attestation, no
   publish, no receipt;
2. an approved tagged recovery of v0.7.0: unchanged assets, unchanged tag, a
   posted receipt naming that run;
3. the next authorized candidate release: tag created *after* preflight, every
   native artifact and registry install verified, and a green receipt.

Until then, the v0.7.0 success remains evidence about the *old* pipeline, and
this file says so rather than presenting it as proof of the new one.

## 7. Slice measurements

Wall clock on this workstation (Linux, debug binary unless noted), not a promise
about CI. Every number is a whole-process measurement, so it includes startup:
that is the cost an operator actually pays.

| Slice | Ordinary flow | Enforcing flow | Delta |
| --- | --- | --- | --- |
| task guards (#638), `task add` ×20 | 0.26 s | 0.26 s | below noise: one small policy read inside the existing transaction |
| task guards (#638), `task advance` ×5 (guard refuses) | 0.06 s | 0.12 s | ≈ +12 ms per transition (policy read, policy digest, task-scoped beat lookup) |
| scenario traceability (#639), Rust self-executing runner (6 cases) | — | 7.4 s for the binary, ≈1.2 s per case (each case spawns the harness, which spawns one child test process) | the runner is a real process per case by construction |
| Go adapter (#639), 1250 `go test -json` events | — | 0.32 s (`go run`, cold module cache) | linear in events; one row per test that asserts a branch |
| Node reporter (#639), 5 tests in 2 files | — | 0.15 s | one row per test that calls `t.diagnostic('SCENARIO_BRANCH: …')` |

Extra violations the enforcing flows found that the ordinary flows accept, from
the committed fixture matrix:

| Fixture | Ordinary flow | Enforcing flow |
| --- | --- | --- |
| advance with no task-scoped beat | advances | `unknown (evidence_missing)` |
| advance after a failing sensor beat | advances | `rejected (fresh_failure)` |
| advance after a policy edit (stale digest) | advances | `unknown (evidence_stale)` |
| add with `contract_version` mismatch | inserted | `rejected (contract_version_mismatch)` |
| add with no `contract_version` declared | inserted | `unknown (contract_version_unavailable)` |

Five additional refusals on the same fixture matrix, and the ordinary flow
inserts/advances in every one of them — which is the point of an opt-in guard.

## 8. Experiment mechanics (no live observations)

Both effectiveness experiments were corrected to refuse the accounting that
cannot support a verdict. Neither produced a measurement here: provider spend is
not authorized, so a fixture replay is mechanics evidence only.

| Experiment | Landed | Refuses | Live prerequisite |
| --- | --- | --- | --- |
| #458 adopter benchmark | fresh workspace per repeat, `(case_id, repeat_index)` pair identity, order counterbalanced per case and reversed per repeat, a third identity arm, paired 10,000-draw case bootstrap (seed 4581), GO/NO_GO/INCONCLUSIVE on the interval, `< 30` distinct cases always INCONCLUSIVE, and attempted/excluded/eligible rows per arm (21/3/18) | duplicate or mismatched pairs; an effect claimed from seven cases | provider authorization, a pinned model/client/adapter, cold cache per case and arm, user-approved spend, 600 s and three attempts |
| #499 fresh-context review | matched pairs only (equal frozen identity, opposite order positions), excluded-with-reason reporting, summed cost with the per-session cap, `stage` on findings, finite cost for a completed measurement, `pinned_at`/`pinned_from` before `pinned` | duplicates, single arms, same-order pairs, unresolved adjudication, missing or partial cost, unverified isolation — each yields INCONCLUSIVE with the reason | a metered, isolation-verified feasibility rerun before any protocol is pinned |

`--corpus benchmarks/adopter-v1.json` (provider-free) still reports
`inconclusive` with `distinct_cases: 7`, which is the rule working, not a result.

## 9. Timeline capture (#649)

The Python producer was replaced by `timeline --capture`; the sidecar, digest and
scope validation are the same contract, now executed by the binary that produced
the evidence. On this branch, merged with `origin/main` at `516ecc7` (which
already carries #669 and #685), the focused suites run green:

| Gate | Result |
| --- | --- |
| `cargo nextest run -p do-harness -E 'binary(timeline_capture) \| binary(timeline)'` | 11 tests, 11 passed |
| `cargo +1.85.0 check --workspace` | clean (MSRV floor) |

The cases cover same-second captures across worktrees with the same task id,
resumed runs, byte-exact binding, a conflicting binding, capture/render mutual
exclusion, a red capture that still exits 1, and rendering the association from
both `--evidence` and the captured `--status` snapshot. Adoption is not claimed:
no adopter has used it yet, and that is the remaining evidence from the issue.

## 10. Skill-eval state observed while landing this work

`do-harness eval --strict-fixtures` is red in this checkout for reasons that
predate the change, and the same failures reproduce on a pristine `origin/main`
worktree with the same binary:

- `harness` case 1 fails on missing `Cargo.toml`/`src/lib.rs` in its walkthrough
  fixture (a fixture setup problem, not a grading change);
- `pr-triage` case 2 fails on a fixture string (`not a readiness report`);
- `issue-to-pr` and `pr-triage` also report `grader-DRIFT` against this
  checkout's local bless baselines, which predate their graders' last commits
  (2026-11-11 and later). `--bless` is the documented remedy and was deliberately
  not run: it would record a baseline for graders this change did not touch.

## 11. Blocked prerequisites (explicit, not silently skipped)

| Work | Blocked on | Exact next authorized action |
| --- | --- | --- |
| #565 | done: closed 2026-11-30T17:58:25Z by `d-o-hub` | evidence cited at closure: [45988734559](https://github.com/d-o-hub/do-harness/actions/runs/45988734559) (`do-harness 0.6.0` with isolated npm and binary caches), #613/#626, and `node --test integrations/npm/test/win32-download.test.mjs` |
| #607 | done: closed 2026-11-30T17:58:49Z by `d-o-hub`; children #602–#606 all `CLOSED/COMPLETED` | evidence: immutable v0.6.0 Release with six assets and the `Consumer Impact`/`Artifacts` sections, recorded in §5 |
| #583 publication | npm bootstrap + PyPI/npm trusted publishers | approve the bootstrap, enable `PUBLISH_SDK_PYPI`/`PUBLISH_SDK_NPM` after the v0.7.0 receipt, then install `do-harness-sdk==<version>` and `do-harness-sdk@<version>` from fresh destinations |
| #575 publication and cutover | two new crates must exist on crates.io before the CLI can depend on them at runtime | one approved package-only release that uploads `do-harness-sensor` (protocol) then `do-harness-sensor-ruff` with trusted publishers configured; then move `do-harness-sensor` from `[dev-dependencies]` back to a runtime dependency and delete the CLI's duplicate parser. Proved now: with a runtime path+version dependency, `cargo publish -p do-harness` fails with ``no matching package named `do-harness-sensor` found``; as a path-only dev-dependency, `cargo package -p do-harness --no-verify` succeeds |
| #648 study | twelve sanitized real investigations plus eight maintainers (two ground-truth validators, six blinded reviewers) | run `plans/timeline-triage-study.md` unchanged: freeze the manifest and blinded answer key before timing, matched counterbalanced assignment, six-minute cap, 36 observations per arm, bootstrap CI with seed 648 |
| #458 adopter benchmark | provider spend authorization, a pinned model/client/adapter, cold cache per case and arm | approve the spend ceiling and the 600-second/three-attempt budget before any live arm runs; the paired bootstrap and 21/3/18 accounting are already in place |
| #499 fresh-context review | a metered, isolation-verified feasibility rerun before the protocol may be `pinned` | approve the metered rerun; the seven existing designs, two repeats per design and arm, and the $0.25 per-session ceiling are frozen in the protocol file |

## 12. Gates run for this branch

Recorded because a green claim is only as good as the command that produced it.
Every line was run on this workstation against the branch head, with the binary
built from that tree:

| Gate | Result |
| --- | --- |
| `cargo nextest run --workspace --no-fail-fast` | 2077 tests, 2077 passed, 3 skipped |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo +1.85.0 check --workspace` | clean (MSRV floor) |
| `do-harness verify --set verification --strict` | all 47 sensors passed |
| `do-harness status --set verification` | green, reason `current` |
| `python3 scripts/tests/test_release_tooling_parity.py` | 26 tests, OK |
| `bash scripts/release-manager.sh --self-test` | passed |
| `bash scripts/verify-published.sh --self-test` | passed |
| `bash scripts/check-package-contract.sh` | OK |
| `check-yamllint` / `actionlint` / `action-pins` / `shell` / `workflow-shell` | all clean, 0 findings |
| `check-artifact-versions` | adoption contract 0.2.0 -> 0.2.1, rust pack 0.1.2 -> 0.1.3 |
| `python3 scripts/workflow-benchmark.py --self-test` | 25 tests, OK |
| `python3 scripts/fresh-context-decision.py --self-test` | 33 tests, OK |
| `python3 scripts/check-workflow-shell.py` | 115 run blocks in 8 workflows |
| `node --test integrations/scenario-runners/node/reporter.test.mjs` | 3 tests, OK |
| `cd integrations/scenario-runners/go && go test ./...` | OK |
| `do-harness eval --strict-fixtures` | red for pre-existing reasons (§10); not a gate this change can turn green |

`contract-first` needed the documented `Contract-schema: additive-only` trailer:
the changed config files add a visibility widening and a parser delegation, not a
key or a field, so bumping `CONFIG_SCHEMA_VERSION` would make this binary write
files older binaries refuse for no benefit.

### Static-analysis gate (Codacy): 66 new issues, then zero

The first analysis of the branch reported `1 critical · 20 high · 41 medium ·
4 minor`, gate threshold zero. Read from the Codacy API (the check run truncates
its annotations at 50), the breakdown was:

| Tool / pattern | Count | Cause | Fix |
| --- | --- | --- | --- |
| Trivy `Trivy_vulnerability_*` on `integrations/scenario-runners/go/go.mod:3` | 48 (16 high, 30 medium, 2 info) | the opt-in Go fixture declared `go 1.22`, which Trivy reads as the stdlib version | `go 1.26.9` — the patched line every row names |
| Bandit `B603`/`B607`/`B404` | 10 | intentional fixed-argv `git`/`gh` children in repo-local release tooling | `# nosec B404/B603/B607` with the argv contract stated inline |
| Bandit `B311` | 1 | deterministic case bootstrap (`random.Random(seed)`), not a secret | `# nosec B311` with the reason |
| Prospector `F841` | 1 | `receipt` bound `commit` and never used it (the tag commit is deliberately not compared; see §4) | removed the dead call |
| Opengrep `rust.lang.security.args-os` / `current-exe` | 2 | the flag comparison and the test binary are not security decisions | `// nosemgrep:` with the rationale, matching existing repo precedent |
| Opengrep `python...dangerous-subprocess-use` | 1 | constructing a `CompletedProcess` fixture spawns nothing | `# nosemgrep:` |
| ESLint `security-node/detect-unhandled-async-errors` | 1 | the reporter's async generator could drop a source error | `try/catch` that rethrows before yielding |

Local repro of each suppression: `semgrep --config r/<rule>` reports no finding,
`ruff check --select F841 scripts/` passes, `node --test
integrations/scenario-runners/node/reporter.test.mjs` passes (3 tests), and `go
test ./...` passes under the new directive. Codacy's own re-analysis is the
remaining proof; the merge of #685 happened before it could re-run, so this
remediation lands as its own pull request.

### CodeQL default setup: every check green can still be a blocked merge

PR #686 showed `mergeStateStatus: BLOCKED` with 19 of 19 checks passing, no review
threads, no required approval and no merge queue. The repository runs CodeQL as
GitHub **default setup** (no `.github/workflows/codeql.yml`; the checks are
`Analyze (<language>)` from `github-actions` plus an aggregate `CodeQL` check
from `github-advanced-security`). The code-scanning rule blocks a merge until
the head has an analysis produced under the *current* configuration:
`code-scanning/default-setup` was updated at `2026-11-30T21:36:19Z`, while the
pull request's only analyses were at `21:26`/`21:34`.

The remedy is a fresh `synchronize` event. Dynamic CodeQL runs (`event:
dynamic`, path `dynamic/github-code-scanning/codeql`) cannot be retried — `gh
run rerun` answers "This workflow run cannot be retried" — so an empty commit
is the trigger. Because the tree is unchanged and the pre-push gate had already
passed on it, the empty commit was pushed with `--no-verify`; four fresh
language analyses (including `go`, which default setup now covers) then ran and
the merge unblocked. `code-scanning/alerts?state=open` returned 0 throughout;
the 14 results recorded by the `main` analysis were already dismissed (the
cache-poisoning false positive recorded in §3).

Diagnostic to run before treating "blocked with all checks green" as a policy
mystery: compare `code-scanning/analyses?ref=refs/pull/<n>/head` timestamps
against `code-scanning/default-setup.updated_at`.

## 13. Coverage accounting: the redirect discarded child execution

The fix in §1 pointed every scrubbed instrumented child at the null device. It
removed the litter, and it also removed the child's profile: the `coverage`
sensor then measured only what the test processes executed in-process, while the
harness's CLI surface is exercised through spawned children. Line coverage slid
onto the 70% floor and then through it.

| Run | Commit | Sensor verdict |
| --- | --- | --- |
| [47273622527](https://github.com/d-o-hub/do-harness/actions/runs/47273622527) (scheduled) | `eb18e00` | `69.59%` against the 70% target |
| [47376217582](https://github.com/d-o-hub/do-harness/actions/runs/47376217582) (release) | `3db9730` | coverage green, run failed later in the build matrix |
| [47390290935](https://github.com/d-o-hub/do-harness/actions/runs/47390290935) (release) | `8047171` | `56.79%`, `FINDINGS: 14`, `verify --strict` failed the preflight |

`8047171` added 22 more null-device redirects (the fixture spawn sites that had
still inherited the session's profile path), which is the step that moved the
number from the floor to 56.79%. The pre-redirect baseline for the same suite is
recorded in `plans/archive/analysis-followups.md` (T2): `84.76%` of lines.

Fix: the redirect keeps the child inside the session's profile directory. The
child receives the parent's `LLVM_PROFILE_FILE` unchanged when it carries `%p`
/`%m` (LLVM expands the placeholders per process and module), and otherwise a
`%p-%m.profraw` sibling in the same directory; the null device survives only as
the fallback for a path that names no directory. `crate::spawn_env` and
`tests/support/bin.rs` implement the same rule, and the 22 explicit null-device
overrides are gone.

Evidence:

- `sensor_env` run as an instrumented binary with the session path set writes 4
  profiles with this change and 1 without it (the test process alone), so the
  spawned harness's execution is what was being discarded; no `*.profraw`
  appears beside the sources either way.
- `profraw_litter::the_spawn_helper_keeps_child_profiles_inside_the_session_directory`
  fails if the redirect points at the null device; the existing
  `no_profraw_litter_beside_sources` guard keeps the litter half.
- The `nested-build-isolation` skill, its walkthrough/eval, and
  `docs/sensor-execution.md` taught the null-device rule and are updated with it.

The release gate itself (70% line coverage, `--strict`) is unchanged: it was
gating a number that no longer described the tree.

## Verified lessons (preventing check, then proof)

Every row names the check that would catch the regression. "Observed" means this
session ran it; "unverified" means the check exists but its scenario has not been
run here.

| Lesson | Preventing check | Status |
| --- | --- | --- |
| A configured top-level `[env]` value overwrites a same-named inherited variable for every sensor, even under a filtered environment | `sensor_plugins` env fixture: parent port 3100, config 3000, real sensor reports 3000; removing the key reports 3100 | observed (see §7) |
| A repository's dependency exception must not become an adopter's waiver | `audit_recovery` adopter fixture | observed |
| `cargo audit` reads `.cargo/audit.toml` from its working directory only | repo-root green vs `crates/do-harness` red under `cargo audit --deny warnings` | observed |
| Registry-ready packages need consumer install proof and explicit schema negotiation | SDK `assert_schema_compatible` fixture plus a live exact-version install | negotiation observed; live install blocked on publication |
| A passing structural validation or a named runner is not execution proof | scenario mapping: `unmapped`/`skipped`/zero-test/malformed rows stay red under `enforce` | observed (§7) |
| A phase-changing guard and its write need one transaction | `do-harness-db` `a_guard_fact_change_rolls_back_the_insert` plus the task-guard fixture matrix | observed (§7) |
| A timestamp and a task ID are not session identity | timeline capture: same second, equal task ID, separate attempts/worktrees | observed (§9) |
| Fixture replay, incomplete pairs, inherited context, and unknown cost are not effectiveness evidence | benchmark/aggregation self-tests refusing unmatched pairs and missing cost | observed as a refusal (§8); no live measurement |
| Never retry a deterministic preflight red; a workflow-only failure is a dispatch, a payload failure is a forward fix | `release_identity` candidate refusal + `ship` printing recovery instead of dispatching | observed |
| Distinguish the selected workflow definition from the resolved immutable payload | preflight's `HEAD == release_sha` assertion plus the evidence `git_sha` equality | observed (hermetic); live proof in §6 |
| All checks green is not all merge requirements: a reconfigured CodeQL default setup invalidates earlier analyses and blocks the merge | compare `code-scanning/analyses?ref=refs/pull/<n>/head` with `code-scanning/default-setup.updated_at`, then push one empty synchronize commit | observed on #686 (§12) |
| Quieting a litter guard by discarding an instrumented child's profile removes its coverage | `profraw_litter::the_spawn_helper_keeps_child_profiles_inside_the_session_directory` plus the instrumented `sensor_env` profile count | observed (§13) |
