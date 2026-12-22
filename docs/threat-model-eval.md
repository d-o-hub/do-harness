# Threat model: eval sandbox

`do-harness eval` executes skill walkthroughs (`evals/walkthrough.sh`) and
graded assertions. This model states exactly what the sandbox does and does
not contain.

## Assets

- The developer/CI machine: walkthrough code runs with the caller's privileges.
- The repository: walkthrough residue must not touch it.
- Grader integrity: `walkthrough.sh`/`evals.json` define what "pass" means.
- Grader inputs: assertions, expected outcomes and walkthrough scripts answer
  the task when the evaluated subject can read them.
- The pass-rate bar: a blessed floor must not be lowered or bypassed.

## Trust boundaries

1. Skill directory (potentially untrusted, e.g. a contributed skill) →
   walkthrough subprocess.
2. Walkthrough subprocess → filesystem and network.
3. User-supplied `--agent-cmd` command → filesystem and network (runs with
   the caller's privileges, one run per eval case, with fresh client state
   per trial: a fresh sandbox `HOME`/temp and an environment rebuilt down to
   `PATH`, locale, OS infrastructure, the `DO_HARNESS_*` contract, and names
   the caller passed explicitly with `--agent-env`).
4. External executor (`--agent-executor`) → the isolation mechanism a caller
   declares for an isolated run. It is verified, never trusted: the harness
   runs its own probe through the template and refuses the run unless the
   probe cannot read the canaries.
5. Database (baselines/bless history) → eval gate.
6. Agent-visible workspace → evaluated subject: the subject sees what the
   fixture declares, and both arms see the same set.

## Threats and mitigations

| Threat | Mitigation | Evidence |
|---|---|---|
| Walkthrough writes outside the sandbox | Each skill runs in a `tempfile` root with skill files copied in; `DO_HARNESS_ROOT` points at that root | `eval_sandbox.rs` |
| The subject reads the grader's assertions or expected outcomes | `evals/` is never mirrored, and a `fixture_version: 2` declaration naming any skill's `evals/` tree is refused as an invalid fixture (lexically and after resolving symlinks) | `eval/fixture.rs`, `eval_sandbox.rs` |
| An undeclared repository path reaches the subject | A declaring fixture's workspace holds exactly its `agent_inputs`; a legacy fixture derives paths from its own text and is reported as `derived`, not silently treated as declared | `eval/fixture.rs`, `eval/orchestrator.rs` |
| The two arms of a comparison see different inputs | Both arms resolve the same fixture declaration, so the only difference stays the guidance payload | `eval/agent.rs`, `eval/trials.rs` |
| An agent trial inherits the caller's client state, session history, or ambient credentials | Every trial starts with a fresh sandbox `HOME` and temp directory, and the inherited environment is rebuilt from scratch: `PATH`, locale, OS infrastructure, and the `DO_HARNESS_*` contract only, plus names the caller passed explicitly with `--agent-env`; nothing else survives, so two trials share no client history and an unnamed credential cannot leak | `eval/agent_state.rs` |
| A caller's leftover `DO_HARNESS_*` shell variable steers the agent | The scrub clears the environment before the harness sets its own contract variables, so the agent only ever sees the ones this run set | `eval/agent_state.rs` |
| An isolation claim is trusted without evidence | An isolated run names an executor template and the harness probes it before the first trial: the probe reads two canaries it placed itself — one in a sibling temp directory (the grader-path case) and one in the host state root (the `HOME` case) — by absolute path and reports whether the marker came back. "Unreadable" is only evidence because the harness knows the file exists; absence from cwd is never accepted | `eval/agent_isolation_probe.rs` |
| An isolated request runs uncontained because the mechanism could not enforce it | A probe that can read either canary, cannot read the permitted input, reaches the controller's loopback endpoint under `--agent-network blocked`, or cannot run at all refuses the run **before any trial launches** (zero launches) — never falling back to trusted-local | `eval/agent_isolation_probe.rs`, `eval/orchestrator.rs` |
| The isolation a run actually had is unrecorded or drifts from the declaration | Every report records requested and effective level, the executor identity as a SHA-256 of the template (never the template text, so no host path enters a report), the declared network reach, the credential **names**, and a digest over the whole non-secret declaration; both arms share one policy, so an equal digest proves identical declared conditions | `eval/agent_isolation.rs`, `eval/render.rs` |
| A walkthrough cannot find the fixture it needs | The grader's own tree is not in the workspace, so a walkthrough reads its fixtures through the script's own path (the controller copy) and writes only residue into the sandbox | `.agents/skills/*/evals/walkthrough.sh`, `tests/eval_grader_assets.rs` |
| A derived workspace silently changes what `init` detects | A skill that scaffolds a repository declares an empty `agent_inputs` (fixture version 2), so the workspace stays greenfield instead of carrying repository paths its prose merely mentioned | `eval/fixture.rs`, `tests/eval_grader_assets.rs` |
| Grader files swapped after blessing | SHA-256 baselines fail drift until `--bless`; the hash covers content, executable bits, and is size-capped | `eval_integrity.rs`, `eval.rs` |
| Anonymous or coerced re-bless | `--bless` requires an approver (`--approver`, `DO_HARNESS_APPROVER`, or git email) and appends an immutable history row | `eval/orchestrator.rs`, `repo_eval.rs`, `0012_bless_history.sql` |
| Oversized grader exhausts memory | Grader files larger than 1 MiB are rejected | `eval_integrity.rs` |
| Failure detail leaks unbounded output | Captured stderr is truncated to a 500-char tail (observability, **not** containment) | `eval_walk.rs` |
| Malicious `cli:` assertion runs arbitrary argv | Reserved root flags are rejected, but the command itself is not sandboxed | `eval_assert.rs` |
| Runaway or hung agent command (`--agent-cmd`) | Explicit user-supplied command; killed after `--agent-timeout` seconds; stdout/stderr captured and bounded | `eval/agent.rs` |

## Explicit non-goals (residual risk)

- **No syscall sandbox.** There is no seccomp filter, network namespace,
  cgroup, or gVisor. A walkthrough runs with the caller's full environment; an
  `--agent-cmd` trial runs with a scrubbed environment and a fresh `HOME`, but
  either process can still open sockets and touch any path the caller can. The
  client-state scrub and the declared input allowlist shape what a trial
  *starts from*; they are not a boundary against a subject that walks `..` or
  reads an absolute path, which is the untrusted-executor case the isolated
  mode exists for.
- Every JSON report carries `isolation_level` and an `isolation` record.
  `trusted-local` means filesystem and client-state shaping only, never
  security isolation. `isolated` means the declared executor passed the probe;
  it is evidence about the probe's reach, not a proof about every process the
  executor might start. Network reach is declared (`--agent-network`) and
  *observed* by the probe, but the harness does not enforce it — the executor
  does. A consumer that needs containment must still provide the outer
  container/VM and must never read `trusted-local` as a containment claim.
- Therefore: run `do-harness eval` only on skills you trust, and only pass
  `--agent-cmd` commands you would run by hand, or wrap the whole command in
  an outer sandbox (container/VM) in CI. The sandbox exists to keep *residue*
  hermetic and client state fresh, not to contain hostile code.
