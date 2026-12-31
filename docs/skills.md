# Skills

Skills are the harness's feedforward guides: markdown directories an agent
loads before coding, paired with executable evals that prove the guidance
works. Sensors are the feedback half (they fire after a change); skills try
to prevent the fire. See `docs/cli.md` for the command reference
(`skills suggest`, `skills drift`, `eval`, `overlap`, `distill`, `learn`).

## Where skills live

- `.agents/skills/` — the source of truth. Every skill the harness evaluates
  lives here.
- `crates/do-harness/templates/skills/` — the scaffolded subset (`harness` +
  `skill-creator`) embedded into `do-harness init` output for adopting
  repositories. One-way sync only: templates mirror the canonical files
  byte-for-byte, enforced by the `skills` sensor
  (`scripts/check-skills-sync.sh`). Edit the canonical copy, never the
  template. `bash scripts/check-skills-sync.sh --write` mirrors the canonical
  files into the existing template subset and then re-runs every check, so a
  canonical edit is repaired mechanically instead of by hand `cp`.
- The development-methodology skills (HTN planning, spikes, event modeling,
  distillation) describe how to build do-harness itself and are intentionally
  not scaffolded into adopting projects.

## The skill catalog

| Skill | Purpose |
|-------|---------|
| `codacy-analysis-cli` | Run local static analysis with the Codacy Analysis CLI |
| `codacy-cloud-cli` | Query Codacy Cloud issues, findings, PRs, tools, and patterns |
| `codacy-code-review` | Enrich pull request reviews with Codacy quality and coverage data |
| `configure-codacy` | Tune Codacy configuration to a project and cut noise |
| `configure-codacy-cloud` | Tune an existing Codacy Cloud repository configuration |
| `crates-io-name-check` | Verify crates.io name availability before publishing |
| `event-modeler` | Type-safe event-sourced slices (commands, events, projections) |
| `eval-maintenance` | Read-only drift triage and reviewed fixture proposals around behavior changes |
| `fail-closed-proxy` | Fail-closed tool-call mediation with audit and metrics |
| `harness` | Feedforward guides + feedback sensors, self-correction, steering loops and the [edit feedback pilot](edit-feedback.md) |
| `htn-planner` | Decompose objectives into task networks with precondition guards |
| `issue-to-pr` | Turn open issues and pending plan tasks into focused pull requests |
| `move-only-decomposition` | Split files at the line ceiling without behavior change |
| `nested-build-isolation` | Keep nested cargo/coverage builds from interfering |
| `npm-github-publish` | Publish npm packages via GitHub OIDC Trusted Publishers |
| `pr-triage` | End-to-end GitHub PR triage, review, and merge |
| `setup-coverage` | Set up coverage reporting and upload it to Codacy |
| `skill-creator` | Scaffold, validate, and evaluate new skills |
| `skill-distiller` | Compress verified traces and fixes into reusable skills |
| `spike-runner` | Isolated de-risking spikes for uncertain APIs or integrations |
| `tokio-performance` | Workload-aware async rules and review flags |

### Vendored Codacy skills

The six `codacy-*`, `configure-codacy*`, and `setup-coverage` skills are
vendored from [`codacy/codacy-skills`](https://github.com/codacy/codacy-skills)
at commit `caa5d6f7f1f7261e469b2de7951707c553b23ee4`. Their shared glossary
lives at `.agents/references/glossary.md`, which is where the upstream
`../../references/glossary.md` links resolve from a skill directory. Each skill
is pinned in `.agents/skills-manifest.toml`; `do-harness skills drift` reports
any local edit as drift instead of updating silently.

Two local adaptations keep the vendored trees inside this repository's gates,
and both are recorded in the manifest header:

- `configure-codacy`'s body exceeded the skill structure gate's
  progressive-disclosure limit, so Steps 0/4/6 and the per-tool tips moved
  verbatim into that skill's `references/`. `SKILL.md` keeps a condensed
  summary plus a pointer for each.
- A `**Field reference**` paragraph in `configure-codacy-cloud` became a
  heading so `markdownlint` (MD036) passes.

Re-vendoring a newer upstream commit means copying the six directories again,
re-applying those two adaptations, refreshing the `content_sha256` pins with
`do-harness skills drift --format json`, and updating the commit recorded here.

## Progressive disclosure

Never read every `SKILL.md` up front. The catalog is a metadata index first:

1. `do-harness skills suggest --query "<task>" --limit 5` ranks skills by
   frontmatter metadata only (offline, deterministic).
2. Inspect the candidate metadata (name, description, path).
3. Select the one or two skills whose contract matches the task.
4. Read only the selected `SKILL.md` plus the `references/` files it names.

## Authoring and grading

New skills go through `skill-creator`: scaffold → write `SKILL.md` with
frontmatter (`name`, `description`) → add graded `evals/evals.json` cases
(explicit, implicit, contextual, and at least one negative out-of-scope case)
→ hermetic `evals/walkthrough.sh` → `quick_validate.py` → `do-harness eval
--skill <name>` → `--bless` with an approver. CI runs `eval
--strict-fixtures` so thin datasets fail instead of passing silently, and a
fixture that grades nothing, or grades assertions and passes none of them,
fails the run on its own (`VACUOUS-MISS`): no blessed floor is needed for a
walkthrough that never ran to be red.

`do-harness eval --drift` is the read-only half of fixture maintenance: it
reports duplicate and missing case IDs, broken fixture and grader references,
ungraded assertions, grader identity drift, and repository paths a skill maps
that no case covers — always as review signals, never as failures, and never
rewriting or blessing anything. The `eval-maintenance` skill turns that report
into classifications and reviewed proposals.

`do-harness eval --plan --base origin/main` is the read-only planning half: it
reports which skills' evals a committed change affects, so a wrapper can run
those instead of the whole suite. Selection is declared, never inferred, in the
`[eval-plan]` table of `do-harness.toml` (`docs/cli.md` documents the keys and
the report). Three rules keep it honest:

- A path under `.agents/skills/<name>/` selects `<name>` implicitly, so editing
  a skill's own guidance needs no entry.
- A mapping's `depends-on` names the other mappings it implicates, so one
  shared helper selects every skill whose evals grade it.
- Everything the plan cannot bound widens to the full suite instead of
  narrowing: an unmapped executable change, a mapping the head table removed,
  an unreadable base revision, and a shallow checkout. Documentation paths and
  the table's own file are omissions, because neither bounds an eval.

Planning runs no trial and writes no state, so it is safe in a pre-flight step;
the execution it selects stays a separate, explicit invocation.

`do-harness eval --history --compare` is the read-only record view: every run
keeps a versioned identity of the inputs its pass rate was measured under
(grader hashes, fixture contract, executor and isolation policy, declared model,
harness version, trial/lift protocol), and the comparison only pairs runs whose
identities agree. A changed identity is excluded with the differing fields
named, so an executor swap is never reported as a skill improvement; the
skill's own guidance is hashed separately, so editing a skill stays comparable
with the run it changes. `docs/cli.md` documents the report and the exclusions.

`do-harness overlap` warns when two skills drift past the accepted similarity
baselines in `plans/invariants.json`. `skills drift` checks manifest-managed
shared skills against their pinned commit and content digest (see
`docs/cli.md`). Both are advisories; the `skills` sensor (sync) is the
gate.

### Agent-visible fixture inputs

The grader owns `evals/`: assertions, expected outcomes and the walkthrough
are never mirrored into the workspace the subject runs in. What the subject
may read outside its own skill directory is a declaration, not a guess. A
fixture opts in with `"fixture_version": 2` and lists `agent_inputs`,
repository-relative paths that must exist and stay outside every skill's
`evals/` tree; the sandbox mirrors exactly that set for both arms, so the only
difference between them stays the guidance payload. A fixture without the key
keeps version 1, where the repository paths its own text names are mirrored —
compatible with the existing corpus, and reported as `derived` rather than
`declared`. `do-harness eval --format json` states the effective contract per
skill under `fixture_inputs`.

### Task-level success and pass@k

An assertion rate answers how many checks passed, which is not the same
question as whether the task was done: one failed functional check can hide
behind dozens of passing nonfunctional ones. Every graded assertion is
therefore **required** by default, and a fixture opts an assertion out — as a
diagnostic — by naming it verbatim in the case's `optional_assertions` array.
A case whose every assertion is optional is reported as ungraded, not as a
success, and `--strict-fixtures` names it.

Binary task success for one attempt is: the executor's own evidence is valid
and every required assertion passed. `do-harness eval --format json` reports it
additively under `task_success`, keyed by case, repeat and arm, next to the
unchanged assertion fields:

- `k` is the number of independent attempts pass@k is evaluated at
  (`--trials`), and the per-arm block reports measured `attempts`, `successes`,
  `failures`, `ungraded`, `missing`, `excluded` (with its reason), and the
  success rate of each repeat under `per_trial`.
- `pass_at_1` is the mean per-task success rate; `pass_at_k` is the mean of
  `1 - C(n-c,k)/C(n,k)` over the tasks with `n >= k`. A suite that ran fewer
  attempts than `k` reports it as unavailable (`null`) instead of extrapolating,
  and repair cycles inside one trajectory are never counted as attempts.
- `paired` reports the with-skill minus without-skill difference in percentage
  points with a case-clustered 95% interval, the count of pairs, and every case
  that could not be paired (`missing`, `unmeasured`, or an exclusion reason).
  Repeated attempts of one case are one cluster, and a baseline that regenerated
  the guidance it was stripped of invalidates its pair instead of being
  compared.
- `signals` counts failure diagnostics per bounded reason code (`timeout`,
  `launch_failed`, `nonzero_exit`, `interrupted`, `invalid_evidence`,
  `missing_evidence`, `assertion_mismatch`) with the attempts and distinct cases
  behind each one against the arm's own totals. The signals overlap, so they are
  never summed into a failure total, and no stdout, stderr or command text is
  carried: one timeout on a ten-assertion case stays ten preserved assertion
  failures, one timeout and zero independently observed mismatches.

The text line carries the same numbers as `task=<successes>/<attempts>`,
`pass@1=` and `pass@k=`, so a 0.90 assertion rate over a failed task is visible
without opening the JSON. The blessed assertion floors keep their existing
meaning and are never derived from task-level metrics.

## Shared safety skills and drift management

Adopting repositories can import and pin shared safety skills—such as local context
sanitization (`private-data` or `fail-closed-boundary` from `d-oit/do-context-shield`)—by
declaring them in `skills-manifest.toml` (under `.agents/`):

```toml
[[skills]]
name = "private-data"
path = ".agents/skills/private-data"
upstream = "d-oit/do-context-shield"
upstream_path = ".agents/skills/private-data"
version = "1.0.0"            # informational; never compared
commit = "a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0"  # immutable 40-hex commit
content_sha256 = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855" # content digest
scope = "local_context_sanitization" # optional execution scope pattern
trigger = "pre_prompt_formatting"    # optional trigger condition
mode = "required"            # optional enforcement classification ("required" | "advisory")
required = true              # optional boolean flag
```

`do-harness skills drift` verifies local copies against these immutable pins without network
access or auto-updating. Drift is reported without silently overwriting locally customized skill
files, and moving branch references (such as `main` or `HEAD`) are rejected to ensure reproducible,
tamper-evident skill inputs.

> **Guidance vs. Runtime Integration Proof:**
> Importing or pinning a shared safety skill installs feedforward guidance (markdown rules and
> instructions) for agents and developers into `.agents/skills/`. It **does not prove or guarantee**
> that the adopting application actually routes prompts or data through the referenced security
> control at runtime (such as `do-context-shield` runtime proxies, sanitizers, or filters). End-to-end
> client integration proof requires runtime verification and testing within the adopting application.

## Auto-update (no stale docs)

`do-harness skills docs` keeps this page and the `README.md` Skills
section honest without loading a single skill body: it compares frontmatter
`name:` lines against the catalog table above, verifies every repo-relative
path named here exists, checks the README pointer, and resolves every relative
Markdown link a skill's `SKILL.md` entry point writes. That last claim is why
the command is also the gate for skill entry points: `docs/contracts.toml`
classifies the skill tree as fixture, so the maintained-document link gate
never reads a skill file, and a link one directory too shallow would otherwise
pass every check. Only entry points are read; a skill's reference bodies stay
unread. After adding, renaming, or removing a skill, run it with `--fix` (it
rewrites only the table rows; new rows arrive with an empty purpose cell for
you to fill — names are mechanical, purposes are judgment), then run it plain
to confirm. The `skills-docs` sensor runs the plain check in CI, so drift fails
the build instead of rotting silently.
