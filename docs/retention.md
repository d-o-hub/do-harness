# Log and artifact retention

| Artifact | Location | Retention | Mechanism |
|---|---|---|---|
| Workflow events / beats | `.do-harness/agent_state.db` | Local; prune beats older than 30 days while keeping ≥20 per task | `do-harness maintenance --prune-beats 30 --keep-per-task 20` |
| Skill-eval history | `.do-harness/agent_state.db` (`skill_eval_runs`, `skill_eval_blesses`) | Full history retained locally (small); bless history is never pruned because it is the approval audit trail | `maintenance` prunes beats only |
| Proxy audit log | `ProxyConfig.audit_log` (e.g. `guardian-audit.jsonl`) | Operator-defined; append-only hash chain, `fsync` per append | rotate by copying and starting a new file; `--verify-audit` checks a file at any time |
| CI evidence | `.do-harness/evidence.json` artifact | GitHub Actions artifact retention (default 90 days), one artifact per run | `actions/upload-artifact` in `.github/workflows/verify.yml` |
| Cargo.lock hash | `.do-harness/Cargo.lock.sha256` artifact | Same as CI evidence | Uploaded alongside the evidence artifact |
| Interaction traces | `.do-harness/agent_state.db` (`traces`) | Local, retained in full — `trace` only adds, lists, or lists sessions | no clear/prune command yet; `maintenance --prune-beats` prunes beats only |
| Agent token usage | `.agents/events/YYYY/MM/DD/token-usage-HHMMSS[-N].json` | Local and ignored (`.agents/events/` is git-ignored), one event per recording per source; a second recording in the same second gets the next free `-N` name instead of replacing the first | delete the dated directory, or keep them as a trend series |

## Agent token usage

`do-harness metrics tokens` reads one agent CLI's session counters
**read-only** and writes one AGENTS.md section 6 metrics event per invocation.
`--source` picks the CLI: `opencode` (default) reads the local `session_v2`
database through `connect_read_only`, `vibe` reads the per-session
`listing-summary.json` files the Vibe CLI maintains. Neither path writes:
the database connection fails every write, and the Vibe reader only reads
summary files.

<!-- example: id=retention_token_usage classification=illustrative reason="Session ids are machine-local; the commands are shown, not executed" -->
```bash
do-harness metrics tokens                             # latest OpenCode session here
do-harness metrics tokens --session ses_abc            # one specific session
do-harness metrics tokens --all --limit 20             # every recent session here
do-harness metrics tokens --report                     # print only, write nothing
do-harness metrics tokens --source vibe                # the latest Vibe session
do-harness metrics tokens --source vibe --store ~/.vibe/logs/session --all
do-harness metrics --format json tokens --source vibe --all --report
```

`--format` belongs to `metrics`, before the `tokens` subcommand. A Vibe
subagent records its own session with its own counters, and the report
aggregates nothing across a parent and its children, so sum only the sessions
you mean.

Selection has one rule on both sources. "Here" is the directory scope — the
current directory, or `--directory` — and it is applied **before** the newest
implicit session is chosen and before `--limit`, so a newer session from another
repository is never attributed to this one; a directory with no sessions is a
diagnostic, not a silent empty report. Explicit `--session` ids are usable
across directories and bypass the limit, and every requested id must exist: one
unknown id fails the run with `requested session(s) not found: <ids>` and writes
no event, so a partial selection never lands as usage for the current project.
Duplicate ids count once.

The event records `input`, `output`, `reasoning`, `cache_read`, `cache_write`
and `total` per session plus a summed total, and the `source` it came from.
`total` is **input + output only**: `reasoning` is a subset of output, and
cache reads and writes are counted separately, so folding them in would
overstate the new context a session actually consumed. Cost is deliberately
not recorded — these events count tokens, not money, and a price is a provider
setting that changes under the log.

The cache columns do **not** mean the same thing on both sides, which is why
the source travels with the event: OpenCode reports cache reads as *additional*
prompt tokens, while Vibe counts cached input *inside* its `inputTokens`. A
cross-CLI comparison therefore rests on `total`, never on `cache_read`.

Events are deliberately local: they describe one machine's sessions. Compare
them across runs with your own tooling, or re-read the current picture with
`do-harness metrics --format json tokens --all --report`.

## Version control

The state database is local and never committed; `.do-harness/` is ignored
(`git check-ignore -v .do-harness/agent_state.db` matches `.gitignore`). Three
reasons, all of them from the tools' own documentation:

- A live SQLite file is not safely copyable. A copy taken while a transaction
  is in flight "might contain some old and some new content, and thus be
  corrupt", and any copy that must be consistent needs the `-journal`/`-wal`
  file alongside it — <https://sqlite.org/howtocorrupt.html> §1.2. `git add`
  is such a copy, and an open database is accompanied by
  `agent_state.db-wal`/`-shm` sidecars that git would either miss or commit as
  meaningless transients.
- It cannot be diffed or merged, so every `verify --record` leaves the tree
  dirty, every run stores a fresh full blob, and any two branches conflict
  irreconcilably.
- Hosting is explicit: "Git is not designed to handle large SQL files. To share
  large databases with other developers, we recommend using a file sharing
  service." — <https://docs.github.com/en/repositories/working-with-files/managing-large-files/about-large-files-on-github>.

It would also publish `beats`, `error_signatures`, and `traces` content
(sensor output tails, commands, diffs, absolute paths) into history forever.

Version the contract, not the cache:

- schema — `crates/db/migrations/*.sql`, applied by `connect_and_migrate`;
- gates — `plans/baselines.json`, `plans/invariants.json`, `plans/dora.json`,
  `plans/methods.json`;
- snapshots — `do-harness task export` (`plans/tasks.json`),
  `metrics --format json`, `sqlite3 .dump`;
- shared state that must outlive a clone — a text export, a CI artifact, a
  release asset, or a server-backed database. Never a live file in git, and
  never Git LFS for a mutable database: LFS versions each rewrite as a new
  blob and cannot merge.
