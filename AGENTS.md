---
version: 0.6.6
---

# AGENTS.md — Autonomous & Interactive Agent Execution Harness

## 1. System Operating Invariants (Hard Constraints)
- **Latest-main First**: Every new top-level repository work request MUST begin by checking and obtaining latest `origin/main` before planning, code inspection, editing, or subagent delegation (`do-harness sync [--switch] [--read-only] [--format json]`; bootstrap fallback: `.agents/skills/harness/scripts/latest-main.sh [--root DIR] [--read-only]` when the installed binary predates the command). The command fetches `origin/main`; `--switch` checks out and fast-forwards a clean `main`; `--read-only` only queries `git ls-remote`. Clean `main` can fast-forward only; dirty, diverged, or in-progress branches are never reset, auto-stashed, or automatically rebased, and `--reset-diverged` is reserved for explicit human-approved recovery because it creates a backup branch before resetting. For new work, branch from the fresh base without discarding existing work; for ongoing PR work, record the fetched base and retain existing branch-update rules. In read-only/dry-run mode, report advertised SHA and local HEAD separately, and inspect upstream sources pinned to that SHA if the object is unavailable locally. Network or fetch failure blocks claims of freshness; do not substitute stale source as latest. Verification never mutates Git state.
- **Modularity Cap**: Maximum 500 Lines of Code (LOC) per source file. Decompose when nearing 450 LOC.
- **Repository-Agnostic Capability Contract**: do-harness is a harness for *every* codebase, not this repository. Every capability it ships — gates, checks, measurements, workflow commands — is a native `do-harness` CLI subcommand that runs on Linux, macOS and Windows, in any git repository, without this checkout's scripts, Python, or a POSIX shell. Repository-local `scripts/**` are development tooling for this repository only and are never a capability's delivery surface; when a capability outgrows a script, it is ported into the CLI (the pattern of `loc` and `helpers`, now also `design-review`). Validate every change against this contract before it lands: an adopter in a different repository, on a different OS, must get identical behavior. A capability that only works here is a defect, not a feature.
- **Persistence Engine**: Local libSQL instance (`.do-harness/agent_state.db`) for tracking beats, task execution traces, and learned heuristics. The database is local state and is never committed (`.do-harness/` is ignored): a live SQLite file has no diff or merge, carries `-wal`/`-shm` sidecars, and a copy taken while a transaction is active can be corrupt. Version the contract instead — `crates/db/migrations/*.sql`, `plans/*.json`, and `task export` snapshots (see `docs/retention.md`).
- **Persistence & Roadmap**: `do-harness-db` implements the persistence writers for tasks, beats, traces, heuristics, error signatures and skill evals; the workflow runtime, fail-fast recovery, sandboxed `eval`, `metrics`, `dora` and commit enforcement are implemented. Architecture policies and sensor decisions live in `plans/invariants.json`, distilled heuristics in `.agents/skills/harness/references/heuristics.md`; the signal contract is `plans/development-signals-epic.md` and the distribution, MCP and governance roadmaps are `plans/distribution-epic.md`, `plans/mcp-conformance-epic.md` and `plans/agt-governance-epic.md`. Capability inventory: [capability status](.agents/skills/harness/references/capability-status.md).
- **Verification Priority**: Computational sensors (`cargo test`, `cargo check`, linters) strictly supersede LLM self-assessment.
- **Workspace Cleanliness**: All skills reside in `.agents/skills/`. Task tracking resides in `plans/`. Architecture rules are **executable invariants**, not prose ADRs (see §7).

---

## 2. Ordinary Working Route (Proportional)

```
[ Objective / User Request ]
             │
             ▼
[ 0. Baseline Freshness (.agents/skills/harness/scripts/latest-main.sh) ]
             │
             ▼
[ 1. Inspect Relevant Context ]
             │
             ▼
[ 2. Scoped Change (apply only the methods the change needs) ]
             │
             ▼
[ 3. Applicable Deterministic Checks (sensors for what changed) ]
             │
             ▼
[ 4. Required Current Completion Evidence (verify + status) ]
```

The ordinary route is proportional to the change. It does not prescribe a
fixed ceremony: decomposition, event modeling, spikes, and distillation are
tools applied when a specific change justifies them, not phases every change
must pass through. The completion gates below remain mandatory however small
or mechanical the change is.

---

## 3. The Ordinary Workflow

### Step 0: Baseline Freshness (Latest-main First)
- At the boundary of every new top-level repository work request, execute `do-harness sync --format json`; use the `latest-main.sh` fallback above only when the installed binary predates the command.
- `do-harness sync` fetches `origin/main`; `--switch` checks out a clean `main` and fast-forwards it; `--read-only` queries without fetching; `--reset-diverged` backs up and resets only when recovery is explicitly approved. Exit 1 means a dirty or diverged checkout was refused; exit 2 is a git, remote, or config failure.
- Clean `main` fast-forwards only. For new work, branch from the refreshed tip; dirty or active feature branches are never reset, auto-stashed, or automatically rebased.
- Read-only planning runs with `--read-only` and inspects pinned upstream source if the object is not local. Remote failure fails closed.

### Step 1: Inspect Relevant Context
- Read the affected code and docs before editing, and load only the skill whose contract matches the task: run `do-harness skills suggest --query "<task>" --limit 5`, inspect the candidate metadata, and read only the selected `SKILL.md` and its references.

### Step 2: Scoped Change
- Implement the minimal change the request calls for, using the project's conventions. Specialized methods are applied only when the change actually needs them (see "Choosing Methods Proportionately"): a typo fix does not need HTN decomposition or an event schema, and a green PR does not compel a skill update.

### Step 3: Applicable Deterministic Checks
- Run the sensors applicable to what changed (`do-harness verify --set verification --changed`, or the targeted individual checks below). Computational sensors strictly supersede LLM self-assessment.
- For targeted re-runs after a specific sensor fires (self-correction protocol), invoke the individual command:
  <!-- example: id=agents_targeted_reruns classification=illustrative reason="Targeted cargo re-runs" -->
  ```bash
  cargo check --workspace
  cargo nextest run --workspace
  cargo clippy --workspace --all-targets -- -D warnings
  ```
- Refactor if necessary while respecting the 500 LOC ceiling. Run the full suite via the unified entrypoint (`do-harness verify` runs every configured sensor — see `[[sensors]]` in `do-harness.toml`):
  <!-- example: id=agents_verify classification=illustrative reason="Self-correction verify command" -->
  ```bash
  do-harness verify
  ```

### Step 4: Required Current Completion Evidence
- A change is complete only when its verification evidence is current and non-vacuous: run `do-harness verify --set verification --strict` (or the verify gate the change targets), then confirm `do-harness status --set verification` is green. Stale evidence — workspace or policy changed since verification — is red, not a pass; a sensor that ran zero checks is a failed gate (see §4).

### Choosing Methods Proportionately
- **Trivial or mechanical changes** (e.g., a docs typo, a rename, a formatting fix): inspect, make the scoped edit, run the applicable checks, confirm completion evidence. No HTN plan, event schema, or distillation artifacts are produced.
- **Localized behavioral bugs**: keep a failing regression test for the defect (red), implement the fix (green), then run the applicable sensors. Prose and mechanical changes do not require a ceremonial red/green fixture.
- **Compound dependent work**: use `.agents/skills/htn-planner` to decompose genuinely multi-step or dependent requests into ordered subtasks; persist the plan only when tracking the work needs it.
- **Durable state transitions/projections**: use `.agents/skills/event-modeler` (Commands → Events → Projections) when the change introduces or modifies domain state transitions that justify Given-When-Then contracts.
- **Concrete external uncertainty**: isolate an uncertain API, performance boundary, or novel integration in a spike via `.agents/skills/spike-runner`; record findings, then clean up scratch code.
- **Distillation**: extract reusable lessons with `.agents/skills/skill-distiller` only when a repeated or consequential failure (or a resolved spike constraint) supplies evidence worth generalizing. Successful work prompts a review for reusable learning; concluding there is no reusable lesson without touching a skill is a valid outcome.

### Ordering the work
- Implement every open bug issue before cutting or merging a release proposal: while a `fix(...)` issue is open, a release waits. Merge your own green pull requests yourself once every check is green, and confirm the merged `main` run is green before starting the next item.

---

## 4. CLI Tool Protocol & Guardrails
- **File Edits**: Inspect AST / types before rewriting files.
- **Fail-Fast Policy**: If a computational sensor fails 3 consecutive times on the same subtask, halt, record the error signature in libSQL, and surface a diagnostic to the developer.
- **Record Recall Before Retry**: before re-attempting a command that already failed in this workstream, or reporting a signature, attempt or resolution as missing, read the record — `do-harness errors list --scope branch:<name>` (or `--scope all`), then `do-harness trace find --query <fragment>`. Do not call a failure new while a recorded signature or strike counter exists. Your earlier turns are not all in context, and compaction drops commands, paths and numbers first. Follow-up reads: [record recall](.agents/skills/harness/references/record-recall.md).
- **No Hallucinated Success**: A subtask is complete only when verified by automated exit codes.
- **No Vacuous Gates**: a green sensor that executed zero checks is a failed gate, not evidence. Treat `0 tests run` or empty sensor output as RED: add a real check (e.g. a doc-test on a public API) or cite the committed can-fail proof for that sensor (the `dogfood.rs` broken-doctest fixture is the model for `doctest`).
- **Hooks**: `pre-commit` (fmt + loc) refuses a commit on a protected branch (`[hooks] protected-branches`), `pre-merge-commit` carries the same guard for merges (git never invokes pre-commit for `git merge`), and `git commit --no-verify` bypasses every hook — this repository forbids that option. `doctor` fails a managed hook that drifted from the template; `do-harness hook install` refreshes it. Keep the PATH-installed binary current after a release build (`cp target/release/do-harness "$(command -v do-harness)"`) and leave `CARGO_TARGET_DIR` unset in a dev checkout; if one is redirected, resolve it with `cargo metadata --format-version 1 --no-deps | jq -r .target_directory`, export `DO_HARNESS_BIN=<that>/release/do-harness`, and treat `is older than workspace sources` as a hard stop. Hook resolution, `CARGO_BUILD_JOBS`, and the OOM-vs-watchdog classes: [dev environment](.agents/skills/harness/references/dev-environment.md).
- **Workflow gates**: pre-commit = `do-harness verify --fail-fast --only fmt --only loc`; pre-push = `do-harness verify --fail-fast`, or `verify --since <remote sha> --fail-fast` in a clone that opted into `git config do-harness.pre-push-selection range`; CI = `verify.yml` (shell lint + `cargo check -p guardian-proxy`) plus `do-harness verify --set verification --format json --strict`, `do-harness status --set verification` (must be green), `verify --set scheduled`, dogfood `init && verify` and `do-harness eval --strict-fixtures`, all aggregated by `pr-required`. Job inventory, the Markdown-only `changes` classification and the heavy-job resource caps: [CI gates](docs/ci-gates.md#the-job-inventory).
- **Workflow YAML guardrail**: keep `.github/**/*.yml` and `.github/**/*.yaml` in the repository's yamllint style, using block mappings for workflow environment and configuration tables. Do not replace them with compact `{ ... }` mappings to save lines: `yamllint` rejects spaces inside flow braces here. After any workflow/config edit, run `bash scripts/check-yamllint.sh` and `bash scripts/check-actionlint.sh` (or `do-harness verify --only yamllint --only actionlint`) before broader verification; formatting sensors take precedence over line-count compression.
- **Main release gate**: the current `verify.yml` main-branch path selects the strict `main` signal set, which is the ordinary verification surface; expensive `coverage` and `powerset` checks remain in the scheduled and final release gates so every push gets fast feedback without weakening release proof. Warnings, skips, missing tools, and stale evidence are red. `auto-release.yml` consumes only a successful `verify` run for the exact current `main` SHA, waits for at least three release-worthy commits since the published release unless manually forced, and never treats a tag without a GitHub Release as complete. Code, test, security, and dependency failures on `main` are human work: no workflow writes a repair directly to `main`.
- **Release hermeticity**: a release builds from a commit, not a workspace, and the artifact is stamped from `git status --porcelain`; an install step that writes unclassified state is a producer to classify in `.gitignore`, never a `-dirty` marker to relax. `Assert the install steps left the checkout clean` and `scripts/tests/test_release_tooling_parity.py` keep that honest. See [preflight hermeticity](docs/releasing.md#preflight-hermeticity-the-payload-is-a-commit-not-a-workspace).
- **Immutable action references**: every external action and reusable workflow in `.github/workflows/**` must reference a full 40-hexadecimal commit SHA, and every Docker action image must carry a `sha256:` digest; a tag, a branch, a short SHA, or an expression is rejected with the file and line. `actionlint` proves the workflow is valid, `action-pins` proves its dependencies cannot move under you. Run `bash scripts/check-action-pins.sh` (or `do-harness verify --only action-pins`) after any workflow edit. The check is offline — it never calls the GitHub API and never resolves a tag — so it proves the shape of a reference, not that the commit exists.
  Source: [GitHub's security hardening guidance](https://docs.github.com/en/actions/security-for-github-actions/security-guides/security-hardening-for-github-actions).
- **Every failing run is addressed**: a red Actions run is a defect to fix, never background noise, and a `startup_failure` is worse than a red job because it reports zero jobs, no logs, and GitHub refuses to retry it. Date the boundary, fix the workflow, prove it by observing a real run start, and never disable the workflow to route around it. Trigger choice is part of the contract: `pull_request_target` runs the *base* branch's file, and a fork's `pull_request` token holds no write scopes. Procedure: [every failing run](docs/ci-gates.md#every-failing-run).
- **Repository-agnostic output**: the CLI must work in *every* GitHub repository, so no shipped surface may name this one where the current repository is meant. A hardcoded `owner/repo` is a silent defect: it is a plausible link, not a crash, and it does the wrong thing in every adopting checkout — `feedback` would file an adopter's incident against this project, and a readiness or metrics report would attribute another repository's checks. Derive the identity at runtime (`gh repo view --json nameWithOwner --jq .nameWithOwner`, or the `origin` remote) and fail closed when it cannot be derived; require it as an explicit argument when the command targets a repository other than the one it runs in. The same rule covers scaffolded artifacts: anything `init` writes into an adopting repository must describe *that* repository, with no link back here except the install line that fetches the tool. The only permitted hardcoded references are the tool's own identity surfaces — its docs landing link, its install script and the release/registry remediations that quote `DO_HARNESS_REPO` or `${GITHUB_REPOSITORY}` — and each one carries its reason in the allowlist of the native `do-harness helpers repo-links`, which is the `repo-links` sensor: it scans the shipped sources, the scaffolded templates and the release scripts, and `--self-test` proves both directions (a leak is rejected, test fixtures and identity surfaces are not). Test fixtures use neutral values (`acme/widget`, `example.invalid`) rather than this repository's name.
- **Portable gates**: every sensor the harness ships, scaffolds, or recommends must run on Linux, macOS and Windows without a POSIX shell. Gate the check with a native subcommand (`do-harness loc --strict`, `do-harness helpers <name>` (`commitlint`, `deps`, `audit`)) and never wire `bash scripts/*.sh` as the sensor argv: a Windows adopter whose only `bash` is the WSL launcher fails before the check measures anything, and the sensor then reads as a tooling failure rather than a code verdict. The same rule governs capabilities, not just gates: a shipped feature (measurement, review, workflow) is a native CLI subcommand usable in any repository (`do-harness design-review` is the pattern), never a repo-local Python or shell script an adopter cannot run. The `scripts/check-*.sh` files stay as thin delegating wrappers for configs that already name them, and `do-harness doctor` reports a shell-routed helper as a helper-portability warning naming the native command to switch to — treat that warning as a defect to fix, not advice. `do-harness helpers repo-links` enforces the sibling rule for repository identity; a gate that ships a shell requirement is the same class of defect.
- **Documentation contract**: after any change to the CLI surface or a maintained document, regenerate the mechanical blocks (`do-harness docs sync --write`), inspect that diff, run the three docs checks (`do-harness docs sync --check`, `do-harness docs links` and `do-harness docs examples` are all native and therefore host-portable), then review the affected narrative by hand — the checks prove the mechanical facts, never the prose; scope, exemptions, and recovery live in `docs/documentation-contract.md`. The man page is the one generated artifact `docs.py` does not write: regenerate it with `target/release/do-harness man man` (it needs a built binary, and the committed page only carries the semantic version — the build fingerprint is normalised away), because `man_sync` inside the `test` sensor is otherwise the first thing to notice a CLI change, ten CI minutes later.
- **Skill maintenance**: the maintained-document link gate never reads a skill, so `skills docs` resolves every relative link in each `.agents/skills/*/SKILL.md` entry point from that directory, naming a dead one with its line and target and refusing a target that leaves the checkout. `--fix` repairs the table, never a link.
- **PR lifecycle**: after opening a PR, load `.agents/skills/pr-triage` and run the sweep without waiting to be asked (review/roast the diff, resolve threads, wait for every check, merge with `gh pr merge --squash --match-head-commit <validated head>`; never auto-merge; a draft, `hold`/`wip`/`do-not-merge` label, or "do not merge" remark is a hard stop — report it, never `gh pr ready` a pull request to make a merge possible, and never merge a draft without explicit human approval recorded in the session, which `.agents/skills/pr-triage/scripts/merge.sh` enforces immediately before the merge from the authorizing `pr ready` receipt). In a dev checkout set `DO_HARNESS_BIN=target/release/do-harness` so the skill uses `do-harness pr review` instead of falling back to the full diff.
- **Persistence commands**: `verify --record` persists beats and bumps error signatures; libSQL is the source of truth and `task import` is validation-only by design. Severity, ratchets, methods and the full command set: [persistence commands](.agents/skills/harness/references/persistence-commands.md).
- **Unattended jobs**: `do-harness job run --spec <FILE>` executes one explicitly authorized task through an external executor in a disposable worktree at a pinned revision, within finite attempt and time budgets. Completion requires fresh strict evidence (`verify --set … --strict --record --unchanged=run` followed by `status` green); an executor exit status or "done" claim is never proof. Stops are typed blocked receipts under `.do-harness/jobs/`, resume continues the remaining budget without renewing it or repeating a completed repair, project policy may declare deterministic `[[repairs]]` in `do-harness.toml`, the spec must name the external isolation mechanism because a worktree alone is not a process/network/filesystem sandbox, and no sensor, hook, or CI path launches a job, so deterministic verification never starts a paid model. See `docs/unattended-jobs.md`.
- **Background job output**: a detached command runs in its own shell, so a log it writes under `/tmp` is not readable from a later tool call or by another agent, while the same write inside the workspace is (observed 2026-11-15: a detached merge loop's `/tmp` log did not exist for the next call, and the identical write under `.do-harness/logs/` did). Long-running output therefore goes inside the workspace — `bash scripts/run-logged.sh <name> -- <command...>` tees to `.do-harness/logs/<name>.log`, gitignored, and exits with the command's status — or is read from the job's own completion output. `/tmp` is never the hand-off surface between turns or between agents, and `/tmp` builds are the same mistake: point a linked worktree's `CARGO_TARGET_DIR` at a per-worktree directory on the main filesystem (never one directory shared by several checkouts, whose artefacts produce spurious test failures).
- **Worktree hygiene**: a squash merge lands the change in `main` but leaves the branch's linked worktree behind — the branch tip keeps its pre-merge commits, so `git branch --merged` never lists it and nothing removes it. `scripts/prune-worktrees.sh` decides from evidence: default dry run, `--apply` removes a worktree only when its work is provably landed (merged PR head ref, zero commits ahead of `origin/main`, a tree identical to it, or every commit patch-equivalent upstream), and `--apply --unmerged-checkouts` drops the checkout of a clean, local-only branch *while keeping the branch ref*. It never force-removes, never touches the repository's own checkout, and never touches a worktree with uncommitted changes. Run it after a merge (the `pr-triage` sweep's last step does), and treat the kept entries as the inventory of outstanding local work.
- **Signal commands**: `verify --set <set>` runs one development decision's sensors (writing `.do-harness/evidence.<set>.json`); `verify --changed` / `explain --set <set> --changed` apply deterministic `when-changed` selection (fail-closed when git state is unreadable); `status --set <set>` reports evidence freshness `green|red|stale|missing` without running sensors; `list --sets` enumerates configured sets.
- **LOC feedforward**: the 500-LOC ceiling is enforced by the `loc` sensor, which runs the **native** gate `do-harness loc --strict`: plain `do-harness loc` reports and exits 0 (a query an agent can loop over), while `--strict` exits 1 on any file over the ceiling. The gate is native, not `scripts/check-loc.sh`, because a harness gate must run on every host — a Windows adopter whose only `bash` is the WSL launcher cannot run the shell wrapper, and `doctor` flags that wiring as a helper-portability warning. On failure the command reports the over-limit rows and a `FINDINGS: <n>` count for the blessed ratchet; `--dir`/`--ext` widen or narrow the scan beyond default workspace language roots (generated trees are pruned), so a front-end tree gets the same ceiling from `do-harness.toml` without forking the command. `--format json` reports the same rows as one parseable value (no marker line). `do-harness split <file> [--dry-run] [--target <name>]` performs the decomposition: it extracts the inline `#[cfg(test)]` module to `<stem>_tests.rs` (declared with `#[path = ...]`), or the largest top-level item that both fits the ceiling and brings the source under it, and refuses with a diagnostic rather than emitting code that cannot compile (`macro_rules!`, `include!`, non-test `#[cfg]`).
- **Sensor policy decisions**: wontfix entries live in `plans/invariants.json` (`do-harness seed --prune` re-syncs libSQL); a tool-dependent sensor SKIPs locally and fails closed under `CI=true`/`DO_HARNESS_REQUIRE_TOOLS=1`; a generated region is repaired with `do-harness docs sync --write`, never by hand. What each workspace sensor enforces: [sensor policies](docs/sensor-execution.md#sensor-policies).
- **Release derivation**: `do-harness release` is the one release entry point, and no shell script shadows it; tagging is deliberately not part of it — the bump lands as a reviewed PR, `auto-release.yml` tags it after merge, and the release is complete only once its GitHub Release exists. A basis tag with no published Release derives `bump=pending-release`. Bump policy, `prepare`, and the npm backfill rule: [cutting a release](docs/releasing.md#cutting-a-release).
- **Artifact Provenance Contract**: language-neutral verification of release-artifact provenance (e.g., `artifact-provenance` sensor). Required inputs: artifact path(s) (`ARTIFACT_PATHS`), expected digest (`EXPECTED_DIGEST`), and verification mode (`VERIFY_MODE`). Evidence output must emit a `COVERAGE: <json>` record containing `artifact`, `digest`, `status` (`pass`|`fail`), and `reason` on failure. Only `digest-only` is implemented: reserved modes (`slsa`, `github-attestation`, `sbom`, `strict`) fail closed rather than reporting a pass they did not verify.
- **Root discovery**: the CLI walks up from cwd for do-harness.toml, or AGENTS.md with .do-harness/ or plans/invariants.json; override with --root. An explicit `--root DIR` selects exactly `<resolved DIR>/do-harness.toml` as a required file: policy-consuming commands (`verify`, `list`, `explain`, `status`, hook install) exit 2 before sensors, beat recording, or evidence writes when it is missing, unless `--config FILE` names another policy file. No ancestor or built-in-pack fallback applies to an explicitly targeted directory.

---

## 5. Concrete Rust Conventions
- **Error Handling**: `thiserror` enums in libraries, `anyhow` in binaries. No `unwrap()` in library code.
- **Safety**: `#![forbid(unsafe_code)]` at workspace and crate roots.
- **Config & Events**: `#[serde(deny_unknown_fields)]` on config and event structs.
- **Constants**: Named constants over magic numbers.
- **Async**: `#[tokio::main(flavor = "current_thread")]` for CLI binaries; sync `main` when no async is required.
- **Output**: print through `output::out`/`output::err`, never `println!`/`eprintln!`, on any path that reports a verdict — the macros panic when the sink refuses a write (`EPIPE`, `EAGAIN`, `ENOSPC`), and the panic hook then files the abort as an internal defect. Follow workload-aware Tokio guidance (template #336, `.agents/skills/tokio-performance/SKILL.md`): short bounded CPU (<10–100µs) stays on worker threads; reserve `spawn_blocking`/pools for genuinely blocking disk/FFI or sustained heavy CPU (>1ms). Review flags: unbounded spawn fan-out, lock-across-`.await`, and repeatedly-ready loops.
- **Commits**: Conventional commits with lowercase subject lines.
- **MSRV**: `rust-version` is a compile gate, not a lint. A language feature newer than the declared minimum (an `if let … && let …` chain needs 1.88 against a 1.85 floor) compiles and lints clean locally and fails only the `msrv` job, because clippy's MSRV-aware lints merely suppress *suggestions*. Prove the change with `cargo +1.85.0 check --workspace` (that toolchain is installed) before pushing, or expect the CI `msrv` job to be the first witness.
- **Cross-target code**: a `#[cfg(unix)]`/`#[cfg(windows)]` block is not compiled on the other host, so a locally green tree can still break the Windows runner. Gate an import with the same `cfg` as its only use, and never compare a raw fixture path against a message that prints a canonical path: `Path::canonicalize` yields a verbatim `\\?\…` path on Windows (strip it with `util::without_verbatim_prefix`) and expands the runner's short temp directory, so assert on the file name and the targeted directory instead.

## Commit convention

This repository enforces its commit convention with commitlint.

- Read the rules before committing: `npx commitlint --print-config json`
- Validate a message before using it: `printf '%s' "<message>" | npx commitlint` (exit 0 = valid)
- If the `commit-msg` hook rejects a commit, fix the rules named in brackets (e.g. `[subject-case]`) and retry.
- **Never use `git commit --no-verify`.**
- **Rule: The entire subject line (type, scope, and description) must be lowercase.** For example: `feat(ci): add guardrails` — not `feat(ci): add CI guardrails`.
- **Dependencies**: Declare versions in `[workspace.dependencies]` with caret ranges; commit `Cargo.lock` for binary applications.

---

## 6. Harness Engineering Model (Feedforward + Feedback)
- **Feedforward guides** (read before coding): `AGENTS.md`, `.agents/skills/` — context, constraints, conventions.
- **Feedback sensors** (fire after coding): `cargo check --workspace`, `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check` — these are the `check`, `test`, `clippy` and `fmt` sensor arguments verbatim (`do-harness.toml`), so a local run cannot pass where the sensor fails; computational output strictly supersedes LLM self-assessment.
- **Self-correction protocol**: classify the failure, apply the minimal fix, re-run the specific sensor, proceed only when green. See `.agents/skills/harness`.
- **Steering loop**: if a sensor fires more than 2 times in one sprint, update the matching feedforward guide (or create one via `.agents/skills/skill-distiller`) so sensors fire less over time.
- **Source grounding**: claims about tool behaviour or "best practice" cite the current official document, fetched and quoted at the time (upstream man/adoc page, vendor docs, spec) with the version verified against; search-result snippets are pointers, never evidence.
- **Metrics events**: after non-trivial tasks, write a JSON event to `.agents/events/YYYY/MM/DD/`. For agent token usage, `do-harness metrics tokens [--source opencode|vibe]` reads one agent CLI's per-session counters read-only (the OpenCode `session_v2` database, or the Vibe `listing-summary.json` files) and writes one event with `source` and `input`/`output`/`reasoning`/`cache_read`/`cache_write`/`total` — token counts only, no cost (see `docs/retention.md`). Compare `total` across CLIs, never `cache_read`: OpenCode bills cache reads as extra prompt tokens while Vibe counts cached input inside input, so the cache columns are not the same quantity.

---

## 7. Executable Architecture Invariants (Replacing Free-Form ADRs)

Architecture rules are machine-verifiable, not prose. Three structures:

1. **Schema Contracts** (`crates/types`): Rust types encode the rules — `DecisionHeader { invariant, rationale, sensor, category }`, typed HTN (`Method`, `Subtask`, `Precondition`, `TaskState`), and event-sourcing traits (`Command`, `DomainEvent`, `Projection`). Invalid states are unrepresentable; `#[serde(deny_unknown_fields)]` rejects stale payloads.
2. **Static Invariants** (linters & scripts): enforced computationally —
   - 500 LOC ceiling: `do-harness loc --strict` (the `loc` sensor)
   - dependency direction (`types` must not depend on storage/adapters): `scripts/check-deps.sh` + `cargo deny check` (`deny.toml`)
   - `cargo clippy --workspace --all-targets -- -D warnings` (`workspace.lints`, `.clippy.toml`)
3. **Machine-Readable Decision Headers**: each decision carries `Invariant` / `Rationale` / `Sensor`. Source of truth: `plans/invariants.json`; persisted to libSQL via `cargo run -p do-harness-db --bin seed_invariants` (upsert into the `invariants` table).
