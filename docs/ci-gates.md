# CI gates

The job inventory behind `verify.yml`, and the procedure for a failing run.
The entry point carries the commands; this file carries the detail.

## The job inventory

pre-commit = `do-harness verify --fail-fast --only fmt --only loc`; pre-push = `do-harness verify --fail-fast`, or `verify --since <remote sha> --fail-fast` in a clone that opted into `git config do-harness.pre-push-selection range` (the hook derives the base from the refs git passes it, and falls back to the full suite for a new ref, two different bases, or a terminal); CI = `verify.yml` lints shell + `cargo check -p guardian-proxy` (default features; the feature-on suites run through the `check-agt`/`check-mcp` sensors) + `do-harness verify --set verification --format json --strict` (exit 0/1/2) + `do-harness status --set verification` (must be green) + `verify --set scheduled` + dogfood `init && verify` + `do-harness eval --strict-fixtures`, alongside `source-distribution`, `msrv`, the sharded `windows-tests`, `windows`, and `selection-portability` jobs, all aggregated by `pr-required`. A `changes` job classifies the pull request: when every changed file is Markdown under `docs/` or `plans/` or a root-level file, `msrv`, `windows-tests`, `windows`, and `selection-portability` are skipped (the Linux `verify` job still runs the docs sensors and the full suite); any other path, a git error, or a non-PR event runs them all. The heavy `release` preflight and `scheduled` jobs add a 4 GB swap file and run `coverage` with `CARGO_BUILD_JOBS=1` and `NEXTEST_TEST_THREADS=1`: the instrumented suite is the documented ~11 GB OOM amplifier, and a hosted runner starved under memory pressure reports only exit 143 plus a shutdown signal. Their runner is pinned to `ubuntu-24.04` because `ubuntu-latest` migrates to 26.04 from 2026-10-19.

`selection-portability` runs on `macos-latest` (arm64): the acceptance suite
needs macOS semantics, not the x86_64 architecture, and GitHub's Intel macOS
image retires 2027-11-29 with no successor of that architecture
(actions/runner-images#13045, #15456). The release `build` matrix follows the
same rule — the x86_64 Darwin artifact is cross-built on the arm64 macOS image
and proved by its Mach-O slice.

## Every failing run

a red Actions run is a defect to fix, never background noise — and a run that never started is worse than a red job, because `startup_failure` reports zero jobs, no logs, and GitHub refuses to retry it, so the gate is silently absent while every PR stays green. Date the boundary (last success, first failure), fix the workflow, and prove it by observing a real run start; never route around it by disabling the workflow. Trigger choice is part of the contract: `pull_request_target` executes the *base* branch's workflow file, so a fix takes effect only after merge and a branch cannot be probed, and under `pull_request` a fork's token holds no write scopes — permissions are "adjusted to change any write permissions to read only" ([workflow syntax](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#permissions)) — so a comment step is guarded with `github.event.pull_request.head.repo.full_name == github.repository` while the verdict applies to every PR. On 2026-12-03 `issue-link-check` and `contributor-reputation` stopped starting on `pull_request_target` (ten-plus runs, zero jobs each, unnoticed because neither is a required check) and were migrated to `pull_request`, which a probe proved starts with the same write scopes.
