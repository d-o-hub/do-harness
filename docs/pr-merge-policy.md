# PR Merge Policy and Server Governance

This document describes repository PR merge policy enforcement, ruleset drift
detection, and the strict GitHub server-side boundary.

## Overview

Computational harness checks provide fast, reproducible local and CI evidence.
However, merge safety ultimately depends on server-side protection rules that
cannot be bypassed by merge automation or client misconfiguration.

The merge policy contract is declared in `plans/pr-merge-policy.toml`.
Compliance is checked via:

<!-- example: id=doctor_pr_policy_cmd classification=illustrative reason="Doctor pr-policy CLI command syntax" -->
```bash
do-harness doctor pr-policy --format json
```

Exit codes:
- `0`: PASS — server rulesets match expected configuration.
- `1`: DRIFT — server rulesets diverge from `plans/pr-merge-policy.toml`.
- `2`: UNKNOWN — permissions, API failure, or malformed policy prevent verification.

## Derived mode: repositories without an overlay

`plans/pr-merge-policy.toml` is **optional**. An adopting repository that never
writes one still gets a merge decision, because the authoritative rules already
exist server-side and are read from
`GET /repos/{owner}/{repo}/rules/branches/{base}` plus the repository's merge
settings. The overlay is a strict tightening, not the only source:

| Overlay | Source of truth | Behaviour |
| --- | --- | --- |
| present | `plans/pr-merge-policy.toml` | Unchanged, including the drift gate |
| absent | the server ruleset | Rules derived; `doctor pr-policy` reports them read-only |
| absent, rules unreadable | — | `policy_unavailable`, still fail-closed (exit 2) |

The derived rules' digest is the required-policy identity the merge receipt
binds, so a ruleset change between collecting the snapshot and merging
invalidates the receipt exactly like a moved head SHA. What counts as a change
is policy *content*, not the bytes of a file: see
[policy identity](#policy-identity-content-not-file-bytes).

**Required-check identity is `(context, integration_id)`, not the context name.**
A required context is satisfied only by a check run whose owning `app.id` equals
the ruleset's `integration_id`. A run named `CI / Required` published by a
different app is blocked as `required_check_app_mismatch`; a run that carries no
app id fails closed rather than assuming it matches. A ruleset entry with
`integration_id: null` is matched on the context alone, because that is all the
server asked for.

Two contradictions are reported rather than silently tolerated:

- the ruleset permits only merge methods the repository disables
  (`policy_drift` with the derived wording);
- the ruleset requires no status checks at all. This is a **warning**, never
  proof: an empty required set says nothing about whether any check ran, and the
  checks module still fails closed on an empty check set.

A repository whose merge settings the API does not report (they are returned
only to a caller with admin permission) is treated as *unknown*, not as "every
method disabled": absence of a field is not a `false`.

## Enforced Ruleset Requirements

Targeting the default branch (`main`), active rulesets must enforce:

1. **Review Thread Resolution:** `required_review_thread_resolution: true`.
   Every conversation thread must be explicitly addressed or resolved on GitHub.
2. **Required Status Checks:**
   - Strict status check policy: `strict_required_status_checks_policy: true`
     (head branch must be up to date with base before merging).
   - Mandatory check contexts:
     - `pr-required` (app ID `15368` / GitHub Actions) aggregating all platform builds.
     - `semver` (app ID `15368` / GitHub Actions) protecting public crate APIs.
3. **No Standing Automation Bypass:**
   - `bypass_actors: []`.
   - `current_user_can_bypass: "never"`.
   - Normal automation and owner accounts must obey branch rules.
4. **Code Quality and Security Scanning:**
   - CodeQL alerts threshold: `high_or_higher` security alerts, `errors_and_warnings`.
   - Code quality severity: `errors`.
   - Deletion protection: `deletion: true`.

## Solo-Maintainer Model

For solo-maintained repositories, `required_approving_review_count` remains `0`.
Mandatory approval count is not fabricated through bot reviews or synthetic accounts;
instead, server enforcement guarantees conversation resolution and required CI checks
pass before any merge can complete.

## Author Policy (`[pr] author_policy`)

Merging was restricted to own/bot/admin-authored pull requests with no way to
relax that. It is now a declared policy whose default is the safe value:

| Value | Merges | Notes |
| --- | --- | --- |
| `owned` (default) | own, bot, and admin/collaborator authors | today's behaviour |
| `owned-or-external-green` | also an external author, when fully green | opt-in |

`--author-policy <POLICY>` on `pr sweep` overrides the key for one invocation, so
a permissive repository can be swept under the tighter boundary without editing
the file. Precedence is flag, then `[pr] author_policy`, then the compiled-in
`owned`.

**"Green" is not a separate judgement.** Under the relaxed policy an external
pull request merges only when the readiness snapshot carries zero blockers — the
same snapshot that gates an owned merge, so the required-check identity rules
from the derived-retirement work, the conversation dispositions, the findings
policy, `CLEAN`/`MERGEABLE` merge state, and proved ancestry all apply unchanged.
Relaxing *who may merge* relaxes nothing about *what must be true*.

**The relaxed policy never widens writing.** An external branch is read and
merged, never modified: no `update-branch`, no auto-merge disarm, no
`@dependabot rebase`, no closure, no thread resolution, no push. That boundary is
structural — the owned path's write helpers are simply not called on the
external path — so no policy value can turn a merge permission into a licence to
rewrite someone's branch. A pull request that *needs* one of those writes is
reported instead:

| Situation | Outcome |
| --- | --- |
| external, zero blockers | merged |
| external, any blocker | `skipped` + the blockers, plus `external_blocked` |
| external, behind its base | `skipped: external_behind` — only its author can update it |
| external, auto-merge armed | `skipped: external_auto_merge_armed` — disarming is a write |
| draft, or `hold`/`wip`/`do-not-merge` | `skipped: draft` / `skipped: held`, for **every** author |
| permission unreadable (`403`) | `skipped: unknown_identity` — never mergeable under any policy |

A draft or a hold label stays a hard stop whichever policy is in force: those are
the author's or a maintainer's own decisions, and a wider merge policy is not a
licence to override them.

The policy that authorised a run is recorded as `author_policy` in the sweep
report, and the effective value together with the input that established it
(`flag`, `repository` or `default`) is bound into the merge receipt, so an audit
can tell which rule permitted a merge rather than inferring it from
configuration that may have changed since. See
[revision-bound evidence](#revision-bound-evidence-before-automated-writes).

### A declaration that cannot be read is an error, never the default

`do-harness.toml` is optional: a repository with no file gets the built-in pack
and the compiled-in `owned` policy. That is the **only** fallback. Every other
way of failing to obtain the declaration — bytes that are not valid UTF-8, a
directory named `do-harness.toml`, a permission error, malformed TOML, or a
non-string `author_policy` — is a configuration error (exit `2`) that names the
file. `pr sweep` resolves the policy before its first `gh` call, so no
inventory, sweep state, or branch update happens under a rule the repository
never resolved. `pr ready` resolves it the same way before its first `gh` call,
because the receipt it issues has to name the rule the write path will apply: a
snapshot that cannot say which eligibility rule it was collected under is not
evidence.

`pr explain` validates the declaration *even when a valid `--author-policy` flag
wins*, and reports from one snapshot of the file. Execution keeps the flag-first
precedence of #519: an explicit flag is returned before the file is read, so a
broken declaration cannot block a deliberately narrow invocation. The difference
is deliberate rather than an inconsistency — the flag states what *this
invocation* may do, while the file states what *the repository* decided, which
is exactly what a diagnostic has to be able to report.

### Upgrade order: the flag before the key

`Config` carries `#[serde(deny_unknown_fields)]`, so a `do-harness.toml` holding
a `[pr]` table is **rejected outright** by a binary that predates this key — not
ignored, and not just for `pr` commands: `verify`, `status`, and every other
config consumer fail closed with `invalid config file … TOML parse error`. The
deployed-binary check is real, not theoretical: a 0.4.5 binary given a config
with `[pr]` exits 2 on `verify --only fmt`.

Failing closed is the right direction — an older binary never silently merges
under a policy it cannot read — but it means the ordering matters when a
repository adopts the key:

1. upgrade every installing binary first (`do-harness upgrade`, or reinstall);
2. only then commit `[pr] author_policy`.

Until the whole fleet is upgraded, use the flag. `--author-policy` needs no
config support, works on any binary new enough to have it, and narrows or widens
a single invocation — so a repository can run one relaxed sweep without writing
the key at all. The flag also cannot be *read* by an older binary: it fails with
`unexpected argument '--author-policy'` and exit 2, which is a visible scripting
error rather than a silent policy downgrade.

## Findings Policy (`[findings]`)

The `[findings]` table declares how CI findings are tracked:

- `policy = "managed-backlog"` (default): introduced and regressed findings
  block, and critical findings stay blocked until they carry a linked issue or
  an authorized disposition. Pre-existing findings outside the changed code are
  tracked with a linked issue instead of silently expanding every PR's scope.
- `policy = "strict-zero-baseline"` (opt-in): every actionable finding blocks,
  including the pre-existing backlog. Choose it when the repository wants no
  merge until the backlog is gone.
- `max_new_issues_per_run` (default 20, hard-capped at 20) bounds issue creation
  so a noisy pipeline cannot flood the tracker.

Changing a threshold never clears a finding: a critical security finding is a
blocker whatever the configured severity floor is.

Workflow-level notices that `GitHub` reports against the workflow directory
rather than a source file (a deprecated action runtime, a runner-image
migration notice) are recorded as infrastructure signals and never gate a
merge: they describe the platform, not a defect the change introduced.

## Operator Remediation

When `do-harness doctor pr-policy` reports `DRIFT`, the JSON or text output
identifies the specific `rule_type`, `field`, `expected`, `actual`, and `remediation`.

### Break-Glass Emergency Procedure

In an emergency where GitHub Actions is down or emergency fixes must be applied:
1. The repository administrator opens the GitHub repository Settings -> Rules -> Rulesets.
2. An authorized operator temporarily modifies bypass rules for a specific administrator session.
3. Once the emergency is resolved, bypass settings are reverted to `never` and verified with:
   `do-harness doctor pr-policy`.

## Revision-bound evidence before automated writes

A green decision is evidence about a revision, not a permission to write. Every
automated write in this harness therefore answers three questions before it
mutates anything: *which* decision the evidence belongs to, *whether* the
authoritative state still matches it, and *what* the caller should do when it
does not.

The merge receipt (`pr ready --format json` → `authorization.receipt`, schema 3)
binds:

| Input | Why it is bound |
| --- | --- |
| `pr`, `repository` | a receipt from another pull request or another repository is not evidence for this one |
| `operation` | the write the evidence authorizes (`merge`) |
| `head_ref_oid`, `base_ref_name`, `base_ref_oid` | the candidate revision and the base the decision was made against |
| `checks_sha256`, `conversations_sha256`, `findings_sha256` | the classified check set, the conversation ledger, and the finding provenance |
| `policy_identity`, `policy_source` | the required policy content that decided, and where it came from |
| `author_policy`, `author_policy_source` | the CLI eligibility rule, and which input established it |
| `ancestry*` | the proved `(base, head)` relationship |
| `issued_at_unix`, `expires_at_unix`, `generation_seconds` | how long the evidence may be reused, bounded by what collecting it cost |

`snapshot_sha256` is the canonical digest of all of them. A supplied receipt can
only ever *downgrade* a fresh decision — to `UNKNOWN` with a structured reason —
never upgrade one, and it is never refreshed onto a different commit, base,
policy, or operation.

Because the eligibility rule is bound together with the input that established
it, a receipt sealed by a run using an explicit `--author-policy` is evidence for
*that* invocation: re-validating it under the repository declaration is a
`receipt_policy_changed` refusal, not a silent re-interpretation of what it
authorized. Reproduce the scope (the same flag, the same declaration) when
re-validating.

### Where each write is guarded

| Write | Evidence record | Preflight re-read | Atomic precondition | Residual race |
| --- | --- | --- | --- | --- |
| `pr sweep` branch update | the snapshot that decided the branch is behind | the PR is re-read after the update | `PUT …/pulls/N/update-branch` with `expected_head_sha` (the API refuses a moved head) | the dependency bot's rebase is asynchronous: it can move the head after the call, and only the next snapshot sees it |
| `pr sweep` merge | the `pr ready` receipt, sealed under the resolved eligibility rule | `FINAL_READY` recomputes the whole snapshot *and* re-reads `[pr] author_policy` | `gh pr merge --match-head-commit <head>` | the policy re-read is a preflight, so a declaration committed between the re-read and the merge applies to the next run; the head precondition stays atomic |
| disarming auto-merge, closing a superseded PR | the snapshot, plus the no-effect proof for a closure | state is re-read after a failed mutation | none: the API offers no expected-revision form | a raced closure or disarm is reported, never retried blind |
| release publication | `release_sha`, the journal, and the `release/verified/<tag>` commit status | every job asserts its checkout is `release_sha`; `tag-ready` compares `refs/tags/<tag>^{commit}` | the tag is created once and never moved | a tag pushed concurrently fails the readiness stage; recovery reconciles against observation instead of the journal |
| task advance or completion | the latest task-scoped beat and the canonical input manifest | inputs are re-checked inside the transaction | one transaction rolls the task and its event back together | the filesystem is not a participant in that transaction, so a worktree must stay stable while the transition runs |
| a commit on a protected branch | none | `git branch --show-current` at commit time | none (`--no-verify` bypasses the hook, which `AGENTS.md` forbids) | a convenience guard, deliberately not a security boundary |

Two gaps are named rather than papered over: the branch-recovery comment depends
on a third party doing the rebase, and the closure and disarm commands accept no
expected revision. Both are the reason the state machine re-reads the pull
request after any uncertain mutation and reports the observed state.

### Policy identity: content, not file bytes

`policy_identity` is a digest of the *typed* policy content that decided: the
source that decided, the required check contexts together with their pinned app
ids, and the review and merge rules. It is computed by serializing the parsed
configuration, so:

- adding a comment or reordering keys in `plans/pr-merge-policy.toml` or
  `do-harness.toml` leaves a valid receipt valid — nothing about the decision
  changed;
- adding or removing a required context, re-pinning its `integration_id`, or
  moving the eligibility rule from the compiled-in default to a declaration
  invalidates the receipt, even when the candidate revision is unchanged;
- editing an advisory skill or any other guidance document never invalidates
  anything, because no advisory content is part of the decision.

The CLI eligibility rule is bound by its own fields (`author_policy`,
`author_policy_source`) in the same snapshot digest, so it is compared and
reported separately: a rule change and a required-content change are different
answers, and both are reported as `receipt_policy_changed` naming which one
moved.

A stale receipt is reported as `receipt_policy_changed` (the rule or the
required content moved), `receipt_changed` (the snapshot moved),
`receipt_expired` (the reuse window closed), or `receipt_invalid` (the document
is malformed, is for another PR, or authorizes another operation). Every one of
them carries a `next_step`, because the only thing that resolves stale evidence
is a new snapshot: its `next_step` reads, for example, `re-run do-harness pr
ready <PR> --format json and review the new snapshot before approving again`.
It is always a revalidation, never a way to carry the old approval onto a new
revision.

`policy_revision` is still reported: it is the raw file `sha256` (or the derived
rules digest) an operator can compare against a checkout. It is deliberately not
bound, because a file hash moves for reasons that do not change a decision.

### What the CLI verifies, and what the host must enforce

The CLI verifies the snapshot it collected: merge state, the classified required
checks, the conversation ledger, the finding provenance, the proved ancestry,
the required policy content, and the eligibility rule it resolved from the
repository declaration. It verifies that a supplied receipt still describes that
same snapshot, policy, and operation.

GitHub decides whether a review counts. The CLI reads its aggregate
`reviewDecision` twice per snapshot and repeats collection before merging.
`REVIEW_REQUIRED` blocks even an eligible author on a clean head. With a
positive approval minimum, only `APPROVED` satisfies the gate. Missing evidence
returns `approval_unavailable` and no receipt. A zero minimum still permits
solo-maintainer workflows. The CLI cannot independently identify the human
behind an account or establish whether a check suite is honest.

The overlay and the active ruleset must agree. For example, if one requires
two approvals and the other requires one, `policy_drift` reports both counts.
Reconcile them at the stricter minimum after independent review. Without an
overlay, the highest applicable server minimum wins. Both paths check required
contexts against the publishing app. A local skip list cannot supply missing
evidence. The head precondition protects the commit during the final request.
GitHub must enforce any review or ruleset change after the last read.

### Downstream example

Consider a Standard adopter updating a pinned shared skill as described in
[template issue #1238](https://github.com/d-o-hub/github-template-ai-agents/issues/1238).
Compare the old pin, the local copy and the proposed update, preserving local
commands, `AGENTS.md` and policy. The shared skill may suggest
`--author-policy owned-or-external-green`. That flag can make an external PR
eligible for automation. It cannot provide the one maintainer review required
by the adopter's protected branch.

Require that review in GitHub, protect the policy files with code owners,
dismiss stale approvals on push and disable bypass. If using the overlay, match
the server settings there and run `do-harness doctor pr-policy` from a trusted
checkout. Use `pr explain` for offline eligibility and `pr ready <PR>` for live
evidence. A proposed change to policy must pass the existing host rules.
Markdown roles and local `required_reviewers` names cannot authenticate a
reviewer. A nonempty local list is unsupported and blocks the merge.

| Operation | Executor and intent | Approval authority |
| --- | --- | --- |
| Branch update | Sweep with update enabled and the expected head | GitHub branch permissions and protections |
| Merge | Sweep with `--execute --merge`, eligible author and fresh receipt | GitHub required reviews and protected checks |
| Release | Release workflow with the verified candidate SHA | Host permissions and configured environment reviewers |
| Policy edit | Contributor proposes a PR under the existing rules | Existing protected branch and required code owners. The CLI cannot enforce independent review on an unprotected branch |
