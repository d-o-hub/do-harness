# Sensor execution trust and limits

Sensors are trusted local commands with the caller's filesystem, user and
network permissions. A working directory, subprocess, timeout and process
group are **not an OS security sandbox**. The harness does not prevent a
command from reading credentials or writing outside the workspace.

For trusted local code, review the policy and run with the permissions the
checks need. For untrusted pull requests, use an ephemeral isolated runner,
restricted token and no production credentials. Review and pin third-party
sensor configuration before execution. An external hardened runner can be an
explicit sensor argv wrapper; do-harness does not ship or claim a container,
VM or kernel isolation adapter.

A sensor may take its command line from a committed `sensor-plugin.toml`
manifest (see [installed sensor commands](adoption.md#installed-sensor-commands))
instead of declaring `argv` inline; once resolved it runs under exactly this
contract.

## Manifest schema versus executable version

A `sensor-plugin.toml` manifest carries one declared version and one undeclared
one, and conflating them is how a repository ends up believing it pinned a tool
it never pinned.

**`schema-version` is the manifest layout.** This binary reads version `1`:
`[[plugins]]` records with a `name` and an `argv` array. Loading fails closed —
before any sensor runs — on an unknown `schema-version`, an unknown field, a
duplicated `name`, an empty or missing `argv`, an invalid `name`, and an entry
that carries both `plugin` and `argv`. A manifest written for a newer layout is
refused rather than partially understood.

**The executable has no declared version, but its bytes are fingerprinted.**
A manifest pins a command line, and the evidence manifest records the resolved
program — its path and the SHA-256 of its contents, whether the command is a
path or a bare name resolved on `PATH`. So editing the manifest's `argv` *and*
replacing the program in place both invalidate the saved evidence of every
sensor that uses it (`status --set <set>` reports `stale`), and a stale artifact
is never a pass. What the evidence does not record is the tool's *version
string*: two builds with identical bytes are one identity, and no digest says
"ruff 0.6.2". Record the version where the pin lives — a locked dev-dependency,
a container digest, or a `--version` run as its own sensor — when a reviewer
must be able to read it.

A manifest grants no additional permission: its command runs through the same
executable lookup, timeouts, retries, output caps and verdict handling as an
inline `argv`, resolution stays offline, and nothing is installed or discovered
automatically. A manifest that references a tool that is not installed is a
failure, never a green skip — a sensor that cannot run must not produce evidence.

## Runtime policy

Every attempt defaults to a ten-minute timeout, which keeps a sensor blocked on
a dead registry or a stalled tool from holding the run: an hour per sensor was
effectively no deadline, and a run printed nothing while it waited. A check that
legitimately needs longer - a cold `clippy` or the whole test suite - declares
its own `timeout` in `do-harness.toml`. Existing positive `timeout` values
retain their seconds. `timeout = 0`
is an explicit unlimited opt-out and requires a nonempty
`timeout-justification`; missing justification is a migration/usage error.
Retries retain their configured finite count, with the timeout applying to
each attempt. Fail-fast cancellation stops further retries immediately.

While a run is in flight, `verify` prints `RUN  <sensor>` on stderr as each
sensor is spawned, so a stalled check is visible immediately instead of after
the run; verdicts keep their stream (stdout in text mode, stderr beside the JSON
payload).

Before spawning, `verify` resolves the path-looking arguments in the sensor's
`argv` (the program itself is skipped, because a missing executable already
fails loudly). A missing script or data file fails the sensor as `not_run`
instead of recording a pass: an interpreter or wrapper can exit 0 while
ignoring the missing path, which would leave the gate green over an unmeasured
tree. Flags, values, shell command strings passed to `-c`, URLs and git refs
are not treated as paths. `doctor` reports the same miss for the effective
sensors as a warning, or as a failure under `--strict`.

A sensor that never started — a spawn failure, an empty `argv`, or a missing
declared `argv` path — is reported as `unrunnable` in the JSON summary. When
every selected sensor is unrunnable, `verify` exits `2` instead of `1`, so a
wrapper can distinguish a configuration error from a gate that ran and failed.

`max-output-bytes` bounds combined raw stdout/stderr at 1 MiB by default,
with supported values from 1 KiB to 16 MiB. Exceeding it terminates the sensor,
retains bounded redacted context, and reports `details.reason: output_limit`,
`output_bytes` and `output_truncated: true`. Capture uses bounded stream tails
and marker buffers in memory, with no capture file on disk. Evidence stores
the redacted output hash and structured details; persisted error tails are
bounded too. A process-level failure cannot be softened by a findings ratchet.

<!-- example: id=sensor_execution_policy classification=parser-check-only reason="Opt-in resource/environment sensor configuration" -->
```toml
[[sensors]]
name = "project-test"
argv = ["python3", "scripts/test.py"]
timeout = 1800
max-output-bytes = 1048576
environment-allowlist = ["PATH", "PYTHONHOME", "SystemRoot"]
redact-env = ["PRIVATE_MARKER"]
```

The environment is inherited by default for compatibility, except Cargo's
launcher-crate identity (`CARGO_PKG_*`, manifest paths, crate/bin names,
primary-package marker and `OUT_DIR`). `environment-allowlist` clears it and
copies only the listed inherited keys. Include executable/runtime selectors
such as PATH and, on Windows, SystemRoot where needed. Stdin is closed;
sensors are noninteractive. No environment dump is recorded.

Under a coverage session (`cargo llvm-cov`), a cleared environment also
receives a redirected `LLVM_PROFILE_FILE` inside the session's profile
directory: the allowlisted child still reads no session state, an instrumented
child cannot write the default `default_*.profraw` beside the sources, and the
lines it executes still reach the report. The redirect copies the parent's path
when it carries a `%p`/`%m` placeholder (LLVM expands it per process and module)
and otherwise points at a `%p-%m.profraw` sibling in the same directory; the
null device is the fallback only for a path that names no directory. Scrubbed
spawn sites outside the sensor path (design-review reviewers, job executors)
redirect the same way. Pointing these children at the null device keeps the tree
clean but discards their execution, which is most of the harness's CLI
coverage: measured 2026-12-04, the `coverage` sensor reported 84.76% with the
profiles collected and 56.79% with them discarded. The `nested-build-isolation`
skill documents the rule and the `no_profraw_litter_beside_sources` guard
enforces the litter half in the `coverage` sensor.

The top-level `[env]` table in `do-harness.toml` sets variables applied to
every sensor process; values override inherited variables of the same name, and
they are applied *after* `environment-allowlist` copying, so a configured value
wins even when the caller's value was filtered out. Whether a variable reaches the
sensor at all is the allowlist's decision; which value wins is `[env]`'s. Remove
the key from `[env]` to let the caller's value through.
`do-harness setup web` writes the web pack's `WEB_AUDIT_*` values there. As
with any environment, values that reach retained output are redacted per the
secret-name rules below.

Nonempty values of secret-like environment names (token, secret, password,
passwd, API key, private key and credential) and `redact-env` keys are replaced
before output retention, across read boundaries and before clipping. Known
values are also redacted from persisted argv. Fixed control markers are
interpreted before redaction so hiding marker text cannot turn a skip or
finding into a pass. This is exact-value redaction, not a detector for unknown
literal secrets, encodings or covert channels. Do not put credentials in
configuration, source, filenames or arbitrary sensor-produced artifacts.

## Cleanup and platforms

POSIX sensors start in an owned process group. Timeout, cancellation,
oversized output and normal parent exit terminate that group with SIGKILL,
including ordinary descendants that ignore SIGTERM. The parent is reaped and
pipes drained, with at most two seconds of additional capture cleanup.
Windows uses `taskkill /T /F` for the live process tree. If inherited pipes
cannot be drained, the result is `cleanup_unverified`, never pass. Windows
process-tree discovery after a parent exits is weaker than an OS job object.
Detached sessions, privilege changes and hostile escape attempts require an
external isolation adapter; process cleanup is not such a boundary.

## Managed paths and artifacts

Default state/evidence paths and init outputs reject traversal, symlink
components and ambiguous non-UTF-8 roots. Database, WAL, SHM and backup paths
are checked before managed state access. Atomic leaf replacement avoids
following a destination symlink. Explicit external evidence paths remain an
intentional caller-selected destination; a symlink leaf is rejected.

Artifact prefixes must remain canonically within the workspace. Non-UTF-8
names, escaped or unreadable matches, and exhausted traversal limits produce
unverified evidence rather than colliding through lossy conversion. Resolution
is bounded to 200 artifacts, 10,000 visited entries, 64 directory levels and
64 MiB per file; files are hashed as streams. Limits/unreadable entries carry
an `unreadable` digest and cannot satisfy strict evidence. Git discovery
requires real repository metadata rather than an arbitrary empty `.git` folder.

Artifact prefix symlinks are rejected even when their targets are contained;
declare the real output directory instead. For artifacts larger than the
digest budget, run a trusted verifier as the sensor and declare its compact
verification report. Evidence reads accept regular files up to 64 MiB and
reject pipes/devices rather than blocking on them.

These path checks assume a stable workspace. They detect existing escapes and
recheck before writes; they cannot make portable pathname operations atomic
against a hostile process renaming parent directories. Arbitrary commands
and hard links likewise need OS isolation for stronger containment. Platform
tests cover POSIX symlinks/non-UTF-8 names and ordinary Windows/POSIX timeout
cleanup; unsupported behavior is explicitly unverified.

Git hooks follow the caller's trusted Git metadata and `core.hooksPath`, which
may intentionally select an external hooks directory. Treat that local Git
configuration as executable policy when installing hooks.

## Sensor policies

What each workspace sensor enforces, and why a tool-dependent one fails closed
instead of passing when it cannot run.

Explicit wontfix entries (gitleaks, SBOM, lockfile freshness, eval bless-drift)
live in `plans/invariants.json`; `do-harness seed --prune` keeps libSQL in sync
and drops stale rows.

- `shell` — shellcheck, fail-closed in CI.
- `actionlint` — GitHub Actions workflow semantics. Tool-dependent, so it SKIPs
  locally and fails closed under `CI=true`/`DO_HARNESS_REQUIRE_TOOLS=1`,
  mirroring shellcheck.
- `action-pins` — every external action and reusable workflow must reference a
  full 40-hexadecimal commit SHA, and every Docker action image a `sha256:`
  digest. The parser is PyYAML, so a missing parser SKIPs locally and fails
  closed under `CI=true`/`DO_HARNESS_REQUIRE_TOOLS=1`, mirroring the actionlint
  policy.
- `workflow-shell` — every workflow `run:` block is re-checked with shellcheck's
  SC2154 enabled after its workflow-, job- and step-level `env:` keys are
  declared, which `actionlint` cannot do because it excludes that check for
  embedded scripts: a step that reads a variable it only wrote to
  `$GITHUB_OUTPUT` fails this gate instead of failing the release run, and
  `--self-test` proves both directions.
- `docs-sync` — the generated regions of `README.md` and `docs/cli.md`, plus
  `tests/fixtures/cli-contract.json`, must render byte-for-byte from the Clap
  definitions. Repair with `do-harness docs sync --write`, never by hand-editing
  a region.
- `docs-examples` — every `<!-- example: ... -->` block in a maintained document
  executes against its manifest fixture as the native
  `do-harness docs examples`, or parses as its classification declares. An
  unmarked CLI/config fence fails, and each fixture runs in its own temporary
  `HOME` through the binary executing the check.
- `docs-links` — maintained-document link and anchor existence as the native
  `do-harness docs links`, inventoried by `docs/contracts.toml`, which is what
  exempts historical, fixture, and vendored documents. It fails closed on an
  empty inventory, and its slugs are a `github-slugger` parity port rather than
  an approximation.
- `check-agt` — guardian-proxy governance feature.
- `check-mcp` — guardian-proxy MCP surface feature.
- `powerset` — guardian-proxy feature-powerset check.
- `machete` — unused-dependency pruning.
- `magic-numbers` — section 5's named-constants rule, warn severity with a
  blessed findings baseline so only an *increase* fails.
- `untrusted-ingest` — the `pr-triage` skill is the only component whose input is
  attacker-controlled by design: its ingest scripts must hold no
  dynamic-execution sink — `eval`, `sh -c`, `child_process.exec`, shell-enabled
  `spawn` — and its untrusted-data contract clause must still be stated. A sink
  lint, not a taint tracker, so it proves the dangerous sinks are absent rather
  than exhaustively proving no path exists.
- `repo-links` — the CLI works in every GitHub repository: no shipped source,
  scaffolded template or release script names this one where the current
  repository is meant. The tool's own identity links are allowlisted with a
  reason and `--self-test` proves both directions.
- `check-promotions` — every recorded `*-promotion` verdict must agree with the
  shipped Cargo defaults. A coherence gate only; it does not re-derive GA,
  because the GA watch exits 0 on every verdict and needs the network, so the
  dated verdict stays recorded epic evidence.
- `release-tooling-parity` — also proves
  `scripts/release_failure_report.py --self-test`, the rules behind `release.yml`'s
  `report-failure` job: `always()`, one issue per release, **failure** naming the
  failing jobs and steps, **warning** when every job passed but the run carries
  warning annotations, nothing when green, and the green run closes the issue a
  red one opened — because `main` takes no repair push and a red badge is not a
  work item, while the job itself never runs on a green pipeline and cannot prove
  itself. The proof rides an existing suite rather than a new script wrapper, so
  the portability ratchet stays monotonic.
