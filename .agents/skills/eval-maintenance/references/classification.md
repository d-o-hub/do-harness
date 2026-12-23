# Classification decision table

Classify every behavior a change touches before proposing fixtures. One
classification per affected behavior; cite the evidence for each.

| Classification | Meaning | Required action |
| --- | --- | --- |
| `covered` | An existing case already asserts the behavior and still passes. | None; cite the case ID. |
| `missing example` | The behavior is real but no case exercises it. | Propose a new case with provenance; pair defect and control when it guards a fix. |
| `missing assertion` | A case exercises the behavior but the expectation lives only in prose (ungraded). | Propose adding a graded assertion; never weaken the existing one. |
| `new capability` | The change adds behavior that did not exist before. | Propose a new case derived from the reviewed specification, not from candidate output. |
| `suspected stale fixture` | A case references superseded behavior (old commands, retired procedures) while remaining syntactically valid. | Flag for review; retain the case and the failure count until a human confirms and re-blesses. |
| `pre-existing defect` | The failure reproduces on the base revision without the change. | Link the defect, retain the failing case, and record the count; propose a paired defect/control fixture only with review. |

Special cases:

- A **behavior-preserving refactor** with regression evidence (drift clean,
  before/after output equivalent) needs zero new examples; record the evidence
  and the empty proposal count.
- A **wording-specific expectation** (an assertion pinned to exact phrasing
  rather than semantics) is an overfit: flag it and reserve unseen paraphrases
  (see fixture-policy.md) instead of tightening the wording.
- An **attempted weakening** — narrowing an assertion, relaxing an
  expectation, or adding an exclusion while implementing the behavior it
  guards — is rejected regardless of test outcome; it needs independent
  review, and the validator refuses it without an approval record.
