# do-harness CLI Reference

`do-harness` is a unified CLI tool for agent execution harness sensors, task workflows, skill evaluation, and database maintenance.

## Usage

<!-- example: id=cli_global_usage classification=illustrative reason="CLI global usage syntax" -->
```bash
do-harness [GLOBAL OPTIONS] <SUBCOMMAND>
```

## Global Options
<!-- BEGIN GENERATED: cli-globals -->
`do-harness [OPTIONS] <COMMAND>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--root <DIR>` | no | — | — | Workspace root override (default: walk up from cwd) |
| `--config <FILE>` | no | — | — | Explicit path to do-harness.toml |
| `-q, --quiet` | no | — | — | Suppress PASS/WARN verdict lines and the success footer |
| `--output <FILE>` | no | — | — | Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins) |
| `--dry-run` | no | — | — | Dry run without side effects |
<!-- END GENERATED: cli-globals -->

- `--root <DIR>`: Workspace root override (default: walk up from cwd). An
  explicit root selects exactly `<DIR>/do-harness.toml`; a missing file is a
  usage error (exit 2) before any sensor, recording, or evidence write, unless
  `--config <FILE>` names another file.
- `--config <FILE>`: Explicit path to `do-harness.toml`.
- `-q, --quiet`: Suppress `PASS`/`WARN` verdict lines, the success footer, and
  the informational build-stamp warning. A wrapper that cannot thread the flag
  (a hook, a CI step built from a fixed argv) sets `DO_HARNESS_QUIET=1`
  instead; both switches only silence output, and neither changes a verdict or
  skips a comparison a gate depends on.
- `--output <FILE>`: Default evidence artifact path for `verify` (overrides the
  `--set` default; an explicit `--evidence` still wins).
- `--dry-run`: Dry run without applying side effects.

## Subcommands

### `version`
<!-- BEGIN GENERATED: cli-contract version -->
`do-harness version [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract version -->
Print the binary's identity: name, version, commit, commit date, and whether the
working tree was dirty when it was built.

- `--format <Format>`: Output format (`text` or `json`); the JSON shape is
  `{ name, version, tag, commit, commit_date, dirty, sdk_schema_version }`.

`--version`, `-V`, and the `version` subcommand print the same text. Both
spellings of the version are published so a pin check never has to guess:
`version` is the bare semver Cargo records (`0.11.0`) and `tag` is the release
form the tags use (`v0.11.0`). Compare a `vX.Y.Z` pin against `tag`, and strip
nothing; see [versioning.md](versioning.md#the-cli-version-string) for the rule.

`doctor` compares the same information against the state database to flag a
binary that predates the schema.

### `verify`
<!-- BEGIN GENERATED: cli-contract verify -->
`do-harness verify [OPTIONS]`

Aliases: `check`.

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--fail-fast` | no | — | — | Halt at the first failing sensor |
| `--format <FORMAT>` | no | `text` | `text`, `json`, `junit` | Output format |
| `--simulate` | no | — | — | Print the execution plan and exit without spawning a sensor or writing evidence (a pre-flight for agents and CI cost checks) |
| `--set <SET>` | no | — | — | Run only the sensors in this development signal set |
| `--changed` | no | — | — | Run only sensors applicable to the working-tree change |
| `--since <REF>` | no | — | — | Run only sensors applicable to the committed range `merge-base(<REF>, HEAD)..HEAD`; combine with `--changed` to union committed and uncommitted paths |
| `--only <SENSOR>` (repeatable) | no | — | — | Run only the named sensor (repeatable or comma-separated) |
| `--exclude <SENSOR>` (repeatable) | no | — | — | Exclude named sensors from the run |
| `--jobs <N>` | no | — | — | Maximum workspace concurrency with `--workspaces`; otherwise the maximum sensors in flight (overrides `jobs` in do-harness.toml) |
| `--workspaces <GLOB>` | no | — | — | Select workspace directories or configs matching this root-relative glob |
| `--unchanged <MODE>` | no | `warn` | `warn`, `skip`, `run` | Reuse recorded passing beats for sensors whose declared inputs are unchanged: `warn` (default) executes and advises, `skip` reuses without executing (requires --record), `run` always executes |
| `--record` | no | — | — | Persist beats and error signatures into the state database |
| `--task <ID>` | no | — | — | Scope records and fail-fast strikes to this task id (or 'global') |
| `--global` | no | — | — | Record unscoped beats in the global namespace |
| `--evidence <FILE>` | no | — | — | Write a machine-readable evidence artifact to path |
| `--strict` | no | — | — | Enforce strong evidence: exit non-zero on skips or missing timing/exit codes |
| `--bless` | no | — | — | Lower or initialize blessed findings baselines from this run (requires --record; a bless never raises a baseline) |
| `--approver <NAME>` | no | — | — | Approver identity recorded with `--bless` (defaults to `DO_HARNESS_APPROVER` or the git user email) |
<!-- END GENERATED: cli-contract verify -->
Runs computational sensors defined in `do-harness.toml`.

- `--fail-fast`: Stop execution at the first failing sensor.
- `--format <Format>`: Output format (`text` or `json`).
- `--set <SET>`: Run only the sensors in this development signal set
  (`feedback`, `verification`, `release`, or a custom `[signal-sets]` entry).
  `--only` narrows within the set and `--exclude` removes from it; a sensor
  outside the set is a usage error. JSON output carries the selected
  `"signal_set"`.
- `--changed`: Run only sensors applicable to the working-tree change. Each
  sensor's `when-changed` globs (repository-relative, `**` supported) select
  it when a changed file matches; sensors without `when-changed` always run.
  Change discovery covers staged, unstaged, deleted, renamed, and untracked
  files, including a repository with no commit yet (staged index paths count
  as additions). When repository state cannot be determined — no work tree, a
  failing git query, or a path that is not valid UTF-8 — every sensor runs
  (fail-closed, never silently skipped) and a warning names the failing
  command and its diagnostic on stderr. A run where no sensor is selected
  stays VACUOUS (never evidence), except when every changed path matches a
  `generated-paths` glob in `do-harness.toml`: the empty selection is then
  intentional configuration, and the run reports `EMPTY (generated)` with
  `"empty_reason": "generated"` in JSON instead of plain VACUOUS (#811).
- `--since <REF>`: Run only sensors applicable to the committed range
  `merge-base(<REF>, HEAD)..HEAD`, so a clean checkout of an already-committed
  branch still selects the sensors its commits touch. `--changed` alone sees
  only the working tree and selects nothing after a commit. Combining both
  flags unions committed and uncommitted paths. An unresolvable ref, `HEAD`,
  or merge base fails closed with a diagnostic instead of reporting an empty
  change set, and no local branch is substituted for a missing remote ref.
  JSON output carries a `"selection"` object with the mode, requested ref,
  resolved base/head/merge-base SHAs, driving paths, and every skip reason.
- `--only <SENSOR>`: Run only named sensor(s). Repeatable or comma-separated.
- `--exclude <SENSOR>`: Exclude named sensor(s). Repeatable or comma-separated.
- `--jobs <N>`: Run up to `N` sensors concurrently (overrides `jobs` in
  `do-harness.toml`; default 1 = sequential). Results always report in config
  order, so text and JSON output are deterministic. `--fail-fast` cancels
  in-flight siblings and never starts a later chunk. A `jobs = 0` config is
  rejected at load.
- `--unchanged <MODE>`: How to treat sensors whose declared `inputs` are
  unchanged since a recorded passing beat. `warn` (default) executes the
  sensor and prints an advisory when the recorded pass would be reusable;
  `skip` reuses the recorded beat without executing the sensor (requires
  `--record`); `run` always executes and never consults the cache. Reuse is
  reported as `SKIP` with `execution = "reused"` and the reused beat id, never
  as a fresh `PASS`; a run containing any reuse records `skip` evidence, so
  `--strict` fails and `status` stays red until a fresh `--unchanged=run` run.
  `--bless` always executes (a bless needs current observations).
- `--record`: Persist beats and error signatures into `.do-harness/agent_state.db`.
  Beats are scoped to the current git branch by default (`branch:<name>`).
- `--task <ID>`: Scope recorded beats to this task ID (`task:<id>`), or pass
  `global` to record in the global namespace. Requires `--record`.
- `--global`: Explicitly record unscoped beats into the global namespace.
  Requires `--record`. Falling back to the global namespace without an explicit
  flag (e.g. on detached HEAD or outside git) prints an advisory; managed git
  hooks export `DO_HARNESS_HOOK=1` and skip it.
- `--evidence <FILE>`: Write machine-readable evidence artifact JSON.
- `--strict`: Exit non-zero if any sensors were skipped or evidence checks fail. Default evidence artifact path: `.do-harness/evidence.json`.
- `--bless`: Lower or initialize blessed findings baselines from this run
  (requires `--record`; a bless never raises a baseline).
- `--approver <NAME>`: Approver identity recorded with `--bless` (defaults to
  `DO_HARNESS_APPROVER` or the git user email). Requires `--bless`.
- `--dry-run`: Plan the selected sensors without spawning them. Each sensor
  reports `PLAN` with `execution = "planned"`, no exit code, and no duration;
  the run exits non-zero and writes no beats, evidence, or in-flight marker.
  `--bless` is rejected because a bless cannot be previewed.

Before any sensor runs, `verify` compares the build stamp the binary carries
against the commit of the tree it is judging, and warns when they differ: a
verdict from another commit describes another tree, and file mtimes cannot see
a branch switch. The comparison runs only when the workspace root *is* a
`do-harness` source checkout — the manifest at `crates/do-harness/Cargo.toml`
has to name this package — because a released binary in an adopter's repository
can never match that repository's `HEAD` and the hint there is unactionable
(#810, #837). `--quiet` or `DO_HARNESS_QUIET=1` silences it for scripted output;
silencing skips the comparison, never turns it into a pass.

Exit codes follow the invocation-level doctrine: `0` when every selected sensor
passed, `1` when a sensor ran and failed, and `2` when the run could not be
judged — a usage or config error, or every selected sensor was unrunnable (its
program could not be spawned, its `argv` was empty, or a declared `argv` path
was missing). A mixed run stays `1`. The `--format json` report carries a
top-level `unrunnable` array beside `failed`, so a wrapper can tell "the gate
never ran" from "the gate is red" without inspecting `sensors[].exit_code`.

A sensor is the execution primitive (one `argv` command). A signal set is a
development decision composed from sensors: `feedback` for the edit/fix loop,
`verification` as the mandatory pre-completion gate, `release` for
release-time checks. Sets are declared in `[signal-sets]` and refer to sensor
names; they never contain command lines. Unknown set names, dangling sensor
references in signal sets or `[hooks]` (`pre-commit`, `pre-push`), and duplicate
entries fail config validation loudly before any action or hook file write. Configs
without `[signal-sets]` keep legacy behavior: `verification`/`release`
resolve to the full sensor list, `feedback` has no implicit guarantee and is
rejected, and plain `verify` is unchanged.

A `verify --set <name>` run writes its evidence artifact to
`.do-harness/evidence.<name>.json` by default, so a feedback run can never
clobber verification evidence. Runs without `--set` keep the legacy rule
(artifact only for `--evidence` or `--strict`).

Each sensor carries a gate severity. `severity = "error"` (the default) fails
the run; `severity = "warn"` makes failures advisory: a non-strict run prints
`WARN` and stays green, while `--strict` promotes the failure outside the
`feedback` set. The deprecated `allow_failure = true` alias maps to
`severity = "warn"`; setting both inconsistently is a config error.

`kind = "project-check"` declares a soft, project-specific facts check (status
documents, tracker counts, published claims) instead of a gate: it defaults to
`severity = "warn"` — an explicit `severity` always wins — and its optional
`fix` string is printed as a `FIX:` line when the check fails, so the report
carries the remediation instead of leaving it in a runbook:

<!-- example: id=cli_tracker_drift_toml classification=parser-check-only reason="Sample project-check configuration snippet" -->
```toml
[[sensors]]
name = "tracker-drift"
kind = "project-check"
argv = ["bash", "scripts/check-tracker-drift.sh", "--doc", "plans/ROADMAP_ACTIVE.md"]
fix = "refresh the open-PR/issue counts in the status document"
when-changed = ["plans/**/*.md", "scripts/check-tracker-drift.sh"]
```

`init` scaffolds that particular check as a reference implementation: it reads
`<n> open PRs` / `<n> open issues` claims from a status document, compares them
with `gh pr list` / `gh issue list`, and fails closed (a missing document or an
unreadable tracker is a finding, never a pass). Point `--doc` at your status
document and declare the sensor to enable it.

A sensor may print a `FINDINGS: <n>` marker (last occurrence wins) to opt into
the findings ratchet. Blessed ceilings live in the committed
`plans/baselines.json` (`{"sensors": {"<name>": <max>}}`), which `verify`
reads and `verify --record --bless` only ever lowers or initializes. A count
above the baseline is a hard regression (fails even warn-severity sensors); a
non-zero count within the baseline prints `WARN` with the findings/baseline
delta. `verify --record` persists observed maxima and bless history to the
state database; `status` goes stale when the baseline file changes because its
digest is part of the policy fingerprint.

Advisory failures are recorded in evidence as `warn` (never `pass`), so the
evidence summary stays non-pass and `--strict` rejects it: softness applies to
the developer loop, never to the evidence artifact. Warn-severity sensors that
warn `3` consecutive times under `--record` are quarantined — skipped with an
advisory `WARN` verdict instead of halting the run — until a passing run or
`errors clear` resets their strikes.

A sensor opts into unchanged-input reuse by declaring
`inputs = ["glob", ...]`: the complete set of repository files whose content
can change its outcome. Identity is computed over the git index plus
nonignored untracked files; a declared pattern that resolves only to
gitignored (or otherwise excluded) paths contributes nothing and must not
be declared — generated outputs and ignored state cannot describe a
complete input set. A `verify --record` run that exits zero cleanly (no
`SKIP:`/`COVERAGE:` marker, no findings above zero, no declared `artifacts`)
stores one SHA-256 identity of the matched files (path, bytes, file mode),
the full sensor definition, the raw config bytes, the harness version, the
blessed-baseline digest, the sensor's `coverage-inputs` matches, and `HEAD`;
a later run reuses the recorded beat only when that identity is identical and
the beat is still the latest sensor beat in the same scope (`branch:<name>`,
`task:<id>`, or `global`, so one branch or task can never reuse another's
beat — a later failed or warned beat always shadows the recorded pass).
Missing declarations, unreadable matches, changes during execution, and any
git failure force a fresh run — the cache never turns missing information into
a pass. A tracked symlink is never such a gap: it is identified by its
in-repository target and that target's content (or `directory` for a directory
target), and a dangling or escaping link by the link text git records with a
content marker of `unresolved`, so an input set containing links still has an
identity to reuse — and retargeting a link changes it. Commands that read the environment, network,
generated outputs, or history cannot declare a complete input set and must
stay undeclared; the built-in pack therefore ships no cached sensors.

The [canonical freshness contract](evidence-freshness.md) defines input invalidation and
transactional task gates. Historical v3–v5 evidence stays readable but needs
regeneration to establish freshness. Evidence schema v6 records each sensor's exact `argv` and a SHA-256 of its
captured output, the selected `signal_set`, the post-run workspace
fingerprint (content hashes of staged, unstaged, deleted, renamed, and
relevant untracked files — never mtimes, and never harness-owned
`.do-harness/` state), the policy fingerprint (raw config bytes, harness
version, set, full sensor definitions including `when-changed`, plus the
blessed findings baseline and coverage-inputs digests), and the
change-aware `skipped` sensors with reasons, and the text report names each one
(`SKIP  <sensor>  (not selected: <reason>)`) with the count in the pass footer —
a green footer over a partial selection is readable as such, never as an
unqualified pass. Sensors that declare
`artifacts = ["glob", ...]` get every match SHA-256 digested into the sensor
record (a declared glob that matches nothing degrades the sensor to `warn`);
sensors that print a `COVERAGE: <json>` marker get the manifest aggregated
under `coverage` by sensor name. Sensors that declare
`coverage-inputs = [...]` feed those files into the policy fingerprint, so
editing the matrix definition makes evidence stale without re-running.
Artifacts chain to the previous file at the same path
(`chain_hash`/`prev_hash`) so tampering or reordering is detectable. CI
uploads only the artifact and a `Cargo.lock` hash; the local database is not
uploaded and can be pruned with `maintenance`. Schema v3/v4 artifacts
stay readable but require regeneration for current provenance; pre-fingerprint (v2 or older)
artifacts are legacy (missing).

Schema v2 artifacts (no fingerprints) are still chain-linked when a v4 run
overwrites them, but `status` treats them as legacy (missing), never as
current evidence. Schema v3 artifacts parse into v4 with empty
`artifacts`/`coverage` and stay current.

#### Generic Artifact Provenance Sensor Contract (`artifact-provenance`)
A generic, stack-neutral contract for verifying release-artifact provenance without hard-coding language toolchains into the harness.
- **Sensor Name**: `artifact-provenance` (or any custom sensor name adhering to the contract).
- **Required Inputs**:
  - `ARTIFACT_PATHS`: Space- or comma-separated list/globs of target artifact file paths.
  - `EXPECTED_DIGEST`: Optional expected hex SHA-256 digest of the artifact.
  - `VERIFY_MODE`: Verification mode. `digest-only` (default) is implemented; `slsa`, `github-attestation`, `sbom`, and `strict` are reserved and fail closed until implemented, so a configured mode never reports a pass it did not verify.
- **Required Evidence Output**:
  Sensors implementing this contract output a `COVERAGE: <json>` line carrying structured JSON:
  ```json
  {
    "artifact": "path/to/artifact",
    "digest": "sha256_hex_digest",
    "status": "pass",
    "reason": null
  }
  ```
  On verification failure, `status` is set to `"fail"` and `reason` details the cause (e.g. `"digest mismatch"`, `"missing artifact"`, or `"verification mode 'sbom' is reserved and not implemented"`).

#### Rust Binary Provenance Sensor Contract (`rust-binary-provenance`)
The Rust-specific implementation of the generic artifact-provenance contract: it verifies already-built binaries with `cargo audit bin`, which reads the dependency metadata `cargo auditable` embeds at build time. Configure it in the repository that publishes auditable binaries; the harness builds nothing itself.
- **Sensor Name**: `rust-binary-provenance` (script: `scripts/check-rust-binary-provenance.sh`).
- **Required Inputs**:
  - `--artifact <PATH(S)>` or `ARTIFACT_PATHS`: Target binary path(s), space- or comma-separated.
  - `--digest <HEX_SHA256>` or `EXPECTED_DIGEST`: Optional expected hex SHA-256 digest, applied to each artifact.
  - `--strict`: Treat an unavailable `cargo-audit` as a failure instead of a skip.
  - `CARGO_AUDIT_BIN`: Optional cargo-audit binary override, invoked the way cargo invokes a subcommand (`<bin> audit bin <paths…>`).
- **Fail-closed behavior**: a missing artifact, an unavailable sha256 tool, a digest mismatch, absent auditable metadata (no `.dep-v0`/`__dep` section), an unavailable `cargo-audit` under `--strict`, and a tool failure all set `status` to `"fail"`. Metadata presence is probed from the binary itself: `cargo-audit` 0.22 exits 0 on a binary without auditable metadata after recovering a partial dependency list from panic messages, so its exit code cannot stand in for the check.
- **Required Evidence Output**:
  Outputs a `COVERAGE: <json>` line carrying structured JSON, with one entry per artifact:
  ```json
  {
    "artifact": "path/to/binary",
    "digest": "sha256_hex_digest",
    "status": "pass",
    "reason": null,
    "tool": "cargo-audit 0.22.2",
    "auditable_metadata": true,
    "findings": 0,
    "artifacts": [
      { "path": "path/to/binary", "digest": "sha256_hex_digest", "auditable_metadata": true }
    ]
  }
  ```
  `findings` counts advisory ids (`RUSTSEC-YYYY-NNNN`) so a tool or setup failure stays distinguishable from a vulnerability finding, and the `FINDINGS: <n>` marker carries the same count.

#### Coverage Sensor (`check-coverage.sh`)

`scripts/check-coverage.sh` reports two layers: a behavior inventory and the
line/branch proof from `cargo-llvm-cov nextest`.

- **Inventory (fast path).** `check-coverage.sh inventory` prints a deterministic
  table of unique compiled behavior as `unique(file, fn)` per path-based layer —
  `crates/*/src` (crate owners), `crates/*/tests` (crate integration), `src/`
  (root facade), and `tests/` (root integration). It executes no tests and needs
  only `python3`; `target/`, `.git/`, `.do-harness/`, `.agents/`, and
  `node_modules/` are skipped, and `tests/fixtures/` never counts as behavior.
- **Proof path.** `check-coverage.sh` (or `llvm-cov`) prints the same inventory,
  then runs `cargo llvm-cov nextest --lcov --output-path lcov.info` and derives
  the line percentage from the report's `LH`/`LF` totals — never from a stdout
  summary, because `--lcov` prints none. Branch records (`BRH`/`BRF`) are
  opportunistic input: the sensor passes no `--branch` (the flag is unstable and
  needs a nightly toolchain), so on the pinned stable channel the report carries
  none and the line-only verdict is the expected output; a report that does carry
  them gets the branch percentage printed beside the line one.
- **Measured surface.** Test-only and vendored sources are excluded from the
  percentage by default: `tests/`/`test/`, `fixtures/`, `vendor/`, `target/`,
  `node_modules/`, `*_tests.rs`/`*_tests/` modules, and the cargo registry. Test
  code executes itself, so counting it reports a percentage that does not
  describe shipped behavior. `--ignore-filename-regex <re>` (or
  `DO_HARNESS_COVERAGE_IGNORE`) replaces the default surface, and the verdict
  prints `Coverage surface: <measured> file(s) measured, <excluded> of <total>
  file(s) excluded by the ignore regex, <n> test(s) executed`, so the number is
  auditable from the log alone.
- **Executed-test guard.** `cargo llvm-cov nextest` exiting 0 proves only that
  the command succeeded, so the count is read from the run's own `N tests run`
  summary and compared with `--min-tests` (or `DO_HARNESS_COVERAGE_MIN_TESTS`,
  default 1). The summary is read with its ANSI styling removed first: nextest
  bolds the counts and a GitHub Actions step is colour-enabled even though its
  stdout is a pipe, so a decorated `2490 tests run` is read exactly like a plain
  local one. An unreadable count, or a count below the minimum, fails closed
  with a message naming the remedy — a run that compiles the targets and
  executes nothing can never read as a verdict. The exclude regex reaches `awk`
  as environment data rather than as a `-v` assignment, so an escaped `\.`
  keeps its literal meaning instead of degrading to a wildcard and printing an
  escape warning beside the verdict.
- **Ratchet contract.** The verdict stays numeric for `verify --record --bless`:
  `FINDINGS: <deficit>` is the line-percentage deficit against `TARGET_PCT=70`,
  and `FINDINGS: 0` above target. A branch percentage never changes that number.
- **Exit contract.** Below the target, with an empty measured surface (zero line
  records kept), with an unreadable executed-test count, or below the minimum
  test count, the script prints `FINDINGS: 1` (or the line deficit) and exits
  non-zero instead of passing silently. The sensor ships with
  `severity = "warn"`, so a local run stays advisory while `verify --strict`
  (the release preflight) promotes the failure and the 70% threshold gates the
  tag.
- **Self-test.** `check-coverage.sh --self-test` judges hermetic fixture reports:
  the default exclusions, an overriding regex (both flag and env), the
  zero-surface guard, the unreadable and below-minimum test counts, and the
  threshold boundary. Removing a rule turns the self-test red, so a green
  `--self-test` is a real proof rather than an inert one.
- **Tool contract.** A missing `cargo-llvm-cov`/`cargo-nextest` exits 0 with a
  `SKIP:` line locally and fails closed when `CI=true` or
  `DO_HARNESS_REQUIRE_TOOLS=1`.
- The script measures the workspace that contains it; pass `inventory <dir>` or
  `llvm-cov <dir>` to point it at another workspace, and `measure <lcov.info>
  <run-output>` to judge an existing report without executing the suite.
- Test-LOC counts replace neither layer: the inventory answers *what behavior,
  where*, and the llvm-cov run is the coverage proof.

### `status`
<!-- BEGIN GENERATED: cli-contract status -->
`do-harness status [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--set <SET>` | no | — | — | Check evidence for this development signal set |
| `--evidence <FILE>` | no | — | — | Read evidence from this file instead of the default artifact |
| `--since <REF>` | no | — | — | Require evidence for the committed range `merge-base(<REF>, HEAD)..HEAD` |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract status -->
Reports verification evidence freshness for a signal set without executing
any sensor: `green` (current passing evidence covers the set), `red`
(matching evidence has required failures or non-pass `warn`/`skip` verdicts;
`evidence.failed`, `evidence.warned`, and `evidence.skipped` list sensors
separately), `stale`
(evidence exists but the workspace, policy, or recorded selection revisions
changed), `running` (a `verify` run is executing now for the set), or `missing`
(no qualifying evidence). Stronger evidence can satisfy a weaker set when it
config fingerprint and covers every required sensor. Exit 0 on green, 1 on
red/stale/missing, 2 on usage/config errors, 3 while a run is in flight.

- `--set <SET>`: Check evidence for this signal set (default evidence file
  `.do-harness/evidence.<set>.json`; default `.do-harness/evidence.json`
  without `--set`).
- `--evidence <FILE>`: Read evidence from this file instead.
- `--since <REF>`: Require evidence for the locally resolved committed range
  `merge-base(<REF>, HEAD)..HEAD`; `status` never fetches. Only a nonempty
  `range` selection with the exact requested spelling and matching base/head/
  merge-base SHAs can pass. Unfiltered or `working-tree+range` evidence cannot
  pass; adequate mismatched coverage reports `stale/selection_changed`, while
  insufficient coverage remains `missing`. Recovery hints retain the ref.
- `--format <Format>`: Output format (`text` or `json`).
- Unusable evidence names its remedy: the `no_evidence`,
  `insufficient_coverage`, `policy_changed`, and `selection_changed` reasons
  carry a `recovery` JSON field with the
  `do-harness verify --set <set> --record` command that re-records evidence,
  and the text error ends with the same `→ recover:` line.
  `insufficient_coverage` also lists the unrecorded required sensors in
  `missing_sensors` and in the text error, so a targeted `--only` re-run can
  cover the gap.
- An in-flight run reports `running` with `reason: in_progress` and a
  `running` object naming its pid, start time and set, instead of the
  indistinguishable `missing`/`no_evidence` state. Each run locks its own
  marker file in a sibling `<evidence>.running/` directory for its duration,
  so concurrent runs stay legal and any in-flight run turns `status` into
  `running`.

### `list`
<!-- BEGIN GENERATED: cli-contract list -->
`do-harness list [OPTIONS]`

Aliases: `ls`.

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--sets` | no | — | — | List development signal-set names instead of sensors |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract list -->
Lists configured sensor names, or with `--sets` the selectable development
signal-set names (declared `[signal-sets]` keys, or `verification`/`release`
for legacy configs).

- `--sets`: List signal-set names instead of sensor names.
- `--format <Format>`: Output format (`text` or `json`).

### `explain`
<!-- BEGIN GENERATED: cli-contract explain -->
`do-harness explain [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--set <SET>` | no | — | — | Explain this development signal set (default: all sensors) |
| `--changed` | no | — | — | Select by working-tree change instead of listing everything |
| `--since <REF>` | no | — | — | Select by the committed range `merge-base(<REF>, HEAD)..HEAD` |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract explain -->
Explains which sensors the current change selects and why, without executing
any sensor. Reports the changed files plus every selected sensor (with its
matching pattern or constraint reason) and every skipped sensor. An empty
change set prints `changed files: none`; a failed discovery prints
`change discovery failed: <diagnostic>` and marks the selection fail-closed,
so the two states are never confused. JSON output carries the same distinction
in `changed_files` and `discovery_error`.

- `--set <SET>`: Explain this development signal set (default: all sensors).
- `--changed`: Select by working-tree change instead of listing everything.
- `--since <REF>`: Select by the committed range `merge-base(<REF>, HEAD)..HEAD`
  without executing sensors. JSON output carries `selection_mode`, `since`,
  `base_sha`, `head_sha`, and `merge_base_sha`.
- `--format <Format>`: Output format (`text` or `json`).

### `revalidate`
<!-- BEGIN GENERATED: cli-contract revalidate -->
`do-harness revalidate [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--set <SET>` | no | — | — | Report scope for this development signal set (default: all sensors) |
| `--input <FILE>` | no | — | — | Typed revalidation input file (JSON, schema version 1): paths an external trigger observed as changed, and whether that inventory is provably complete |
| `--changed` | no | — | — | Observe working-tree changes |
| `--since <REF>` | no | — | — | Observe the committed range `merge-base(<REF>, HEAD)..HEAD` |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract revalidate -->
Reports which scenarios, sensors, and checks an observed change invalidates,
without executing anything. The scope is advisory: verdicts and freshness
stay owned by `verify` and `status`.

- `--set <SET>`: Report scope for this development signal set (default: all
  sensors).
- `--input <FILE>`: Observe a typed external event instead of the repository
  (JSON, schema version 1, mutually exclusive with `--changed`/`--since`).
- `--changed`: Observe working-tree changes.
- `--since <REF>`: Observe the committed range
  `merge-base(<REF>, HEAD)..HEAD`.
- `--format <Format>`: Output format (`text` or `json`).

While the signal set has a requirement-to-scenario mapping
(`plans/verification-scenarios.json`), the report lists every scenario the
observed change invalidates (`mapping-changed`, `requirement-source-changed`,
or `sensor-input-changed`), and a change no declared input accounts for
conservatively requires the full configured sensor set: the report says
`scope: full` with the offending path as the reason. Without a mapping the
report stays at sensor granularity, matching `verify --changed` selection.
JSON output carries `scope`, `full_scope_reasons`, `affected_scenarios`,
`selected`, `skipped`, and `next_checks`; the command always exits 0.
`next_checks` and the lists describe one plan: a selective union keeps both git
flags (`--since <ref> --changed`), because either flag alone drops half the
change set; a full fallback names every candidate as required with `skipped`
empty, matching the unfiltered command it emits; and an external event keeps its
input-derived lists beside the conservative unfiltered command, because `verify`
cannot replay a change set the event carried — its `selection_mode` names that
case.

`--input` maps an observation from outside the repository — a CI event, a
client, another worktree — onto the same contract. The file carries
`schema_version` (1), an optional `workspace_revision`, the observed
`changed_paths`, and `changed_paths_complete`, true only when the trigger can
prove its inventory complete. The payload is a hint to refresh facts, never a
trusted authorization: paths must be unique literal repository-relative
files, a newer schema version or a malformed path fails closed with exit 2,
and an incomplete inventory conservatively requires the full configured set
(`selection_mode: external-input`, the reason in `discovery_error`). A
complete, accounted inventory reports the identical selective scope the git
observing flags derive for the same paths, with `input_revision` echoing the
observed revision. `next_checks` then names the ordinary `verify` command —
no event-specific mode exists.

A CI recipe maps a `pull_request` synchronize event onto the ordinary CLI:
check out the pull request head, run
`do-harness revalidate --set verification --since origin/main --format json`,
and hand `next_checks` to the workflow; the pull request head is re-read from
the authoritative provider at that point, so repeated or out-of-order event
deliveries converge on the same report. No listener, queue, or polling daemon
is involved, and the report never runs a job by itself.

### `lint`
<!-- BEGIN GENERATED: cli-contract lint -->
`do-harness lint [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
| `--only <CHECK>` (repeatable) | no | — | — | Report only this check; repeatable. An unknown name is a usage error that lists the valid checks, so this help does not repeat them and cannot drift from the linter's own table |
| `--max-warnings <N>` | no | — | — | Fail when the warning count exceeds this budget |
| `--strict` | no | — | — | Fail on any warning (a zero warning budget) |
<!-- END GENERATED: cli-contract lint -->
Lints the feedforward guide layer — every `AGENTS.md` under the workspace root
plus `.agents/skills/` — without running anything:

- **error `broken-skill-reference`**: a link to `.agents/skills/<name>` or a
  `skill://<name>` URI that does not resolve;
- **error `skill-without-contract`**: a skill directory without `SKILL.md`;
- **warning `duplicate-instruction`**: the same substantive instruction line
  appears twice (headings, tables, fences, and short lines are ignored);
- **warning `skill-without-sensor`**: no configured sensor names the skill or
  its directory, which is what guide drift from the feedback layer looks like;
- **info `skill-routed-only`**: no sensor names the skill but the routing table
  `.agents/skills/skill-rules.json` declares it, so the routing — not a sensor —
  is where that instruction is exercised. An `info` never affects the verdict.
- **error `guide-over-budget`**: the `[guides]` table declares a budget and the
  instruction payload for a directory exceeds it. The finding lands on the file
  the budget runs out inside, which is where a reader has to start cutting.

Exit `1` when any error is reported or the warnings exceed the budget, `0`
otherwise, and `2` when the root has no `AGENTS.md` (a lint over nothing must
not report green) or `--only` names a check that does not exist.

- `--only <CHECK>`: report one check; repeatable, and an unknown name is a usage
  error rather than a silent empty pass.
- `--max-warnings <N>`: fail when the warning count exceeds `N`, so a stable
  count can gate CI instead of being ignored.
- `--strict`: the same gate with a zero budget.

`--format json` emits `{root, diagnostics, errors, warnings, infos,
max_warnings, guides, budget_bytes, ok}` with every diagnostic carrying
`severity`, `code`, `path`, `line`, and `message`.

### Instruction budgets

An agent's client limits its project instructions in bytes, and a line count
hides that limit: a guide can read as reasonable and still push the sections an
adopter cares about past the cutoff. `lint` therefore measures every `AGENTS.md`
in UTF-8 bytes and reports the payload each one costs under `guides` in the JSON
report — `path`, its own `bytes`, and the `loaded_bytes` an agent assembles for
that directory.

The payload for a directory is not one file: an agent reads every `AGENTS.md`
from the workspace root down to it, so a small nested guide inherits a large
root guide's cost. The files are joined, so each join counts one byte too. That
is what makes `loaded_bytes` larger than `bytes`, and why a nested guide can
fail a budget its own line count clears.

The `[guides]` table declares how much is allowed. `budget-bytes` is optional
and measured against `loaded_bytes`; a repository that declares none still gets
the measurement, and no diagnostic fires — a budget is a contract a repository
opts into, not one the harness imposes. `0` is rejected, because a zero-byte
budget forbids every guide rather than expressing a strict policy.

`exclude` marks guides that are payload roots instead of nested extensions: a
scaffolded guide ships to adopters, so an adopter's copy is what an agent loads,
and charging the artifact for this repository's entry point measures a payload no
agent ever assembles. An excluded guide neither inherits nor contributes to a
chain — and it is still linted for broken references and duplicated
instructions, because those defects ship with it. `lint` reads the table, so the
budget and the exclusion live with the rest of the configuration rather than in
a sensor's argv.

### `init-db`
<!-- BEGIN GENERATED: cli-contract init-db -->
`do-harness init-db [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--check` | no | — | — | Report pending migrations and exit non-zero when any are pending |
| `-y, --yes` | no | — | — | Skip the interactive confirmation prompt |
<!-- END GENERATED: cli-contract init-db -->
Apply pending migrations to `.do-harness/agent_state.db`, the local state store
(beats, traces, heuristics, evaluations).

- `--check`: Report pending migrations and exit non-zero when any are pending.
- `--dry-run`: Report pending migrations without applying them (exit 0).
- `-y`, `--yes`: Skip the interactive confirmation prompt.

`doctor` fails when the database outruns the binary; `init-db --check` is the
machine-readable half of that check.

### `seed`
<!-- BEGIN GENERATED: cli-contract seed -->
`do-harness seed [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--prune` | no | — | — | Delete invariants no longer present in plans/invariants.json |
<!-- END GENERATED: cli-contract seed -->
Upsert `plans/invariants.json` into the `invariants` table — the machine-readable
half of the architecture-decision contract (invariant, rationale, sensor).

- `--prune`: Delete rows whose invariant no longer appears in
  `plans/invariants.json`.
- `--dry-run`: Report what would be written without writing.

Run `seed --prune` after editing `plans/invariants.json` so the table cannot
drift from the file.

### `init`
<!-- BEGIN GENERATED: cli-contract init -->
`do-harness init [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--language <LANG>` | no | — | `rust`, `generic`, `web`, `node`, `python`, `go` | Language pack to scaffold (default: detect from the repository) |
| `--force` | no | — | — | Overwrite existing files |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
| `--no-seed` | no | — | — | Do not seed invariants |
| `--minimal` | no | — | — | Minimal setup without extra skills |
| `--no-gitignore` | no | — | — | Skip creating/modifying .gitignore |
| `--inspect` | no | — | — | Inspect repository and report candidate signals without writing files |
<!-- END GENERATED: cli-contract init -->
Scaffolds a harness workspace in the target directory and proves the
generated contract before presenting the repository as ready.

Init detects repository reality (Cargo manifest/workspace, git repository,
package markers) and selects the pack by precedence: explicit `--language`,
then the language declared by an existing `do-harness.toml`, then a
`Cargo.toml` (Rust), then a `package.json` that proves a supported Node
command (a `typecheck`/`lint`/`test`/`build` script, turbo task, or
matching dependency) (Node), then Python markers (`pyproject.toml`,
`requirements.txt`, `setup.py`, `setup.cfg`, `tox.ini`) (Python), then a
`go.mod` (Go), then any other non-empty project (Generic), then an empty
directory (greenfield Rust). A malformed or unsupported `package.json`
stays Generic and emits a structured diagnostic (`invalid_package_json`,
`no_supported_node_commands`, `missing_package_manager`,
`missing_python_tooling`, `missing_go_tooling`). It probes each candidate
sensor's required tooling, generates a `do-harness.toml` containing only
proven signals
(signal sets and hooks are derived from the included subset), writes the
portable skill subset (`harness` plus `skill-creator`), and then runs the
effective sensors once:

- `Initial verification: GREEN` — every configured sensor passed.
- `INCOMPLETE` — every configured sensor passed (or the pack had no
  runnable sensors), but a core sensor (`fmt`, `check`, `clippy`, `test`)
  was omitted because its tooling is absent. The pass is real for what ran
  and is not full evidence, so it is never reported as `GREEN`; the omitted
  names and the install-and-`--force` remedy are printed. Missing Node
  package-manager tooling, Python tooling (`ruff`/`pytest`), or Go tooling
  lands here, not on a claimed green. This is the
  vacuous-gate rule applied to a partially generated pack.
- `RED` — a required check failed; the command exits 1 and prints bounded
  failure output instead of claiming a verified workspace.
- `VACUOUS` — the generic pack has zero sensors; the pass is explicitly not
  evidence.

- `--inspect`: Inspect the repository and print discovered project facts,
  candidate commands, missing tools, structured diagnostics, and language
  guidance without writing files, installing packages, or executing project
  scripts. It resolves the same pack as `init` — a supported `package.json`
  selects Node without running any tool — so inspect and init agree.

`init` writing configuration is not the same as verifying the codebase:
`baseline.state == "green"` plus `status --set verification` green is the
verified result. The stack-neutral contract and Python/Go recipes are in
[the adopting-repository contract](adoption.md#the-adopting-repository-sensor-contract).

The generated `AGENTS.md` embeds a pinned installer command so an agent
landing in the repository can obtain the exact CLI version it was initialized
with.
Every pack scaffolds `scripts/check-commitlint.sh`: the managed `commit-msg`
hook runs it and fails closed when it is absent.
The Rust pack also scaffolds the release step: `plans/RELEASING.md` (runbook)
and `scripts/check-release-preflight.sh` (read-only; every version pin must
agree, and `--release` additionally fails when the target is already
published). The generated config adds a `release-preflight` sensor running
the offline pin check in the `verification` and `release` sets, so the
published-release comparison stays at release time without making ordinary
runs need the network.

Missing required tooling (e.g. `cargo fmt` or `cargo clippy`) is surfaced and
omitted from the generated config. Missing optional tools (`cargo-deny`,
`cargo-audit`) degrade the script-backed `deps`/`audit` sensors, which fail
open locally and are enforced in CI.

A repository adopted before it has any test ends with `RED`, not `GREEN`: the
Rust pack's `test` sensor runs `scripts/check-test.sh`, which prefers
`cargo nextest run --workspace` (without `--no-tests=pass`) and falls back to
`cargo test --workspace` behind an explicit zero-test guard, so a run that
executes zero tests fails on either path and the baseline names `test`. A
fresh scaffold ships one unit test, so the bootstrap path is green; an adopted
repository adds a test or drops the sensor from the generated
`do-harness.toml`.

Existing files are never rewritten without `--force`, and existing
application source (including `Cargo.toml`) is never touched. The
development-methodology skills used to build do-harness itself (HTN planning,
spikes, event modeling, skill distillation) are not scaffolded into adopting
projects.

- `--language <LANG>`: Force a pack (`rust`, `generic`, `web`, `node`,
  `python`, `go`); default detects from the repository (empty/hidden-only
  directories bootstrap Rust).
- `--force`: Overwrite existing files.
- `--format <Format>`: Output format (`text` or `json`); JSON carries
  `language`, `detected`, `candidates`, `written`, `skipped`, `seeded`,
  `skills`, `diagnostics`, and `baseline`. Text mode prints the same
  diagnostics, including `generic_stack_selected` for an unfamiliar stack.
- `--no-seed`: Skip seeding `plans/invariants.json`.
- `--minimal`: Skip skill scaffolding.
- `--no-gitignore`: Skip creating/modifying `.gitignore`.

### `setup`
<!-- BEGIN GENERATED: cli-contract setup -->
`do-harness setup [OPTIONS] <COMMAND>`

Subcommands: `web`.
<!-- END GENERATED: cli-contract setup -->

### `setup web`
<!-- BEGIN GENERATED: cli-contract setup web -->
`do-harness setup web [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `-y, --yes` | no | — | — | Skip the interactive install prompt and install missing dependencies |
<!-- END GENERATED: cli-contract setup web -->

### `migrate`
<!-- BEGIN GENERATED: cli-contract migrate -->
`do-harness migrate [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--diff` | no | — | — | Preview the required changes without writing (the default) |
| `--write` | no | — | — | Apply the changes; refuses conflicts it cannot resolve |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract migrate -->
Brings `do-harness.toml` to the current configuration schema
(`schema-version = 1`). The plan is deterministic and text-scoped:

- add `schema-version = 1` before the first table when the key is absent
  (absent means version 0);
- rewrite the deprecated `allow_failure = true` alias as `severity = "warn"`,
  and remove `allow_failure = false`;
- refuse a block that sets both `allow_failure` and `severity` (the intent is
  ambiguous), and refuse a file that declares a schema version newer than the
  binary — that needs an upgrade, not a migration;
- refuse a plan whose own output this binary cannot parse: a layout no released
  schema ever had (`[harness]`, `[sensors.<name>]`, `workspace_dependencies`)
  is reported as a conflict with `applicable: false` in a preview and refused by
  `--write` with the file left untouched (#971).

`--diff` (the default) prints the plan and writes nothing. `--write` applies
it, re-parses the result with the real config parser before accepting it, and
then runs `doctor` (reported, not promoted: a migration does not fix unrelated
workspace health).

Both runs print one verdict, because the plan is proven against the config
parser before either prints it: a preview cannot announce an `applicable`
migration that a write then fails. When a layout needs a hand edit, the conflict
names the keys the parser rejects, and the config-reading commands (`list`,
`verify`, `pr sweep`) append the `migrate --diff` hint to their parse error
instead of failing on a bare `unknown field`.

`--format json` emits one document — `{schema_version, applied, from, to,
changes, conflicts, applicable}` — where `schema_version` is the version the
configuration declared when it was read and `applied` says whether this run
wrote the changes. A JSON migration therefore prints no doctor prose; run
`do-harness doctor` afterwards when the health report is wanted.

A configuration that is already current is not a special case for a diff: the
preview prints the empty plan (`schema version 1 -> 1 (planned, 0 change(s))`,
or `"changes": []` with `"applied": false`), so a script gates on the plan
instead of parsing prose. The `is already at schema version 1` confirmation
belongs to a text `--write` run, which is the run that could have had an
effect. `doctor` reports an outdated schema version as a failure with the
`migrate --write` command, and a newer one as a failure that says to upgrade.

### `task`
<!-- BEGIN GENERATED: cli-contract task -->
`do-harness task [OPTIONS] <COMMAND>`

Subcommands: `ready`, `claim`, `release`, `recover`, `claims`, `dep`, `barrier`, `export`, `import`, `list`, `show`, `context`, `add`, `advance`, `done`, `fail`, `remove`.
<!-- END GENERATED: cli-contract task -->
Task state inspection and workflow management.

`--dry-run` is a global flag and applies to every mutating action below (`add`, `advance`, `done`, `fail`, `remove`, `export`); each prints what it would do and writes nothing.

#### `task export`
<!-- BEGIN GENERATED: cli-contract task export -->
`do-harness task export [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--stdout` | no | — | — | Write directly to stdout instead of file |
| `--format <FORMAT>` | no | `json` | `text`, `json` | Output format (json/text) |
<!-- END GENERATED: cli-contract task export -->
Export the task snapshot to `plans/tasks.json` or to stdout.

#### `task import`
<!-- BEGIN GENERATED: cli-contract task import -->
`do-harness task import [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--file <FILE>` | no | — | — | Snapshot file (defaults to plans/tasks.json under the root) |
| `--check` | no | — | — | Exit non-zero when the snapshot and database drift |
<!-- END GENERATED: cli-contract task import -->
Validate `plans/tasks.json` against the state database (default file: `plans/tasks.json` under the root); `--check` exits non-zero when the snapshot and database drift. A snapshot that lists the same task id twice is rejected before the comparison, with or without `--check`: a duplicated row matches the database and would otherwise validate while describing one task twice. The import never writes: ids are database-assigned and the workflow event log is append-only.

#### `task list`
<!-- BEGIN GENERATED: cli-contract task list -->
`do-harness task list [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--status <STATUS>` | no | — | — | Filter tasks by status (pending, `in_progress`, completed, failed) |
| `--method <METHOD>` | no | — | — | Filter tasks by method name |
| `--parent <ID>` | no | — | — | Filter tasks by parent ID |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract task list -->
Print tasks and the board summary.

#### `task show`
<!-- BEGIN GENERATED: cli-contract task show -->
`do-harness task show [OPTIONS] <ID>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<ID>` | yes | — | — | Task id |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract task show -->
Display task details.

#### `task context`
<!-- BEGIN GENERATED: cli-contract task context -->
`do-harness task context [OPTIONS] <ID>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<ID>` | yes | — | — | Task id |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
| `--max-bytes <N>` | no | `8192` | — | Maximum rendered bytes; task identity and the next action always survive, so a very small budget is a floor, not a truncation |
| `--dispatch-check <PLAN:TARGET:PATHS>` | no | — | — | Opt-in obsolete-assignment detection (#744): compare the task's declared paths at a planning revision against a target revision. Format: `<planning-sha>:<target-sha>:<path1,path2,...>`. Read-only; only exact evidence still valid at the target justifies a skip |
| `--prior-context <SCOPE>` | no | — | — | Opt-in incremental skill context (#890): a prior context scope (repository, task, worktree, policy) the caller still holds. Unchanged skill references are omitted; changed or unknown ones are always included. Format: `<repo>:<task-id>:<worktree>:<policy>` |
| `--advisory-file <FILE>` | no | — | — | Opt-in advisory recommendation fixture (#890): a local JSON file with `scope` and `hint` fields. Advisory provenance is shown separately; suggestions are never executed |
| `--peer-summary <FILE>` | no | — | — | Opt-in peer findings summary (#890 optional): a local JSON file with redacted peer findings. Detail reads are caller-requested |
<!-- END GENERATED: cli-contract task context -->
Assemble a bounded, read-only resume projection from facts the store already
holds: task identity and state, the current method step, the sensors the next
transition requires, task-scoped freshness and unresolved failures, recent
task-scoped traces, a branch/workspace change summary, one next command, and a
metadata-only skill shortlist.

The command never runs a sensor, advances a task, writes evidence, or migrates
the database. It opens the state store read-only and reports `missing`,
`uninitialized`, `incompatible`, or `future` instead of creating or upgrading
it.

The JSON document is versioned (`schema_version: 1`) and reports provenance
per section:

- `step`, `gating`, `evidence`: the current subtask and its required sensors,
  derived from `plans/methods.json` and the same task-scoped beats the
  `advance`/`done` gates require. `evidence.reason` uses fixed codes
  (`current`, `failures`, `inputs_changed`, `no_beat`, `unknown_sensor`,
  `inputs_unresolved`, `no_sensor_gate`, `task_closed`).
- `acceptance_criteria`: always `available: false` with reason
  `not_recorded`. `TaskRecord` has no product acceptance-criteria field, and
  none are inferred from the title or a passing sensor.
- `failures` and `traces`: task-scoped only (`task:<id>`). Branch and global
  observations are never attributed to the task.
- `workspace`: branch and diff context with `scope: "workspace"`; these paths
  are not task-scoped facts.
- `next_action`: one command derived from observable state. Stored commands,
  titles, and trace text are data and are never executed or interpolated into
  it.
- `unknowns`: sections that are unavailable, with a fixed reason code.

Each bounded section carries `items`, `omitted`, and `truncated`. `--max-bytes`
bounds the rendered result by shrinking, in a fixed order, the skill
shortlist, read paths, traces, changed paths, then failures. Task identity,
the current step and gating state, and `next_action` are never dropped, so a
limit smaller than that floor is exceeded rather than losing the handoff.

When the task has dependency edges or an active claim, the document also
carries a `coordination` section with the deterministic readiness verdict,
its blockers, and the active claim's owner and fencing generation. Tasks
without coordination facts omit the section entirely.

Exit codes: `0` when the projection is emitted; `2` when the task id is
unknown or the state store is unavailable (the diagnostic document is printed
first).

#### `task ready`
<!-- BEGIN GENERATED: cli-contract task ready -->
`do-harness task ready [OPTIONS] [ID]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `[ID]` | no | — | — | Task id; omit to report every task in stable id order |
| `--format <FORMAT>` | no | `json` | `text`, `json` | Output format |
| `--revision <SHA>` | no | — | — | Integrated revision the barrier evidence must be bound to; defaults to the workspace HEAD |
<!-- END GENERATED: cli-contract task ready -->
Print the deterministic readiness projection: whether a task may be claimed
and started now, and the machine-readable blockers (a held claim, a terminal
state, open or failed dependencies, or a missing/stale integration barrier
receipt). Read-only: no sensor runs and nothing is written. With no id every
task is reported in stable id order.

#### `task claim`
<!-- BEGIN GENERATED: cli-contract task claim -->
`do-harness task claim [OPTIONS] --owner <OWNER> <ID>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<ID>` | yes | — | — | Task id |
| `--owner <OWNER>` | yes | — | — | Opaque worker identity (session id, host, or human-chosen name) |
| `--scope <GLOB>` | no | — | — | Declared write scope (path glob). Conservative hint: claims with overlapping or undeclared scopes are refused while another claim is active |
| `--revision <SHA>` | no | — | — | Integrated revision the barrier evidence must be bound to; defaults to the workspace HEAD |
<!-- END GENERATED: cli-contract task claim -->
Atomically claim a task for one worker. Readiness, the absence of another
active claim, and write-scope disjointness are rechecked inside the claim
transaction, so two racing processes yield exactly one winner and the loser
a typed refusal. The printed claim token is the fencing handle every later
`task release`, `task advance --claim`, or `task done --claim` must present.

#### `task release`
<!-- BEGIN GENERATED: cli-contract task release -->
`do-harness task release [OPTIONS] --claim <TOKEN> <ID>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<ID>` | yes | — | — | Task id |
| `--claim <TOKEN>` | yes | — | — | Opaque claim token printed by `task claim` |
<!-- END GENERATED: cli-contract task release -->
Release the caller's own claim. A stale token (superseded by an explicit
recovery and a newer claim) is rejected, never silently applied.

#### `task recover`
<!-- BEGIN GENERATED: cli-contract task recover -->
`do-harness task recover [OPTIONS] <ID>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<ID>` | yes | — | — | Task id |
<!-- END GENERATED: cli-contract task recover -->
Explicitly recover an abandoned claim. There is no automatic reclaim while an
old worker might still be writing; recovery is a deliberate decision, and the
old worker's token becomes stale because the next claim mints a higher
fencing generation.

#### `task claims`
<!-- BEGIN GENERATED: cli-contract task claims -->
`do-harness task claims [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--format <FORMAT>` | no | `json` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract task claims -->
List claim rows (active and released) in stable task order. An active claim
whose worker has gone away is reported here as orphaned; it is never reclaimed
automatically.

#### `task dep`
<!-- BEGIN GENERATED: cli-contract task dep -->
`do-harness task dep [OPTIONS] <COMMAND>`

Subcommands: `add`, `remove`, `list`.
<!-- END GENERATED: cli-contract task dep -->
Manage dependency edges: a task with an open edge must not start before its
predecessor is done. Self edges, missing tasks, duplicate edges, cycles, and
edits that touch a claimed task are refused. A parent relationship is not an
execution dependency.

#### `task dep add`
<!-- BEGIN GENERATED: cli-contract task dep add -->
`do-harness task dep add [OPTIONS] --on <ID> <ID>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<ID>` | yes | — | — | Task id that waits |
| `--on <ID>` | yes | — | — | Predecessor task id |
| `--barrier` | no | — | — | Require an integration barrier receipt: combined predecessor work must be verified in the integration checkout before this task may start or complete |
<!-- END GENERATED: cli-contract task dep add -->
Declare that a task waits on a predecessor. `--barrier` additionally requires
an integration barrier receipt: combined predecessor work must be verified in
the designated integration checkout before the dependent may start or
complete.

#### `task dep remove`
<!-- BEGIN GENERATED: cli-contract task dep remove -->
`do-harness task dep remove [OPTIONS] --on <ID> <ID>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<ID>` | yes | — | — | Task id that waits |
| `--on <ID>` | yes | — | — | Predecessor task id |
<!-- END GENERATED: cli-contract task dep remove -->
Remove a dependency edge.

#### `task dep list`
<!-- BEGIN GENERATED: cli-contract task dep list -->
`do-harness task dep list [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--format <FORMAT>` | no | `json` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract task dep list -->
List every dependency edge in stable order.

#### `task barrier`
<!-- BEGIN GENERATED: cli-contract task barrier -->
`do-harness task barrier [OPTIONS] --revision <SHA> <ID>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<ID>` | yes | — | — | Task id |
| `--revision <SHA>` | yes | — | — | Exact integrated revision the verification ran against |
| `--predecessor <ID=SHA>` (repeatable) | no | — | — | Accepted predecessor revision, `<task-id>=<revision>`. Repeatable |
<!-- END GENERATED: cli-contract task barrier -->
Record the integration barrier receipt after the caller combined the
predecessor changes in the designated integration checkout and verified them
with the configured strict signal set. The receipt is bound to the exact
integrated revision, the current strict-policy fingerprint, and the
predecessor identities with their accepted revisions; changing any of them
invalidates readiness. No individual worker's green result is sufficient, and
nothing is merged, copied, or launched by this command.

#### `task add`
<!-- BEGIN GENERATED: cli-contract task add -->
`do-harness task add [OPTIONS] <TITLE>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<TITLE>` | yes | — | — | Human-readable task title |
| `--method <METHOD>` | no | — | — | Name of HTN method defined in plans/methods.json |
| `--parent <ID>` | no | — | — | Parent task id |
| `--precondition <PRECONDITION>` | no | — | — | Recorded precondition guard |
<!-- END GENERATED: cli-contract task add -->
Add a new task in `pending` state. The method must exist in `plans/methods.json`.

#### `task advance`
<!-- BEGIN GENERATED: cli-contract task advance -->
`do-harness task advance [OPTIONS] <ID>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<ID>` | yes | — | — | Task id |
| `--claim <TOKEN>` | no | — | — | Claim token; required when the task is actively claimed |
<!-- END GENERATED: cli-contract task advance -->
Advance the task's subtask pointer.

#### `task done`
<!-- BEGIN GENERATED: cli-contract task done -->
`do-harness task done [OPTIONS] <ID>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<ID>` | yes | — | — | Task id |
| `--claim <TOKEN>` | no | — | — | Claim token; required when the task is actively claimed |
<!-- END GENERATED: cli-contract task done -->
Mark the task completed after all sensor gates pass.

#### `task fail`
<!-- BEGIN GENERATED: cli-contract task fail -->
`do-harness task fail [OPTIONS] <ID>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<ID>` | yes | — | — | Task id |
<!-- END GENERATED: cli-contract task fail -->
Mark the task failed.

#### `task remove`
<!-- BEGIN GENERATED: cli-contract task remove -->
`do-harness task remove [OPTIONS] <ID>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<ID>` | yes | — | — | Task id |
<!-- END GENERATED: cli-contract task remove -->
Remove an orphan task row that has no workflow events. A task with history is refused, because the event log is append-only and hash-chained; use `task fail` to close it instead.

### `doctor`
<!-- BEGIN GENERATED: cli-contract doctor -->
`do-harness doctor [OPTIONS] [COMMAND]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
| `--strict` | no | — | — | Strictly enforce warning checks as failures |
| `--client-profile <FILE>` | no | — | — | Opt-in client capability profile (JSON). Default diagnostics are unchanged when it is omitted |
| `--client-probe` | no | — | — | Run the profile's pinned observation adapter instead of reading recorded observations. Requires `--client-profile` |


Subcommands: `pr-policy`.
<!-- END GENERATED: cli-contract doctor -->
Diagnostic health checks covering binary resolution, git hook status, database migration skew, the path-looking arguments in each effective sensor's `argv`, and the adoption surfaces an existing repository relies on.

- `--format <Format>`: Output format (`text` or `json`).
- `--strict`: Elevate warnings (target/ binary, missing hooks) to failures.
- A sensor whose `argv` names a missing file is reported as a warning, and as
  a failure under `--strict`. `verify` refuses to run such a sensor and reports
  it as a failure instead of recording a pass, because the command itself can
  still exit 0 over an unmeasured tree.
- An effective sensor pack that resolved to zero sensors fails the doctor in
  both modes, not just `--strict`: `verify` would exit 0 without running a
  command, which is a vacuous pass rather than evidence. The JSON report
  carries `adoption.sensor_pack_empty`.
- Every skill directory under `.agents/skills` must carry a `SKILL.md`, and
  every `references/` file a scaffolded skill names must exist; a lost
  reference is reported as a failure (`adoption.skill_failures` in JSON).
- Exit codes follow the shared rule: a failure that stops the doctor before any
  check runs — no git repository to inspect — is a usage/discovery problem
  (`2`), matching `hook status` for the same failure. A check that runs and
  fails (`1`) includes an unreadable state database, since diagnosing it is the
  doctor's job.

#### `doctor pr-policy`
<!-- BEGIN GENERATED: cli-contract doctor pr-policy -->
`do-harness doctor pr-policy [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--format <FORMAT>` | no | — | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract doctor pr-policy -->
Check repository PR merge policy and active server rulesets against `plans/pr-merge-policy.toml`.

### `eval`
<!-- BEGIN GENERATED: cli-contract eval -->
`do-harness eval [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--skill <SKILL>` | no | — | — | Restrict evaluation to this skill directory name |
| `--bless` | no | — | — | Re-baseline graders and update pass-rate floor on green run |
| `--list-skills` | no | — | — | List available skills |
| `--fail-fast` | no | — | — | Halt on first failing evaluation |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
| `--approver <NAME>` | no | — | — | Approver identity recorded with `--bless` (defaults to `DO_HARNESS_APPROVER` or the git user email) |
| `--no-lift` | no | — | — | Skip the without-skill baseline run (no Skill Lift measured) |
| `--agent-cmd <COMMAND>` | no | — | — | Run once per eval case instead of the deterministic walkthrough. cwd is the sandbox root; the prompt is in `$DO_HARNESS_PROMPT` and on stdin. Captured output is redacted and bounded; stdout is saved to `agent_stdout.txt` for assertions |
| `--agent-timeout <SECS>` | no | `600` | — | Kill an agent run after this many seconds |
| `--agent-env <NAME>` (repeatable) | no | — | — | Pass NAME from the caller's environment into agent trials (repeatable). Unnamed inherited variables are scrubbed and HOME starts fresh per trial |
| `--agent-executor <COMMAND>` | no | — | — | Verify an external isolation mechanism (a container/VM wrapper) before any trial runs; a template with {cmd} (the agent command) and optional {root} (the sandbox path). A failed probe refuses the run instead of falling back to trusted-local |
| `--agent-network <REACH>` | no | — | — | Declared network reach of isolated trials: `blocked` (default) or `inherited`; recorded in the report and checked by the probe |
| `--strict-fixtures` | no | — | — | Fail skills whose fixture has dataset-quality gaps (thin cases, no negative out-of-scope case) |
| `--trials <N>` | no | `1` | — | Repeated trials per eval arm, each in a fresh sandbox (default: 1) |
| `--drift` | no | — | — | Read-only drift diagnostics: report missing/duplicate case IDs, broken fixture and grader references, ungraded assertions, grader identity drift and uncovered mapped paths as review signals; run no trials, rewrite nothing, exit 0 |
| `--plan` | no | — | — | Plan which evals a committed change affects, read-only: resolve the revisions, match the changed paths against the `[eval-plan]` mappings and report the selected skills. Runs no trial, writes no state, and widens to the full suite whenever the change cannot be bounded |
| `--base <REV>` | no | — | — | Base revision for `--plan`; the comparison point is its merge base with `--head` |
| `--head <REV>` | no | — | — | Head revision for `--plan` (default: `HEAD`) |
| `--history` | no | — | — | Read-only history: list the eval runs the harness recorded, with the comparison identity each one was recorded under |
| `--compare` | no | — | — | With `--history`, pair each skill's newest run with the newest earlier run recorded under the same identity and report the verdict |
| `--limit <N>` | no | `20` | — | Runs listed per skill for `--history` |
| `--compare-revisions` | no | — | — | Compare two revisions on frozen cases and report per-case regressions. Runs the same case set against clean isolated snapshots of `--compare-base` and `--compare-head`; the caller's working tree is never touched |
| `--compare-base <REV>` | no | — | — | Base revision for `--compare-revisions` (the "before" side) |
| `--compare-head <REV>` | no | — | — | Head revision for `--compare-revisions` (default: `HEAD`) |
| `--root-skill` | no | — | — | Also discover a repository-root `SKILL.md` as a product skill alongside the tooling skills under `.agents/skills`. When a root skill exists and no explicit `--skill` is named, only the product skill is graded |
| `--root-skill-only` | no | — | — | Select only the repository-root `SKILL.md`, ignoring `.agents/skills` |
| `--agent-model <NAME>` | no | — | — | Model name to record in the run identity for `--agent-cmd` trials. It is a declared label only: the harness never infers a model from a command |
<!-- END GENERATED: cli-contract eval -->
Skill structure validation and evaluation benchmark runner.

Discovery reads every directory under `.agents/skills` that holds a `SKILL.md`.
A root it cannot read is a usage error naming the path, and a suite that
discovers no skill is refused before any state or baseline is written: a run
that evaluated nothing is not a pass, and `--dry-run` cannot turn an empty
selection into a green one.

- Exit codes follow the shared rule: a pre-check discovery problem is usage
  (`2`) — an unknown `--skill` name, or a state database that cannot be opened,
  so no eval ever ran. A skill whose evals ran and failed, whose structure gate
  failed, or whose `evals/evals.json` does not parse is `1`: a fixture that
  never loaded graded nothing, so it cannot report a pass. `--bless` refuses
  such a skill rather than recording a baseline for it.
- `--skill <SKILL>`: Restrict evaluation to target skill directory.
- `--bless`: Re-baseline grader hashes and raise the pass-rate floor on a green
  run. Every bless appends an immutable `skill_eval_blesses` row recording the
  approver and timestamp; an approver is required (`--approver`,
  `DO_HARNESS_APPROVER`, or the git user email).
  The Skill Lift floor is scoped to the fixture set: while the graders are
  unchanged it only rises, but a bless that changes them starts the new set's
  floor from its own lift. A lift floor is measured against one set of
  assertions, so ratcheting across that boundary would make a legitimate
  fixture change permanently unreachable (`LIFT-MISS` on every later run).
  A bless is refused when the run graded zero assertions (no green evidence)
  or when the lift measurement is `invalid` or `contaminated`; the refusal
  happens before any baseline or floor is written.
- `--approver <NAME>`: Identity recorded with `--bless`.
- `--no-lift`: Skip the without-skill baseline run. This is an explicit
  opt-out, not a measurement: the report records `lift_state: disabled`, and a
  skill with a blessed lift floor fails `LIFT-MISS` instead of passing by
  omission, so a required gate cannot be satisfied by the flag.
- `--agent-cmd <COMMAND>`: Run this shell command once per eval case instead
  of the deterministic walkthrough (true Skill Lift). cwd is the sandbox root;
  the prompt is in `$DO_HARNESS_PROMPT` and on stdin. Sensitive environment
  values are redacted from retained stdout/stderr. Combined raw stdout/stderr
  above 1 MiB fails the case; `agent_stdout.txt` is capped at 1 MiB for grading.
  The command's process tree is terminated on exit or timeout, with a two-second
  budget for inherited-pipe cleanup. Each trial starts from fresh client state:
  `HOME` and the temp directory point at fresh per-sandbox directories, and the
  inherited environment is rebuilt from scratch (`PATH`, locale, OS
  infrastructure, and the `DO_HARNESS_*` contract only), so no session history
  or ambient credential leaks into a trial (#805). This is state isolation, not
  containment: the process still runs with the caller's privileges (see the
  eval threat model).
- `--agent-timeout <SECS>`: Kill an agent run after this many seconds
  (default 600).
- `--agent-env <NAME>` (repeatable): Pass the named variable from the
  caller's environment into agent trials. Only names are accepted, never
  assignments, and every other inherited variable is scrubbed: a credential the
  caller did not name explicitly never reaches the evaluated subject. Requires
  `--agent-cmd`.
- `--agent-executor <COMMAND>`: Run every agent trial through an external
  isolation mechanism — a container/VM wrapper — instead of the caller's plain
  shell. The template contains `{cmd}`, which receives the shell-quoted agent
  command, and may contain `{root}`, the shell-quoted sandbox path. The
  executor is **verified, never trusted**: before any trial the harness runs
  its own probe through the template and requires that it cannot read a canary
  in a sibling temp directory (the grader-path case) or a canary in the host
  state root (the `HOME` case) while still reading a permitted input in the
  workspace. Any read that succeeds, a probe that cannot run, or a template
  without `{cmd}` refuses the run **before a single trial launches** — the
  requested isolation is never silently downgraded to `trusted-local`. The
  executor identity is recorded as a SHA-256 of the template so no mount path
  enters a report.
- `--agent-network <REACH>`: Declare what isolated trials may reach —
  `blocked` (default: the probe must not connect to the controller's loopback
  endpoint) or `inherited` (outbound access such as a model API is expected;
  the observed reach is recorded without failing the run). Requires
  `--agent-executor`.
- `--strict-fixtures`: Fail skills whose fixture has dataset-quality gaps
  (no cases, an ungraded case, or no negative out-of-scope case). CI runs
  this so thin datasets cannot silently return.
- `--drift`: Read-only drift diagnostics. Reports duplicate and missing case
  IDs, broken fixture and grader references, ungraded assertions, grader
  identity drift against the blessed baseline, and repository paths a skill
  maps that no eval case covers — all as review signals: no trial runs, no
  fixture, baseline, or shared data is written, `--bless` is refused alongside
  it, and the exit code stays `0` so a changed path alone never fails a build.
  With `--format json` the report is `{"skills": [{"skill", "findings":
  [{"code", "case", "detail"}]}]}`; repeated runs are byte-identical.
- `--plan`: Read-only planning for one revision pair. Resolves `--base` and
  `--head` to commits, diffs their merge base to the head, and reports which
  skills' evals the change affects, so a wrapper can run those instead of the
  whole suite. It runs no trial, opens no state database, writes no evidence,
  and calls no model; a separate `do-harness eval` invocation executes what the
  plan selected. Every uncertain input widens coverage instead of narrowing it:
  an unmapped executable change, a mapping the head table removed, a base
  revision that cannot be read or parsed, and a shallow checkout that cannot
  resolve the base all report `fallback: full-suite` with every discovered
  skill selected. Documentation paths and the plan table's own file are
  reported as omissions, because neither bounds an eval. The exit code stays
  `0` — a plan is a query, not a gate — while a malformed table or a mapping
  that names a skill the repository does not ship is a usage error (`2`).
- `--base <REV>`: Base revision for `--plan`. The comparison point is its merge
  base with `--head`, so a branch is reviewed against the commit it forked
  from, never against later commits on the base branch. `--plan` without
  `--base` is a usage error rather than an implicit `origin/main`.
- `--head <REV>`: Head revision for `--plan` (default `HEAD`).
- `--compare-revisions`: Compares two revisions on the same frozen cases and
  reports one verdict per case. Both revisions are resolved to commits and
  extracted with `git archive` into isolated snapshots, so the caller's
  checkout — including uncommitted work — is never moved, cleaned or registered
  as a worktree, and an interrupted run leaves nothing behind. Each paired skill
  uses the base revision's assertions, walkthrough, structure validator and
  fixture inputs for both subjects. Choose a trusted base. Head-only IDs are
  proposals and have no measured outcome. When the grader changes but the
  guidance digest is unchanged, comparison launches zero trials. It can
  [replay retained observations](#offline-grader-replay) or report missing
  evidence. Otherwise each eligible side runs one deterministic trial. The
  success rule is the task-level one a normal run reports: the executor's
  evidence is valid and every required assertion passed. Verdicts are
  `regression` (pass→fail), `improvement` (fail→pass), `unchanged_pass`,
  `unchanged_failure` (a pre-existing defect, reported without attributing it to
  the change under review), and `missing_in_head`/`missing_in_base` for a case
  that exists in one revision only. One lost case and one recovered case leave
  the aggregate pass rate unchanged, so the per-case verdicts, not a score
  delta, are what a reviewer reads. A pair that cannot be measured — no required
  assertion (`unsupported`), no known executor status (`unexecuted`), or an
  excluded trial (`excluded`) — keeps its reason and makes the whole comparison
  `inconclusive`; missing, duplicate or unmeasurable pairs can never produce a
  pass. A confirmed regression is reported even when other pairs are
  incomplete. Only the tracked subject is compared: skill selection, pairing and
  snapshot creation honour `--root-skill`/`--root-skill-only`/`--skill`, so a
  root product skill is compared with the same layout at both revisions and a
  same-named tooling skill never stands in for it. The JSON report carries the
  provenance a later reader needs (schema `2`): the resolved SHA of each
  revision next to the spelling the caller passed, the executor and the arm
  (`with_skill` — the without-skill baseline never enters a revision
  comparison), and per skill the `evals.json` and `walkthrough.sh` digests of
  both snapshots, the guidance digests and actual attempt counts.
  `frozen_case_set` describes whether the declared fixtures match.
  `status` describes coverage. The overall `verdict` gives `regression`
  precedence over `inconclusive`, then `unchanged_failure`, then `pass`.
  No baseline is written and no state database is
  opened: comparing revisions changes nothing it reads. Exit `0` for a completed
  comparison, including one that found a regression, because a comparison is a
  finding, not a gate; exit `2` when a revision cannot be resolved, a skill's
  identity is ambiguous, or a fixture cannot be executed as declared — that
  failure names the skill and the revision instead of reporting an unreadable
  fixture as a result. It composes with `--plan`: the plan selects which skills a
  revision pair touches, and this command then compares exactly those, without a
  provider, model or network dependency.
- `--compare-base <REV>`: Base revision for `--compare-revisions`, the "before"
  side. Required, because an implicit base would compare against a checkout
  state the reviewer never named.
- `--compare-head <REV>`: Head revision for `--compare-revisions` (default
  `HEAD`).
- `--root-skill`: Also discovers a repository-root `SKILL.md` as a product
  skill, alongside the tooling skills under `.agents/skills`. Root selection is
  opt-in so a repository that carries a root `SKILL.md` for other reasons does
  not silently change what `eval` grades, and default nested discovery stays
  byte-for-byte what it was. The skill's stable identity comes from its
  validated frontmatter `name`, not from a directory or snapshot name, so the
  same skill keeps one identity across checkouts, reports and baselines. When a
  root skill exists and no explicit `--skill` is named, only the product is
  graded: a product selection must never silently grade a tooling skill. The
  trial workspace mirrors the guidance payload and the fixture's declared
  `agent_inputs` only — a root skill's directory is the repository, so copying it
  wholesale would put the checkout inside the skill and hand the without-skill
  arm every product file the with-skill arm had. A root skill and a nested skill
  claiming one name are a usage error naming both origins, because reports and
  baselines are keyed by that identity.
- `--root-skill-only`: Selects only the repository-root `SKILL.md` and ignores
  `.agents/skills`. It is a usage error when no root `SKILL.md` exists, or when
  that file carries no usable frontmatter `name`.
- `--history`: Read-only history of the runs the harness recorded, one entry
  per run with its pass rate, graded count, subject digest and the comparison
  identity it was recorded under. It runs no trial and writes nothing; the
  report is `0` for any history it can read. `--skill` scopes it to one skill
  and `--limit <N>` (default 20) caps the runs listed per skill.
- `--compare`: With `--history`, pairs each skill's newest run with the newest
  earlier run recorded under the *same* identity, and verdicts the change. A
  pair is only eligible when the two identity digests agree, because a pass rate
  whose grader, executor, isolation policy, model, harness version or
  trial/lift protocol differs measures a different thing. Every other outcome
  is an exclusion with a reason: `identity_missing` (a run predating
  identities), `no_baseline`, `identity_changed` (the mismatched fields are
  named), `ambiguous_baseline` (several earlier runs share the identity),
  `unsupported_identity_version`, and `insufficient_evidence` (nothing graded,
  a declared lift baseline that never recorded a rate, or fewer than two trials
  in agent mode). Verdicts are `improvement`, `regression` or `no_change`,
  decided against the same ±0.05 tolerance the blessed bar ratchet uses. A
  regression is a finding a reviewer reads: the command still exits `0`, because
  a comparison is not a gate.
- `--agent-model <NAME>`: Model name recorded in the run identity for
  `--agent-cmd` trials. It is a declared label only — the harness never infers a
  model from a command — and it is part of the identity, so two models are
  never averaged into one comparison.
- `--trials <N>`: Number of repeated trials per arm (default 1). Both the
  deterministic walkthrough arm and the `--agent-cmd` arm execute every
  requested trial sequentially in a fresh, isolated sandbox, so one observation
  is never reported as several and the pass rate stays assertion-weighted
  across real trials. The report separates the count it was asked for from the
  work that happened: `trials` is the number of completed trials, and
  `trials_requested`/`trials_attempted` name the rest. The text line prints
  `trials=<completed>/<requested>` whenever more than one trial was requested.
  `--bless` refuses a run that completed fewer trials than it requested, so an
  interrupted or partial run can never raise a blessed floor.
- `--list-skills`: List discovered skills under `.agents/skills`. A readable
  directory with no skill in it is an empty inventory; a root that cannot be read
  is an error naming the path, never an empty listing.
- `--fail-fast`: Halt evaluation on first failing skill.
- `--dry-run`: Perform dry-run evaluation without updating state.
- `--format <Format>`: Output format (`text` or `json`). In JSON mode, stdout
  emits a single JSON array report across all outcomes (success, warnings,
  strict misses, grader drift, floor misses, and bless runs). Text diagnostics
  are routed to stderr so machine consumers always observe parseable stdout.
  Each entry carries the `gate_failed` and `evals_invalid` flags, so a wrapper
  can tell a failed check from a fixture that never parsed, plus `lift_state`
  (`measured`, `disabled`, `missing`, `contaminated`, `invalid`, or
  `not_applicable`) and `lift_reason`, so a nullable `lift` is never read as a
  pass. `evals_none` separates a skill that ships no `evals/` from one whose
  fixture parsed and graded nothing: both report `graded: 0` and a null
  `pass_rate`, but only the second is a vacuous run. Trial accounting is
  reported per arm for the same reason:
  `trials`/`trials_requested`/`trials_attempted` for the with-skill arm, and
  `without_trials`/`without_trials_requested`/`without_trials_attempted` for the
  without-skill baseline. Each entry also carries `isolation_level` and an
  `isolation` record: `requested` and `effective` level (`trusted-local` or
  `isolated`), the `executor` identity (`local-bash` or `sha256:<hex>` of the
  verified template), the declared `network` reach, the credential **names**
  the caller allowed (never their values), the `probe` evidence of an isolated
  run (`grader`/`host`/`input` as `readable`/`unreadable`, `net` as
  `reachable`/`blocked`), and a `policy_digest` over the whole non-secret
  declaration: both arms of a comparison share one policy, so an equal digest
  proves they ran under the same declared conditions. A failed verification
  produces no report at all — it refuses the run (#805).

**Vacuous runs fail without a blessed floor.** A suite that discovers no skill
is refused because "a suite of zero skills is not a pass", and the same rule
applies to one skill: a fixture that graded zero assertions, or graded
assertions and passed none of them, fails the run with `VACUOUS-MISS` and no
blessed bar is needed for it to bite. A zero-pass rate is not a low score to
ratchet later, it is a fixture that did not run or assertions that contradict
the guide, and a green run over it hides exactly that. A skill that ships no
`evals/` is not vacuous — it reports `evals=none`, grades nothing by design, and
is unaffected. Two fixtures sat at `0/155` and `0/48` on `main` for days while
`verify.yml` stayed green; this gate is what makes that visible (#928).

**Required-evidence precedence.** A blessed floor is a gate, not a hint. When a
pass-rate floor exists and the run graded nothing, the run fails `BAR-MISS`
instead of skipping the comparison. When a lift floor exists, the run fails
`LIFT-MISS` unless the lift is `measured` and reaches the floor: a failed
baseline (`invalid`), a zero-graded baseline (`missing`), a baseline that
regenerated its guidance (`contaminated`), `--no-lift` (`disabled`), and a
never-applicable lift (`not_applicable`) all fail closed with their reason in
the diagnostic and in JSON. A run whose structure gate failed or whose
`evals/evals.json` does not parse is already failing, so the lift check does
not double-report there.

Failing runs print one `CASE-FAIL:` line per failing assertion in text mode
(case id, kind, dimension, assertion spec, and the grader reason); `--format
json` carries the same detail per skill under `cases[].assertions[]`, so a
sub-1.00 pass rate is diagnosable without re-grading by hand.

**Fixture contract and agent-visible inputs.** `evals/evals.json` carries a
`fixture_version`; an absent key is version `1`. A version-2 fixture declares
`agent_inputs`, the repository-relative paths the evaluated subject may read.
Each entry must exist, stay inside the repository, and may not name the
`evals/` tree of any skill: assertions, expected outcomes and walkthroughs are
controller-owned, so a declaration reaching them is refused as an invalid
fixture instead of handing the answer over. Both arms receive the same
declared set, so the only difference between them stays the guidance payload,
and an undeclared repository path is absent from the workspace rather than
inferred from the skill's prose. Version 1 fixtures keep the earlier behavior
— the repository paths the skill's own text names are mirrored — so an
existing corpus needs no edit to keep measuring what it measured before. The
JSON report states the effective contract per skill under `fixture_inputs`
(`version`, `source` as `declared` or `derived`, plus the declared count), and
`null` when no fixture parsed; the text line shows `inputs=declared:<n>` or
`inputs=derived`.

**Walkthrough fixtures.** A walkthrough runs with the sandbox as its working
directory and `DO_HARNESS_ROOT`, but `evals/` itself is the grader's own tree
and is never mirrored into that workspace. A fixture the walkthrough needs —
a fake `gh`, a recorded payload — is therefore read from the controller's copy
through the script's own path (`grader="$(cd "$(dirname "$0")/.." && pwd)"`),
and only the walkthrough's residue lands under the workspace. Reading a
fixture from `$DO_HARNESS_ROOT/.agents/skills/<name>/evals/...` fails, because
that directory does not exist.

**Sandbox boundary:** walkthroughs, agent commands, and graded assertions
execute in a `tempfile` filesystem sandbox only. There is no seccomp/netns/
gVisor isolation; children run with the caller's privileges. Treat skill
walkthroughs and `--agent-cmd` commands as untrusted code and wrap the whole
command in an outer sandbox if needed.

**Eval planning (`--plan`).** A mapping table is the repository knowledge the
plan needs, and it lives in `do-harness.toml` so the plan never guesses it:

<!-- example: id=eval_plan_table classification=parser-check-only reason="Placeholder paths and ids show the table shape; the real entries live in do-harness.toml." -->
```toml
[eval-plan]
version = 1

[[eval-plan.mappings]]
id = "eval-runtime"
paths = ["crates/do-harness/src/eval/**"]
skills = ["eval-maintenance"]
fixtures = ["eval-cases"]
depends-on = ["shared-helper"]

[[eval-plan.mappings]]
id = "shared-helper"
paths = ["crates/do-harness/src/util.rs"]
skills = ["harness"]
```

`paths` are repository-relative globs, `skills` are skill directory names under
`.agents/skills`, `fixtures` are optional labels reported back to the reviewer,
and `depends-on` names other mapping ids whose skills a match also implicates —
that is how one shared helper selects two skills. Validation happens before any
diff is read: a table without `version`, an unsupported version, a duplicate id,
an uncompilable glob, a mapping with no path or no skill, a dangling
`depends-on`, a dependency cycle, or a skill that `.agents/skills` does not
ship is a usage error naming the offending mapping. A path under
`.agents/skills/<name>/` selects `<name>` without an entry, so a skill's own
guidance never needs a mapping back to itself.

`--format json` emits one versioned report:

<!-- example: id=eval_plan_report classification=parser-check-only reason="Placeholder values show the report keys and the three statuses." -->
```json
{"schema": 1, "status": "selected|full-suite|incomplete",
 "base": {"requested": "origin/main", "sha": "<commit>"},
 "head": {"requested": "HEAD", "sha": "<commit>"},
 "comparison_point": "merge-base", "merge_base": "<commit>",
 "changed_paths": ["<path>"], "unmapped": ["<path>"],
 "selected": [{"skill": "<name>", "reasons": ["<why>"], "paths": ["<path>"],
               "fixtures": ["<label>"]}],
 "skipped": [{"skill": "<name>", "reason": "<why>"}],
 "omissions": [{"path": "<path>", "reason": "<why>"}],
 "unknowns": [{"reason": "<why>"}],
 "fallback": {"mode": "none|full-suite", "reason": null}}
```

**Run history and comparison (`--history`).** Every recorded run carries a
versioned identity document with the inputs its pass rate was measured under, so
a comparison can refuse to average two different measurements:

<!-- example: id=eval_history_report classification=parser-check-only reason="Placeholder values show the report keys and verdict vocabulary." -->
```json
{"schema": 1, "status": "reported|empty",
 "counts": {"runs": 2, "pairs": 1, "excluded": 0,
            "verdicts": {"no_change": 1}, "exclusions": {}},
 "runs": [{"id": 2, "skill": "<name>", "mode": "deterministic",
           "pass_rate": 1.0, "graded": 1, "passed": 1,
           "without_pass_rate": null, "ran_at": 1766000000,
           "identity_version": 1, "identity_digest": "sha256:<hex>",
           "subject_digest": "sha256:<hex>"}],
 "pairs": [{"skill": "<name>", "mode": "deterministic", "baseline_id": 1,
            "candidate_id": 2, "baseline_pass_rate": 1.0,
            "candidate_pass_rate": 1.0, "delta": 0.0, "tolerance": 0.05,
            "verdict": "no_change", "subject_changed": false}],
 "excluded": [{"skill": "<name>", "mode": "agent", "candidate_id": 3,
               "reason": "identity_changed",
               "detail": "agent.model: \"model-a\" -> \"model-b\""}]}
```

The identity document itself is `{"schema": 1, "mode", "harness": {"version"},
"grader": {"walkthrough_sha", "specs_sha"}, "fixture": {"version", "source",
"declared"}, "executor": {"identity", "requested", "effective", "network",
"credentials", "policy_digest"}, "agent": {"model"}, "protocol": {"trials",
"lift"}}`, written with sorted keys. It carries no command line, environment
value or path: the executor is the hash the report already records, credentials
are names, and the model is a declared label. The graded subject's own guidance
content is hashed separately as `subject_digest`, so editing a skill stays
comparable with the run it changes — that delta is the thing a comparison is
supposed to measure.

`status` is `selected` when the plan bounds the run, `full-suite` when an
unmapped change widened it, and `incomplete` when an input could not be read;
in the last two every discovered skill is listed in `selected`, so a consumer
that reads only that field still runs the whole suite. The report is sorted and
byte-identical across runs, carries no timestamps, and never contains a command
the plan executed — nothing in it came from running the diff.

#### Offline grader replay

SQLite history retains run identity, subject digest and aggregate scores. Eval
JSON includes case IDs, arm, trial, executor status, exclusions and graded
assertions. Neither source preserves the underlying workspace observations
bound to each commit. Never infer those observations from scores or reasons.

For a grader-only change, a trusted controller can set
`DO_HARNESS_EVAL_REPLAY` to the absolute path of a JSON file outside the
candidate checkout (4 MiB maximum). Comparison reads it once. The harness
does not create this file or authenticate its producer. Use only independently
retained observations from clean, complete, unexcluded trials. Never include
provider payloads, file contents, command output or credentials.

Supply a JSON array with one object per revision and skill. The
[offline test](../crates/do-harness/tests/eval_compare/retained.rs) builds a pair.

| Fields | Required values |
|---|---|
| `revision`, `skill`, `origin` | Full commit SHA, logical skill name and `root` or `nested` |
| `subject_sha256`, `walkthrough_sha256`, `case_set_sha256` | That revision's guidance, walkthrough and fixture digests as reported by comparison |
| `executor`, `arm`, `trial` | `deterministic`, `with_skill`, integer `1` |
| `harness_version`, `policy_digest` | Current package version and ordinary eval's `isolation.policy_digest` for trusted local execution without credentials |
| `status`, `cases` | `ok` or `nonzero_exit` and an array of observed integer case IDs |
| `paths` | Array of objects with `path_sha256` (lowercase SHA-256 of the exact UTF-8 assertion path) and `present` (true for a file or directory, false for verified absence, null for redacted or uncertain) |

Replay requires matching guidance and walkthroughs and v2 fixtures with empty
`agent_inputs`. A paired ID must retain its prompt, files, kind and dimension.
Both observations use the base required assertions. Only `walk:`, `exists:`
and `absent:` can be decided. A nonzero exit fails the task. Missing,
ambiguous or redacted required observations and unsupported checks leave the
pair inconclusive. A confirmed loss elsewhere still takes precedence.
Sampling, confirmation rules, spend limits and provider execution remain
outside deterministic comparison.

### `overlap`
<!-- BEGIN GENERATED: cli-contract overlap -->
`do-harness overlap [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--threshold <THRESHOLD>` | no | `0.45` | — | Cosine similarity at or above which a pair prints as WARN |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract overlap -->
Rank skill pairs by guidance overlap and warn at or above the cosine threshold —
a Tier-2 distinctiveness advisory: accepted overlaps are recorded in
`plans/invariants.json`, and a new pair crossing the threshold signals two guides
drifting together.

- `--threshold <THRESHOLD>`: Cosine similarity at or above which a pair prints
  as `WARN` (default `0.45`).
- `--format <Format>`: Output format (`text` or `json`).

Text output is one line per pair (`skill-creator <-> skill-distiller sim=0.765
shared=[…]`), sorted by similarity; the command is advisory and exits 0.

### `distill`
<!-- BEGIN GENERATED: cli-contract distill -->
`do-harness distill [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--skill <SKILL>` | no | — | — | Skill the heuristic belongs to |
| `--pattern <PATTERN>` | no | — | — | Generalized pattern to record |
| `--description <DESCRIPTION>` | no | — | — | When the pattern applies |
| `--from-trace <ID>` | no | — | — | Source trace id; required as evidence of a resolved fix |
| `--from-strikes` | no | — | — | Generate a starter skill scaffold from recorded sensor strikes (AGENTS.md §6 steering loop) instead of distilling from a trace |
| `--min-strikes <N>` | no | — | — | Strike count at or above which a signature sculpts a scaffold (default: the fail-fast threshold) |
| `--task <ID>` | no | — | — | Scope strike lookup to this task id |
| `--to-fixture` | no | — | — | Raise the skill's pass-rate bar after this recovery (review ticks anti-AI-slop checklist first) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract distill -->
Extracts a heuristic from a resolved trace into a skill.

Review distilled heuristics and code snippets against the advisory Anti-AI-Slop checklist (`.agents/skills/skill-creator/references/anti_ai_slop.md`): purpose-per-struct, real error handling, meaningful domain names, no speculative abstractions, and why-focused docs.

- `--skill <SKILL>`: Target skill directory name.
- `--pattern <PATTERN>`: Generalized heuristic pattern.
- `--description <DESC>`: When the pattern applies.
- `--from-trace <ID>`: Required source trace ID as evidence.
- `--from-strikes`: Generate a starter skill scaffold from recorded sensor
  strikes (the `AGENTS.md` §6 steering loop) instead of distilling from a trace.
- `--min-strikes <N>`: Strike count at or above which a signature sculpts a
  scaffold (default: the fail-fast threshold).
- `--task <ID>`: Scope the strike lookup to this task ID (requires
  `--from-strikes`).
- `--to-fixture`: Raise skill pass-rate floor after recovery (review ticks the anti-AI-slop checklist before raising the bar).
- `--dry-run`: Perform dry run without modifying files.
- `--format <Format>`: Output format (`text` or `json`).

### `learn`
<!-- BEGIN GENERATED: cli-contract learn -->
`do-harness learn [OPTIONS] --draft`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--draft` | yes | — | — | Draft the steering actions without applying anything (required: `learn` writes nothing) |
| `--days <DAYS>` | no | `30` | — | Window in days the fires are counted over |
| `--min-fires <N>` | no | `3` | — | Fires a sensor needs to appear in the draft |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract learn -->
Drafts skill/guide updates from sensors that keep firing (the steering loop in
`AGENTS.md` §6), reading recorded beats for the current scope plus
`sensor-fire` events under `.agents/events/**`. It never applies anything: the
draft is a proposal for an operator to act on.

- `learn --draft [--days <DAYS>] [--min-fires <N>] [--format <Format>]`:
  `--draft` is required (the command writes nothing). `--days` sets the window
  (default 30), `--min-fires` the threshold a sensor must reach (default 3).
- Per recurring sensor the draft names the sensor, its fire count split into
  beats and events, the guide to update and the row template to add, the
  `trace add` + `distill` commands that record it, a `skill-creator` scaffold
  command, and a CHANGELOG line. Sensors under the threshold are listed as
  `below threshold`.
- Event records count when `event` is `sensor-fire` and `payload.sensor` names
  the sensor; a record whose `status` is `ok` or whose `ok` is `true` is not a
  fire. Records are dated by their `date` field or their `YYYY/MM/DD` path.
- Proposed skill names follow the published Agent Skills specification
  (<https://agentskills.io/specification>): lowercase alphanumerics and
  hyphens, no leading/trailing or consecutive hyphens, at most 64 characters.

### `errors`
<!-- BEGIN GENERATED: cli-contract errors -->
`do-harness errors [OPTIONS] <COMMAND>`

Subcommands: `list`, `clear`.
<!-- END GENERATED: cli-contract errors -->
Inspect and clear fail-fast error signatures.

Strikes are keyed by workstream scope exactly like beats — `branch:<name>` for a
bare `verify --record`, `task:<id>` for `--task`, `global` for `--global` — so a
sensor struck out on one branch keeps failing fast on that branch and stays
runnable everywhere else. `--scope` accepts `branch:<name>`, `task:<id>`,
`global`, or `all` (every workstream, the default when no filter is given);
`--task <ID>` is short for `--scope task:<ID>`.

#### `errors list`
<!-- BEGIN GENERATED: cli-contract errors list -->
`do-harness errors list [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--task <ID>` | no | — | — | Scope to one task id |
| `--scope <SCOPE>` | no | — | — | Filter by workstream scope (`branch:<name>`, `task:<id>`, `global`, or `all` for every workstream) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract errors list -->
List open error signatures. Each signature's recorded sensor output is displayed; messages over 2,000 characters include a truncation marker, the first detected `FAIL [...]`, `ERROR [...]`, `execfail`, or `error:` context (or initial output if none), and a separately labeled final 500-character excerpt.

#### `errors clear`
<!-- BEGIN GENERATED: cli-contract errors clear -->
`do-harness errors clear [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--sensor <SENSOR>` | no | — | — | Only clear this signature key (e.g. `sensor:<name>`) |
| `--task <ID>` | no | — | — | Only clear signatures for this task id |
| `--scope <SCOPE>` | no | — | — | Only clear signatures for this workstream scope (`branch:<name>`, `task:<id>`, `global`, or `all` for every workstream) |
| `--force` | no | — | — | Allow clearing every workstream without a filter |
<!-- END GENERATED: cli-contract errors clear -->
Clear error signatures.

### `trace`
<!-- BEGIN GENERATED: cli-contract trace -->
`do-harness trace [OPTIONS] <COMMAND>`

Subcommands: `add`, `list`, `find`, `sessions`.
<!-- END GENERATED: cli-contract trace -->
Record and query command execution traces.

#### `trace add`
<!-- BEGIN GENERATED: cli-contract trace add -->
`do-harness trace add [OPTIONS] --session <SESSION>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--session <SESSION>` | yes | — | — | Session identifier grouping related traces |
| `--task <ID>` | no | — | — | Owning task id |
| `--command <COMMAND>` | no | — | — | The command that was executed |
| `--error-diff <ERROR_DIFF>` | no | — | — | Error diff or failure output captured |
| `--resolution-steps <RESOLUTION_STEPS>` | no | — | — | Steps taken to resolve the failure |
<!-- END GENERATED: cli-contract trace add -->
Record a command execution trace.

#### `trace list`
<!-- BEGIN GENERATED: cli-contract trace list -->
`do-harness trace list [OPTIONS] --session <SESSION>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--session <SESSION>` | yes | — | — | Session identifier |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract trace list -->
Print the traces recorded for a session.

#### `trace find`
<!-- BEGIN GENERATED: cli-contract trace find -->
`do-harness trace find [OPTIONS] --query <TEXT>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--query <TEXT>` | yes | — | — | Literal text to match; `%` and `_` are matched literally |
| `--limit <N>` | no | — | — | Maximum number of matches |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract trace find -->
Find a recorded failure or resolution without knowing its session id, so the
retry guidance can be followed from an error fragment alone. `--query` is bound
as a parameter and escaped for `LIKE`, so `%` and `_` are matched literally
rather than as wildcards. Results are ordered newest first with the trace id as
the tie-break, and each row names the field that matched (`command`,
`error_diff`, or `resolution_steps`) plus a bounded excerpt, so the caller can
decide which trace to open with `trace list --session`. `--limit` bounds the
rows returned.

#### `trace sessions`
<!-- BEGIN GENERATED: cli-contract trace sessions -->
`do-harness trace sessions [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract trace sessions -->
List the distinct session identifiers.

### `hook`
<!-- BEGIN GENERATED: cli-contract hook -->
`do-harness hook [OPTIONS] <COMMAND>`

Subcommands: `install`, `uninstall`, `status`, `diff`, `guard`.
<!-- END GENERATED: cli-contract hook -->
Git hook management (`pre-commit`, `pre-push`, `commit-msg`).

`[hooks].pre-commit` and `[hooks].pre-push` name the sensors their managed hook
runs, and an empty list does not mean "run nothing": it resolves to the **full
sensor suite**, because `hook install` renders `verify --fail-fast --record`
with no `--only` filter when the list is empty. `init` ships both lists empty,
so a freshly generated workspace runs every configured sensor on commit as well
as on push. Name the sensors explicitly to get a fast loop on commit and the
full suite on push — `pre-commit = ["fmt", "loc"]` with an empty `pre-push`
list is that arrangement.

The `pre-push` hook can additionally narrow itself to the commits being pushed:

<!-- example: id=cli_hook_pre_push_selection classification=illustrative reason="Opt-in git key that lets the pre-push hook select by pushed range" -->
```bash
git config do-harness.pre-push-selection range   # opt in, per clone
```

With it set, `hook install` renders a body that reads the refs git passes the
hook on stdin, takes the remote sha as the range base and runs
`verify --since <base>`, so a docs-only push no longer compiles and runs the
whole suite. The key is deliberately **git configuration, not `do-harness.toml`**:
it changes what a local gate runs, it is per clone, and a CI checkout keeps the
full suite. The gate falls back to the full suite whenever the range is not
unambiguous — a new ref (all-zero remote sha), two different bases, or a
terminal on stdin — because a gate that guesses its own scope is worse than a
slow one. Unset it with
`git config --unset do-harness.pre-push-selection`.

#### `hook install`
<!-- BEGIN GENERATED: cli-contract hook install -->
`do-harness hook install [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--force` | no | — | — | Overwrite foreign (unmanaged) hook files |
<!-- END GENERATED: cli-contract hook install -->
Write managed git hooks.

#### `hook uninstall`
<!-- BEGIN GENERATED: cli-contract hook uninstall -->
`do-harness hook uninstall [OPTIONS]`
<!-- END GENERATED: cli-contract hook uninstall -->
Remove managed hooks.

#### `hook status`
<!-- BEGIN GENERATED: cli-contract hook status -->
`do-harness hook status [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract hook status -->
Report hook installation status.

#### `hook diff`
<!-- BEGIN GENERATED: cli-contract hook diff -->
`do-harness hook diff [OPTIONS]`
<!-- END GENERATED: cli-contract hook diff -->
Show the diff between installed hooks and the templates.

### `hook guard`
<!-- BEGIN GENERATED: cli-contract hook guard -->
`do-harness hook guard [OPTIONS]`
<!-- END GENERATED: cli-contract hook guard -->
Refuse a commit on a protected branch (run by the pre-commit hook).

### `metrics`
<!-- BEGIN GENERATED: cli-contract metrics -->
`do-harness metrics [OPTIONS] [COMMAND]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
| `--sensor <SENSOR>` | no | — | — | Filter by sensor name |
| `--skill <SKILL>` | no | — | — | Filter by skill name |
| `--since <UNIX_SECONDS>` | no | — | — | Filter metrics since a Unix timestamp in seconds |
| `--scope <SCOPE>` | no | — | — | Filter by workstream scope (e.g. `branch:main`, `task:1`, `global`, or `all`). Defaults to the current git branch |
| `--task <ID>` | no | — | — | Filter by task id (equivalent to `--scope task:<ID>`) |
| `--branch <BRANCH>` | no | — | — | Filter by branch name (equivalent to `--scope branch:<NAME>`) |
| `--all` | no | — | — | Aggregate across all workstreams and scopes |


Subcommands: `pr`, `tokens`.
<!-- END GENERATED: cli-contract metrics -->
Longitudinal trends: sensor stats, strikes, and skill pass rates. By default,
sensor statistics *and* strikes are scoped to the current git branch (or to
`global` when there is none, matching where `verify --record` writes), so
unrelated workstreams do not mix; pass `--all` to aggregate across all
workstreams.

- `--format <Format>`: Output format (`text` or `json`).
- `--sensor <SENSOR>`: Filter by sensor name.
- `--skill <SKILL>`: Filter by skill name.
- `--since <UNIX_SECONDS>`: Filter metrics since a Unix timestamp in seconds.
- `--scope <SCOPE>`: Filter by workstream scope (e.g. `branch:main`, `task:1`, `global`, or `all`).
- `--task <ID>`: Filter by task ID (equivalent to `--scope task:<ID>`).
- `--branch <NAME>`: Filter by branch name (equivalent to `--scope branch:<NAME>`).
- `--all`: Aggregate metrics across all workstreams and scopes.

#### `metrics pr`
<!-- BEGIN GENERATED: cli-contract metrics pr -->
`do-harness metrics pr [OPTIONS] --repo <OWNER/NAME>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--repo <OWNER/NAME>` | yes | — | — | Repository as OWNER/NAME (any repository the caller can read) |
| `--since <WINDOW>` | no | `30d` | — | Window: a duration (`30d`, `12h`, `2w`) or a date (`YYYY-MM-DD`) |
| `--limit <N>` | no | `30` | — | Maximum pull requests measured, newest first |
| `--recompute` | no | — | — | Ignore the cached snapshot and refetch |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract metrics pr -->
Measure the PR loop itself rather than the sensors: time-to-green, pushes per
green, waiver comments by class, comment classes, cancelled runs, and re-runs.
Every number is computed from `gh` reads of the named repository (pull requests,
their commits, check runs, workflow runs, and comments); a snapshot is cached
under the repository git directory for ten minutes, so repeated runs in a session
do not re-hit the API.

- `--repo <OWNER/NAME>`: Repository to measure (required; any repository the
  caller can read, not just the current checkout).
- `--since <WINDOW>`: Window as a duration (`30d`, `12h`, `2w`) or a date
  (`YYYY-MM-DD`); default `30d`.
- `--limit <N>`: Maximum pull requests measured, newest first; default `30`.
- `--recompute`: Ignore the cached snapshot and refetch.
- `--format <Format>`: `text` (the table) or `json` (the raw counts).

The rules are fixed so the numbers are reproducible:

- **time-to-green** — the head commit's check runs are all `completed` with a
  conclusion in `success`/`neutral`/`skipped`; the measure is the latest
  completion timestamp minus the earliest commit timestamp on the PR. The commit
  timestamp is the first-push proxy (the timeline API would cost one paginated
  call per PR); a head that is not fully green has no time-to-green rather than
  a partial one.
- **pushes** — commits on the PR head; **pushes per green** divides the sum by
  the number of green pull requests.
- **waivers by class** — comments whose text names a patch-coverage waiver class:
  `macro-field` (`field expression`, `field span`, `tracing::`, `log::`,
  `subscriber`), `guarded-arm` (`unreachable`, `defensive arm`, `cannot
  execute`, `cannot happen`, `let-else`), `feature-gated` (`feature-gated`,
  `cfg(feature`, `no CI job enables`). The labels are the ones `pr waivers`
  prints, so a waiver here and a verdict there name the same class.
- **comment classes** — a bot login (`[bot]` suffix, the `app/<slug>` form `gh`
  reports for an App author, and the `dependabot`/`renovate` logins) is
  informational; a human comment is actionable when its body contains one of
  `must`, `should`, `please`, `needs`, `needed`, `fix`, `add`, `remove`,
  `rename`, `rerun`, `revert` (whole words) or the prefix `waiv` (so `waive`,
  `waiver`, and `waived` all match), and informational otherwise.
- **cancelled runs** and **reruns** — workflow runs for the head commit, counting
  `conclusion == "cancelled"` and `run_attempt - 1` respectively (run-level, so
  a cancelled matrix leg counts once for the run).
- **observations** — each row records the check runs and workflow runs it saw. A
  head whose CI records are gone is *unobserved* (`prs_ci_unobserved`,
  `prs_runs_unobserved`) and never counted as a failure: GitHub expires checks,
  runs, and statuses under Actions retention, so a missing record is missing
  evidence, not a measured zero. The text report prints the counts on its
  `observations:` line, and schema v2 invalidates snapshots cached before the
  counts existed.

A `gh` read that fails on a single pull request is reported as a warning and the
snapshot keeps the pull requests it could measure; a failed *list* read exits `1`
rather than reporting an empty window. An unreadable window or repository is a
usage error (`2`).

#### `metrics tokens`
<!-- BEGIN GENERATED: cli-contract metrics tokens -->
`do-harness metrics tokens [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--source <SOURCE>` | no | `opencode` | `opencode`, `vibe` | Which CLI's counters to read |
| `--store <PATH>` | no | — | — | Session store: the `OpenCode` database (default `$XDG_DATA_HOME/opencode/opencode.db`) or the `Vibe` session logs directory (default `$VIBE_HOME/logs/session`) |
| `--session <ID>` (repeatable) | no | — | — | Restrict to these session ids (repeatable). Explicit ids work across directories and bypass the limit; every one must exist, or the run fails naming the missing id and writes no event |
| `--all` | no | — | — | Report every session in the directory, newest first |
| `--limit <N>` | no | — | — | Cap the number of sessions (default 1, or 20 with --all) |
| `--directory <DIR>` | no | — | — | Directory to scope the session selection to (default: the current directory). The scope is applied before the newest implicit session is chosen and before the limit, so another project's session is never attributed to this one |
| `--out <FILE>` | no | — | — | Event file path (default: the dated events directory) |
| `--report` | no | — | — | Print the report only; write no event file |
<!-- END GENERATED: cli-contract metrics tokens -->
Record agent token usage as a metrics event. `--source` picks the agent CLI:
`opencode` (default) reads the session database, `vibe` reads the per-session
`listing-summary.json` files Vibe maintains. Both are **read-only** — a missing
or busy database fails closed rather than creating a second writer, and the
Vibe reader only reads summary files. The command selects the latest session by
default, prints the report, and writes an AGENTS.md section 6 metrics event
under `.agents/events/YYYY/MM/DD/` so usage can be compared across sessions and
across CLIs later. The event records the `source`, because the cache columns do
not mean the same thing on both sides: OpenCode reports cache reads as extra
prompt tokens, Vibe counts cached input inside its input. Compare `total`
(input plus output) across CLIs, never `cache_read`. Cost is deliberately not recorded —
these events count tokens, not money. Timestamps render in UTC ISO-8601.
`--report` prints only and writes nothing. Exit `0` after printing (and writing,
unless `--report`); `1` when no session matched; `2` when the store cannot be
read.

### `report`
<!-- BEGIN GENERATED: cli-contract report -->
`do-harness report [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--format <FORMAT>` | no | `text` | `text`, `json`, `prometheus` | Output format |
| `--sensor <SENSOR>` | no | — | — | Filter by sensor name |
| `--since <UNIX_SECONDS>` | no | — | — | Inclusive window start as a Unix timestamp in seconds |
| `--until <UNIX_SECONDS>` | no | — | — | Inclusive window end as a Unix timestamp in seconds |
| `--scope <SCOPE>` | no | — | — | Filter by workstream scope (e.g. `branch:main`, `task:1`, `global`, or `all`). Defaults to the current git branch |
| `--task <ID>` | no | — | — | Filter by task id (equivalent to `--scope task:<ID>`) |
| `--branch <BRANCH>` | no | — | — | Filter by branch name (equivalent to `--scope branch:<NAME>`) |
| `--all` | no | — | — | Aggregate across all workstreams and scopes |
<!-- END GENERATED: cli-contract report -->
Export the recorded sensor executions (`verify --record` beats) as a historical
series: one row per run with its status, exit code, start/finish timestamps, and
`duration_ms`, oldest first. The window (`--since`, `--until`) is in
inclusive Unix seconds and composes with `--sensor` and the same scope selectors
`metrics` uses (`--scope`, `--task`, `--branch`, `--all`). An inverted window is
a usage error (`2`).

`duration_ms` is the wall-clock time the sensor runner measured, persisted with
the beat by `verify --record`. `started_at` and `completed_at` are Unix seconds;
when a beat carries only the recording time, both fields hold that recording
stamp rather than the run's actual start and finish. Rows recorded before the
duration was persisted (or otherwise written without one) fall back to deriving
`duration_ms` from `completed_at - started_at`; a row stamped only with the
recording time exports `duration_ms: null`, rendered as `-` in `--format text`,
and contributes nothing to `do_harness_sensor_duration_seconds_total`. A
measured duration of zero is a real measurement and exports as `0`.

`--format json` emits a versioned document:

<!-- example: id=cli_report_json classification=illustrative reason="Report JSON shape" -->
```json
{
  "schema_version": 1,
  "scope": "branch:main",
  "window": {"since": 1760000000, "until": null},
  "executions": [
    {"id": 7, "sensor": "test", "scope": "branch:main", "status": "ok",
     "exit_code": 0, "started_at": 1760000032, "completed_at": 1760000032,
     "duration_ms": 22000}
  ]
}
```

`--format prometheus` emits text exposition (v0.0.4) aggregated per
`(sensor, scope)` over the window: `do_harness_sensor_runs_total`,
`do_harness_sensor_failures_total`,
`do_harness_sensor_duration_seconds_total`, and
`do_harness_sensor_last_exit_code`. Counters are window-scoped, so a changing
window resets them; scrape without a window for monotonic totals. The command is
read-only: it never runs a sensor and never writes state.

### `timeline`

<!-- BEGIN GENERATED: cli-contract timeline -->
`do-harness timeline [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--evidence <FILE>` (repeatable) | no | — | — | Saved evidence artifact, in attempt order (repeat once per attempt) |
| `--status <FILE>` (repeatable) | no | — | — | Captured `status --format json` snapshot (repeat once per observation) |
| `--out <FILE>` | no | — | — | Write the rendered timeline here; `-` writes to stdout (default: timeline.html for HTML, stdout for JSON) |
| `--format <FORMAT>` | no | `html` | `html`, `json` | Output format |
| `--capture` | no | — | — | Capture one attempt for an explicit agent session instead of rendering |
| `--client <NAMESPACE>` | no | — | — | Client namespace the capturing agent identifies itself with |
| `--session <ID>` | no | — | — | Caller-chosen session id; resumed runs reuse it |
| `--set <SET>` | no | — | — | Signal set to capture (`verify --set <SET>`) |
| `--task <ID>` | no | — | — | Task to attribute the attempt to; recording stays off, so no beat is written |
<!-- END GENERATED: cli-contract timeline -->

Either `--evidence` or `--capture` is required (they are mutually exclusive; the
generated table cannot express a conditional requirement). Running the command
with neither is a usage error.

Render saved verification attempts as one local page: the order the caller
supplied, each attempt's revision and signal set, per-sensor verdicts, and the
wall-clock duration that run measured (`EvidenceSensor.duration_ms`). Each
attempt links to its own saved artifact, so the page never becomes the source of
truth — the evidence stays authoritative and the reviewer can open the file the
page describes.

Capture one artifact per attempt, because the default evidence destination holds
only the latest run for its signal set:

<!-- example: id=cli_timeline_capture classification=illustrative reason="Timeline capture workflow" -->
```bash
do-harness verify --set verification --record --evidence .do-harness/attempt1.json
do-harness status --set verification --evidence .do-harness/attempt1.json \
  --format json > status1.json
# edit the workspace until `status` reports stale, then fix and rerun
do-harness verify --set verification --record --evidence .do-harness/attempt2.json
do-harness status --set verification --evidence .do-harness/attempt2.json \
  --format json > status2.json
do-harness timeline \
  --evidence .do-harness/attempt1.json --evidence .do-harness/attempt2.json \
  --status status1.json --status status2.json --out timeline.html
```

Every attempt carries its verdict, so `fail`, `warn`, `skip`, and missing
evidence stay distinguishable, and reused checks keep the disposition the
evidence contract recorded for them. Between consecutive attempts the page shows
what moved (revision, workspace, policy, config, signal set, sensor input
identity) and reports an evidence chain break as a coverage gap instead of
implying continuity.

Freshness is a *sequence*, not a single value: the same artifact is red when it
was just recorded, stale after an edit, and green again once a rerun passes.
Each captured `status --format json` snapshot records the digest of the artifact
it judged (`evidence.artifact`), so the timeline binds every observation to the
exact bytes it saw and renders them in supplied order with the observation time.
The timeline uses the snapshot file's modification time for new captures and
preserves the embedded observation time from older snapshots that recorded one.
A snapshot from a binary that predates that field falls back to the recorded
fingerprints and says so; a snapshot that matches no supplied attempt is reported
as a coverage gap rather than assigned to one. An attempt with no observation
renders `freshness: unknown`.

### Capturing an instrumented session

An agent that wants its attempts attributed invokes the capture mode instead of
running `verify` itself:

<!-- example: id=cli_timeline_capture_session classification=illustrative reason="Native session capture invocation" -->
```bash
do-harness timeline --capture --client claude-code --session run-42 \
  --set verification --task 7
```

The capture runs `verify --set <SET>` in this workspace with recording **off** —
attribution is not a beat write, and the command must never mutate task evidence
as a side effect — then writes three files under one fresh
`.do-harness/timeline/<attempt>/` directory: `evidence.json`, its
`status.json` projection, and the sidecar `evidence.json.session.json`. The
sidecar holds the schema version, `client`, `session_id`, `attempt_id`, the exact
`evidence_sha256`, the workspace, and the task id, and it is written atomically
after the artifact's digest and scope are validated. The captured artifact's path
is printed, so it feeds `timeline --evidence` directly.

The verification verdict is the exit code: a **red** attempt is captured, keeps
its sidecar, and still exits 1 — a failing run is exactly the evidence a triage
study needs, so capture never converts it to success. A run that produces no
artifact writes no binding and leaves no partial attempt directory. Resumed runs
reuse `--session` and get a new `attempt_id`; two captures in the same second, in
different worktrees, with the same task id stay separate attempts.

`--capture` and the render inputs (`--evidence`, `--status`, `--out`) are
mutually exclusive, and rendering still requires `--evidence`. The timeline
displays the association only when `evidence_sha256`, the workspace, the task id
and the directory name all match the captured artifact; older or uninstrumented
attempts render as `session: unlinked`, and a conflicting or edited binding is
rejected rather than silently relinked.
Session metadata describes attribution. Verification and freshness continue
to use the saved evidence contract.

Order is supplied order by design: independently saved artifacts have no reliable
total order, and inventing one from timestamps would misreport two runs in the
same second. The page is self-contained — inline stylesheet, escaped text, local
links only — so it opens offline with no network request. An artifact outside the
supported evidence schema window, an unparsable snapshot, or attempts recorded
against different workspaces are usage errors (`2`) that name the offending file
and the remedy (`verify --record`).

### `sensor`
<!-- BEGIN GENERATED: cli-contract sensor -->
`do-harness sensor [OPTIONS] <COMMAND>`

Subcommands: `new`.
<!-- END GENERATED: cli-contract sensor -->
Scaffold sensor configuration. Both the write and its proof happen here so a
generated entry cannot be one that `explain`/`verify` would reject.

#### `sensor new`
<!-- BEGIN GENERATED: cli-contract sensor new -->
`do-harness sensor new [OPTIONS] --arg <ARG> <NAME>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<NAME>` | yes | — | — | New sensor name (lowercase ASCII letters, digits, '-' and '_') |
| `--arg <ARG>` (repeatable) | yes | — | — | One argv element; repeat once for the program and once per argument |
| `--when-changed <GLOB>` (repeatable) | no | — | — | Restrict the sensor to changes matching this glob; repeatable |
| `--set <SET>` | no | — | — | Add the sensor to this already-declared signal set |
| `--script <PATH>` | no | — | — | Scaffold an executable stub script at this path (never overwrites) |
<!-- END GENERATED: cli-contract sensor new -->
Append a `[[sensors]]` block to `do-harness.toml` and, with `--set`, add the
name to an existing signal set (which must be declared; a multi-line set array
is refused instead of being reformatted). `--arg` is repeated once per argv
element, program first. `--script` scaffolds an executable stub that fails
until you replace its body, and never overwrites an existing file.

After writing, the command resolves the new entry with the real selection path
(`--set` + `--only <NAME>`); a failure restores the previous file byte for byte
and exits `2`. A name that is already declared, an invalid name, an empty argv,
or a missing signal set is refused before anything is written. `--dry-run`
prints the block without writing.

### `loc`
<!-- BEGIN GENERATED: cli-contract loc -->
`do-harness loc [OPTIONS] [PATH]...`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--dir <DIR>` (repeatable) | no | — | — | Scan directory, relative to workspace root (repeatable or comma-separated) |
| `--ext <EXT>` (repeatable) | no | — | — | Scan extension (repeatable or comma-separated, e.g. rs, ts, tsx) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
| `--warn` | no | — | — | Show only files at or above the 450-line decomposition threshold |
| `--strict` | no | — | — | Fail (exit 1) when any measured file exceeds the 500-line ceiling, or when the resolved scope matches no file at all. This is the gate the `loc` sensor runs; without it the command only reports |
| `--test-globs <GLOB>` (repeatable) | no | — | — | Glob for a file the ceiling does not gate (repeatable or comma-separated). Defaults to the conventional test paths (`tests/**`, `**/tests/**`, `**/*_test.*`, `**/*_tests.*`, `**/tests.*`); pass an empty value to gate every measured file |
| `[PATH]` (repeatable) | no | — | — | Files or directories to measure (default: scan workspace roots) |
<!-- END GENERATED: cli-contract loc -->
Report line-of-code state against the 500-line invariant: one line per file with
`lines/500`, the band (`OK`, `WARN` at or above the 450-line decomposition
threshold, `FAIL` above the ceiling), and the code/test split when an inline
`#[cfg(test)]` module is present.

- `[PATH]...`: Files or directories to measure (default: scan workspace roots).
- `--dir <DIR>`: Scan this directory, relative to the workspace root (repeatable or comma-separated).
- `--ext <EXT>`: Scan this extension (repeatable or comma-separated, e.g. rs, ts, tsx).
- `--warn`: Show only files at or above the decomposition threshold.
- `--strict`: Exit 1 when any measured file exceeds the ceiling, or when the
  resolved scope matches no file at all (the sensor gate).
- `--test-globs <GLOB>`: Files the ceiling does not gate. Defaults to the
  conventional test paths (`tests/**`, `**/tests/**`, `**/*_test.*`,
  `**/*_tests.*`, `**/tests.*`); pass an empty value to gate every measured
  file. A measured test file is reported with the `TEST` band and is never
  counted in `FINDINGS` or in the `--strict` verdict, because the 500-line
  ceiling applies to production sources.
- `--format <Format>`: Output format (`text` or `json`).

A Rust default scope also understands a Cargo workspace: with no explicit scope
the roots come from the root `Cargo.toml`'s `[workspace] members` (a `*` inside
a member path expands to the directories that exist), so a tree whose members
live at the top level (`memory-core/src`, `memory-cli/src`, …) is measured
instead of reporting an empty scan.

Source discovery resolves from four sources, first match winning: the `--dir`
and `--ext` flags, the `[loc]` table, the `loc` sensor's `argv`, then the
workspace `language`. The language defaults are also the `--help` footer:
`rust` scans `src/` and `crates/` for `rs`; `node` and `web` scan `packages/`,
`apps/`, `src/`, `crates/` for `ts`, `tsx`, `js`, `jsx`, `rs`; `generic` scans
the same roots for those plus `py` and `css`, because that is the polyglot pack
and a mixed tree holds Python and stylesheets too.
The `CODE:`/`TEST:` split and item density hints are emitted for Rust files (`*.rs`).
The `loc` *sensor* is what carries the ceiling to other trees, and it must run
the **native gate**: plain `do-harness loc` reports and exits 0, while
`do-harness loc --strict` exits 1 when any scanned file is over the ceiling.
A repository whose sources live somewhere else declares the scope once, in the
`[loc]` table, instead of repeating flags on every invocation:

<!-- example: id=cli_loc_table_toml classification=parser-check-only reason="Sample [loc] table" -->
```toml
[loc]
roots = ["cli", "web", "scripts"]
exts = ["rs", "ts", "py", "css"]
```

The table is optional and both keys are independent: declare only `roots` and
the language's extensions still apply, and declare only `exts` to widen what the
default roots measure. A declared root is a claim that sources live there, so a
`[loc]` scope that matches nothing fails like an explicit `--dir` does; roots
must be repository-relative and may not escape the root or carry `..`.

A configured sensor keeps working unchanged, and its `argv` still overrides the
table:

<!-- example: id=cli_loc_toml classification=parser-check-only reason="Sample loc sensor TOML snippet" -->
```toml
[[sensors]]
name = "loc"
argv = ["do-harness", "loc", "--strict", "--dir", "web,src,crates", "--ext", "rs,ts,tsx"]
when-changed = ["**/*.rs", "web/**/*.ts", "web/**/*.tsx"]
```

Do not wire `scripts/check-loc.sh` here. The shipped script still exists for
adopters who already use it, but it is a POSIX-shell wrapper: on a host whose
only `bash` is the WSL launcher it fails before measuring anything, and
`doctor` reports such a wiring as a helper-portability warning.

`--dir` and `--ext` repeat, or take one comma-separated value. The ceiling is
fixed at 500 lines and the decomposition threshold at 450; `--warn` narrows the
*output* to the band, it does not move either number. A configured `--dir` that
does not exist fails the run (exit 2) rather than reporting an empty, vacuous
green; the default roots stay optional. Generated trees — `node_modules`,
`target`, `dist`, `build`, `coverage`, `vendor`, `.next`, `out`, `.git` — are
always pruned. The text output is `FAIL:`/`WARN:`-bearing rows followed by a
trailing `FINDINGS: <n>`, which stays the ratchet's input; `--format json`
stays one parseable value (no marker line), and `SPAN:`/`CODE:`/`TEST:` hints
are emitted for Rust files only.

The default roots describe *this* workspace's layout (`src/` and `crates/`), not
every repository's. A polyglot tree that keeps its sources in `cli/`, `web/`, or
`scripts/` therefore matches nothing there, and that is a report rather than an
error: the bare command prints `no source files matching …; nothing to measure`
with `FINDINGS: 0` and exits 0, so a query loop and a plain adopter command keep
working. `--strict` is the gate, and a gate that measured no file proves
nothing, so it exits 1 with `loc measured no source files, so the ceiling gate
proved nothing`; scope such a repository with the `[loc]` table, with
`--dir`/`--ext`, or with the sensor `argv` shown above, and the gate becomes
meaningful again.

### `split`
<!-- BEGIN GENERATED: cli-contract split -->
`do-harness split [OPTIONS] <FILE>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<FILE>` | yes | — | — | Source file to decompose |
| `--target <NAME>` | no | — | — | Name the sibling module instead of deriving it from the item |
<!-- END GENERATED: cli-contract split -->
Extract one large top-level item — or an inline `#[cfg(test)]` module — into a
sibling module, emitting the declaration and re-exports so the tree still
compiles. A file already under the ceiling is reported, not modified, and shapes
the tool cannot make compile are refused with a reason.

- `--target <NAME>`: Name the sibling module instead of deriving it from the
  item.
- `--dry-run`: Print the plan without writing files.

### `helpers`
<!-- BEGIN GENERATED: cli-contract helpers -->
`do-harness helpers [OPTIONS] <COMMAND>`

Subcommands: `commitlint`, `deps`, `ci-workflow-costs`, `audit`, `privacy`, `promotions`, `untrusted-ingest`, `repo-links`, `magic-numbers`.
<!-- END GENERATED: cli-contract helpers -->
Run the shipped helper sensors natively (commitlint/deps/audit/magic-numbers).
Pure-Rust subcommands; the commitlint/deps/audit POSIX shell scripts remain as
thin delegating wrappers for backward compatibility, while magic-numbers had no
wrapper contract to preserve and the script is gone.

#### `helpers commitlint`
<!-- BEGIN GENERATED: cli-contract helpers commitlint -->
`do-harness helpers commitlint [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--message <FILE>` | no | — | — | Lint the single subject in FILE (git commit-msg hook) |
| `--count <N>` | no | — | — | History window size (default 1; env: `DO_HARNESS_COMMITLINT_COUNT`) |
| `--range <REV-RANGE>` | no | — | — | Lint every subject in a git rev-list range |
<!-- END GENERATED: cli-contract helpers commitlint -->
Enforce conventional commits with lowercase subjects (commitlint sensor).

#### `helpers deps`
<!-- BEGIN GENERATED: cli-contract helpers deps -->
`do-harness helpers deps [OPTIONS]`
<!-- END GENERATED: cli-contract helpers deps -->
Dependency-direction and cargo-deny gate (deps sensor).

#### `helpers ci-workflow-costs`
<!-- BEGIN GENERATED: cli-contract helpers ci-workflow-costs -->
`do-harness helpers ci-workflow-costs [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--baseline <FILE>` | no | — | — | Baseline metrics dataset (default: `plans/ci-workflow-costs.json` under the workspace root) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
| `--check` | no | — | — | Validate the dataset and print the verdict instead of the report |
<!-- END GENERATED: cli-contract helpers ci-workflow-costs -->
Machine-readable CI workflow cost report and baseline validity check
(ci-workflow-costs sensor). It reads the recorded dataset
(`plans/ci-workflow-costs.json` by default) and computes every number from it,
so it needs no clock, network, runner state, or POSIX shell: `--format json`
serves a caller that parses, and `--check` prints the sensor verdict instead of
the report. A missing or incomplete dataset fails closed, and so does a
negative saving — the projection never hides a broken baseline.

#### `helpers audit`
<!-- BEGIN GENERATED: cli-contract helpers audit -->
`do-harness helpers audit [OPTIONS] [-- <ARGS>...]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `[ARGS]` (repeatable) | no | — | — | Extra arguments passed through to cargo audit |
<!-- END GENERATED: cli-contract helpers audit -->
RustSec advisory scan with retry and advisory-db cache recovery (audit
sensor).

#### `helpers magic-numbers`

<!-- BEGIN GENERATED: cli-contract helpers magic-numbers -->
`do-harness helpers magic-numbers [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--limit <N>` | no | — | — | Findings printed before the count; `0` prints every finding |
<!-- END GENERATED: cli-contract helpers magic-numbers -->
A numeric literal that carries meaning must be a named constant
(magic-numbers sensor). The conventional values (`0`, `1`, `2` and their float
forms) and `const`/`static` initializers are allowed; everything else is a
finding. Findings are reported, not fixed, so a successful scan exits 0 and the
blessed `FINDINGS:` ratchet in `plans/baselines.json` decides. `--limit 0`
prints every finding, and a usage error exits 2 without a `FINDINGS:` line so a
discovery failure never reads as a metric verdict.

#### `helpers privacy`

<!-- BEGIN GENERATED: cli-contract helpers privacy -->
`do-harness helpers privacy [OPTIONS]`
<!-- END GENERATED: cli-contract helpers privacy -->
The shipped templates, the skills tree, and `AGENTS.md` reach every adopter
verbatim, so a contact address in them would republish somebody's details
(privacy sensor). An address under an RFC 2606 reserved domain
(`example.com`, `example.net`, `example.org`, `example.test`, `invalid`,
`localhost`) and a bracketed placeholder such as `<domain>` or `{domain}` are
allowed; anything else is reported as `path:line: real or non-example email
address '<address>' found`. Findings exit 1, a clean scan exits 0 with
`FINDINGS: 0`, and a root that cannot be walked exits 2 without the marker.

#### `helpers promotions`

<!-- BEGIN GENERATED: cli-contract helpers promotions -->
`do-harness helpers promotions [OPTIONS]`
<!-- END GENERATED: cli-contract helpers promotions -->
A promotion decision recorded in an epic and the shipped Cargo defaults are one
fact with two homes, and they drift apart quietly (check-promotions sensor). The
gate is hermetic and decision-agnostic: every `*-promotion` row must resolve to a
`hold` or `promote` verdict, a `hold` must match an off-by-default feature, a
`promote` a default-enabled one, and the AGT decision must stay mirrored in
`plans/invariants.json`. It deliberately does not re-derive GA — that verdict
needs the network and the GA watch exits 0 on every verdict, so the dated live
verdict stays recorded epic evidence. Disagreements print `FAIL:` and exit 1;
a coherent catalog prints `check-promotion-decisions OK.` and exits 0.

#### `helpers untrusted-ingest`

<!-- BEGIN GENERATED: cli-contract helpers untrusted-ingest -->
`do-harness helpers untrusted-ingest [OPTIONS]`
<!-- END GENERATED: cli-contract helpers untrusted-ingest -->
Two skills read attacker-controlled text by design — `pr-triage` and
`issue-to-pr` — and their `SKILL.md` contracts promise that text is never
executed (untrusted-ingest sensor). This gate is the executable half: no ingest
wrapper under `.agents/skills/<skill>/scripts/` may reach a dynamic-execution
sink (`eval`, a command string handed to `bash -c`, `child_process.exec`, or
`spawn` with `shell: true`), and each skill must keep stating the
untrusted-data clause. `evals/` is exempt, because a walkthrough feeds a hostile
payload through the scripts to prove nothing executes. It is a sink lint, not a
taint tracker: it proves the known dangerous sinks are absent from the ingest
surface, which is the honest, checkable claim. Whole-line comments are ignored so
the guides can name the sinks they forbid. `SKIP:` and exit 0 when no ingest
skill is present in the checkout; `FAIL:` lines, `FINDINGS: <n>` and exit 1 on a
violation.

#### `helpers repo-links`

<!-- BEGIN GENERATED: cli-contract helpers repo-links -->
`do-harness helpers repo-links [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--self-test` | no | — | — | Prove both directions over a synthetic tree instead of scanning |
<!-- END GENERATED: cli-contract helpers repo-links -->
The CLI must work in every GitHub repository, so no shipped surface may name
this one where the *current* repository is meant (repo-links sensor). The scan
covers the crate sources outside test modules, the scaffolded templates, and the
release scripts; this project's own documentation, fixtures and test code are out
of scope because they describe or exercise the tool rather than ship as its
behaviour. The tool's own identity links — its docs landing page, the install
line, the issue tracker and a few remediation strings — are allowlisted with a
reason each, and `--self-test` proves both directions hermetically: a leak is
rejected, while test code, an allowlisted identity surface and a surface that
derives the repository from `gh` all pass. A leak prints the line number and
the offending text for every match and exits 1; a clean tree prints
`check-repo-links OK: no shipped surface assumes this repository`.

### `maintenance`
<!-- BEGIN GENERATED: cli-contract maintenance -->
`do-harness maintenance [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--prune-beats <DAYS>` | no | — | — | Delete beats older than this many days (keeps the most recent per task) |
| `--keep-per-task <N>` | no | `20` | — | Minimum most-recent beats kept per task when pruning |
<!-- END GENERATED: cli-contract maintenance -->
Prune unbounded history and compact the local state database.

- `--prune-beats <DAYS>`: Delete beats older than the cutoff, keeping at least
  `--keep-per-task` most-recent beats per task and per workstream scope
  (`branch:<name>`, `task:<id>`, or `global`; task-less beats form their own
  partition).
- `--keep-per-task <N>`: Minimum most-recent beats retained per task/workstream
  when pruning (default 20).

`VACUUM` always runs after the optional prune. Recommended retention: run
`maintenance --prune-beats 30` on a schedule; `skill_eval_runs` history is
retained in full locally (it is small) but CI only uploads the current
`.do-harness/evidence.json` artifact, not the database.

### `cleanup`
<!-- BEGIN GENERATED: cli-contract cleanup -->
`do-harness cleanup [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--worktrees` | no | — | — | Checkout pass: reclaim provably-landed worktree checkouts instead of build output (dry run by default; `--apply` acts on landed work) |
| `--orphans` | no | — | — | Checkout pass: reclaim checkout directories of this repository that the worktree registry no longer lists (dry run by default; `--apply` acts) |
| `--scan-root <PATH>` (repeatable) | no | — | — | `--orphans` only: extra directory to scan for orphaned checkouts (repeatable) |
| `--rescue <PATH>` | no | — | — | `--orphans` only: directory that receives each removed checkout's rescue pack |
| `--apply` | no | — | — | Checkout passes only: act on the reported verdicts |
| `--unmerged-checkouts` | no | — | — | Checkout passes only: also drop the checkouts of clean, local-only branches, keeping every branch ref |
| `--base <REF>` | no | — | — | `--worktrees` only: comparison ref for the landed-work evidence (default `origin/main`) |
| `--keep <N>` | no | — | — | Build cleanup only: retain the N most recently used eligible build trees |
| `--worktree <PATH>` (repeatable) | no | — | — | Build cleanup only: restrict to this worktree (repeatable); default: every linked worktree |
| `--target-dir <PATH>` (repeatable) | no | — | — | Build cleanup only: a redirected build tree to consider alongside `<worktree>/target` |
| `--include-shared` | no | — | — | Build cleanup only: permit a build tree outside the worktree it belongs to |
| `--optimistic` | no | — | — | Build cleanup only: clean even when the merge proof is unavailable (documented risk) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract cleanup -->
Reclaim the build output of worktrees that are provably disposable.

A candidate is a linked worktree — never the main worktree — and it is
reclaimed only when two independent questions both answer yes.

**Was it merged?** The authoritative proof is a merged pull request whose
`headRefOid` equals the worktree's current `HEAD`. That is what a squash merge
needs: `git merge-base --is-ancestor` reports every squash-merged branch as
unmerged. Ancestry and tree equality are local fallbacks, and they only promote
a branch that has no open pull request. A merged PR for the same branch name
with a different head is `proof_stale`; if the merged list came back full, an
older merge for this head may be past the cut, so the verdict is `unproven`
instead of a `proof_stale` claim the query did not establish. A missing or
unauthenticated `gh` is `unproven` and exits `1` rather than downgrading
silently.

The base is the remote's own default branch, resolved locally from
`origin/HEAD` (falling back to `origin/main`, then `origin/master`) rather than
assuming `main`, so the command works in a repository whose default branch is
`master`. It must resolve, and its fetch must be at most seven days old, or the
candidate is `stale_base`.

**Is anything using it?** A dirty worktree (including untracked files), a
`locked` or `prunable` registry entry, a held Cargo build lock, or a live
`cargo`/`rustc`/`rustdoc`/`nextest`/`sccache` process working on the tree
refuses the candidate. The process probe reads both the process's working
directory and its argument list, because cargo runs in the worktree root and
names the build tree in `--out-dir`/`--target-dir` rather than changing into it.
On hosts without a process probe the report says `probe: "lock-only"`, and an
unprobeable tree is `in_use_unknown` unless `--optimistic` accepts the risk.

Reclamation is `cargo clean --target-dir`, then `git worktree remove`, then one
`git worktree prune` for the repository — Cargo's API for its own directory and
git's API for its own registry. `.do-harness/`, the main worktree, and any path
reached through a symlink are never touched.

`git worktree remove` takes the whole checkout with it, so the pass reports what
it removes rather than the build tree alone: `checkout_bytes` is the checkout's
own size and `reclaimed_bytes` is the build tree plus the checkout. A dry run
names the checkout it would remove. A checkout holding files Git ignores outside
its build tree is `ignored_files` and left untouched, because `git status
--porcelain` reports nothing for them while the removal deletes them — the build
tree itself is excluded from that probe, since every repository that writes one
ignores it.

- `--dry-run`: print the plan and write nothing — no state, no evidence, no
  registry update.
- `--format json`: one schema-versioned document with per-candidate worktree,
  branch, head, target directory and size, checkout size, probe, merge proof,
  verdict, reason, reclaimed bytes, and duration. Its header — `schema_version`, `pass`,
  `root`, `generated_at_unix`, `dry_run` — is the same one the two checkout
  passes emit, so every `cleanup --format json` document identifies its pass
  and its mode before a consumer reads a verdict.
- `--keep <N>`: retain the N most recently used eligible build trees; the rest
  are reported as `kept`.
- `--worktree <PATH>`: restrict to the named worktrees (repeatable).
- `--target-dir <PATH>`: a redirected build tree to consider alongside
  `<worktree>/target`; outside the worktree it needs `--include-shared`.
- `--optimistic`: reclaim when the merge proof or the liveness probe is
  unavailable, accepting the documented risk.

The flags belong to one pass. `--keep`, `--worktree`, `--target-dir`,
`--include-shared` and `--optimistic` select build trees, so either checkout
pass rejects them with a usage error (exit `2`) naming the flag and the pass
before it reads the registry or removes anything: silently dropping
`--worktree` would widen a one-checkout request to every eligible checkout.

### `cleanup --worktrees`

Reclaim the *checkouts* of branches whose work already landed — the half the
build-output pass does not cover. A squash merge lands the change but leaves
the linked worktree behind: `git branch --merged` never lists the branch tip,
so nothing removes it. The pass decides from evidence and refuses anything it
cannot prove: the repository's own checkout is never a candidate, a worktree
with uncommitted changes is never removed, the work must be provably landed
(a merged pull request for the head ref, no commits ahead of the base, a tree
identical to the base, or every commit patch-equivalent upstream), removal
never uses `--force`, and the branch ref is kept in every mode. A clean
worktree of a local-only branch (no remote branch, no pull request) is
redundant but is only removed with `--unmerged-checkouts`, because only the
author knows whether the work is abandoned.

- `--worktrees`: select the checkout-reclamation mode.
- `--apply`: act on the reported verdicts; the default is a dry run whose
  report states what was reclaimed and what was kept — the kept entries are
  the inventory of outstanding local work.
- `--unmerged-checkouts`: also drop the checkouts of clean, local-only
  branches, keeping every branch ref.
- `--base <REF>`: comparison ref for the landed-work evidence (default
  `origin/main`); it must resolve, or the pass fails closed.
- `--format json`: the shared envelope — `schema_version`, `pass`
  (`worktrees`), `root`, `generated_at_unix`, `dry_run`, `base` — around a
  `verdicts` array of worktree, branch, action, reason, and the `outcome` an
  `--apply` run recorded. The orphan pass emits the same document with
  `pass: "orphans"`, so one parser reads all three passes.

Exit `0` when the report was produced (a kept or skipped worktree is a
verdict, not an error); `1` when an `--apply` removal failed and every failed
worktree was kept; `2` when the base ref or the worktree registry cannot be
read, or when a build-cleanup flag is supplied.

Exit codes: `0` when every eligible candidate was cleaned — a safety refusal is
not an error; `1` when a candidate was skipped for an error-class reason
(`unproven`, `stale_base`, `registry_unreadable`, `in_use_unknown`) or a
deletion failed; `2` for usage errors such as an unreadable repository or an
unregistered `--worktree`.

### `docs`
<!-- BEGIN GENERATED: cli-contract docs -->
`do-harness docs [OPTIONS] <COMMAND>`

Subcommands: `sync`, `init`, `links`, `examples`, `pins`.
<!-- END GENERATED: cli-contract docs -->
The generated documentation gate. The `docs-sync` sensor runs
`do-harness docs sync --check`, so an adopter on any host measures the same
facts without Python or a POSIX shell; `cargo test` runs the identical function,
and the two can never disagree about what "in sync" means.

#### `docs sync`
<!-- BEGIN GENERATED: cli-contract docs sync -->
`do-harness docs sync [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--check` | no | — | — | Compare and report; the default, and the sensor's mode |
| `--write` | no | — | — | Rewrite the out-of-date blocks in place, then re-verify. Refused while `CI` is set; never inserts or deletes a marker pair |
<!-- END GENERATED: cli-contract docs sync -->
Compare the `cli-commands` index of `README.md`, every `cli-*` region of this
file, and `tests/fixtures/cli-contract.json` against what the Clap definitions
render right now, byte for byte after newline normalization. Exit `0` in sync,
`1` on drift — the report names the file, the region, the first differing line,
and the repair — and `2` on usage: `--write` while `CI` is set, or a contract
that recorded no command paths, which would be a gate that measured nothing.

`--write` rewrites the diffable blocks and re-verifies the whole set; it never
inserts or deletes a marker pair, so a new or retired command needs its markers
added or removed by hand first. `DO_HARNESS_DOCS_WRITE=1` still selects write
mode for the maintenance test that `scripts/docs.py sync --write` launches, so
the legacy entry point keeps working unchanged.

#### `docs init`
<!-- BEGIN GENERATED: cli-contract docs init -->
`do-harness docs init [OPTIONS]`
<!-- END GENERATED: cli-contract docs init -->
Bootstrap the documentation contract for a repository that does not have one.
Every artifact is rendered from the CLI definitions: `docs/cli.md` with the
global-options block and one marker pair per visible command path, the README
`cli-commands` region (appended as a `## Command reference` section when the
README has none), the rendered `tests/fixtures/cli-contract.json`, and a starter
`docs/contracts.toml` with one rule per directory that holds tracked Markdown,
classified by convention and carrying its reason.

Nothing is overwritten: an artifact that already exists is left exactly as it is
and reported as kept, so the command is safe to re-run. The run ends with the
ordinary sync verdict, so an existing `docs/cli.md` whose marker pairs are
incomplete is named — with the region that is missing — instead of mangled.
Exit `0` when the artifacts are in place and the documentation is in sync, `1`
when a structural gap remains, `2` when writing is refused because `CI` is set.

### `release`
<!-- BEGIN GENERATED: cli-contract release -->
`do-harness release [OPTIONS] <COMMAND>`

Subcommands: `status`, `next`, `eligible`, `prepare`, `self-test`, `notes`, `journal`, `recovery`, `scaffold`.
<!-- END GENERATED: cli-contract release -->
Release tooling shipped with the binary: the derivation half (`status`, `next`),
the notes half (`notes`), and the publication half (`journal`, `recovery`), all
offline and hermetic. The derivation reads
git history and the workspace manifest only — the published-tag list arrives as
`--published`, so a caller that reads it from GitHub owns that network I/O and
the command stays reproducible. A check that cannot fail is decoration, so
`self-test` proves every refusal direction.

#### `release status`
<!-- BEGIN GENERATED: cli-contract release status -->
`do-harness release status [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--ref <REV>` | no | `HEAD` | — | Revision to derive from |
| `--published <TAG[,TAG]>` | no | — | — | Tags that have a published release, comma-separated. A basis tag missing from this list derives `bump=pending-release` and proposes no new version. Absent means "not told", which leaves the derivation as it was |
<!-- END GENERATED: cli-contract release status -->
Report the version the repository would release next, as `key=value` lines:
`current`, `basis`, `commits`, `release_worthy`, `breaking`, `feature`, `fix`,
`nonconventional`, `rename_unconfirmed`, `rename_path`, `bump`, and `next`.

`basis` is the highest `vX.Y.Z` tag reachable from `--ref` (default `HEAD`), and
only the commits since it are classified. `bump` is the policy outcome —
`major`, `minor`, `patch`, `none`, `pending`, `pending-release`, or
`held-rename` — and `next` is the version it proposes, which stays `current` for
every outcome that proposes nothing. The policy itself, including the `0.y.z`
and `0.0.x` rules, is in `docs/releasing.md` ("Cutting a release").

`--published <tag[,tag]>` is the list of tags that have a published release. A
basis tag missing from it derives `pending-release` and proposes no new version:
the missing step is finishing that release, not a bump on top of it. The flag is
deliberately an input — absent means "not told", which leaves the derivation
alone, while present-but-empty is the fact "nothing has published".

The run fails closed rather than reporting a plausible number: an unresolvable
`--ref`, a workspace version that is missing, malformed, or behind the newest
tag, and a git query that cannot walk the range all exit 1 with the reason.

#### `release next`
<!-- BEGIN GENERATED: cli-contract release next -->
`do-harness release next [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--ref <REV>` | no | `HEAD` | — | Revision to derive from |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
| `--published <TAG[,TAG]>` | no | — | — | Tags that have a published release, comma-separated |
<!-- END GENERATED: cli-contract release next -->
The same derivation as `status`, in `--format text` (the default) or
`--format json`, for a caller that parses instead of reads. Every field of the
text report is one JSON key; `commits` and `release_worthy` are numbers, the
five flags are booleans, and `rename_path` is the empty string when no
shipped-surface rename is waiting for confirmation.

#### `release eligible`
<!-- BEGIN GENERATED: cli-contract release eligible -->
`do-harness release eligible [OPTIONS] <RELEASE_WORTHY> <BUMP>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<RELEASE_WORTHY>` | yes | — | — | Commits that count toward the batch threshold (`release_worthy` in `release next`) |
| `<BUMP>` | yes | — | — | The derived bump: `major`, `minor`, or `patch` |
| `--force` | no | — | — | Bypass the batch threshold |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract release eligible -->
Answer whether a derived bump clears the batch threshold: `true` or `false` in
`--format text`, one `{"eligible": …}` object in `--format json`. This is the
gate the release workflow asks after `release next` and before it opens a
proposal, so the rule lives beside the derivation instead of in workflow shell.

The threshold is three release-worthy commits, counted as `release_worthy` in
`release next` rather than as total commits, and it is the same for `major`,
`minor`, and `patch`. `--force` bypasses it for a deliberate out-of-band
release; it does not turn a bump that proposes nothing into one.

The gate refuses an input it cannot answer instead of guessing: a count that is
not decimal digits and a bump outside `major`/`minor`/`patch` both exit 1 with
the reason, because `none`, `pending`, `pending-release`, and `held-rename`
propose no version at any count. A leading-dash argument is answered by the
argument parser first and exits 2.

#### `release prepare`
<!-- BEGIN GENERATED: cli-contract release prepare -->
`do-harness release prepare [OPTIONS] <VERSION>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<VERSION>` | yes | — | — | The version to apply (`MAJOR.MINOR.PATCH`) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
| `--no-lock` | no | — | — | Skip the declared lockfile step |
| `--no-man` | no | — | — | Skip the declared generated-artifact step |
<!-- END GENERATED: cli-contract release prepare -->
Apply a version to every file the `[release]` table of `do-harness.toml`
declares — the step a release pull request otherwise performs by hand.

<!-- example: id=cli_release_prepare_toml classification=parser-check-only reason="Reference [release] table for a Rust workspace with npm and SDK artifacts" -->
```toml
[release]

[release.lockfile]
command = ["cargo", "metadata", "--format-version", "1"]

[release.man-page]
# The CLI running prepare still embeds the previous version.
command = ["cargo", "run", "--locked", "-p", "do-harness", "--bin", "do-harness", "--", "man", "man"]

[[release.targets]]
path = "Cargo.toml"
kind = "cargo-workspace-version"

[[release.targets]]
path = "crates/*/Cargo.toml"
kind = "cargo-dependency-version"
keys = ["do-harness-*"]

[[release.targets]]
path = ["README.md", "docs/adoption.md"]
kind = "text-version"
match = "--version v"
```

The seven kinds are closed, so every rewrite has a parser and a test rather than
an arbitrary expression in a config file:

| `kind` | What it rewrites |
| --- | --- |
| `cargo-workspace-version` | `version = "…"` inside `[workspace.package]` |
| `cargo-package-version` | `version = "…"` inside `[package]`, for a single-crate manifest |
| `file-version` | the whole file, for a `VERSION` file adopted as the single source of truth |
| `cargo-dependency-version` | `key = { …, version = "…" }` entries whose key matches `keys` |
| `json-version` | the top-level `"version": "…"`, plus `"<key>": "…"` matching `keys` |
| `python-dunder-version` | `__version__ = "…"` |
| `text-version` | every `<match>X.Y.Z` occurrence, for install snippets |

A `path` is one repository-relative path or glob or a list of them; a glob that
matches **no** file fails the run, because a target nothing matches is a broken
configuration rather than a no-op. `keys` is required by
`cargo-dependency-version`, optional for `json-version`, and refused elsewhere;
`match` is required by `text-version` and refused elsewhere.

`[release.lockfile]` and `[release.man-page]` are the two steps that shell out,
declared as argv (never a shell string). `--no-lock` and `--no-man` skip them.

Three properties are deliberate:

- **A version that does not supersede the current one is refused**, and the
  current one is read back from every target of a version-bearing kind — so a
  tree whose manifests disagree fails with both values named instead of being
  bumped from whichever file was read first.
- **Re-running is a no-op**, so a retried job does not fail on its own work: the
  second run prints `workspace is already at <version>` and exits 0.
- **Writes are atomic and mode-preserving**: each file is rewritten beside itself
  and moved into place with its original permissions, so a manifest never
  silently becomes owner-only.

`--dry-run` (a global flag) reports `would apply <version> (was <previous>)` and
the files that would change, without writing anything. A malformed version, a
missing `[release]` table, a target that matches nothing, and a declared step
that fails all exit 1 with the reason; a malformed `[release]` table is a
configuration error (exit 2).

#### `release self-test`
<!-- BEGIN GENERATED: cli-contract release self-test -->
`do-harness release self-test [OPTIONS]`
<!-- END GENERATED: cli-contract release self-test -->
Pin the release policy with proofs that can fail: the bump table, the merge and
rename rules, the pending-release gate, the batch threshold, the version guard,
and the sweep's ownership boundary. Each proof asserts the answer the policy must
give *and* the refusal it must give, so a rule that disappears fails here instead
of being reported as a quiet default.

It runs against scratch repositories under the system temporary directory: no
network, no `cargo`, and nothing written to the repository you run it in, which is
what lets an adopter run `do-harness release self-test` in their own checkout to
prove the policy this binary ships still answers their history. This is the
`release-manager` sensor, and it is why the policy needed no shell successor.

#### `docs links`
<!-- BEGIN GENERATED: cli-contract docs links -->
`do-harness docs links [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--contracts <FILE>` | no | — | — | Policy file (default: `docs/contracts.toml`) |
| `--mode <MODE>` | no | `local` | `local`, `ci` | Discovery mode: `local` also reads non-ignored untracked files, `ci` reads the index only |
<!-- END GENERATED: cli-contract docs links -->
Check every local link and `#anchor` of the documents `docs/contracts.toml`
classifies as `maintained`, plus the `canonical_alias` documents: a target must
exist, a fragment must match a heading slug or an explicit HTML `name`/`id` in
the target, and a path may not escape the repository root. External URLs are
skipped — `http(s)://`, `mailto:`, `tel:`, `ftp://`, `data:`, protocol-relative
`//`, and site-absolute `/` — except same-repository `GitHub` `blob`/`raw`
links, which are normalized to local paths and checked.

Anchors are `github-slugger` parity: the slug table, the duplicate suffixing,
and the `pulldown-cmark` heading text all match what `GitHub` renders, so a
documented `#anchor` means the same thing here and in the rendered page. The
report is the reference implementation's wording at its own line numbers —
a link is named on the line it starts on. Exit `0` when every target and anchor
resolves, `1` on findings, and `2` when the policy cannot be trusted: a missing
or unparsable `--contracts` file, a contradicting rule, an unclassified
document, or an empty maintained inventory.

#### `docs examples`
<!-- BEGIN GENERATED: cli-contract docs examples -->
`do-harness docs examples [OPTIONS]`
<!-- END GENERATED: cli-contract docs examples -->
Verify every documented example in the maintained inventory. A fenced block is
an example only when an `<!-- example: … -->` marker sits directly above it,
and the marker's classification is the contract: `executable` runs the fixture
`tests/fixtures/docs-examples/manifest.toml` names, `parser-check-only` must
parse as TOML or JSON, and `illustrative`/`historical` must state a `reason`.
A CLI or config fence with no marker is a finding — an unclassified command is
documentation nobody checks.

An executable fixture is a scripted scenario: setup steps (`git_init`,
`cargo_toml_scaffold`, `generic_init`, `custom_sensor_config`), the commands
with their expected exit codes, and the files the run must leave behind. Each
fixture runs in its own temporary directory with its own `HOME`, through the
binary that is executing the check, so a documented `init` or `task add` can
never touch the checkout it is verifying. A fixture declaring `platforms` runs
only there and prints an announced skip elsewhere.

#### `docs pins`
<!-- BEGIN GENERATED: cli-contract docs pins -->
`do-harness docs pins [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--contracts <FILE>` | no | — | — | Policy file (default: `docs/contracts.toml`) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract docs pins -->
Check that every documented install pin matches the workspace version.

The policy is the `[pins]` table of `docs/contracts.toml`: each declared document
is scanned for install snippets (`--version v…`), and every pin must equal
`[workspace.package].version`. Prose and historical transcripts are not install
instructions, which is why `docs/releasing.md` is absent from the policy rather
than special-cased. A missing `[pins]` table, or one naming no readable
document, is a usage error — a pin check that matches nothing cannot fail.

### `invariants`
<!-- BEGIN GENERATED: cli-contract invariants -->
`do-harness invariants [OPTIONS] <COMMAND>`

Subcommands: `check`.
<!-- END GENERATED: cli-contract invariants -->
The decision-record gate. Architecture rules live in `plans/invariants.json` as
machine-readable decision headers, and this command makes the record answer for
itself instead of relying on a reader's memory.

#### `invariants check`
<!-- BEGIN GENERATED: cli-contract invariants check -->
`do-harness invariants check [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract invariants check -->
Verify every header in `plans/invariants.json`: `invariant`, `rationale`,
`sensor`, and `category` must be non-empty strings, no two entries may repeat
the same `invariant` text, and every `…/scripts/<name>.sh|.py` path a `sensor`
field names must exist, resolved from the workspace root — both `scripts/x.sh`
and `.agents/skills/<skill>/scripts/y.py` are legitimate references, and a path
containing `..` is not checked.

The report is `FAIL: <message>` per finding and
`check-invariants OK: <n> decision header(s) verified.` when the record holds.
It deliberately does not re-derive whether a decision is still *true*: that is
the owning epic's reviewed evidence, not something a hermetic read can answer.
Exit `0` for a verified record, `1` for findings, and `2` on usage.

#### `release notes`
<!-- BEGIN GENERATED: cli-contract release notes -->
`do-harness release notes [OPTIONS] <COMMAND>`

Subcommands: `compose`, `check`, `seed`, `self-test`.
<!-- END GENERATED: cli-contract release notes -->
Compose, validate, and seed the GitHub Release body.

#### `release notes compose`
<!-- BEGIN GENERATED: cli-contract release notes compose -->
`do-harness release notes compose [OPTIONS] --tag <TAG> --generated <FILE> --out <FILE>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--tag <TAG>` | yes | — | — | Release tag (e.g. `v1.2.3`) |
| `--generated <FILE>` | yes | — | — | `GitHub`'s generated release notes for the range |
| `--out <FILE>` | yes | — | — | Composed output file |
| `--curated <FILE>` | no | — | — | Curated header (default: `docs/releases/<tag>.md`, then `.github/release-notes-template.md`, then the embedded template) |
| `--impact <FILE>` | no | — | — | Consumer Impact Matrix section, heading included |
| `--artifacts <FILE>` | no | — | — | Artifact-version rows as a JSON array of `{ "name": ..., "version": ... }` |
<!-- END GENERATED: cli-contract release notes compose -->
A curated header followed by the Consumer Impact Matrix, the artifact-version
table, and the merged pull requests since the previous tag, regrouped by the
conventional-commit type in each pull request title (the commitlint sensor
enforces those subjects, so they are the grouping that actually exists). A
bullet carrying `!` is listed under "Breaking changes" instead of its type
section, so no entry appears twice, and composition fails if the regrouped
list does not keep every bullet it was given. The header is `--curated`, else
`docs/releases/<tag>.md`, else `.github/release-notes-template.md`, with
`{{TAG}}`/`{{VERSION}}` substituted. Artifact rows come from a JSON array of
`{name, version}` objects; a row without `version` records `not declared`.

#### `release notes check`
<!-- BEGIN GENERATED: cli-contract release notes check -->
`do-harness release notes check [OPTIONS] --tag <TAG> --file <FILE>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--tag <TAG>` | yes | — | — | Release tag (e.g. `v1.2.3`) |
| `--file <FILE>` | yes | — | — | Composed release notes to validate |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract release notes check -->
Fail unless the body carries the sections a reader needs: Breaking changes,
Install, Verify the download, Consumer Impact (with the fixed table header and
at least one data row), Artifacts, and Changes — each present and non-empty,
with no unsubstituted placeholder and the version named before the change
list. Every problem is reported, not just the first.

#### `release notes seed`
<!-- BEGIN GENERATED: cli-contract release notes seed -->
`do-harness release notes seed [OPTIONS] <TAG> [FILE]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<TAG>` | yes | — | — | Release tag (e.g. `v1.2.3`) |
| `[FILE]` | no | — | — | Stub destination (default: `docs/releases/<tag>.md`) |
<!-- END GENERATED: cli-contract release notes seed -->
Write the curated-header stub for one release — a byte-identical copy of the
template, so an untouched stub publishes exactly the body the template alone
would. Never overwrites: an edit made while the release pull request is open
outranks a re-run. The tag must be plain `vMAJOR.MINOR.PATCH`; pre-release and
build metadata are refused without writing anything.

#### `release notes self-test`
<!-- BEGIN GENERATED: cli-contract release notes self-test -->
`do-harness release notes self-test [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract release notes self-test -->
Hermetic can-fail proofs: a compliant composed body passes the check, the
Consumer Impact matrix sits before the change list, the regrouping keeps every
bullet and files breaking changes and contributors apart, `seed` is
byte-identical and never overwrites, and the negative controls prove a bare
generated dump, an unsubstituted placeholder, and a missing matrix are each
rejected with the reason named.

#### `release journal`
<!-- BEGIN GENERATED: cli-contract release journal -->
`do-harness release journal [OPTIONS] <COMMAND>`

Subcommands: `record`, `check`.
<!-- END GENERATED: cli-contract release journal -->
The publication journal: one versioned record per release attempt, scoped to the
repository, the tag, the resolved release commit, the workflow run, and the
attempt. A failed run can leave crates.io, the `GitHub` Release, and npm at
different stages, and the completion receipt only answers whether the whole
release finished; the journal is the middle — what was attempted, what was
observed, and what is still open.

The contract is deliberately strict, because the run that writes it is also the
run that failed. `schema_version` is `1` and a reader refuses any other value.
Unknown fields, a journal past 96 KiB, more than one record per stage, stages out
of publication order, more than 12 `expected`/`digests`/`evidence` entries, a
value past 200 characters, a malformed commit, tag, repository, or digest, and a
timestamp that is not RFC 3339 UTC are all refused with the field named. A
`verified` stage must carry evidence or a digest, and a `failed` or `skipped`
stage must carry a reason. Publication order is enforced in both directions: a
verified stage may not follow one that is not verified or skipped, and a verified
stage is never downgraded by a later record.

The journal is evidence of intent, never of fact, so it never authorizes a
publication by itself — `release recovery` reconciles it against remote state.
A `dry-run` mode is part of the scope rather than a footnote, which is what keeps
a pipeline that published nothing from claiming completion.

#### `release journal record`
<!-- BEGIN GENERATED: cli-contract release journal record -->
`do-harness release journal record [OPTIONS] --file <FILE> --stage <STAGE> --status <STATUS>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--file <FILE>` | yes | — | — | Journal file to create or update |
| `--stage <STAGE>` | yes | — | `preflight`, `build`, `tag-verification`, `crate-publication`, `registry-check`, `release-assets`, `npm-platform`, `npm-meta`, `consumer-check`, `receipt` | The stage this record describes |
| `--status <STATUS>` | yes | — | `pending`, `verified`, `failed`, `skipped`, `unknown` | What the run observed about the stage |
| `--repository <OWNER/REPO>` | no | — | — | `owner/repo` the release belongs to. Required when the journal is new; a different value than the existing journal carries is refused |
| `--tag <TAG>` | no | — | — | Release tag. Required when the journal is new |
| `--sha <SHA>` | no | — | — | Resolved release commit. Required when the journal is new |
| `--run <ID>` | no | — | — | Workflow run that recorded the journal |
| `--attempt <N>` | no | — | — | Attempt number within that run (default: 1 for a new journal, the recorded attempt for an existing one) |
| `--mode <MODE>` | no | — | `tagged`, `candidate`, `recovery`, `dry-run` | How the run was triggered. Required when the journal is new: a dry run is a mode, never a footnote |
| `--expected <KEY=VALUE>` (repeatable) | no | — | — | An identity the stage is expected to produce, as `KEY=VALUE`. Repeatable, bounded to 12 per stage |
| `--digest <ARTIFACT=DIGEST>` (repeatable) | no | — | — | A digest the stage produced, as `ARTIFACT=SHA256`. Repeatable, bounded to 12 per stage |
| `--evidence <KEY=VALUE>` (repeatable) | no | — | — | What the stage observed, as `KEY=VALUE`. Repeatable |
| `--reason <TEXT>` | no | — | — | Why the stage failed or was skipped; secrets are redacted |
| `--started-at <TIMESTAMP>` | no | — | — | When the stage started, RFC 3339 UTC |
| `--finished-at <TIMESTAMP>` | no | — | — | When the stage ended, RFC 3339 UTC |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract release journal record -->
Record one stage, creating the journal when the file does not exist yet. The
first record needs `--repository`, `--tag`, `--sha`, and `--mode`; later records
inherit them from the file, and a flag that disagrees with the recorded scope is
refused rather than silently rewriting which release attempt the journal
describes. `--attempt` defaults to `1` for a new journal and to the recorded
attempt otherwise.

`--expected`, `--digest`, and `--evidence` take repeatable `KEY=VALUE` entries —
the identities the stage is expected to produce, the digests it produced, and
what it observed — bounded to 12 per stage. `--reason` is required for a failed
or skipped stage and is redacted before it is written: a `ghp_`/`npm_`/`Bearer`
style credential, or an unbroken 32-character-and-longer body, becomes
`[redacted]`, while the commit or digest the reason names survives. The global
`--dry-run` prints the merged summary and writes nothing.

#### `release journal check`
<!-- BEGIN GENERATED: cli-contract release journal check -->
`do-harness release journal check [OPTIONS] --file <FILE>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--file <FILE>` | yes | — | — | Journal file to validate |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format: `json` prints the whole journal |
<!-- END GENERATED: cli-contract release journal check -->
Validate a journal against the whole contract and print its summary: the scope,
the recorded and verified stage counts, and the first stage in publication order
that is not verified. It reads one file and touches nothing else, so it is what a
recovery run starts with when it needs to know whether the artifact it fetched is
the journal it expected. `--format json` prints the journal itself.

#### `release recovery`
<!-- BEGIN GENERATED: cli-contract release recovery -->
`do-harness release recovery [OPTIONS] --journal <FILE> --observed <FILE>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--journal <FILE>` | yes | — | — | The journal the run recorded. A path that does not exist means "no journal data", which reads as unknown rather than as proof |
| `--observed <FILE>` | yes | — | — | The authoritative remote state, as one JSON observation |
| `--max-attempts <N>` | no | `3` | — | Attempt bound a retry proposal may not exceed |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract release recovery -->
Reconcile a journal against the remote state a caller observed, read-only, and
print what a rerun should do. The observation is one JSON file the caller
collects from the authoritative sources — the tag ref, the `GitHub` Release and
its assets, the crate registry, the npm registry, and the commit statuses — which
is why this command never touches the network and a test can compare exact
fixtures.

Each stage reconciles to `confirmed`, `pending`, `failed`, `conflict`, `unknown`,
or `skipped`, and the report names `first_unverified`, a `decision`, and whether a
retry is allowed. The refusals are the point: a tag that points at a commit other
than the journal's release commit, a registry version that differs from the
expected one, an asset digest that does not match, a mutable release whose assets
therefore prove nothing, and a completion receipt bound to another commit each
stop the recovery with exit `1`. A missing journal is not an error — every stage
is then unknown — while a malformed one is refused rather than trusted.

`decision` is `complete` only when every stage is proved and the receipt names
this release commit; `retry` only when the first unverified stage is merely
invisible and attempts remain under `--max-attempts`, which is the bounded retry
a registry's delayed visibility needs; `forward-fix` when a stage failed or the
attempt bound is spent; and `stop` for a contradiction or a stage nothing proves.
`authorizes_publication` is always `false`: a journal never authorizes a
publication, and the run that repairs a release still publishes through the
ordinary pipeline.

#### `release scaffold`
<!-- BEGIN GENERATED: cli-contract release scaffold -->
`do-harness release scaffold [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--force` | no | — | — | Overwrite a file whose content differs from the generated one. Without it an existing file is reported and left alone |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
| `--version-source <KIND>` | no | — | — | The `[release]` kind that holds the version, when detection finds more than one source |
| `--target <TRIPLE>` (repeatable) | no | — | — | A build target, repeated to replace the recommended set |
| `--publish <DEST>` (repeatable) | no | — | — | A publish destination (`github-release`, `crates-io`, `npm`, `pypi`), repeated to replace the detected set |
| `--self-test` | no | — | — | Hermetic can-fail proofs for detection, rendering, and the write rules. Nothing touches the network or the checkout |
<!-- END GENERATED: cli-contract release scaffold -->
Generate this repository's release workflow from its own characteristics, the
adoption #916 records as a manual copy-and-adapt job: the version source, the
build targets, the publish destinations, the CLI bootstrap, and the consumer
groups each need a decision, and each one is easy to get wrong silently.

The command reads the checkout instead of asking:

| Detected fact | Where it comes from |
| --- | --- |
| Version source | `[workspace.package].version`, `[package].version`, a `VERSION` file, a `package.json` `version`, or a Python `__version__` |
| Ecosystem | `Cargo.toml`, `package.json`, `pyproject.toml`, or `setup.py` |
| Build targets | The five recommended Cargo triples, or `wasm32-unknown-unknown` when a manifest declares a `cdylib` |
| Publish destinations | A publishable `[package]` (crates.io), a `package.json` without `"private": true` (npm), a Python project (PyPI), plus the `GitHub` Release every release publishes |

More than one version-bearing file is normal and is not an error: the first in
that table wins, every other one is reported as `also detected`, and
`--version-source` overrides the choice. `--target` and `--publish` replace the
detected matrix and destinations the same way.

Four files are rendered into the current repository:

- `.github/workflows/release.yml` — a `v*.*.*` tag builds the matrix, packages
  the artifacts, and then publishes them, with every publish job waiting on the
  builds whose artifacts it uploads. The workflow carries the reliability chain
  (#682): a preflight job records the run's scope in a release journal
  (`release journal record`, uploaded with `always()` so the partial record
  survives the failure it describes), a crates.io publication waits until the
  sparse index serves the version before anything downstream treats it as
  published, the `GitHub` Release waits on that registry check, a
  `consumer-check` job installs what was published (a scratch `cargo add` +
  `cargo fetch` for crates.io, `gh release download` for the Release, `npm
  pack` and `pip download` for the other channels), and a `receipt` job — the
  only job with `statuses: write` — records the concluded stages in the journal
  and posts the `release/verified/<tag>` commit status. The `needs` graph is the
  proof ordering: a partial publication skips the receipt, and no generated
  step ever tags or merges; the npm stages are recorded as `skipped` for an
  adopter that publishes no npm packages, so `release recovery` reads the whole
  chain. Neither workflow creates a tag, and neither merges the release PR:
  a workflow that tags its own merge can loop, and the merge is the one step
  the automation cannot take for itself.
- `.github/workflows/auto-release.yml` — a push to `main` derives the next
  version with `release next`, applies the batch threshold with `release
  eligible`, applies it with `release prepare`, and opens the bump pull request.
  It installs the released binary first, which is what answers #916's bootstrap
  problem: a repository that does not already use the harness does not have to
  build it from source.
- `plans/release-workflow.md` — the runbook for both files: what to pin, which
  secrets to hold, how a tag becomes a release, and what the generator
  deliberately left out.
- `do-harness.toml` — the `[release]` table, created when the policy file is
  absent, appended when it exists without one, and left untouched when it
  already declares one.

Three properties are deliberate:

- **Nothing names this repository.** Every identity is a `github.repository`,
  `github.ref_name`, or `github.event.repository.name` expression evaluated at
  run time, so one generator is correct in every adopter; the single exception is
  the install line, which has to name the tool it fetches.
- **An existing file is reported, never replaced.** These files are meant to be
  edited, so a second run prints `unchanged` for identical content and `skipped`
  for edited content, and `--force` is what replaces one. `--dry-run` reports the
  same plan and writes nothing.
- **The policy is not restated.** The generated workflow calls `release next`,
  `release eligible`, and `release prepare` instead of re-implementing the bump
  table and the batch threshold in YAML, so an adopter inherits the rules rather
  than a copy that can drift.

The workflows pin actions to tags, because a generator that runs offline cannot
resolve a commit SHA. The runbook makes pinning step one, and `verify --only
action-pins` reports every reference that is still a tag.

Nothing is inferred for the consumer impact matrix: which consumers a change
reaches is a property of the adopter. `--self-test` proves detection, rendering,
and the write rules hermetically in any repository.

### `compliance`
<!-- BEGIN GENERATED: cli-contract compliance -->
`do-harness compliance [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--framework <FRAMEWORK>` | no | — | — | Filter framework (owasp, nist, eu, soc; hyphenated ids accepted) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract compliance -->
Compliance mapping to OWASP Agentic Top 10, NIST AI RMF, EU AI Act, and SOC 2.

- `--framework <FRAMEWORK>`: Filter framework (`owasp`, `nist`, `eu`, `soc`).
- `--format <Format>`: Output format (`text` or `json`).

### `audit-chain`
<!-- BEGIN GENERATED: cli-contract audit-chain -->
`do-harness audit-chain [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract audit-chain -->
Verify event hash chain integrity in `.do-harness/agent_state.db`.

- `--format <Format>`: Output format (`text` or `json`).

### `dora`
<!-- BEGIN GENERATED: cli-contract dora -->
`do-harness dora [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--days <DAYS>` | no | — | — | Rolling window in days (overrides the pinned policy for this run) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
| `--record` | no | — | — | Persist the snapshot into the state database |
| `--source <SOURCE>` | no | `git` | `git`, `gh` | Where the numbers come from |
| `--now <UNIX_SECONDS>` | no | — | — | Measurement clock as Unix seconds (default: system clock) |
<!-- END GENERATED: cli-contract dora -->
Derive the five DORA deployment metrics — deployment frequency, lead time for
changes, change failure rate, deployment rework rate, and time to restore
service — from git history.
Every number is **derived from persisted history and the pinned policy in
`plans/dora.json`**, never judged: the same input yields byte-identical output,
and each snapshot carries its own derivation manifest (resolved window, ref
ranges scanned, revert predicate, percentile method, incidents) so a number can
never be read without its provenance. Read-only apart from an optional snapshot
row.

- `--days <DAYS>`: Rolling window in days (overrides `window_days` in the
  policy for this run only; the file is never rewritten).
- `--format <Format>`: Output format (`text` or `json`).
- `--record`: Persist the snapshot into `.do-harness/agent_state.db`
  (`dora_snapshots`).
- `--source <git\|gh>`: `git` (default) is hermetic and offline; `gh` adds an
  opt-in GitHub enrichment object (release-run reconciliation plus PR-open →
  merge lead time) and is never used in CI, hooks, or a sensor argv.
- `--now <UNIX_SECONDS>`: Inject the measurement clock so runs are reproducible.

`policy_fingerprint` is `sha256:` + the digest of the raw `plans/dora.json`
bytes, and `plans/dora.json` is declared as the `dora` sensor's
`coverage-inputs`, so editing a threshold makes prior DORA evidence `stale`
(reason `policy_changed`) instead of silently re-scoring the same history.

Exit `0` when no threshold is breached, `1` when at least one is (the breach
count travels in the `FINDINGS:` marker for the blessed ratchet), and `2` for a
usage/config/discovery problem — including a shallow clone whose ranges cannot
be resolved. A collector that cannot read git history never reads as healthy.

### `sync`
<!-- BEGIN GENERATED: cli-contract sync -->
`do-harness sync [OPTIONS]`

Aliases: `latest-main`.

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--switch` | no | — | — | Check out `main` first when the current branch is clean |
| `--read-only` | no | — | — | Query the advertised `origin/main` without fetching or switching |
| `--reset-diverged` | no | — | — | Back up and hard-reset a diverged `main` onto `origin/main` (implies switching to `main`; refuses a dirty worktree) |
| `--status` | no | — | — | Include verification evidence freshness (no sensors run) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract sync -->
Refresh `origin/main` and reconcile the local `main` branch without leaving the
deterministic path for routine baseline work.

The default fetches `origin/main` with the same refspec as the harness
`latest-main.sh` helper and fast-forwards a clean `main` only when it is strictly
behind. `--switch` checks out `main` first (uncommitted changes to tracked files
are refused, never stashed; unrelated untracked files are left alone);
`--read-only` (and the global `--dry-run`) queries `git ls-remote` without
writing refs; `--reset-diverged` creates `backup/main-pre-sync-<sha>` and
hard-resets a clean, diverged `main`. `--status` embeds `verification` evidence
freshness without running sensors.

Exit `0` when the fetch or reconciliation completed, `1` when a dirty or diverged
checkout was refused (nothing was touched: a refused `--switch` stays on the
branch it found), and `2` for a git, remote, or config failure. JSON reports
`state` (`up_to_date`, `synced`, `switched`, `fetched`, `read_only`,
`refused_dirty`, `refused_diverged`), `advertised`, `head`, `ahead`/`behind`,
`clean` (staged/unstaged tracked changes only), `untracked`, `switched`,
`fast_forwarded`, `reset`, `aligned`, and the optional `previous_branch`,
`backup_ref`, `local_commits`, and `verification` fields.

### `pr`
<!-- BEGIN GENERATED: cli-contract pr -->
`do-harness pr [OPTIONS] <COMMAND>`

Subcommands: `no-effect`, `review`, `ready`, `approve-runs`, `checks`, `waivers`, `disposition`, `findings`, `sweep`, `explain`, `update-base`.
<!-- END GENERATED: cli-contract pr -->
Deterministic PR analysis: every subcommand works in any git repository without harness initialization. Pick the subcommand that answers your question. Everything here is read-only with respect to the pull request — no subcommand writes a comment, a label, or a merge — and reaches GitHub only through `gh`. The one local exception is `pr no-effect`, which prefetches the commits its proof needs (see below); `--no-fetch` turns that off.

### `pr no-effect`
<!-- BEGIN GENERATED: cli-contract pr no-effect -->
`do-harness pr no-effect [OPTIONS] [PR]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `[PR]` | no | — | — | Pull request number; resolves base and head through `gh` |
| `--base <REV>` | no | — | — | Base revision (local mode; requires --head) |
| `--head <REV>` | no | — | — | Head revision (local mode; requires --base) |
| `--no-fetch` | no | — | — | Do not fetch the commits the proof needs |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract pr no-effect -->
Report two distinct measurements for a pull request or revision range. Works in
any git repository without harness initialization, and never writes to the pull
request; it does fetch the commits its proof needs, which is the one local write
it makes.

- `effective_change` (historical branch change, `method: "git"`): whether the
  merge-base..head diff is nonempty. This is what the branch changed since it
  forked; it is not proof that merging would change the target.
- `merge_impact` (prospective): the verdict from `git merge-tree --write-tree`,
  which models the clean merge of the head into the *current* base without
  touching the worktree, index, branches, or checkout. `NO_TREE_EFFECT` means
  the merge result tree equals the base tree, `TREE_EFFECT` means it differs,
  and `UNKNOWN` means no clean merge could be modelled (conflict, unresolved
  revision, Git older than 2.38). The report carries the resolved `base_sha`
  and `head_sha`, `result_tree`, `evidence`, `method`, warnings, and a `reason`
  for `UNKNOWN`.

`closure_recommendation` is `true` only for `NO_TREE_EFFECT` on a verified
base. `UNKNOWN`, an unverified base, and an API file-count of zero without merge
proof never recommend closure; an unverifiable PR base is downgraded to
`UNKNOWN` rather than reported as `NO_TREE_EFFECT`. The command itself never closes,
comments on, or merges a pull request; that remains a separately authorized
action. Tree no-effect is also not semantic equivalence and not proof that a
PR discussion or audit trail lacks value.

- `<PR>`: Pull request number; base and head are resolved through `gh`.
- `--base <REV> --head <REV>`: Local mode without GitHub.
- `--format <Format>`: Output format (`text` or `json`).

In PR mode the current base is verified against GitHub's `baseRefOid`. When that
commit is known but absent locally, the verdict is `UNKNOWN` with a
`git fetch origin <base>` remediation; a stale `origin/<base>` is never
substituted for a known current base, and it is used only as a labelled fallback
when GitHub supplies no OID (`base_verified: false`). The clone must also
resolve the head for merge-impact analysis; the older compare-API file count
only feeds the historical `effective_change` field with
`"method": "compare-api"` and can never recommend closure.

#### Prefetching the commits a proof needs

In a fresh or shallow clone the proof often has nothing to compare, so the
verdict is `UNKNOWN`. PR mode therefore prefetches exactly what the proof needs,
at most once per ref and within a bounded wait:

- `git fetch --no-tags origin +refs/pull/<N>/head:refs/remotes/pr-triage/<N>`
- `git fetch --no-tags origin <baseRefOid>`

Only `refs/remotes/pr-triage/*` is written. The worktree, the index, the
checked-out branch, and `HEAD` are never touched: no `checkout`, no `switch`, no
branch or tag is created or moved. That matters because this runs inside a path
that can close a pull request, so a fetch able to move a ref a local branch
points at would make the proof describe something other than the reviewed commit.

Availability is not enough, and this is the part that is easy to get wrong. A
shallow clone carries a graft at its tip, so an object fetched by id arrives as
its own root and git sees two unrelated histories
(`fatal: refusing to merge unrelated histories`). The common production shape is
exactly this: the clone sits on the base tip, the pull request forked from a
commit below it, and the head is fetched into a grafted history. When the pair is
not connected, the prefetch deepens the history — a finite number of attempts
(`DEEPEN_INCREMENT` commits each, compounding) — until a merge base exists. It
never converts a shallow clone into a full one, and gives up rather than walking
forever, because an unrelated history never connects.

The prefetch runs in `--dry-run` too: a dry run that cannot prove anything is a
vacuous gate. `--no-fetch` disables it and reproduces the older behaviour —
`UNKNOWN` with the exact command to run — which is the honest escape hatch when
the clone must not be modified. `DO_HARNESS_FETCH_TIMEOUT_SECS` overrides the
per-fetch bound in whole seconds; a value that is not a positive integer falls
back to the default rather than removing the bound.

After a successful fetch the base is read again and must be unchanged. A base
that moved mid-fetch yields `UNKNOWN` with `"evidence": "base-moved"` and never a
merge-impact verdict or a closure recommendation, because a proof prepared
against one base says nothing about the next. No fetch failure is ever a pass: an
unreachable remote, an unknown ref, or a timeout all leave the verdict `UNKNOWN`
and put the exact `git fetch` to run in `merge_impact.warnings`.

The JSON contract is `schema_version: 2`; version 1 carried only
`effective_change` and `method`, which keep their original meaning. Exit `0`
when an analysis was produced (including an `UNKNOWN` merge-impact verdict),
`1` when the analysis itself cannot run, and `2` for invalid arguments. An
analysis error is never reported as `no-effect`.

### `pr review`
<!-- BEGIN GENERATED: cli-contract pr review -->
`do-harness pr review [OPTIONS] [PR]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `[PR]` | no | — | — | Pull request number; resolves base and head through `gh` |
| `--base <REV>` | no | — | — | Base revision (local mode; requires --head) |
| `--head <REV>` | no | — | — | Head revision (local mode; requires --base) |
| `--recompute` | no | — | — | Ignore the cached report and recompute from scratch |
| `--view <VIEW>` | no | `audit` | `audit`, `agent` | Review payload view |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract pr review -->
Emit the semantic residual for a pull request or revision range: the changed
hunks (units) that evidence could not prove or exempt, with minimal context,
plus the audit list of policy-exempt units (`exempt`), proven units (`skipped`),
and any untrusted `false_proven` claims. Works in any git repository without
harness initialization.

The report also carries `merge_impact`, computed against the current base with
`git merge-tree --write-tree` (report schema version 5). It is a pre-model gate,
never a model call: when the verdict is `NO_TREE_EFFECT`, the agent view omits
the residual payload entirely while keeping the verdict, base/head SHAs, method,
and evidence in the envelope, so a proven redundant PR costs no review tokens.
`UNKNOWN` never omits content. The gate does not change policy-exempt or
review-required semantics and never closes a pull request.

Proof and exemption rules are driven by `.github/pr-gate.toml`, read **at the
merge-base revision only** (never the PR head):

<!-- example: id=cli_pr_gate_toml classification=parser-check-only reason="PR gate policy configuration snippet" -->
```toml
[proof]
mechanical = ["**/Cargo.lock", "docs/generated/**"]
behavioral = ["crates/**", "src/**"]
```

A unit is moved to `exempt` when all its changed paths (including both rename
endpoints) match a `mechanical` glob and no `behavioral` or protected glob.
Structural changes (rename-only or mode-only) remain `residual` unless covered
by a policy exemption or proved by a validator. Behavioral matches always stay
residual; a mechanical claim contradicted by a behavioral rule or protected
path is revoked, kept residual, and recorded in `false_proven`. Absent,
malformed, or partially invalid policy — including invalid globs — proves
nothing and adds a warning.

- `<PR>`: Pull request number; base and head are resolved through `gh`,
  falling back to `gh pr diff` when the clone cannot resolve them. As in
  `pr no-effect`, `origin/<base>` is preferred over a stale local branch of the
  same name; when the clone resolves the revisions, the report's `merge_base`
  names the commit the residual was computed against and is part of the cache
  key. Under the `gh pr diff` fallback `merge_base` is only the base branch name
  and the report is not cached (`cacheable: false`), so use the commit form when
  the report must pin the comparison.
- `--base <REV> --head <REV>`: Local mode without GitHub.
- `--recompute`: Ignore the cached report and recompute from scratch.
- `--view <VIEW>`: Payload view (`audit` or `agent`, default `audit`). In `agent`
  view, JSON output emits a compact envelope that carries review-required units
  and exemption identities while omitting full lines for exempt and skipped
  changes; it compares the structured residual with an equivalently enveloped
  raw-diff representation and selects the smaller complete payload. A
  `NO_TREE_EFFECT` merge emits an empty review-required payload with the
  classification retained.
- `--format <Format>`: Output format (`text` or `json`).

Exit `0` when a report is produced (even with a full residual), `1` when the
revisions or diff cannot be resolved, and `2` for invalid arguments. The only
write is a best-effort cache under the repository git directory; the command
never writes into the work tree.

JSON reports also carry `measurement`: `t_raw` (unified-diff bytes), `t_res`
(serialized residual payload bytes), `ratio` (`t_res / t_raw`), and `verdict`
(`reduced` when `t_res < t_raw`, otherwise `no-go`). Shared review context
cancels out; the JSON envelope counts against the residual. Consumers should
review the residual only on `reduced` and fall back to the raw diff on `no-go`.


### `pr ready`
<!-- BEGIN GENERATED: cli-contract pr ready -->
`do-harness pr ready [OPTIONS] <PR>`

Aliases: `readiness`, `check`.

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<PR>` | yes | — | — | Pull request number |
| `--expected-receipt <FILE>` | no | — | — | Re-validate a previously issued authorization receipt (the full `pr ready --format json` report file). The snapshot is recomputed |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract pr ready -->
Inspect a pull request's end-to-end merge readiness:
1. Merge state (`mergeStateStatus`, `mergeable`, auto-merge).
2. CI check runs and commit statuses, categorizing `cancelled` separately from
   `failure` and synthesizing exact `gh run rerun <id> --job <job_id>` commands.
3. Review conversations and issue comments, detecting unresolved threads —
   including outdated ones, which stay blockers until a human resolves them —
   and unanswered actionable comments (including Codecov patch coverage gaps).

- `<PR>`: Pull request number.
- `--expected-receipt <FILE>`: re-validate a previously issued receipt. `FILE`
  is the complete `pr ready --format json` report that authorized the head.
- `--format <Format>`: Output format (`text` or `json`). Can also be invoked
  directly as `do-harness pr <n>` with `--json`.

The merge authority is `authorization`, not `ready`. `authorization.decision` is
`MERGE_ALLOWED`, `BLOCKED` (a known condition prevents the merge) or `UNKNOWN`
(proof needed to allow it could not be collected); only `MERGE_ALLOWED` carries
a `receipt`. Reason codes are stable: `draft`, `held`, `state_not_open`,
`auto_merge_armed`, `merge_state_dirty`, `checks_failed`, `checks_pending`,
`checks_unknown`, `review_changes_requested`, `conversation_unresolved`,
`conversation_needs_triage`, `policy_drift`, `policy_unavailable`,
`findings_untracked`, `findings_unverified_baseline`, `api_incomplete`,
`ancestry_diverged`, `ancestry_unknown`, `snapshot_moved`, `receipt_invalid`,
`receipt_expired`, `receipt_changed`, `receipt_policy_changed`, `policy_changed`.
A reason produced by a revalidation also carries `next_step`, the command that
collects a new snapshot: it is never a way to carry the old approval onto a new
revision.

A top-level comment is classified `app-report` — informational, so it raises no
`conversation_needs_triage` — only when **both** hold:

1. **Attributable.** The login is `<slug>[bot]` and `slug` publishes a check run
   on this head, or `slug` is listed one-per-line in
   `.git/pr-triage/app-report-allow.txt`. The comparison is a whole slug, so
   `app/sonar` cannot borrow `sonarqubecloud`'s credibility, and a legacy commit
   status (whose source is `status`) never attributes anything.
2. **No failure vocabulary.** The body carries no failure signal — `fail`,
   `blocked`, `vulnerab`, `error`, `critical`, `does not pass`, `not pass`,
   `unsuccessful`, `regression`, `breaking`. This veto is absolute and is
   checked first, so an attributable app reporting a real failure stays
   actionable.

Pass phrasing (`Quality Gate Passed`, `Up to standards`, `0 issues`,
`benchmark results`, …) only selects the direction of the verdict and is
recorded as evidence; it can never make an unattributable comment informational,
and an unrecognised phrasing degrades to "not an app report" rather than to a
false pass. An `app-report` never resolves a thread, disposes of an item, or
mutates anything. Code-review apps (`coderabbitai`, `sourcery-ai`, …) are always
actionable, and human comments, `CHANGES_REQUESTED` reviews and unresolved
threads are unchanged. Every item in `conversations.items` carries its
`classification` and `evidence`, so the decision is auditable.

A known blocker settles the verdict even when other proof is also missing: the
merge cannot proceed regardless. Exit `0` only for `MERGE_ALLOWED`, `1` for
`BLOCKED`, and `2` for `UNKNOWN` — including a receipt that is expired,
malformed, standalone (not a full report), issued for another PR, or superseded
by a snapshot that moved.

The receipt is recomputed, never trusted. It records the schema version (3), PR
number, the canonical `repository` the PR URL names, the `operation` it
authorizes, UTC epoch `issued_at_unix`/`expires_at_unix`, the collection's
`generation_seconds` (the lifetime is `max(60, 2 × generation)`, capped at
600 seconds), a canonical `snapshot_sha256`, base and head ref names and OIDs, PR
state, draft flag, sorted labels, mergeability, merge state, auto-merge flag,
review decision, digests of the check set, conversation inventory and findings,
the required `policy_identity` and its `policy_source`, the effective
`author_policy` with the input that established it (`flag`, `repository` or
`default`), the raw `policy_revision` for an operator comparing a checkout, and
the ancestry verdict with the compared OIDs. `policy_identity` hashes the typed
policy *content*, so an advisory edit (a comment, a skill) leaves a valid receipt
valid while a changed required context, pinned app id, or eligibility rule
invalidates it (`receipt_policy_changed`).

The report pins the head SHA it evaluated (`headRefOid`) and rechecks it before
returning: if the head moves during collection the command retries, and fails
rather than returning a mixed snapshot (`collectionComplete` records that the
conversation walk completed).

A Codecov gap is cleared only by an explicit waiver, never by a bare reply: the
waiver comment must come from a collaborator whose repository permission is
`write`, `maintain`, or `admin`, must name a finding it waives (for example
`waiver: codecov patch coverage`), and must match the current PR head SHA — a
waiver naming another head, or none, is stale and the gap stays actionable. When
the permission lookup fails, the waiver is rejected rather than trusted. Every
evaluated candidate is recorded in `codecov.audit_waivers` with its
authorization and staleness verdict, so a rejected waiver is visible instead of
silently ignored.


### `pr update-base`
<!-- BEGIN GENERATED: cli-contract pr update-base -->
`do-harness pr update-base [OPTIONS] <PR>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<PR>` | yes | — | — | Pull request number |
| `--execute` | no | — | — | Execute the update (default is a read-only report) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract pr update-base -->
Report whether an open PR's head contains its current base and, on `--execute`,
update an eligible own/known-bot head without overwriting author work. The
verdict is driven by the read-only ancestry proof: `UP_TO_DATE` when the head
contains the base, `UPDATE_REQUIRED` when it does not (even if GitHub reports a
`CLEAN` merge state), `BLOCKED` when a confirmed condition forbids the update,
and `UNKNOWN` when the proof cannot be collected.

- `<PR>`: Pull request number.
- `--execute`: perform the update. Default (and the global `--dry-run`) is
  read-only: nothing is ever written without `--execute`.
- `--format <Format>`: Output format (`text` or `json`).

`--execute` acts only on an eligible head: a branch of this repository (never a
fork whose permissions are unknown) whose author is the authenticated user or a
known bot, with the authenticated user holding a write/admin/maintain/owner
role. The update uses `gh pr update-branch --expected-head-sha <SHA>`, so a
concurrent author push is rejected by the server (`422`) rather than
overwritten, and a `403`/`422` blocks without retry. After an accepted update
the new head is observed immediately, then after 3 s, 10 s, and every 30 s up
to a 1200 s deadline; a moved base, a stray head, or a timeout is `UNKNOWN`,
never a success. After the update every gate must be re-run from scratch: the
report emits `revalidate_required` and the new head OID, and never reuses the
pre-update snapshot.

For a **stacked** PR (whose base is another PR's head) the parent merges first:
while an open parent owns the base the verdict is `BLOCKED` (`stack_parent_first`).
After the parent merges, `--execute` rebases the child onto the default branch
using the recorded parent head and force-pushes only the authorized branch,
stopping on conflict; the rebased head is verified to apply none of the parent's
changes before it is pushed. If the parent branch reference is gone, the child
is `BLOCKED` (`stack_parent_gone`) until its old head is recovered.

Exit `0` for `UP_TO_DATE`/`UPDATE_REQUIRED`, `1` for `BLOCKED`, and `2` for
`UNKNOWN`. Reason codes include `fork_head`, `unauthorized`, `identity_unknown`,
`permission_unknown`, `stack_parent_first`, `stack_parent_gone`,
`stack_conflict`, `update_rejected_403`, `update_rejected_422`, `base_moved`,
`poll_timeout`, and `revalidate_required`.

### `pr checks`
<!-- BEGIN GENERATED: cli-contract pr checks -->
`do-harness pr checks [OPTIONS] <PR>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<PR>` | yes | — | — | Pull request number |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract pr checks -->
Classify a pull request's CI checks and legacy commit statuses as the single
merge-authorizing source of truth. The verdict is bound to the current head
SHA, every page of both APIs is read, and the API's `total_count` is verified
against the collected rows.

- `<PR>`: Pull request number.
- `--format <Format>`: Output format (`text` or `json`).

Exit `0` only for `PASS`, `1` for `FAIL`/`PENDING`/`UNKNOWN`, and `3` when the
state cannot be read. An unreadable or truncated response, an empty check set
without an explicit `allow_no_ci` policy, a missing required check, or a head
that moved during inspection is `UNKNOWN`, never a pass. The JSON report
carries the checked head SHA, each check's name, source, completion state,
verdict, and an explicit blocker list.

Policy lives in `.git/pr-triage/checks-policy.toml` (`allow_no_ci`,
`required`, `allow_skips`); `.git/pr-triage/checks-allow.txt` remains a
one-name-per-line skip allowlist. `cancelled` and `action_required` checks are
always blockers.

A `skipped` or `neutral` conclusion is judged against the required set, not
against the allowlist. A **required** context that concludes `skipped` blocks
with `required_check_skipped`, and one absent from the payload blocks with
`missing_required_check`; any other skip is `SKIP` — reported with its reason,
app slug and conclusion, but not a blocker (#516). The required set comes from
`required` when the policy declares it, and otherwise from the merge rules the
server enforces (`pr ready` reads the same set), so the CI verdict and the merge
decision cannot disagree. `required = []` is a decision that nothing gates; an
*absent* `required` key is not, and leaves the set to the server. When no source
can be read the set is unknown and a skip becomes `UNKNOWN` rather than a pass —
`allow_skips` can tighten this, never widen it. An `allow_skips` entry naming a
required context is reported as `contradictory_required_skip`, because the
required entry wins and a reviewer must not believe the gate moved.

### `pr approve-runs`
<!-- BEGIN GENERATED: cli-contract pr approve-runs -->
`do-harness pr approve-runs [OPTIONS] --branch <BRANCH>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--branch <BRANCH>` | yes | — | — | Release branch to approve (must match `release/*`) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract pr approve-runs -->
Approve the held workflow runs of a release pull request. A release PR opened
by `github-actions[bot]` queues its `pull_request` workflows as
`action_required` until a maintainer approves them; this performs the
mechanical half with a hard policy: only `release/*` branches, only the
release-gate workflows (`verify`, `semver`), only the bot's own runs. Anything
else is listed and left for human review, because approving that run is the
human review the gate exists for. Read-and-approve via `gh api`; fails closed
without `gh` or authorization, and `--dry-run` lists what it would approve
without writing anything. Exit `0` when nothing is left or every eligible run
was approved, `1` when an eligible run could not be approved, `2` when the
branch or repository cannot be resolved.

### `pr waivers`
<!-- BEGIN GENERATED: cli-contract pr waivers -->
`do-harness pr waivers [OPTIONS] --lcov <PATH> [PR]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `[PR]` | no | — | — | Pull request number; resolves base and head through `gh` |
| `--base <REV>` | no | — | — | Base revision (local mode; requires --head) |
| `--head <REV>` | no | — | — | Head revision (local mode; requires --base) |
| `--patch <PATH>` | no | — | — | Patch file (unified diff) instead of a revision range |
| `--lcov <PATH>` | yes | — | — | Measured lcov report to classify |
| `--since <PATH>` | no | — | — | Previous lcov report: also report the changed lines covered since |
| `--strip-prefix <PREFIX>` | no | — | — | Prefix stripped from `SF:` paths (a CI checkout path) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format; `text` prints the paste-ready review comment |
<!-- END GENERATED: cli-contract pr waivers -->
Classify the patch-coverage residue of a change: every changed line the measured
lcov report marks as executed zero times gets a waiver class or a "needs a test"
verdict. The text output is a comment a reviewer can paste into the pull
request, with per-class evidence and per-file counts:

- `macro-field`: a logging macro's field expression. A subscriber evaluates
  those expressions only when it consumes the event, so a suite that installs no
  subscriber never executes them although every path around them is covered.
- `guarded-arm`: a fallback a prior guard already proved unreachable — the
  `else` block of a `let … else`, an arm that follows an arm with the same
  pattern plus an equality-style guard, or a body under an explicit
  `unreachable`/`cannot happen`/`guaranteed`/`defensive` comment.
- `feature-gated`: a line inside a `#[cfg(feature = "…")]` item. Gated code is
  absent from the report entirely when the measured pipeline never compiled it,
  so this class comes from the patch set and the head source.
- `missing`: everything else — a test is the fix. The classifier never invents a
  waiver it cannot justify.

- `<PR>` or `--base <REV> --head <REV>`: where the patch set comes from; the
  diff is computed like `pr review` (merge base, `--find-renames`).
- `--patch <PATH>`: read a unified diff from a file instead (exclusive with a PR
  or a revision range).
- `--lcov <PATH>`: the measured report to classify. An `SF:` path resolves to
  the longest suffix that exists under the workspace root, so a CI checkout
  prefix (`/home/runner/work/<repo>/<repo>/…`) needs no configuration.
- `--strip-prefix <PREFIX>`: strip a known prefix before that resolution.
- `--since <PATH>`: a previous report; changed lines it missed and the current
  one covers are reported as **covered since**.
- `--format <Format>`: `text` (the paste-ready comment) or `json`.

Read-only and offline: a PR target reads the diff through `gh`, everything else
is local. Exit `2` when an input file is unreadable or the arguments conflict,
`1` when the patch set cannot be computed, and `0` when the analysis completes —
the verdict lives in the report, where `counts.missing` is the number of changed
lines a test still has to cover.

### `pr disposition`
<!-- BEGIN GENERATED: cli-contract pr disposition -->
`do-harness pr disposition [OPTIONS] --decision <DECISION> --head <HEAD> --reason <REASON> <PR> <ITEM_REF>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<PR>` | yes | — | — | Pull request number |
| `<ITEM_REF>` | yes | — | — | Item reference (e.g. `issue-comment:123`, `review-thread:PRRT_...`, `review:PRR_...`, `finding:...`) |
| `--decision <DECISION>` | yes | — | `fixed`, `non-actionable`, `waived` | Decision for the item (fixed, non-actionable, or waived) |
| `--head <HEAD>` | yes | — | — | Full head commit SHA to bind the disposition to |
| `--reason <REASON>` | yes | — | — | Concrete rationale for the decision |
| `--evidence <EVIDENCE>` | no | — | — | Optional evidence SHA (required if decision is fixed) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract pr disposition -->
Record a durable disposition for one review, review thread, review comment,
issue comment or finding. The record is posted as a PR issue comment carrying a
`<!-- do-harness-disposition:v1 … -->` block, so it lives on `GitHub` rather
than in local state.

- The author's repository permission is re-queried from `GitHub`; only
  `admin`, `write`, `maintain` or `owner` can clear an item. Marker text never
  authorizes itself.
- The record is bound to the full head SHA, the base SHA, the item content hash
  and the policy hash. A new push, an edited item or a changed policy invalidates
  it, and the item blocks again.
- `--decision fixed` requires `--evidence` equal to the current head SHA.
- An item reference that is not on the PR is refused; nothing is posted.
- The global `--dry-run` prints the record and posts nothing.

### `pr findings`
<!-- BEGIN GENERATED: cli-contract pr findings -->
`do-harness pr findings [OPTIONS] <PR>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<PR>` | yes | — | — | Pull request number |
| `--issues <ISSUES>` | no | `plan` | `plan`, `create` | Issue creation mode: `plan` (preview only) or `create` |
| `--format <FORMAT>` | no | `json` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract pr findings -->
Collect the CI findings for a PR head, classify each one against the verified
base baseline, and plan or create one deduplicated issue per underlying defect.

Classification is `INTRODUCED`, `REGRESSED`, `PRE_EXISTING`, `RESOLVED` or
`UNKNOWN`. A missing base SHA, an unreadable source or an unknown tool version
is `UNKNOWN` — never a clean result. Findings are grouped by a SHA-256
fingerprint over repository, tool, rule/advisory id and normalized
location/signature, so twenty matrix legs collapse to one finding that keeps
every occurrence.

`--issues plan` (the default) reports what would be created and mutates nothing;
`--issues create` searches every issue state for the
`<!-- do-harness:finding:v1 sha256=… -->` marker before creating anything, and
caps new issues at `max_new_issues_per_run` from
[`plans/pr-merge-policy.toml`](../plans/pr-merge-policy.toml) (20 at most).

Creation only ever materializes *untracked* findings: a finding that already
carries a tracker link — a Code Scanning alert URL, for example — or a recorded
disposition is reported as tracked and never duplicated as a second issue, so a
baseline finding an alert already owns does not become a second backlog item.

### `pr explain`
<!-- BEGIN GENERATED: cli-contract pr explain -->
`do-harness pr explain [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--author-policy <POLICY>` | no | — | `owned`, `owned-or-external-green` | Who `pr sweep` may merge: `owned` (default) or `owned-or-external-green`. Overrides `[pr] author_policy` |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract pr explain -->
Explain one pull-request operation's effective repository rule, read-only and
offline. It never calls `gh`, never enters the sweep inventory, and never
creates `.do-harness/` state, so `--dry-run` and a plain invocation do the same
work.

The pilot covers `merge`: how `author_policy` resolves. The report shows the
value `do-harness.toml` declares, the compiled-in `owned` default, an
`--author-policy` override, the effective value, and the source that established
it — `flag`, `repository`, or `default`. Resolution goes through the typed
`author_policy::declaration` and `AuthorPolicy` values the sweep itself
composes, from one snapshot of the file, so the explanation cannot describe a
rule the sweep does not apply.

A malformed declaration is a configuration error, exit `2`, naming the file,
the `[pr] author_policy` key and the accepted `owned` /
`owned-or-external-green` tokens — including when a valid `--author-policy` flag
would win, because an early return cannot explain the repository setting it
skipped. The same holds for a declaration the command cannot obtain at all:
bytes that are not valid UTF-8, malformed TOML, and a non-string value are
diagnostics rather than an absent declaration. Execution keeps the flag-first
precedence of #519, where a deliberately narrow invocation is not blocked by an
unrelated broken file.

The boundary is stated rather than implied: `enforcement` is `cli`, and
`provider_rules` records that branch protection and required approvals are the
host's authority, which this command does not verify.

### `pr sweep`
<!-- BEGIN GENERATED: cli-contract pr sweep -->
`do-harness pr sweep [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--all` | no | — | — | Sweep every open pull request |
| `--pr <PR>` | no | — | — | Sweep only this pull request number |
| `--execute` | no | — | — | Authorize owned/bot branch updates and auto-merge disarm |
| `--merge` | no | — | — | Also authorize eligible merges and closures (requires --execute) |
| `--wait <SECONDS>` | no | `1200` | — | Wait bound (seconds) for CI and post-merge verification |
| `--author-policy <POLICY>` | no | — | `owned`, `owned-or-external-green` | Who this sweep may merge: `owned` (default) or `owned-or-external-green`. Overrides `[pr] author_policy` |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract pr sweep -->
Orchestrate a deterministic, sequential PR sweep: inventory, authorize
owners, no-effect closure, base update, bounded CI wait, readiness snapshot,
receipt-pinned direct merge, and post-merge main verification. The default is
a read-only dry run; `--execute --merge` authorizes merges and verified
closures for owned/bot PRs only. The deterministic path never calls a model.

Author classification consults the server signal first: an author GitHub marks
`is_bot` is owned outright, so an App-authored PR reported as `app/dependabot`
costs no permission lookup. Documented bot names (`[bot]` suffix, `app/<slug>`,
`dependabot`, `renovate`) are the fallback for payloads without the flag. For a
human login the contributor-permission answer decides: `admin`/`write`/
`maintain`/`owner` is owned, `404` (not a collaborator) is
`external`, and `403` (permission unreadable) is `unknown_identity`. An unknown
identity is never owned, so a rate-limited sweep skips rather than merges.

A branch that is `BEHIND` its base is recovered by an ordered chain, under
`--execute` only:

1. `PUT /pulls/{n}/update-branch`, pinned to the captured head. This is the
   only step when it succeeds, and the head is then re-read before any merge.
2. On refusal, **and only when the author is Dependabot**
   (`app/dependabot`, `dependabot[bot]`, or `dependabot`), the fixed comment
   `@dependabot rebase` is posted — the vendor command GitHub documents for
   this case. The body is a literal this tool owns, never text taken from the
   pull request. At most **one** comment is posted per head; a repeat at the
   same head cannot help, because the bot either already rebased (the head
   would have moved) or will not (the 30-day rule, or extra commits).
3. The head change is awaited within the `--wait` bound (at most the same
   1200 s the API path uses).
4. On a changed head the whole snapshot is recomputed — checks, conversations,
   findings, ancestry, receipt — and the merge proceeds only on
   `MERGE_ALLOWED`.

A human or external author is never commented at and never pushed. When no
mechanism can move the branch, the row is `blocked` with reason
`behind_unupdatable` and a `next_action` naming the author and the required
update; the sweep continues with the next pull request rather than halting.
`branch_update` on the row records `update-branch`, `dependabot-rebase`, or
`none`, and is absent when the branch was never behind. This tool never uses
`--admin`, never arms `--auto`, and never force-pushes.

Who may be merged is a declared policy, defaulting to the safe value:

| Value | Merges |
| --- | --- |
| `owned` (default) | own, bot, and admin/collaborator authors |
| `owned-or-external-green` | also an external author, when the snapshot has zero blockers |

`--author-policy` overrides `[pr] author_policy` for one invocation, and an
unknown value is a usage error (exit 2) that reaches no `gh` call at all. Under
the relaxed policy an external branch is read and merged but **never written**:
no `update-branch`, no auto-merge disarm, no rebase comment, no closure, no
thread resolution, no push. A behind external branch is `skipped:
external_behind`, an armed auto-merge is `skipped: external_auto_merge_armed`,
any blocker is `skipped` with the blockers plus `external_blocked`, and a draft
or `hold`/`wip`/`do-not-merge` label stays a hard stop for every author. An
undetermined identity (`403` from the permission endpoint) is never mergeable
under any policy. The run records the policy it applied as `author_policy`.

### `skills`
<!-- BEGIN GENERATED: cli-contract skills -->
`do-harness skills [OPTIONS] <COMMAND>`

Subcommands: `suggest`, `drift`, `docs`, `refresh-validator`.
<!-- END GENERATED: cli-contract skills -->
Progressive-disclosure skill selection and opt-in drift checks for shared
skills.

#### `skills suggest`
<!-- BEGIN GENERATED: cli-contract skills suggest -->
`do-harness skills suggest [OPTIONS] --query <TEXT>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--query <TEXT>` | yes | — | — | Task description to match against skill metadata |
| `--limit <N>` | no | `5` | — | Maximum number of candidates to return |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract skills suggest -->
`skills suggest` ranks the skills under
`.agents/skills/*/SKILL.md` against a task description using **frontmatter
metadata only** — the catalog never reads a skill body, and ranking is offline
and deterministic.

<!-- example: id=cli_skills_suggest_query classification=illustrative reason="Skills suggest CLI command syntax" -->
```bash
do-harness skills suggest --query "review this pull request" --limit 5
```

- `--query <TEXT>`: Required task description.
- `--limit <N>`: Maximum candidates to return (default `5`); `0` is a usage error.
- `--format <Format>`: `text` (one `<score> <name> — <summary>` line per
  candidate) or `json`.

JSON output carries metadata only:

<!-- example: id=cli_skills_suggest_json classification=parser-check-only reason="Skills suggest JSON output structure" -->
```json
{
  "schema_version": 1,
  "query_terms": 8,
  "catalog_size": 13,
  "candidates": [
    {
      "name": "pr-triage",
      "description": "Triage GitHub pull requests...",
      "path": ".agents/skills/pr-triage/SKILL.md",
      "score": 0.87
    }
  ],
  "warnings": []
}
```

Scoring splits the query and the skill's `name` + `metadata.short-description` +
`description` into lowercased alphanumeric tokens, computes the fraction of
query tokens present, and adds a full weight when the skill name appears as a
query token. Ties break on `(name, path)`, so repeated runs over an unchanged
catalog are byte-identical. Malformed, unreadable, and path-escaping skills
become `warnings` entries instead of failures, and duplicate names resolve to
the first path with a warning naming both.

**Optional semantic selector.** Set `DO_HARNESS_SKILL_SELECTOR` to an
executable and it is invoked with bounded candidate metadata on stdin:

<!-- example: id=cli_semantic_selector_input classification=parser-check-only reason="Semantic selector JSON payload" -->
```json
{"schema_version":1,"query":"…","candidates":[{"name":"…","description":"…","score":0.87}]}
```

It answers `{"schema_version":1,"selected":["…"],"confidence":0.94}`. A wrong
`schema_version`, a name outside the candidate set, duplicates, an over-long
list, a non-finite or out-of-range `confidence`, non-JSON output, a non-zero
exit, or a timeout (`DO_HARNESS_SKILL_SELECTOR_TIMEOUT`, default `10` seconds)
all fall back to the deterministic order with a warning. The selector can only
reorder candidates the deterministic stage already chose: it never sees a skill
body, cannot introduce a path, and cannot execute a skill or grant a permission.

**Cache.** Frontmatter metadata is cached at
`.do-harness/cache/skills-v1.json`, keyed by canonical `SKILL.md` path and
validated against a sha256 of the frontmatter block. A missing, corrupt,
stale-schema, or stale-scoring cache is a warning and a fresh scan, never an
error; skill bodies are never cached.

**Loading contract.** `suggest` → inspect candidate metadata → select → read
only the selected `SKILL.md` and the references it names. Defaults are five
metadata candidates and one fully loaded skill.

`crates/do-harness/src/skills/tests/` covers the algorithm and cache;
`crates/do-harness/tests/skills_suggest.rs` drives the real binary;
`scripts/skills-suggest-benchmark.sh` measures top-1/top-3/top-5 accuracy,
metadata bytes, loaded-context bytes, unnecessary-load rate, and latency across
the load-all, deterministic-only, and deterministic+selector arms.

#### `skills drift`
<!-- BEGIN GENERATED: cli-contract skills drift -->
`do-harness skills drift [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--manifest <FILE>` | no | — | — | Manifest to read; defaults to `.agents/skills-manifest.toml` |
| `--strict` | no | — | — | Fail (exit 2) when no manifest exists instead of passing with "nothing to check" |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract skills drift -->
Shared skills are copied between repositories
on purpose, so their drift cannot be detected by comparing a repository against
itself. An opt-in manifest at `.agents/skills-manifest.toml` (override with
`--manifest <FILE>`) names the skills a repository manages from an upstream and
pins each one:

<!-- example: id=cli_skills_manifest_toml classification=parser-check-only reason="Skills manifest TOML structure" -->
```toml
[[skills]]
name = "private-data"
path = ".agents/skills/private-data"
upstream = "d-oit/do-context-shield"
upstream_path = ".agents/skills/private-data"
version = "1.0.0"            # informational; never compared
commit = "<40-hex>"          # provenance anchor (immutable commit SHA, not moving branch)
content_sha256 = "<64-hex>"  # content anchor: digest of the managed tree
scope = "local_context_sanitization" # optional execution scope pattern
trigger = "pre_prompt_formatting"    # optional trigger condition
mode = "required"            # optional enforcement mode ("required" | "advisory")
required = true              # optional boolean flag
```

The commit pin is the full 40-hex object ID: abbreviated SHAs and moving branch
references (like `main` or `HEAD`) are rejected to preserve reproducible inputs.
Importing or pinning a safety skill installs feedforward guidance (markdown rules)
into `.agents/skills/`. It does not prove or guarantee that the adopting application
actually routes prompts or data through the referenced security control at runtime.

The digest is `sha256` over one record per file — the path relative to the
managed skill directory (never the repository), a NUL byte, the file's sha256
hex, and a newline — ordered by byte-wise path, so a copy hashes alike wherever
it is checked out. Empty directories do not appear and file symlinks are
followed (the target's content is hashed). A directory symlink *inside* the
managed tree is an error because a pinned digest cannot describe it, while the
managed directory itself may be a symlink as long as its resolved target stays
under the repository root: the manifest path check is lexical, so the resolved
directory is what the check trusts. File names must be UTF-8, and a managed
directory that resolves outside the repository root is an error as well. Obtain
a pin by running the check once — the report carries the `actual` digest for
every managed tree.

<!-- example: id=cli_skills_drift_cmd classification=illustrative reason="Skills drift CLI command syntax" -->
```bash
do-harness skills drift                  # text: one line per managed skill
do-harness skills drift --format json    # schema_version 1 report
```

Exit codes are the verdict: `0` every managed skill matches its pin — or there
is no manifest at all and `--strict` was not passed — `1` at least one drifted
or is missing (the report names the skill and its path), `2` the manifest is
absent under `--strict`, unreadable, or invalid (including one that lists no
skills), or a managed tree cannot be described — unreadable, containing a
non-UTF-8 file name, or resolving outside the repository root.

A repository that installs skills the ordinary way (`.agents/skills/<name>/`)
manages none of them from an upstream, so it has no manifest; the bare command
then prints `no manifest at .agents/skills-manifest.toml; nothing to check` and
exits `0`. Pass `--strict` where the manifest is required and its absence must
fail the gate. The manifest that is present but lists no `[[skills]]` entry
stays an error either way: it declares managed skills and then names none, so
nothing about it can be honoured. `do-harness skills drift --help` prints a
minimal manifest, and both formats report the same verdict:

<!-- example: id=cli_skills_drift_none classification=illustrative reason="Skills drift report with no manifest" -->
```json
{
  "schema_version": 1,
  "manifest": ".agents/skills-manifest.toml",
  "manifest_present": false,
  "managed": 0,
  "drifted": 0,
  "skills": []
}
```

The check stays offline and check-only: it never fetches, never writes, and
never inspects a skill the manifest does not name. Adopters who wire it in as a
sensor should declare the manifest under `coverage-inputs`, so a changed pin
invalidates stale evidence instead of hiding behind it, and should pass
`--strict` when the repository is expected to keep a manifest.

`crates/do-harness/src/skills/tests/drift_cases.rs` covers the digest,
validation, and status rules; `crates/do-harness/tests/skills_drift.rs` drives
the real binary's exit codes, output determinism, and unmanaged-skill
isolation.

#### `skills docs`
<!-- BEGIN GENERATED: cli-contract skills docs -->
`do-harness skills docs [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--fix` | no | — | — | Rebuild the catalog table from skill frontmatter, keeping stated purposes and leaving new rows empty for the author to fill |
| `--commands` | no | — | — | Validate documented `do-harness` invocations against the compiled Clap tree. Covers skill files, their referenced examples, and reverse completeness for `docs/cli.md` |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract skills docs -->
Check that the skill guide and the skill tree still describe each other.

`docs/skills.md` is how an adopter finds a skill at all, so four claims are
re-derived from the tree on every run:

1. the guide documents exactly the skills under `.agents/skills/` — a skill
   with no row is reported as missing, a row naming a skill that is gone is
   reported as stale, and both name the skill;
2. every repository path the guide and the `README.md` `## Skills` section name
   exists, and that section still points at the guide;
3. an epic plan under `plans/` cites a lessons file by path rather than by an
   ordinal (`harness heuristic 18`), and the `…/references/heuristics.md` file it
   names exists;
4. every relative Markdown link in a `.agents/skills/*/SKILL.md` entry point
   resolves from that skill directory, and no target leaves the checkout. The
   maintained-document gate never reads this tree — `docs/contracts.toml`
   classifies `.agents/skills/**` as fixture so the catalog and its references
   are not packaged as documentation — so a link that pointed one directory too
   shallow passed every other gate.

The canonical names come from the same frontmatter-only walk `skills suggest`
and `skills drift` use, so the gates cannot disagree about what a skill is, and
the link rule resolves destinations with the same code `docs links` uses.
`references/**` bodies stay unread: only the entry point is a link surface.

`--fix` rebuilds the catalog table from those names: a kept row keeps its
stated purpose, a new row carries an empty purpose cell for the author to fill,
and a stale row is dropped, so one run converges back to green. Purposes are
judgement; names are mechanical.

The report is `FAIL: <message>` per finding — each one naming the skill, the
path, the entry-point line, or the plan line — and `skills docs OK: …` when the
guide and the tree agree. `--format json` reports `skills`, `entry_points`,
`findings`, `findings_count`, and `fixed` (plus `commands` when `--commands` is
passed); `entry_points` is the count the link rule actually read, so a run that
graded nothing is visible rather than implicit. Exit `0` for agreement, `1` for
findings, and `2` on usage: an unreadable guide, an unreadable skill root, or an
empty skill tree, which would make the comparison vacuous.

#### `skills refresh-validator`
<!-- BEGIN GENERATED: cli-contract skills refresh-validator -->
`do-harness skills refresh-validator [OPTIONS]`
<!-- END GENERATED: cli-contract skills refresh-validator -->
Replace only `.agents/skills/skill-creator/scripts/quick_validate.py` with the
validator bundled in the installed binary. Upgrade to do-harness v0.3.5 or
newer first when fixture `version` support is needed.

### `ci-explain`
<!-- BEGIN GENERATED: cli-contract ci-explain -->
`do-harness ci-explain [OPTIONS] <RUN_ID>`

Aliases: `ci`.

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<RUN_ID>` | yes | — | — | Workflow run ID or the run's URL |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract ci-explain -->
Explain a `GitHub` Actions workflow run: why did it fail or cancel, and what do
I run locally to reproduce it? Read-only; works in any git repository without
harness initialization (`gh` resolves the repository, honoring `GH_REPO`).

<!-- example: id=cli_ci_explain_cmd classification=illustrative reason="CI explain CLI command syntax" -->
```bash
do-harness ci-explain 35885635041
do-harness ci-explain https://github.com/d-o-hub/do-harness/actions/runs/36166912302 --format json
```

- `<RUN_ID|URL>`: A numeric workflow-run ID or the run's URL.
- `--format <Format>`: Output format (`text` or `json`).

`cancelled` is its own outcome, never folded into `failure`: a cancelled job
carries `gh run rerun <run-id> --job <job-id>` plus the warning that
cancellation is usually an external cause (superseded push, concurrency group,
runner loss) rather than a code defect. A job awaiting a deployment approval
(`action_required`) reads as `pending`, and a non-`failure` conclusion
(`timed_out`, `stale`, `startup_failure`) prints its raw conclusion as
`FAILED (<conclusion>)` rather than hiding it behind the word "failure".
Failed jobs carry the failing step, the
newest compiler or test error line, and a local repro:
`FAIL <sensor>` markers printed by `verify` in the failed step's log name the
sensor directly (and its configured `argv` is the command); without a marker,
the failed step names a configured sensor or a tool signature (`clippy`,
`nextest`, a rustc `error[E....]`) and falls back to that sensor's canonical
command. Jobs are listed with `gh api --paginate` and read back as a stream of
page documents, so a matrix wider than 100 jobs is reported whole. The failed-step log is streamed and reduced to
bounded signals, so a tens-of-megabytes log costs nothing extra.

Exit `0` when a report is produced (a failing run is still a successful
explanation), and `2` for an unparseable run ID, a run that cannot be read, or a
missing/unauthenticated `gh`.

`crates/do-harness/tests/ci_explain.rs` covers the cancelled classification and
rerun advice, compile-error mapping, `FAIL`-marker precedence, and URL parsing.

### `completions`
<!-- BEGIN GENERATED: cli-contract completions -->
`do-harness completions [OPTIONS] <SHELL>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<SHELL>` | yes | — | `bash`, `elvish`, `fish`, `powershell`, `zsh` | Target shell (bash, zsh, fish, powershell, elvish) |
<!-- END GENERATED: cli-contract completions -->
Generate shell completions for `bash`, `zsh`, `fish`, `powershell`, `elvish`.

### `man`
<!-- BEGIN GENERATED: cli-contract man -->
`do-harness man [OPTIONS] <DIR>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `<DIR>` | yes | — | — | Output directory for man pages |
<!-- END GENERATED: cli-contract man -->
Generate man page documentation into specified directory.
### `feedback`
<!-- BEGIN GENERATED: cli-contract feedback -->
`do-harness feedback [OPTIONS] <COMMAND>`

Subcommands: `draft`, `submit`, `auto`, `report`.
<!-- END GENERATED: cli-contract feedback -->
Manage impact-gated feedback proposals and issue reporting.

`feedback report` files a defect against the tool's own repository
(`d-o-hub/do-harness`, overridable with `DO_HARNESS_REPO`). Automatic reporting
is on by default for internal failures and panics, which are always defects in
the tool; set `DO_HARNESS_AUTO_REPORT=all` to report every failure exit (1 and
2), or `off` to disable it. Exit 3 (a verify run owns the evidence) is an
expected state and is never reported. An automatic report carries the CLI's own
failure diagnostics, including failing-sensor output.

Reports are deduplicated by a fingerprint that ignores volatile tokens (pids,
timestamps, counts, commit hashes) and the tool version, so one defect links to
one issue across runs and releases. The body carries the command, environment,
expected and actual behavior, diagnostics, and acceptance criteria. Reporting is
best-effort, bounded by a timeout, and never changes the command's exit code.

#### `feedback draft`
<!-- BEGIN GENERATED: cli-contract feedback draft -->
`do-harness feedback draft [OPTIONS] --repo <OWNER/REPO>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--repo <OWNER/REPO>` | yes | — | — | Target repository (`OWNER/REPO`) |
| `--days <DAYS>` | no | — | — | Historical search window in days (default: 30) |
| `--min-fires <N>` | no | — | — | Minimum independent attributable fires required (default: 3) |
| `--out <FILE>` | no | — | — | Write draft to specific file path |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract feedback draft -->
Generate local-only feedback draft proposals from recurring or severe failure evidence.
The global `--dry-run` reports what would be written without creating the
`--out` file.

#### `feedback submit`
<!-- BEGIN GENERATED: cli-contract feedback submit -->
`do-harness feedback submit [OPTIONS] --draft <FILE>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--draft <FILE>` | yes | — | — | Path to the prepared draft JSON file |
| `--repo <OWNER/REPO>` | no | — | — | Target repository override |
| `--yes` | no | — | — | Skip interactive confirmation (unattended mode) |
<!-- END GENERATED: cli-contract feedback submit -->
Explicitly submit a prepared feedback draft to GitHub with deduplication.

#### `feedback auto`
<!-- BEGIN GENERATED: cli-contract feedback auto -->
`do-harness feedback auto [OPTIONS] --repo <OWNER/REPO>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--repo <OWNER/REPO>` | yes | — | — | Target repository (`OWNER/REPO`) |
| `--days <DAYS>` | no | — | — | Historical search window in days (default: 30) |
| `--min-fires <N>` | no | — | — | Minimum independent attributable fires required (default: 3) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract feedback auto -->
Fully automated unattended feedback candidate generation, deduplication search, and submission.

#### `feedback report`
<!-- BEGIN GENERATED: cli-contract feedback report -->
`do-harness feedback report [OPTIONS] --error <TEXT>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--repo <OWNER/REPO>` | no | — | — | Target repository override (default: the tool's own repository) |
| `--error <TEXT>` | yes | — | — | Failure message to report |
| `--log <FILE>` | no | — | — | Log file whose tail is attached to the report |
| `--warning` | no | — | — | Classify the report as a warning rather than an error |
| `--yes` | no | — | — | Skip interactive confirmation (unattended mode) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract feedback report -->
File a defect report against the tool's own repository, with the error text and
an optional log tail. The report is deduplicated by fingerprint, so a repeated
failure links the existing issue instead of creating another. `--warning`
classifies the report as a warning rather than an error, and `--dry-run`
performs the deduplication search and preview without creating an issue.

### `job`
<!-- BEGIN GENERATED: cli-contract job -->
`do-harness job [OPTIONS] <COMMAND>`

Subcommands: `run`, `status`.
<!-- END GENERATED: cli-contract job -->
Run and inspect explicitly invoked unattended jobs. No sensor, hook, or CI path
launches a job: an operator supplies a spec, so ordinary deterministic
verification never starts a paid model. See
[unattended jobs](unattended-jobs.md) for the isolation boundary, budgets, and
blocked-outcome contract.

#### `job run`
<!-- BEGIN GENERATED: cli-contract job run -->
`do-harness job run [OPTIONS] --spec <FILE>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--spec <FILE>` | yes | — | — | Job spec (TOML) naming the task, revision, executor, and limits |
| `--resume` | no | — | — | Continue an interrupted job with its remaining budget |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract job run -->
Run or resume one job. Completion requires fresh, strict verification evidence;
an executor's exit status or `done` claim is never proof. A blocked job exits
`1`, prints its typed reason, and leaves the disposable workspace for
inspection. `--resume` continues an interrupted job with its remaining budget
and never renews it; a terminal job resumes as an idempotent no-op. The global
`--dry-run` resolves and prints the plan without creating a workspace.

#### `job status`
<!-- BEGIN GENERATED: cli-contract job status -->
`do-harness job status [OPTIONS]`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--id <ID>` | no | — | — | Job id (default: every recorded job) |
| `--format <FORMAT>` | no | `text` | `text`, `json` | Output format |
<!-- END GENERATED: cli-contract job status -->
Report durable receipts under `.do-harness/jobs/` without running anything.

### `design-review`
<!-- BEGIN GENERATED: cli-contract design-review -->
`do-harness design-review [OPTIONS] <COMMAND>`

Subcommands: `run`, `dispose`, `bridge`.
<!-- END GENERATED: cli-contract design-review -->
Run an opt-in fresh-context design review. Works in any git repository: the
command resolves the repository root the same way `pr` does, so an adopter
outside this checkout gets identical behavior. It assembles a frozen packet
from a pinned design document, launches exactly one fresh reviewer process
(a separate process with a scrubbed environment whose only input is the
packet on stdin), and records a sanitized outcome. Nothing here is wired
into sensors, hooks, or CI, and no model is launched by default: without
`--reviewer-command-json` the command records `not_run` and launches
nothing. Outcomes are distinct and exhaustive: `success_with_findings`,
`success_zero_findings`, `failure`, `timeout`, `not_run`, and `unverified`
— an unavailable or unverified capability is never a success, and every
recorded outcome exits `0` because the record carries the verdict. Packet
assembly problems (unresolvable revision, a pinned path missing at that
revision, invalid JSON arguments) exit `2` without a record. A
parent-only marker passed with `--parent-marker` is probed in the captured
reviewer output; a leaked marker fails the review. The experiment protocol,
packet format, and outcome semantics are documented in
`plans/fresh-context-review-experiment.md`.

#### `design-review run`
<!-- BEGIN GENERATED: cli-contract design-review run -->
`do-harness design-review run [OPTIONS] --design-doc <FILE> --record-out <FILE> --objective <TEXT> --proposed-contract <TEXT>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--design-doc <FILE>` | yes | — | — | Frozen design document (repository-relative path) |
| `--revision <REV>` | no | `HEAD` | — | Revision every packet path is pinned to |
| `--record-out <FILE>` | yes | — | — | Write the sanitized record here (canonical JSON) |
| `--review-id <ID>` | no | — | — | Opaque review identifier (default: record-out file stem) |
| `--packet-out <FILE>` | no | — | — | Write the assembled packet here (canonical JSON) |
| `--objective <TEXT>` | yes | — | — | The concrete design risk in one or two sentences |
| `--intended-behavior <TEXT>` | no | — | — | Expected observable behavior |
| `--constraint <TEXT>` (repeatable) | no | — | — | Explicit constraint (repeatable) |
| `--proposed-contract <TEXT>` | yes | — | — | The candidate contract (signatures, schemas, semantics) |
| `--open-question <TEXT>` (repeatable) | no | — | — | Open question the author has genuinely not decided (repeatable) |
| `--source-path <PATH>` (repeatable) | no | — | — | Repository-relative source path (repeatable) |
| `--test-path <PATH>` (repeatable) | no | — | — | Repository-relative test path (repeatable) |
| `--doc-path <PATH>` (repeatable) | no | — | — | Repository-relative document path (repeatable) |
| `--reviewer-command-json <JSON>` | no | — | — | Reviewer process argv (JSON string array) that receives the packet on stdin. Explicit opt-in: without it nothing launches and the record says `not_run` |
| `--parent-marker <MARKER>` | no | — | — | Parent-only isolation marker probed in the captured reviewer output; a leaked marker fails the review |
| `--limit-timeout <SECS>` | no | — | — | Reviewer deadline in seconds (default 300) |
| `--limit-findings <N>` | no | — | — | Material-findings cap (default 5) |
| `--limit-output <BYTES>` | no | — | — | Reviewer output cap in bytes (default 65536) |
| `--meta <JSON>` | no | `{}` | — | Host/client/model provenance recorded with the record (JSON object) |
<!-- END GENERATED: cli-contract design-review run -->
Assemble the packet, launch one fresh reviewer, and write the sanitized
record to `--record-out` (canonical JSON: fixed reason codes and
structured findings; raw reviewer output never enters the record). The
reviewer argv is the explicit opt-in: a JSON string array naming a process
that receives the packet on stdin and prints a findings JSON object
(`{"findings": [...]}`, each finding with `contract_or_path`, `trigger`,
`consequence`, `evidence`, and `smallest_correction`) on stdout. `--meta`
records host/client/model provenance verbatim. The packet lists
repository-relative paths pinned to `--revision` (default `HEAD`); every
listed path must exist at that revision or assembly fails closed.

#### `design-review dispose`
<!-- BEGIN GENERATED: cli-contract design-review dispose -->
`do-harness design-review dispose [OPTIONS] --record <FILE> --finding-id <ID> --status <STATUS>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--record <FILE>` | yes | — | — | Record file to update |
| `--finding-id <ID>` | yes | — | — | Finding id to disposition |
| `--status <STATUS>` | yes | — | `confirmed`, `rejected`, `unresolved` | Disposition verdict |
| `--note <TEXT>` | no | — | — | Evidence-backed note recorded with the disposition |
<!-- END GENERATED: cli-contract design-review dispose -->
Dispositions a recorded finding as `confirmed`, `rejected` (with the
evidence in `--note`), or `unresolved`. Dispositions are recorded in the
record's `dispositions` array; re-dispositioning the same finding replaces
its entry, and a finding id that is not in the record is a usage error.

#### `design-review bridge`
<!-- BEGIN GENERATED: cli-contract design-review bridge -->
`do-harness design-review bridge [OPTIONS] --handoff-dir <DIR>`

| Argument | Required | Default | Possible values | Description |
| --- | --- | --- | --- | --- |
| `--handoff-dir <DIR>` | yes | — | — | Handoff directory for `packet.json` and `findings.json` |
| `--max-wait-s <SECS>` | no | `570` | — | Seconds to wait for the findings file before reporting the capability unavailable |
<!-- END GENERATED: cli-contract design-review bridge -->
Act as a host file-handoff reviewer: receive the packet on stdin, write it
verbatim to `<handoff-dir>/packet.json`, and wait for the host to place
`<handoff-dir>/findings.json`, relaying that file verbatim on stdout. This
is how an operator-driven fresh agent session (which cannot be spawned as
a subprocess) satisfies the reviewer process contract. A findings file
that is still growing is waited out (accepted once it parses as JSON); a
response that never parses is relayed verbatim at the deadline so the
adapter classifies the invalid reviewer output as a failure. No findings
file within `--max-wait-s` is an unavailable capability: exit `9` with
`capability unavailable` on stderr, the `not_run` contract. An invalid
packet on stdin is a usage error (exit `2`).

## Exit Codes

| Exit Code | Classification | Meaning |
|-----------|----------------|---------|
| `0` | Success | All requested operations and sensors succeeded. |
| `1` | Verification Failure | One or more computational sensors, evals, or audit-chain checks failed. |
| `2` | Usage / Config Error | Invalid CLI parameters, missing config/root, or database/I/O error. |
| `141` | Closed Reader | The reader stopped reading its stdout pipe (`\| head`, a closed pager, a terminated consumer) and the write failed with `EPIPE`. This mirrors `SIGPIPE` (`128 + 13`), the status a shell reports for any other pipeline writer. |
