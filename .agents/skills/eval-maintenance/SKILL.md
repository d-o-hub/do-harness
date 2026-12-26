---
name: eval-maintenance
description: >
  Maintain and repair skill eval fixtures around a behavior-changing change:
  run read-only drift diagnostics with `do-harness eval --drift`, classify
  each affected behavior, and draft reviewed fixture proposals as diffs.
  Use when a PR changes skill-relevant behavior, an eval fails after a
  refactor, a fixture looks stale, or drift findings need triage into
  examples, assertions, or defect fixtures. Never weakens acceptance
  criteria: expectation, exclusion, grader, and floor changes require
  independent review, and nothing is blessed, deleted, or rewritten
  automatically.
license: Apache-2.0
metadata:
  short-description: Drift-triage and reviewed fixture proposals
---
## Guides
See references/classification.md for the decision table and
references/fixture-policy.md for provenance, pairing, and reporting rules.

# Eval Maintenance

Keep eval suites measuring what they claim across behavior changes, without
letting the implementing agent weaken its own acceptance criteria. All
diagnostics are read-only; every change to expectations is a proposal a human
reviews.

## Process

1. Inspect before touching anything: run
   `do-harness eval --drift --skill <name> --format json`. The report names
   duplicate and missing case IDs, broken fixture and grader references,
   ungraded assertions, grader identity drift, and mapped repository paths no
   case covers. Findings are review signals, not failures; a changed path
   alone is a signal, never an auto-bless.
2. Derive expectations first. Before observing any candidate output, write
   the expected behavior down from a reviewed source: a specification, the
   issue, or a confirmed trace. Record provenance (source link or trace ID)
   with every expectation.
3. Classify each affected behavior with references/classification.md:
   `covered`, `missing example`, `missing assertion`, `new capability`,
   `suspected stale fixture`, or `pre-existing defect`. A behavior-preserving
   refactor needs regression evidence only and can require zero new examples.
4. Draft proposals, never edits. Represent each proposed fixture change as a
   diff against the current `evals.json`, keeping the original input and
   evidence intact. Validate the proposal file with
   `scripts/validate_proposal.py <proposals.json>`: empty evidence, duplicate
   proposals, unknown classifications, and unapproved expectation changes are
   rejected; a defect proposal must pair a fixture that fails on the known
   bug with a control that passes.
5. Escalate, do not apply. If both the old and new revisions fail, investigate
   the contract, retain the failing case, and link known defects with counts.
   Changes to expectations, exclusions, graders, or floors require independent
   review. Never invoke `--bless`, never delete a case, never update shared
   grading data automatically.
6. Report. Produce the compact report defined in
   references/fixture-policy.md: evidence, affected case IDs, the proposal
   diff, remaining gaps, verdict, and the actual commands run. When planning
   or comparison input is unavailable, say so and stop after step 1: a drift
   report with no follow-up beats an invented expectation.

## Fixture Policy Highlights

- Keep original inputs and evidence; proposals are diffs, not rewrites.
- For natural-language cases, reserve two or three unseen paraphrases until
  final evaluation; a case pinned to exact wording is an overfit.
- Never send private grading data (expected outputs, assertions, walkthroughs)
  to the executing agent; the grader's `evals/` tree stays controller-only.
- A defect fixture must fail on the known bug and pass on a valid control,
  mirroring the paired-fixture principle of `synthesise_eval_case.py`, with no
  runtime dependency on that script.

## References

- Classification decision table: see
  [references/classification.md](references/classification.md).
- Provenance, pairing, paraphrase reservation, and report format: see
  [references/fixture-policy.md](references/fixture-policy.md).
- Drift output shape: `do-harness eval --drift --format json` and
  [docs/cli.md](../../../docs/cli.md).

## Gotchas

- A shared failing assertion alone never rewrites an expectation: retain the
  case and investigate the contract instead.
- Repeated inspection is idempotent: run drift twice and confirm identical
  output before writing the report.
- Do not infer policy from prose: without a machine-readable rule-to-fixture
  mapping, report the coverage gap rather than inventing coverage.
