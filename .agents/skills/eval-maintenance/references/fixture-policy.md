# Fixture policy: provenance, pairing, and reporting

## Expectations precede observation

Derive every expected output from a reviewed source — a specification, the
issue text, or a confirmed trace — and record it **before** observing
candidate output. Attach provenance to each expectation: the source link,
issue number, or trace ID. An expectation written after watching the
implementation is a description of the implementation, not a criterion.

## Keep originals; propose as diffs

The original input and the evidence that motivated the change are never
edited. Every fixture change is a proposal: a unified diff against the
current `evals.json`, validated by `scripts/validate_proposal.py` and applied
only after independent review.

## Paraphrase reservation

For natural-language cases, reserve two or three unseen paraphrases of the
prompt until final evaluation. A suite that only passes on the exact training
wording is an overfit; the reserved paraphrases are the held-out check. Do
not spend them on intermediate runs.

## Grading data stays private

Never send expected outputs, assertions, or walkthroughs to the executing
agent: the grader's `evals/` tree is controller-only and is never mirrored
into a subject workspace. Proposals reference case IDs, never embedded
grading content, when handed to an executor.

## Paired defect/control fixtures

A defect fixture must fail on the known bug and pass on a valid control
(the principle of `synthesise_eval_case.py`, restated here with no runtime
dependency on it). A proposal that guards a defect therefore carries both a
known-bug input and a control input, and the validator checks the proposed
assertion discriminates them: it fails on the bug output and passes on the
control output. A proposal with only the failing side measures nothing.

## Weakening is refused

A proposal that changes an expectation, adds an exclusion, or touches a
grader or floor without an approval record (`reviewer` plus `approved: true`)
is rejected. If both revisions fail, investigate the contract, retain the
failing case, link known defects, and record failure counts — a shared
failure alone never rewrites an expectation.

## Report format

Every maintenance pass ends with a compact report:

```
evidence:        what was inspected (drift report, diff, traces)
affected_ids:    case IDs touched or implicated
proposal:        what is proposed, as a diff reference
remaining_gaps:  uncovered paths, unreviewed classifications, reserved paraphrases
verdict:         propose-only | nothing-to-propose | blocked (reason)
usage:           the exact commands run
```

When planning or comparison input is unavailable (no reviewed spec, no base
revision to compare), stop after the read-only drift inspection and report
`blocked` with the reason. Repeated inspection is idempotent and writes
nothing: drift reports are safe to re-run at any time.
