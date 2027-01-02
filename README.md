# do-harness

A compiled agent-execution harness CLI: feedforward guides (AGENTS.md, `.agents/skills/`) plus feedback sensors (computational checks) that agents and CI must pass.

Optional [client boundary conformance](https://github.com/d-o-hub/do-harness/blob/main/docs/client-conformance.md) distinguishes
installed guidance, sanitizer fixture capability, and instrumented client
observations. A passing fixture alone never proves client mediation.

## Install

Zero-install with npx (Node 18+): Linux and macOS resolve the prebuilt
platform binary from npm; Windows x64 downloads the matching release binary on
first use (SHA-256 verified against the release `checksums.txt`, cached under
`%LOCALAPPDATA%\do-harness`). The `do-harness-win32-x64` platform package is
blocked by npm's name screening, so the wrapper fetches the release zip
instead — see
[docs/adoption.md](https://github.com/d-o-hub/do-harness/blob/main/docs/adoption.md#windows)
for details.

<!-- example: id=npx_quickstart classification=illustrative reason="npx runner invocation" -->
```bash
npx do-harness init
npx do-harness verify --set verification --changed --strict
```

Prebuilt binaries for Linux (x86_64/aarch64, static musl), macOS
(x86_64/arm64), and Windows (x86_64, zip; included starting with `v0.1.1`;
`v0.1.0` shipped Linux/macOS only) are published as GitHub Releases
with SHA-256 checksums. Windows npx installs fetch this zip automatically
(see above); the zip remains the canonical Windows artifact because npm
rejects the `do-harness-win32-x64` package name (HTTP 403, "Package name
triggered spam detection"). See
[docs/adoption.md](https://github.com/d-o-hub/do-harness/blob/main/docs/adoption.md#windows)
for details.

<!-- example: id=install_script classification=executable fixture=installer_local_artifact -->
```bash
# latest release (resolved from the releases/latest redirect)
curl -fsSL https://raw.githubusercontent.com/d-o-hub/do-harness/main/scripts/install.sh | sh

# pinned, reproducible install
curl -fsSL https://raw.githubusercontent.com/d-o-hub/do-harness/main/scripts/install.sh \
  | sh -s -- --version v0.13.0
```

The installer verifies the artifact against the release `checksums.txt` before
installing to `$HOME/.local/bin` (override with `--bin-dir` /
`DO_HARNESS_INSTALL_DIR`). Checksums share the release origin, so they detect
corruption and truncated downloads, not a compromised origin. See
[docs/provenance-trust-model.md](https://github.com/d-o-hub/do-harness/blob/main/docs/provenance-trust-model.md) for the complete
provenance trust boundary and verification model.

Rust users can fetch the prebuilt release through `cargo-binstall`:

<!-- example: id=cargo_binstall classification=illustrative reason="cargo binstall tool" -->
```bash
cargo binstall do-harness
```

Registry source installs through 0.2.1 do not include the checkout's libSQL
teardown fix; `--locked` does not restore that missing code. That fix ships from
0.3.0 on — published with registry validation on musl and Windows — so source
installs use the maintained `do-harness-libsql` fork. Install the current
release, or pin the oldest version that carries the fix:

<!-- example: id=cargo_install_registry classification=illustrative reason="Registry source install commands; the pinned version documents the libSQL fix boundary." -->
```bash
cargo install do-harness --locked                  # current release
cargo install do-harness --version 0.3.0 --locked  # oldest version with the fix
```

Every release is validated from the registry on musl and Windows before the
GitHub Release and npm packages are published (see
[source-distribution validation](https://github.com/d-o-hub/do-harness/blob/main/docs/releasing.md#source-distribution-validation));
published versions are listed on the
[releases page](https://github.com/d-o-hub/do-harness/releases/latest).

Building from source requires Rust 1.85+:

<!-- example: id=cargo_build_release classification=illustrative reason="Cargo build command" -->
```bash
cargo build --release --locked -p do-harness
```

The binary lands at `target/release/do-harness`.

To install a source checkout on `PATH` (for use in other repositories):

<!-- example: id=cargo_install_crates classification=illustrative reason="Cargo install path command" -->
```bash
cargo install --path crates/do-harness --locked
```

## Use in another repo

The harness is designed to be adopted by any codebase, Rust or not:

1. Install the CLI onto `PATH` as the primary adoption flow — the prebuilt
   installer for any stack, or `cargo install --path` for a vendored or
   air-gapped checkout:

   <!-- example: id=use_another_repo_install classification=illustrative reason="Alternative adoption installation flows" -->
   ```bash
   curl -fsSL https://raw.githubusercontent.com/d-o-hub/do-harness/main/scripts/install.sh \
     | sh -s -- --version v0.13.0
   # or, from a vendored checkout:
   cargo install --path vendor/do-harness/crates/do-harness
   ```

   > **Warning**: Do NOT build `do-harness` into the adopting repository's shared `target/` directory (e.g. `cargo build --manifest-path vendor/do-harness/Cargo.toml -p do-harness --target-dir target`). Running `cargo clean` in the adopting workspace will delete the binary and silently break installed git hooks!

   Then from the target repository root run:

   <!-- example: id=init_language_packs classification=executable fixture=generic_adoption -->
   ```bash
   do-harness init                      # detect the pack from the repository
   do-harness init --language rust      # Rust sensor pack, explicit
   do-harness init --language generic   # no built-in sensors
   do-harness init --language web       # web UI audit pack (viewport, a11y, console, perf, visual, i18n)
   do-harness init --language node      # Node/JS/TS pack (typecheck, lint, test, build)
   do-harness init --language python    # Python pack (ruff lint/format, optional typecheck, pytest)
   do-harness init --language go        # Go pack (gofmt, go vet/test, optional staticcheck)
   ```

   Plain `init` detects the target instead of assuming Rust: an explicit
   `--language` wins, an existing `do-harness.toml` keeps its declared pack, a
   `Cargo.toml` selects rust, a `package.json` that proves a supported Node
   command selects node, Python markers (`pyproject.toml`, `requirements.txt`,
   `setup.py`, `setup.cfg`, `tox.ini`) select python, a `go.mod` selects go,
   any other non-empty project selects the generic pack, and an empty directory
   bootstraps rust.

   The web pack's sensors require the `WEB_AUDIT_*` environment plus the
   `playwright`, `@axe-core/playwright`, and `lighthouse` peer dependencies
   before they run: an unconfigured web pack SKIPs, and `--strict` treats a
   SKIP as a failure. See [docs/adoption.md web pack
   configuration](https://github.com/d-o-hub/do-harness/blob/main/docs/adoption.md#web-pack-configuration).

   This writes `do-harness.toml`, `AGENTS.md`, `USE_RESTRICTIONS.md` (standalone
   policy for high-risk operations and human approval boundaries), `plans/invariants.json`,
   `.agents/skills/` (the `harness` skill plus `skill-creator` for building
   project-specific skills), and `.gitignore` entries, then initializes the
   local libSQL state and seeds the invariants. Existing files are left
   untouched unless you pass `--force`. When no `Cargo.toml` exists, the rust
   pack also scaffolds a minimal crate (`Cargo.toml` + `src/lib.rs`) so
   `init && verify` is green on a truly empty tree; existing crates are never
   touched, not even with `--force`. Every pack also gets an inert, commented
   recipe for the optional context-sanitization check
   (`scripts/check-context-sanitization.py`): the sensor is off unless you
   declare it and set `DO_HARNESS_CONTEXT_SANITIZATION=enabled`, and it never
   captures prompts, tool arguments, or vault contents. `init` then runs the
   generated contract once and reports
   `Initial verification: GREEN | INCOMPLETE | RED | VACUOUS`, exiting non-zero
   on RED instead of claiming a verified workspace.
   Every pack also gets `scripts/check-commitlint.sh`, a thin wrapper over
   the native `do-harness helpers commitlint` subcommand that the managed
   `commit-msg` hook runs directly, blocking the commit when the subject is
   not conventional and lowercase.

   The generated `AGENTS.md` is a routing/completion contract only. This
   repository's own `AGENTS.md` and `.agents/skills/` describe how to develop
   do-harness itself (HTN planning, spikes, event modeling, ATDD, skill
   distillation); those development-methodology skills are intentionally not
   scaffolded into adopting projects.

2. Configure sensors for your stack in `do-harness.toml`. Language packs:
   `rust` (fmt/check/clippy/test/loc/deps/audit/commitlint), `generic`
   (ships no sensors — add your own `[[sensors]]` entries), `web` (web UI
   audit pack: viewport text, axe accessibility, console noise, performance, visual
   diffs, i18n), `node` (Node/JS/TS pack: typecheck, lint, test, build),
   `python` (ruff lint/format, optional typecheck, pytest), and `go` (gofmt,
   go vet/test, optional staticcheck).
   With zero sensors `verify` exits 0 without running any command: a vacuous
   pass, not evidence. Define real sensors before treating verify output as proof.
   Language packs are presets over the stack-neutral `[[sensors]]` contract;
   the manual recipes in
   [the adoption contract](docs/adoption.md#cross-stack-command-recipes) remain
   available for hand-declared sensors.
   For soft, project-specific facts checks (status-document drift, tracker
   counts) declare `kind = "project-check"`: warn-only unless `severity` says
   otherwise, with an optional `fix` hint printed on failure. `init` scaffolds
   the `scripts/check-tracker-drift.sh` reference implementation.

3. Wire the git hooks:

   <!-- example: id=readme_hook_install classification=illustrative reason="Hook install command snippet" -->
   ```bash
   do-harness hook install
   ```

   Hooks locate the binary at runtime: `$DO_HARNESS_BIN`, then `do-harness`
   on `PATH`, then `<repo>/target/release/do-harness`.

4. Run diagnostics and the suite:

   <!-- example: id=readme_doctor_verify classification=illustrative reason="Diagnostics and verify snippet" -->
   ```bash
   do-harness doctor               # verify binary resolution, git hooks & state-db migration skew
   do-harness verify               # run sensor suite
   ```

### Dev setup & CI snippet

For local developer setup scripts or CI workflows in adopting repositories:

<!-- example: id=dev_setup_script classification=illustrative reason="Multi-step developer setup script" -->
```bash
#!/usr/bin/env bash
set -euo pipefail

# Prebuilt binary (pinned):
curl -fsSL https://raw.githubusercontent.com/d-o-hub/do-harness/main/scripts/install.sh \
  | sh -s -- --version v0.13.0
# ...or a vendored checkout (installs outside the workspace target/):
# cargo install --path vendor/do-harness/crates/do-harness

# Initialize and verify harness setup
do-harness hook install
do-harness doctor
do-harness verify
```

See [docs/adoption.md](https://github.com/d-o-hub/do-harness/blob/main/docs/adoption.md) for per-ecosystem quickstarts,
air-gapped mirrors, and the agent evidence loop. See [docs/fast-builds.md](https://github.com/d-o-hub/do-harness/blob/main/docs/fast-builds.md)
for opt-in `sccache` + `mold` build performance notes and measurements.

The green path is dogfooded, not assumed: `crates/do-harness/tests/dogfood.rs`
runs the real binary on fresh temp workspaces and asserts the rust pack goes
green after `init`, goes red once the crate is removed, and that the generic
pack's pass is vacuous. CI repeats `init && verify` on every push (see
`.github/workflows/verify.yml`).

For CI, install the pinned binary first, then invoke `do-harness verify --format json --evidence .do-harness/evidence.json --strict` (exit 0/1/2) — no build step required.

<!-- example: id=ci_path_export classification=illustrative reason="CI environment path export snippet" -->
```bash
curl -fsSL https://raw.githubusercontent.com/d-o-hub/do-harness/main/scripts/install.sh \
  | sh -s -- --version v0.13.0
export PATH="$HOME/.local/bin:$PATH"
```

## Commands

<!-- The table below is generated from the CLI definitions; refresh it with
`do-harness docs sync --write` (it refuses in CI). -->
<!-- BEGIN GENERATED: cli-commands -->
| Command | Description |
| --- | --- |
| `version [OPTIONS]` | Print CLI version information — flags: `--format <FORMAT>` |
| `verify [OPTIONS]` | Run computational sensors (alias: `check`) — flags: `--fail-fast`, `--format <FORMAT>`, `--simulate`, `--set <SET>`, `--changed`, `--since <REF>`, `--only <SENSOR>`, `--exclude <SENSOR>`, `--jobs <N>`, `--workspaces <GLOB>`, `--unchanged <MODE>`, `--record`, `--task <ID>`, `--global`, `--evidence <FILE>`, `--strict`, `--bless`, `--approver <NAME>` |
| `migrate [OPTIONS]` | Migrate do-harness.toml to the current configuration schema — flags: `--diff`, `--write`, `--format <FORMAT>` |
| `list [OPTIONS]` | List sensor names (alias: `ls`) — flags: `--sets`, `--format <FORMAT>` |
| `revalidate [OPTIONS]` | Report which scenarios, sensors, and checks an observed change invalidates, without running anything — flags: `--set <SET>`, `--input <FILE>`, `--changed`, `--since <REF>`, `--format <FORMAT>` |
| `explain [OPTIONS]` | Explain which sensors the current change selects, without running them — flags: `--set <SET>`, `--changed`, `--since <REF>`, `--format <FORMAT>` |
| `lint [OPTIONS]` | Lint the feedforward guides (AGENTS.md and skills) against the sensors — flags: `--format <FORMAT>`, `--only <CHECK>`, `--max-warnings <N>`, `--strict` |
| `status [OPTIONS]` | Report verification evidence freshness without running sensors — flags: `--set <SET>`, `--evidence <FILE>`, `--since <REF>`, `--format <FORMAT>` |
| `sync [OPTIONS]` | Refresh `origin/main` and reconcile the local `main` branch (alias: `latest-main`) — flags: `--switch`, `--read-only`, `--reset-diverged`, `--status`, `--format <FORMAT>` |
| `pr no-effect [OPTIONS] [PR]` | Report the prospective merge impact of a PR or revision range — flags: `--base <REV>`, `--head <REV>`, `--no-fetch`, `--format <FORMAT>` |
| `pr review [OPTIONS] [PR]` | Emit the semantic residual: changed units evidence could not prove — flags: `--base <REV>`, `--head <REV>`, `--recompute`, `--view <VIEW>`, `--format <FORMAT>` |
| `pr ready [OPTIONS] <PR>` | Check whether a pull request is ready to merge: merge state, CI checks, and review conversations (aliases: `readiness`, `check`) — flags: `--expected-receipt <FILE>`, `--format <FORMAT>` |
| `pr approve-runs [OPTIONS] --branch <BRANCH>` | Approve the held workflow runs of a release pull request; anything outside the release policy (branch, workflow, actor) is listed and left for human review — flags: `--branch <BRANCH>`, `--format <FORMAT>` |
| `pr checks [OPTIONS] <PR>` | Classify a pull request's CI checks and commit statuses; fail closed on unknown — flags: `--format <FORMAT>` |
| `pr waivers [OPTIONS] --lcov <PATH> [PR]` | Classify patch-coverage residue: waivable classes and lines needing tests — flags: `--base <REV>`, `--head <REV>`, `--patch <PATH>`, `--lcov <PATH>`, `--since <PATH>`, `--strip-prefix <PREFIX>`, `--format <FORMAT>` |
| `pr disposition [OPTIONS] --decision <DECISION> --head <HEAD> --reason <REASON> <PR> <ITEM_REF>` | Record a structured disposition for a review, thread, comment, or finding — flags: `--decision <DECISION>`, `--head <HEAD>`, `--reason <REASON>`, `--evidence <EVIDENCE>`, `--format <FORMAT>` |
| `pr findings [OPTIONS] <PR>` | Collect and classify findings (annotations, code scanning, artifacts) and track issues — flags: `--issues <ISSUES>`, `--format <FORMAT>` |
| `pr sweep [OPTIONS]` | Orchestrate a deterministic, sequential PR sweep (read-only by default) — flags: `--all`, `--pr <PR>`, `--execute`, `--merge`, `--wait <SECONDS>`, `--author-policy <POLICY>`, `--format <FORMAT>` |
| `pr explain [OPTIONS]` | Explain one operation's effective repository rule, read-only and without any `gh` call: `merge` currently resolves `author_policy` only — flags: `--author-policy <POLICY>`, `--format <FORMAT>` |
| `pr update-base [OPTIONS] <PR>` | Update a pull request's branch to the latest base without overwriting author work (default is read-only; `--execute` acts only on an authorized own/known-bot head) — flags: `--execute`, `--format <FORMAT>` |
| `skills suggest [OPTIONS] --query <TEXT>` | Rank skills by relevance to a query using metadata only — flags: `--query <TEXT>`, `--limit <N>`, `--format <FORMAT>` |
| `skills drift [OPTIONS]` | Check manifest-managed shared skills against their pinned digests — flags: `--manifest <FILE>`, `--strict`, `--format <FORMAT>` |
| `skills docs [OPTIONS]` | Check that `docs/skills.md` documents exactly the skills in the tree and that relative links in skill entry points resolve; `--fix` rebuilds the catalog table — flags: `--fix`, `--commands`, `--format <FORMAT>` |
| `skills refresh-validator [OPTIONS]` | Replace only the installed skill-creator structure validator |
| `init-db [OPTIONS]` | Apply pending database migrations — flags: `--check`, `-y, --yes` |
| `seed [OPTIONS]` | Seed invariants from plans/invariants.json — flags: `--prune` |
| `init [OPTIONS]` | Scaffold a harness workspace in a target directory — flags: `--language <LANG>`, `--force`, `--format <FORMAT>`, `--no-seed`, `--minimal`, `--no-gitignore`, `--inspect` |
| `setup web [OPTIONS]` | Bootstrap the web audit pack: check the playwright/@axe-core/playwright/ lighthouse peer dependencies, install what is missing, and patch `do-harness.toml` with the `WEB_AUDIT_*` environment block — flags: `-y, --yes` |
| `task ready [OPTIONS] [ID]` | Print the deterministic readiness projection (read-only, #753) — flags: `--format <FORMAT>`, `--revision <SHA>` |
| `task claim [OPTIONS] --owner <OWNER> <ID>` | Atomically claim a task for one worker (cooperative, opt-in) — flags: `--owner <OWNER>`, `--scope <GLOB>`, `--revision <SHA>` |
| `task release [OPTIONS] --claim <TOKEN> <ID>` | Release the caller's own claim with its fencing token — flags: `--claim <TOKEN>` |
| `task recover [OPTIONS] <ID>` | Explicitly recover an abandoned claim; the old token becomes stale |
| `task claims [OPTIONS]` | List claims, active first, in stable task order — flags: `--format <FORMAT>` |
| `task dep add [OPTIONS] --on <ID> <ID>` | Declare that a task must not start before another task is done — flags: `--on <ID>`, `--barrier` |
| `task dep remove [OPTIONS] --on <ID> <ID>` | Remove a dependency edge — flags: `--on <ID>` |
| `task dep list [OPTIONS]` | List every dependency edge in stable order — flags: `--format <FORMAT>` |
| `task barrier [OPTIONS] --revision <SHA> <ID>` | Record an integration barrier receipt after combined predecessor work was verified in the integration checkout — flags: `--revision <SHA>`, `--predecessor <ID=SHA>` |
| `task export [OPTIONS]` | Write the task list to plans/tasks.json or specified output — flags: `--stdout`, `--format <FORMAT>` |
| `task import [OPTIONS]` | Validate plans/tasks.json against the state database — flags: `--file <FILE>`, `--check` |
| `task list [OPTIONS]` | Print tasks from the state database — flags: `--status <STATUS>`, `--method <METHOD>`, `--parent <ID>`, `--format <FORMAT>` |
| `task show [OPTIONS] <ID>` | Show details for a specific task — flags: `--format <FORMAT>` |
| `task context [OPTIONS] <ID>` | Assemble a bounded, read-only resume context for a task — flags: `--format <FORMAT>`, `--max-bytes <N>`, `--dispatch-check <PLAN:TARGET:PATHS>`, `--prior-context <SCOPE>`, `--advisory-file <FILE>`, `--peer-summary <FILE>` |
| `task add [OPTIONS] <TITLE>` | Add a task in `pending` state — flags: `--method <METHOD>`, `--parent <ID>`, `--precondition <PRECONDITION>` |
| `task advance [OPTIONS] <ID>` | Advance the task's subtask pointer — flags: `--claim <TOKEN>` |
| `task done [OPTIONS] <ID>` | Mark a task done once its sensor-gated subtasks have passed — flags: `--claim <TOKEN>` |
| `task fail [OPTIONS] <ID>` | Mark a task failed |
| `task remove [OPTIONS] <ID>` | Remove or cancel a task |
| `trace add [OPTIONS] --session <SESSION>` | Record a trace of an executed command and its resolution — flags: `--session <SESSION>`, `--task <ID>`, `--command <COMMAND>`, `--error-diff <ERROR_DIFF>`, `--resolution-steps <RESOLUTION_STEPS>` |
| `trace list [OPTIONS] --session <SESSION>` | Print traces for a session — flags: `--session <SESSION>`, `--format <FORMAT>` |
| `trace find [OPTIONS] --query <TEXT>` | Find recorded traces by a literal fragment of a command, error, or resolution — flags: `--query <TEXT>`, `--limit <N>`, `--format <FORMAT>` |
| `trace sessions [OPTIONS]` | List distinct trace session identifiers — flags: `--format <FORMAT>` |
| `distill [OPTIONS]` | Extract a heuristic from a resolved trace into a skill. Review output against the anti-AI-slop checklist (.agents/skills/skill-creator/references/anti_ai_slop.md) — flags: `--skill <SKILL>`, `--pattern <PATTERN>`, `--description <DESCRIPTION>`, `--from-trace <ID>`, `--from-strikes`, `--min-strikes <N>`, `--task <ID>`, `--to-fixture`, `--format <FORMAT>` |
| `errors list [OPTIONS]` | List fail-fast error signatures (prefixed with `sensor:`) — flags: `--task <ID>`, `--scope <SCOPE>`, `--format <FORMAT>` |
| `errors clear [OPTIONS]` | Clear fail-fast error signatures (`--sensor sensor:<name>`) — flags: `--sensor <SENSOR>`, `--task <ID>`, `--scope <SCOPE>`, `--force` |
| `loc [OPTIONS] [PATH]...` | Report line-of-code state for the 500-LOC invariant — flags: `--dir <DIR>`, `--ext <EXT>`, `--format <FORMAT>`, `--warn`, `--strict`, `--test-globs <GLOB>` |
| `split [OPTIONS] <FILE>` | Extract a large top-level item into a sibling module — flags: `--target <NAME>` |
| `helpers commitlint [OPTIONS]` | Enforce conventional commits with lowercase subjects (commitlint sensor) — flags: `--message <FILE>`, `--count <N>`, `--range <REV-RANGE>` |
| `helpers deps [OPTIONS]` | Dependency-direction and cargo-deny gate (deps sensor) |
| `helpers ci-workflow-costs [OPTIONS]` | Machine-readable CI workflow cost report and baseline validity check (ci-workflow-costs sensor) — flags: `--baseline <FILE>`, `--format <FORMAT>`, `--check` |
| `helpers audit [OPTIONS] [-- <ARGS>...]` | `RustSec` advisory scan via cargo-audit (audit sensor) |
| `helpers privacy [OPTIONS]` | Non-placeholder email addresses in the shipped templates, skills, or `AGENTS.md` (privacy sensor) |
| `helpers promotions [OPTIONS]` | Coherence gate for recorded `*-promotion` decisions against the shipped guardian-proxy default features (check-promotions sensor) |
| `helpers untrusted-ingest [OPTIONS]` | Prove the attacker-controlled ingest skills hold no dynamic-execution sink (untrusted-ingest sensor) |
| `helpers repo-links [OPTIONS]` | No shipped surface may name this repository where the current one is meant (repo-links sensor) — flags: `--self-test` |
| `helpers magic-numbers [OPTIONS]` | Numeric literals that carry meaning must be named constants (magic-numbers sensor) — flags: `--limit <N>` |
| `eval [OPTIONS]` | Validate skill structure and benchmark skill evals — flags: `--skill <SKILL>`, `--bless`, `--list-skills`, `--fail-fast`, `--format <FORMAT>`, `--approver <NAME>`, `--no-lift`, `--agent-cmd <COMMAND>`, `--agent-timeout <SECS>`, `--agent-env <NAME>`, `--agent-executor <COMMAND>`, `--agent-network <REACH>`, `--strict-fixtures`, `--trials <N>`, `--drift`, `--plan`, `--base <REV>`, `--head <REV>`, `--history`, `--compare`, `--limit <N>`, `--compare-revisions`, `--compare-base <REV>`, `--compare-head <REV>`, `--root-skill`, `--root-skill-only`, `--agent-model <NAME>` |
| `hook install [OPTIONS]` | Write pre-commit and pre-push hooks into `.git/hooks/` — flags: `--force` |
| `hook uninstall [OPTIONS]` | Remove managed hooks, leaving foreign hook files untouched |
| `hook status [OPTIONS]` | Show whether the managed hooks and release binary are present — flags: `--format <FORMAT>` |
| `hook diff [OPTIONS]` | Show diff between installed hooks and current templates |
| `hook guard [OPTIONS]` | Refuse a commit on a protected branch (run by the pre-commit hook) |
| `doctor [OPTIONS] [COMMAND]` | Run diagnostic checks on binary resolution and git hook health — flags: `--format <FORMAT>`, `--strict`, `--client-profile <FILE>`, `--client-probe` |
| `doctor pr-policy [OPTIONS]` | Check repository PR merge policy against configured expectations — flags: `--format <FORMAT>` |
| `metrics [OPTIONS] [COMMAND]` | Report harness trends: sensor stats, strikes, eval pass-rate history — flags: `--format <FORMAT>`, `--sensor <SENSOR>`, `--skill <SKILL>`, `--since <UNIX_SECONDS>`, `--scope <SCOPE>`, `--task <ID>`, `--branch <BRANCH>`, `--all` |
| `metrics pr [OPTIONS] --repo <OWNER/NAME>` | PR-loop measures: time-to-green, pushes per green, waivers, comments, cancelled runs, reruns — flags: `--repo <OWNER/NAME>`, `--since <WINDOW>`, `--limit <N>`, `--recompute`, `--format <FORMAT>` |
| `metrics tokens [OPTIONS]` | Agent token usage: read one agent CLI's session counters read-only, print the report, and record a metrics event — flags: `--source <SOURCE>`, `--store <PATH>`, `--session <ID>`, `--all`, `--limit <N>`, `--directory <DIR>`, `--out <FILE>`, `--report` |
| `report [OPTIONS]` | Export recorded sensor executions (durations, exit codes, failures) — flags: `--format <FORMAT>`, `--sensor <SENSOR>`, `--since <UNIX_SECONDS>`, `--until <UNIX_SECONDS>`, `--scope <SCOPE>`, `--task <ID>`, `--branch <BRANCH>`, `--all` |
| `timeline [OPTIONS]` | Render an offline timeline of saved verification attempts (issue #647) — flags: `--evidence <FILE>`, `--status <FILE>`, `--out <FILE>`, `--format <FORMAT>`, `--capture`, `--client <NAMESPACE>`, `--session <ID>`, `--set <SET>`, `--task <ID>` |
| `sensor new [OPTIONS] --arg <ARG> <NAME>` | Add a validated `[[sensors]]` entry to do-harness.toml — flags: `--arg <ARG>`, `--when-changed <GLOB>`, `--set <SET>`, `--script <PATH>` |
| `learn [OPTIONS] --draft` | Draft skill/guide updates from sensors that keep firing (never applies them) — flags: `--draft`, `--days <DAYS>`, `--min-fires <N>`, `--format <FORMAT>` |
| `overlap [OPTIONS]` | Rank skill pairs by guidance overlap (Tier-2 distinctiveness advisory) — flags: `--threshold <THRESHOLD>`, `--format <FORMAT>` |
| `maintenance [OPTIONS]` | Prune old beats and compact the state database — flags: `--prune-beats <DAYS>`, `--keep-per-task <N>` |
| `cleanup [OPTIONS]` | Reclaim build output, checkout worktrees, or orphaned checkouts — flags: `--worktrees`, `--orphans`, `--scan-root <PATH>`, `--rescue <PATH>`, `--apply`, `--unmerged-checkouts`, `--base <REF>`, `--keep <N>`, `--worktree <PATH>`, `--target-dir <PATH>`, `--include-shared`, `--optimistic`, `--format <FORMAT>` |
| `release status [OPTIONS]` | Report the version, the newest reachable release tag, the commits since it, and the bump the policy table derives — flags: `--ref <REV>`, `--published <TAG[,TAG]>` |
| `release next [OPTIONS]` | The same derivation as `status`, as `--format text` (the default) or `--format json` for a caller that parses instead of reads — flags: `--ref <REV>`, `--format <FORMAT>`, `--published <TAG[,TAG]>` |
| `release eligible [OPTIONS] <RELEASE_WORTHY> <BUMP>` | Report whether a derived bump clears the batch threshold: the gate the release workflow consumes before it opens a proposal — flags: `--force`, `--format <FORMAT>` |
| `release prepare [OPTIONS] <VERSION>` | Apply a version to every file the `[release]` table declares: the workspace version, dependency pins, package manifests, install pins, and the declared lockfile and generated-artifact steps — flags: `--format <FORMAT>`, `--no-lock`, `--no-man` |
| `release self-test [OPTIONS]` | Hermetic can-fail proofs for the derivation, the batch gate, the version guard, and the sweep: run it in any repository to prove the policy this binary ships still answers that history. Nothing touches the network or the checkout |
| `release notes compose [OPTIONS] --tag <TAG> --generated <FILE> --out <FILE>` | Compose the release body: a curated header, the Consumer Impact Matrix, the artifact-version table, and the conventional-commit regrouped changelog. Hermetic: every input is a file — flags: `--tag <TAG>`, `--generated <FILE>`, `--out <FILE>`, `--curated <FILE>`, `--impact <FILE>`, `--artifacts <FILE>` |
| `release notes check [OPTIONS] --tag <TAG> --file <FILE>` | Fail unless the release body carries the sections a reader needs — flags: `--tag <TAG>`, `--file <FILE>`, `--format <FORMAT>` |
| `release notes seed [OPTIONS] <TAG> [FILE]` | Write the curated-header stub for one release, byte-identical to the template: the repository's `.github/release-notes-template.md` when it exists, otherwise the copy embedded in the binary. An existing file is never overwritten |
| `release notes self-test [OPTIONS]` | Hermetic can-fail proofs: composition, regrouping, and every refusal — flags: `--format <FORMAT>` |
| `release journal record [OPTIONS] --file <FILE> --stage <STAGE> --status <STATUS>` | Record one stage, creating the journal when the file does not exist yet. A later record for the same stage replaces the earlier one and never downgrades a verified stage; a failure reason is redacted before it is written — flags: `--file <FILE>`, `--stage <STAGE>`, `--status <STATUS>`, `--repository <OWNER/REPO>`, `--tag <TAG>`, `--sha <SHA>`, `--run <ID>`, `--attempt <N>`, `--mode <MODE>`, `--expected <KEY=VALUE>`, `--digest <ARTIFACT=DIGEST>`, `--evidence <KEY=VALUE>`, `--reason <TEXT>`, `--started-at <TIMESTAMP>`, `--finished-at <TIMESTAMP>`, `--format <FORMAT>` |
| `release journal check [OPTIONS] --file <FILE>` | Validate a journal against the contract and print its summary — flags: `--file <FILE>`, `--format <FORMAT>` |
| `release recovery [OPTIONS] --journal <FILE> --observed <FILE>` | Reconcile a journal against the remote state a caller observed, read-only. It names the first unverified stage and never authorizes a publication — flags: `--journal <FILE>`, `--observed <FILE>`, `--max-attempts <N>`, `--format <FORMAT>` |
| `release scaffold [OPTIONS]` | Generate this repository's release workflow from its own characteristics: the version source, the build targets, and the publish destinations — flags: `--force`, `--format <FORMAT>`, `--version-source <KIND>`, `--target <TRIPLE>`, `--publish <DEST>`, `--self-test` |
| `docs sync [OPTIONS]` | Compare the generated documentation blocks with the CLI definitions; `--write` rewrites the fixable ones in place — flags: `--check`, `--write` |
| `docs init [OPTIONS]` | Create the documentation contract an adopting repository does not have: `docs/cli.md` with a marker pair per generated block, the README `cli-commands` region, the rendered `tests/fixtures/cli-contract.json`, and a starter `docs/contracts.toml`. Existing files are never rewritten |
| `docs links [OPTIONS]` | Check that every maintained document's local links and anchors resolve — flags: `--contracts <FILE>`, `--mode <MODE>` |
| `docs examples [OPTIONS]` | Verify every documented example against its fixture contract |
| `docs pins [OPTIONS]` | Check that every documented install pin matches the workspace version — flags: `--contracts <FILE>`, `--format <FORMAT>` |
| `invariants check [OPTIONS]` | Verify every decision header in `plans/invariants.json` — its required fields, its referenced scripts, and its invariant text — flags: `--format <FORMAT>` |
| `compliance [OPTIONS]` | Print compliance mapping to OWASP Agentic Top 10, NIST AI RMF, and EU AI Act — flags: `--framework <FRAMEWORK>`, `--format <FORMAT>` |
| `audit-chain [OPTIONS]` | Recompute workflow event hash chain and report first divergence — flags: `--format <FORMAT>` |
| `dora [OPTIONS]` | Derive DORA deployment metrics from git history (deterministic, read-only) — flags: `--days <DAYS>`, `--format <FORMAT>`, `--record`, `--source <SOURCE>`, `--now <UNIX_SECONDS>` |
| `ci-explain [OPTIONS] <RUN_ID>` | Explain a CI run's failures and cancellations with local repro commands (alias: `ci`) — flags: `--format <FORMAT>` |
| `completions [OPTIONS] <SHELL>` | Generate shell completions |
| `man [OPTIONS] <DIR>` | Generate man page documentation |
| `feedback draft [OPTIONS] --repo <OWNER/REPO>` | Generate a local feedback draft from recurring or severe failure evidence — flags: `--repo <OWNER/REPO>`, `--days <DAYS>`, `--min-fires <N>`, `--out <FILE>`, `--format <FORMAT>` |
| `feedback submit [OPTIONS] --draft <FILE>` | Explicitly submit a feedback draft — flags: `--draft <FILE>`, `--repo <OWNER/REPO>`, `--yes` |
| `feedback auto [OPTIONS] --repo <OWNER/REPO>` | Fully automated end-to-end feedback generation, deduplication, and submission — flags: `--repo <OWNER/REPO>`, `--days <DAYS>`, `--min-fires <N>`, `--format <FORMAT>` |
| `feedback report [OPTIONS] --error <TEXT>` | File a defect report against the tool's own repository — flags: `--repo <OWNER/REPO>`, `--error <TEXT>`, `--log <FILE>`, `--warning`, `--yes`, `--format <FORMAT>` |
| `job run [OPTIONS] --spec <FILE>` | Run an explicitly authorized unattended job from a spec — flags: `--spec <FILE>`, `--resume`, `--format <FORMAT>` |
| `job status [OPTIONS]` | Report durable job receipts without running anything — flags: `--id <ID>`, `--format <FORMAT>` |
| `design-review run [OPTIONS] --design-doc <FILE> --record-out <FILE> --objective <TEXT> --proposed-contract <TEXT>` | Assemble a frozen packet from a design document, launch one fresh reviewer process, and record the sanitized outcome — flags: `--design-doc <FILE>`, `--revision <REV>`, `--record-out <FILE>`, `--review-id <ID>`, `--packet-out <FILE>`, `--objective <TEXT>`, `--intended-behavior <TEXT>`, `--constraint <TEXT>`, `--proposed-contract <TEXT>`, `--open-question <TEXT>`, `--source-path <PATH>`, `--test-path <PATH>`, `--doc-path <PATH>`, `--reviewer-command-json <JSON>`, `--parent-marker <MARKER>`, `--limit-timeout <SECS>`, `--limit-findings <N>`, `--limit-output <BYTES>`, `--meta <JSON>` |
| `design-review dispose [OPTIONS] --record <FILE> --finding-id <ID> --status <STATUS>` | Disposition a recorded finding as confirmed, rejected, or unresolved — flags: `--record <FILE>`, `--finding-id <ID>`, `--status <STATUS>`, `--note <TEXT>` |
| `design-review bridge [OPTIONS] --handoff-dir <DIR>` | Act as a host file-handoff reviewer bridge: packet on stdin, findings on stdout. Exit 9 with `capability unavailable` on stderr when no findings file appears within the wait — flags: `--handoff-dir <DIR>`, `--max-wait-s <SECS>` |

Global flags: `--root <DIR>`, `--config <FILE>`, `-q, --quiet`, `--output <FILE>`, `--dry-run`.
<!-- END GENERATED: cli-commands -->

`--dry-run` previews every mutating `task` action and writes nothing.

## Exit codes

| Code | Meaning |
|------|---------|
| 0 | All sensors passed |
| 1 | A sensor failed |
| 2 | Usage/config/discovery error (e.g. not inside a do-harness workspace, missing git repo for `hook install`), or every selected sensor was unrunnable |

A sensor is unrunnable when its program cannot be spawned, its `argv` is empty,
or a declared `argv` path is missing. A mixed run stays `1`; the JSON report
names the unrunnable sensors in `unrunnable`.

## JSON output

`verify --format json` emits a single JSON object:

<!-- example: id=readme_json_report classification=parser-check-only reason="JSON verification output structure" -->
```json
{
  "ok": false,
  "root": "/path/to/workspace",
  "failed": ["clippy"],
  "unrunnable": [],
  "sensors": [
    {"name": "fmt", "ok": true, "exit_code": 0, "duration_ms": 320},
    {"name": "clippy", "ok": false, "exit_code": 1, "duration_ms": 4100}
  ]
}
```

Failure output tails are printed to stderr so stdout stays parseable.

## Persistence

Task lifecycle commands (`task add`/`advance`/`done`/`fail`) append each
emitted workflow event to an append-only `workflow_events` log in the same
transaction as the task-row mutation; `task list` folds that real event
stream into its board summary.

`verify --record` persists each sensor result as a beat into
`.do-harness/agent_state.db` and bumps an error signature
(`sensor:<name>`) for every failing sensor. Once a sensor's error
signature reaches 3 consecutive failures, it is halted: it is not
executed and is reported failed with a "halted" diagnostic until the
underlying issue is resolved (strikes do not grow while halted). `task list` reads task state
from the same store (`--format text|json`); `task export` writes
`plans/tasks.json` as an agent-readable snapshot — libSQL remains the
source of truth.

On session start or resume, `task context <ID>` projects the current step,
required sensors, task-scoped freshness and failures, recent traces, and one
next command into a bounded, read-only result (`--format json` is versioned).
It never runs a sensor or writes state, and a context packet is not proof that
the task is complete: the sensor gates still decide.

Unattended jobs are separate from task state: `job run --spec <FILE>` executes
one explicitly authorized task through an external executor in a disposable
worktree at a pinned revision, within finite attempt and time budgets, and ends
only on fresh strict evidence. Every stop is a typed blocked receipt under
`.do-harness/jobs/`; resuming continues the remaining budget without renewing
it, and no sensor, hook, or CI path launches a job. See
[unattended jobs](https://github.com/d-o-hub/do-harness/blob/main/docs/unattended-jobs.md).

## Hooks

`do-harness hook install` writes three managed hooks into `.git/hooks/`:

- **pre-commit**: runs `verify --fail-fast --record --only fmt --only loc`
- **commit-msg**: runs `scripts/check-commitlint.sh --message` against the prepared message (fail-closed: blocks the commit when the repo or script is missing)
- **pre-push**: runs the full `verify` suite

Managed hooks carry a marker identifying them as do-harness-owned; re-running `hook install` overwrites them, and `--force` overwrites any pre-existing hook at the same path. `hook uninstall` removes only managed hooks. `hook status` reports which hooks are present and who owns them.

A repository that delegates its hooks is reported, not warned about: when an executable hook file carries the pre-commit wrapper, or `.pre-commit-config.yaml` declares pre-commit as the owner, `doctor` and `hook status` report `delegated to pre-commit`, and `doctor --strict` accepts the delegation. A foreign hook under a configured `core.hooksPath` is reported as delegated to that directory. Absent hooks, and foreign hooks with no owner to attribute them to — including an empty or non-executable hook file, which git never runs — still fail `--strict`. Without `--force`, `hook install` refuses to overwrite a delegated wrapper and names the manager it would replace.

Alternative for users of the pre-commit framework: this repo ships
`.pre-commit-config.yaml` with a `local` hook (`language: system`) that builds
the CLI and runs the same `verify --fail-fast --only fmt --only loc` gate. It
resolves the binary through `DO_HARNESS_BIN` and otherwise through
`CARGO_TARGET_DIR`'s release directory, so a redirected target directory cannot
make it execute a stale binary. The check itself is already gated in CI by the
`feedback` set, and the managed hook's execution is covered end to end, so this
integration adds a second entry point rather than a second gate.

## Skills

Skills (`.agents/skills/`) are the harness's feedforward guides — markdown
plus executable evals that agents load before coding, complementing the
feedback sensors that check the result. See
[docs/skills.md](https://github.com/d-o-hub/do-harness/blob/main/docs/skills.md)
for the catalog, the progressive-disclosure loading contract (`skills
suggest` → inspect metadata → select → read one body), the authoring loop
(`skill-creator`: scaffold → evals → `eval --strict-fixtures` → `--bless`),
and the one-way sync rule (templates mirror `.agents/skills/`; edit the
canonical copy).

## CI

The offline [workflow effectiveness benchmark](https://github.com/d-o-hub/do-harness/blob/main/docs/workflow-benchmarks.md)
checks a versioned synthetic corpus and measurement contract. External agent
comparisons are explicit, bounded, and advisory; fixture replay is not evidence
that a skill improves an agent.

GitHub Actions runs three cadences as separate gates. Per pull request,
`.github/workflows/verify.yml` lints shell sensors, builds `do-harness`,
dogfoods `init && verify` on fresh rust/generic workspaces, runs `do-harness
eval --strict-fixtures`, and runs `verify --set verification --format json
--strict` — the set whose `check`/`test`/`check-agt`/`check-mcp` sensors cover
the adjacent `guardian-proxy` crate with default features and with its optional
features off and on — then asserts `status --set verification`. Nightly,
`.github/workflows/scheduled.yml` runs `verify --set scheduled --format json
--strict` over the work no diff can invalidate (the `powerset` feature matrix
and the instrumented `coverage` run) and asserts `status --set scheduled`. Tag
pushes run `verify --set release --format json --strict` in
`.github/workflows/release.yml`. Which sensors belong to which set is maintained
in `do-harness.toml` (`[signal-sets]`), not copied here.

> **Runtime proxy note:** `do-harness` itself stays a dev-loop harness (no traffic proxy). The adjacent `crates/guardian-proxy` is an *optional* fail-closed sidecar (off by default; governance via `agt-governance`, MCP Streamable HTTP ingress via `mcp-surface`) and the only tool-call mediation surface, via its `ProxyMediator` gate — see `crates/guardian-proxy/README.md` when present.

## DeepSeek Harness integration

`integrations/deepseek-harness/` ships an out-of-tree DSH bundle that exposes
do-harness development signals as one typed `development_signals` tool and an
optional strict completion gate. The Rust core has no DeepSeek, Cordis, or
Node.js dependency, and removing the bundle leaves normal CLI use unaffected.
All verification policy stays in the CLI; the bundle only invokes it through
DSH's managed subprocess seam. See
[`integrations/deepseek-harness/README.md`](https://github.com/d-o-hub/do-harness/blob/main/integrations/deepseek-harness/README.md)
for the install walkthrough and configuration.

GitLab CI:

<!-- example: id=readme_gitlab_ci classification=illustrative reason="GitLab CI configuration file snippet" -->
```yaml
verify:
  image: rust:latest
  script:
    - cargo build --release -p do-harness
    - ./target/release/do-harness verify --format json
```

## Compliance positioning

`do-harness` enforces deterministic, computational controls over the agent development loop (build-time verification sensors, workflow gates, tamper-evident logs, and machine-readable evidence artifacts). It is designed to satisfy dev-loop assurance requirements in regulated environments without over-claiming runtime policy or proxy capabilities.

See [docs/compliance.md](https://github.com/d-o-hub/do-harness/blob/main/docs/compliance.md) for full mappings against the **OWASP Agentic Top 10 (2026)**, **NIST AI RMF 1.0**, the **EU AI Act**, and **SOC 2**.

## Configuration

Sensors have documented [execution trust and resource limits](https://github.com/d-o-hub/do-harness/blob/main/docs/sensor-execution.md),
including a one-hour default timeout, bounded redacted output and an optional
environment allowlist. Local commands retain the caller's permissions. A
sensor can also reference a command registered in a committed
[`sensor-plugin.toml` manifest](https://github.com/d-o-hub/do-harness/blob/main/docs/adoption.md#installed-sensor-commands)
by name instead of an inline command line.

`do-harness.toml` at the workspace root configures the harness:

- `language` — the language pack (`"rust"`, `"generic"`, `"web"`, `"node"`,
  `"python"`, or `"go"`; the generic pack ships no sensors).
- `[hooks]` — `pre-commit` / `pre-push` lists naming the sensors each hook runs; an empty list means the full suite, so `init`'s empty lists gate every commit with every sensor.
- `[[sensors]]` — each sensor has a `name` and an `argv` (the command to execute).
  Optional `when-changed` globs declare when the sensor applies to the current
  change (`verify --changed` / `explain`); sensors without it always run.
- `[signal-sets]` — named sensor selections for a decision (`feedback` for the
  edit loop, `verification` for pre-completion, `release` for releases).
  `verify --set <name>` runs only that set; without `[signal-sets]`,
  `verification`/`release` mean the full list and `feedback` is rejected.

When no config is found, the CLI falls back to the built-in Rust sensor pack. The config file is also the workspace-root marker used for discovery.

## Contributing

Contributions follow an issue-first workflow: open or claim a triaged issue
before opening a PR, link the issue from the PR, and follow the documented
branch and commit conventions. See
[CONTRIBUTING.md](https://github.com/d-o-hub/do-harness/blob/main/CONTRIBUTING.md)
for the full guide, including sensor expectations and what maintainers gate on.

## License

MIT. See `LICENSE`.
