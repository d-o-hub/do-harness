# Open work: issues and plan residuals

> **Status:** live — the single queue for "what is left, who can move it, and what proves it".
> **Maintained:** update on every merge, close, or new blocker. Recorded 2026-12-29.

This file exists so the backlog is one list rather than a directory of epics plus a
GitHub issue tracker. Each row names the evidence that it is still open and the
smallest next action. A row whose next action needs a human is marked so: the
harness can write code, but it cannot grant a registry publisher, approve a spend,
or decide a design.

**Ordering.** Bugs land before a release proposal is cut or merged (AGENTS.md,
"Ordering the work"). #906 is held by that rule.

## Queue

| Item | What remains | Blocked by | Next action |
| --- | --- | --- | --- |
| **#805** *(bug, P0)* | Slice 1 merged (#911): the agent workspace no longer mirrors `evals/`, and every arm grades from the controller copy. Slice 2: the agent arm re-checks the stripped payload after every without-guidance trial and names the first contaminated case/trial (`BaselineTrials::contaminated_at`), so a re-created `SKILL.md`/`references/` reports `contaminated` and suppresses the paired lift instead of averaging a mixed baseline. Slice 3: the fixture declares its agent-visible inputs (`fixture_version: 2` + `agent_inputs`), a declaration naming any skill's `evals/` tree is refused as an invalid fixture, version-1 fixtures keep the derived behavior, and every report carries `fixture_inputs` (`version`, `source`, declared count). Remaining: outer isolation for an untrusted executor with a *denied* access test, and the isolation-level/eligible-count fields the policy evidence needs | the isolation slice needs a container/VM decision | the isolation slice after that decision |
| **#906** *(release)* | `chore(release): v0.13.0` opened by `auto-release`: 7 release-worthy commits, minor bump | **#805** (bug-first rule) | after #805 closes, approve the held `verify`/`semver` runs on `release/v0.13.0` and merge |
| #881, #880 | release publication stages and revision-bound evidence revalidation before automated writes | design decision per item | triage, then pick the smaller one (record stages) |
| #879, #878 | documented commands/flags validated against Clap; eval history compared only when configurations match | none | #879 next: a native check over the docs' CLI surfaces |
| #883, #884, #885 | eval selection from a diff, base/head comparison, portable eval maintenance skill | none | #883 first (selection feeds the other two) |
| #863 | attach `install.sh` and its SHA-256 to each GitHub Release | none | add the two assets beside `checksums.txt` in `release.yml`'s `release` job, with a parity test |
| #807, #895 | task-level success/paired pass@k reporting; an explicit repository-root product skill | #884 for the comparison half | triage both; they share the reporting surface |
| #753, #744, #890 | task dependency readiness, obsolete-assignment detection, incremental skill context on resume | none | experiments: each needs a recorded measurement, not just code |
| #755, #754 | recurring review findings as executable checks; client-runtime-free sensors after edits | none | experiments, same rule as above |
| #735 | retire the `serde_json` advisory waiver via the agentmesh migration | upstream migration | revisit when agentmesh publishes |
| #684 | 25 shell-routed sensors; the native set (`docs sync/links/examples/pins`, `metrics tokens`, `magic-numbers`, `check-invariants`, `ci-workflow-costs`) is done and every remaining entry has a recorded `wontfix` | each port needs its own cycle | port `docs impact` next, then re-argue one `wontfix` with the tool's portability surface |
| #682, #916 | `release scaffold` emitting a release workflow | the generated chain is reviewed against #682's acceptance list (`docs/releasing.md#what-the-generated-chain-covers-and-what-stays-yours`), the boundary decision is recorded in `plans/distribution-epic.md` and `plans/invariants.json`, and the offline chain proves partial publication, a failed consumer installation and the skipping retry | the two recorded deviations need a maintainer decision: emitting action SHAs (needs the network) and making `--dry-run` the default (would invert the documented adoption sequence) |
| **#919** | adoption of an existing repository: the plan-first `init` (#955), the shared adopter fixture (`tests/adoption_fixture.rs`), the release generator on the same fixture, and the new-versus-existing path in `docs/adoption.md#adopting-an-existing-repository` | a maintainer accepts the #682 deviations above | close #919 with #682 once that decision is recorded |
| #583 | both SDK packages implemented; neither is on a registry | **human**: PyPI trusted publisher, npm bootstrap publish, `sdk-pypi`/`sdk-npm` environments + variables | create the grants, then enable `PUBLISH_SDK_*` |
| #499, #458, #648 | fresh-context review verdict, adopter benchmark run, verification-timeline study | **human**: reviewers, spend authorization, sessions | run the recorded protocol for whichever gains capacity first |
| `libsql-distribution.md` | 0.10.0 rebase decision is due | **human**: rebase or re-defer | decide and record |
| `actions-lockfile-evaluation.md` | verdict Defer, four preconditions recorded | **human**: policy decision | leave deferred until a precondition changes |
| `dependency-checkpoints.md` | next checkpoint 2027-02-15 | calendar | nothing until then |
| guardian-proxy residuals | failed audit write still allows the call; caller identity from a client header; client errors echo upstream; no audit rotation and unredacted parameters | **human**: each changes the documented fail-open/audit contract | decide per item against `.agents/skills/fail-closed-proxy/SKILL.md` |

## Recently closed by this queue

- #899, #907, #908, #909 — a failing run could abort instead of reporting its verdict: `println!`/`eprintln!` panic when the sink refuses a write (`EPIPE`, `EAGAIN`, `ENOSPC`), and the panic hook then filed the abort as an internal defect, which is how the duplicates were generated. Fixed by #910: `output::out`/`output::err` retry a transient refusal and never panic, proved against the released `v0.12.0` binary (`/dev/full`: SIGABRT before, exit 1 after).
- #805 slice 1 — #911: the sandbox no longer mirrors `evals/`, and the deterministic and baseline arms grade from the controller copy instead of a directory the subject can write.
- #888 — #905: `lint` measures every guide in UTF-8 bytes against `[guides] budget-bytes`, and the entry point was cut from 47,749 to 31,627 bytes.
- #900, #892 — v0.12.0 was tagged but unpublished; the tagged recovery run published crates.io, npm, the immutable Release and the `release/verified/v0.12.0` receipt.
- #691 — release gate could not post a receipt (#690, #694); v0.7.0's receipt exists.
- #692 — this index omitted live records; #693 fixed it.
- #696 — `pin-project-lite 0.2.17` was yanked; #697 replaced it.
- #695 — the `dora_sensor` fixture inherited `CARGO_TARGET_DIR`; #701 fixed it.
- #702, #703, #704 — guardian-proxy and persistence hardening from a workspace review.

## How to use this file

1. Pick the highest row whose blocker is empty.
2. Implement it in its own worktree; verification is the repository's sensors, not this table.
3. When it merges, move the row to "Recently closed" with the PR number; when it gains a blocker, name the blocker exactly — "needs design", not "blocked".
