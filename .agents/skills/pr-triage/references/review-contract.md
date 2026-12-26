# Review contract

Review only the changed semantic units: the `do-harness` residual when
available, otherwise the PR diff. Do not review unrelated files.

## Review Depths

When semantic routing is active (`scripts/semantic-route.sh`), review depth selects the reasoning depth. Every depth still reports concrete defects with evidence and minimal fix rather than generic commentary.

### cheap
Used for high-confidence non-behavioral changes (e.g. docs, test assertions, comments):
- Changed-unit correctness and obvious regression
- Tests/docs coherence with implementation
- Minimal verification budget

### focused
Standard review depth (current default):
- Changed-unit logic and edge cases
- Immediate local callers and error paths
- Standard review contract

### deep
Full reasoning review for high-risk changes (public API, security, state machines, cross-file invariants):
- Public API compatibility and breaking contract changes
- Cross-file invariants and state machine transitions
- Concurrency, races, and resource lifecycle (for async code, flag: cargo-cult `spawn_blocking` on short bounded CPU, unbounded spawn fan-out without backpressure, holding locks across `.await`, or repeatedly-ready spin loops — see `.agents/skills/tokio-performance/SKILL.md`)
- Persistence, data integrity, and database schema consequences
- Security and failure-path analysis

## What to hunt

Report only defects in these categories:

- Correctness and edge cases
- Security and authorization
- Data integrity and transaction semantics
- Concurrency, races, and resource lifecycle (e.g. Tokio workload-aware offloading, lock-across-.await; see .agents/skills/tokio-performance/SKILL.md)
- Compatibility: API breaks, migrations, versioning
- Error handling and failure propagation

## Finding format

Every finding is exactly:

```
path:symbol — SEVERITY — failure mode: <what goes wrong and when>
evidence: <the specific line or construct>
smallest fix: <the minimal change>
```

- `SEVERITY` is `blocking` or `minor`. Only `blocking` stops the merge.
- `minor` findings are posted in the PR comment but do not block.

## Output budget

- At most 5 blocking findings per PR, plus at most 5 minor ones.
- No praise, no summary, no restating the diff, no suggestions outside the
  categories above.
- If nothing is found, say `no blocking findings` in one line.

## Caller checks for changed public signatures

Before concluding, run a caller check for every changed public signature or
export. Evidence belongs to the exact revisions you reviewed: never switch a
branch, check out the base, or write the index to get it.

1. **Record the revisions.** Use the identities already resolved for `pr review`
   (`merge_base`, the review `head`, and the merge-impact `base_sha`); in the
   plain Git fallback resolve them yourself with `git rev-parse`. Write the full
   base and head commit ids into the review evidence. A head that moved after
   the evidence was taken — force-push, rebase, branch update — invalidates it:
   re-run against the new ids, never reuse the old finding.
2. **Check object availability.** `git cat-file -e <commit>^{commit}` for each
   revision. A missing object makes the check incomplete, never compatible.
3. **Select names from the declaration.** A review unit's `header` is git's
   function anchor and its `id` is `path:new_start`; both are navigation hints,
   not declarations. Confirm the removed or renamed declaration in the base tree
   (`git show <base>:<path>`) before choosing names, and search the old and the
   new name.
4. **Search each tree separately.** `scripts/callers.sh --base <base> --head
   <head> --name <old> [--name <new>]` resolves the ids, proves both objects
   exist, runs `git grep -nF -e <name> <rev> --` per revision (never in the
   working tree), and labels each match `declaration`, `alias` or `reference`
   with a short excerpt, capped by `--max-results`. Plain Git fallback:
   `git grep -nF -e <name> <rev> --`.
5. **Inspect the match before reporting breakage.** Open the matched import,
   declaration and call, and compare both revisions to establish what this PR
   introduced. Blocking is a reference at the head that still names a symbol the
   PR removed. Not a finding: a declaration, an alias that keeps the old name
   exported (`export { parseNew as parseOld }`), or a caller the PR already
   updated — the same text at the head is not automatically the same symbol.
6. **Cite revision and path** in a confirmed finding:
   `src/consumer.ts:1@<head sha> — blocking — failure mode: …`.
7. **Bound the evidence** to the matching locations and short excerpts.
   Unrelated source never enters the review context: no surrounding file dumps,
   no scan of trees the PR did not touch.
8. **Zero matches prove nothing.** Tracking, code generation, re-exports, a
   dynamic reference, or a private name colliding with the public one all defeat
   a text search, so a clean search is not a compatibility claim. External code
   search (`gh api search/code`) is discovery only: it may not index the head,
   so it is never evidence.
9. **Report incomplete coverage explicitly.** A missing object, an unresolvable
   revision, a capped result set, or a reference you cannot resolve is stated as
   `caller check incomplete: <reason>` with both revisions, and it goes to
   [Escalate instead of blocking](#escalate-instead-of-blocking) instead of
   becoming a blocking guess.
10. **Keep the check outside the gate.** It adds no proof claim, no decision and
    no merge authority to `pr review`: it informs a finding's evidence, never
    the proof classification or the compact agent envelope.

Also, for every changed unit:

- Note removed or weakened tests that previously covered it.
- For dependency changes, rely on the dependency tooling; do not read lockfiles
  unless a finding depends on their contents.

## Do not report

- Formatting, naming, and style that sensors or linters already enforce.
- Speculative concerns without a concrete failure mode and evidence.
- Missing tests unless the behavior change is untested and risky.

## Escalate instead of blocking

Human decisions (product behavior, intentional API breaks), privileged changes
(CI, release, security policy, agent instructions), and anything you cannot
verify with evidence go to the sweep report as escalations.
