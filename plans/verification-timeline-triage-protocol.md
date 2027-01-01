# Verification timeline triage protocol (v1)

**Issue:** #648 — measure whether the verification timeline speeds up human
triage and decide `ADOPT` / `REVISE` / `STOP` / `INCONCLUSIVE`.

**Version:** 1 (frozen). This protocol is predeclared: it is frozen before
any timed comparison runs, and it changes only by a versioned revision that
also precedes results. No numeric threshold in this document may be adjusted
after results are collected.

**Corpus:** `benchmarks/verification-timeline-triage-v1/` (cases, expected
diagnoses, and timing rules).
**Machine-readable thresholds:** `benchmarks/verification-timeline-triage-v1/protocol.json`.
**Adjudication machinery:** `scripts/verification_timeline_triage/` with
wrapper `scripts/verification-timeline-triage.py` (`check-corpus`,
`aggregate`, `--self-test`).

## 1. Dependency and opt-in status

This protocol freezes the measurement design and the adjudication machinery.
The actual paired timing runs are **explicit opt-in human-study work** that:

1. depends on the verification timeline report from #647 being usable; and
2. requires human reviewers performing timed triage tasks, never launched
   from sensors, CI, or any default gate.

Until timed runs are collected, the decision machinery yields `INCONCLUSIVE`
by the pinned `insufficient sample` rule. No paid runs or human-study
results are implied by this protocol.

Reporting and usage provenance reuse the #458 runner contract
(`scripts/workflow_benchmark/runner.py`). Human triage time and accuracy are
reported **separately** from agent cost and completion — the two outcome
types have independent decision thresholds and never share a denominator.

## 2. Problem statement

Issue #647 proposes an evidence-linked report for tasks that take multiple
verification attempts. A disposable task established that failing, stale, and
passing evidence can be captured. The maintainer time saved on real
investigations is still unmeasured. This protocol defines the paired
comparison that measures it.

## 3. Case set

The frozen corpus is a representative set of sanitized real cases:

| Case ID | Scenario | Expected disposition |
| --- | --- | --- |
| `triage-failed-then-pass` | Failed attempt followed by a fresh passing rerun | Blocking check identified; passing artifact cited |
| `triage-stale-evidence` | Source edited after green evidence | Stale evidence detected; re-verification required |
| `triage-blocked-missing` | Work still blocked with missing evidence | Unresolved disposition; missing evidence identified |
| `triage-failed-then-pass-2` | Second failed-then-pass variant (different check type) | Blocking check identified; passing artifact cited |
| `triage-stale-evidence-2` | Second stale-evidence variant (different edit type) | Stale evidence detected; re-verification required |
| `triage-blocked-missing-2` | Second blocked variant (different missing evidence) | Unresolved disposition; missing evidence identified |
| `triage-clean-pass` | Single passing run, no prior failures (control) | No blocking check; passing artifact cited |

Each case freezes before timing:
- the expected blocking check or checks;
- the exact passing artifact (for passing cases); or
- the expected unresolved disposition (for blocked cases).

Case material is synthetic/sanitized; no production code, conversation data,
or private trace is used.

## 4. Paired comparison design

- **Baseline arm:** the normal CLI and CI workflow (`ci-explain` for CI
  cases, `task context` and `status` for local tasks).
- **Treatment arm:** the same workflow plus the verification timeline report.
- Both arms access the **same underlying evidence**.
- Run order is **counterbalanced** per case (`order_in_pair`), and matched
  cases or different reviewers limit learning from seeing the same incident
  twice.
- Repetition: `repeated_runs_per_case_per_arm` — pinned at **2** so every
  case runs both `order_in_pair` slots.

## 5. Reviewer count and time limit

- **Reviewer count:** `reviewer_count` — pinned at **2** (minimum for
  counterbalancing; a single reviewer cannot counterbalance order).
- **Time limit per case:** `time_limit_seconds` — pinned at **300** (5
  minutes), after which the case is recorded as a timeout.

## 6. Measured outcomes

Per case and per run, record:

- **Elapsed time** from opening the case to submitting both the diagnosis
  and the supporting evidence (the primary outcome).
- **Correctness:** whether the submitted diagnosis matches the frozen
  expected disposition (binary per case).
- **Timeouts:** whether the run exceeded `time_limit_seconds`.
- **Collection and rendering overhead:** time spent capturing and rendering
  the evidence (treatment arm only; baseline overhead is recorded as the
  equivalent manual evidence-gathering time).

Time and correctness are reported **together** — a faster but incorrect
diagnosis is not a success.

## 7. Numeric thresholds (pinned)

All thresholds are declared bounds (no pilot data exists yet); they are
frozen before any timed run and may not be adjusted after.

- **Minimum worthwhile time saving** (`min_time_saving_percent`): **20** —
  the treatment arm must reduce median triage time by at least 20% versus
  baseline to justify adoption. Follows the #458 minimum-effect precedent.
- **Acceptable accuracy loss** (`max_accuracy_loss_percent`): **5** — the
  treatment arm's correctness rate may not drop by more than 5 percentage
  points versus baseline.
- **Minimum complete cases** (`min_complete_cases`): **6** — all scenario
  types must be represented; allowing one incomplete case of the seven.
- **Maximum collection overhead** (`max_overhead_percent`): **15** — the
  time spent capturing and rendering the timeline must not exceed 15% of
  the total treatment-arm triage time.

## 8. Decision rule

Let `n` = complete cases (both arms submitted a diagnosis within the time
limit). The verdict is computed only from predeclared thresholds:

- `INCONCLUSIVE` when:
  - `n < min_complete_cases` (insufficient sample), or
  - the time-saving interval straddles `min_time_saving_percent`, or
  - coverage is too sparse to support a decision.
- `STOP` when, with a sufficient sample:
  - accuracy loss exceeds `max_accuracy_loss_percent`, or
  - collection overhead exceeds `max_overhead_percent`, or
  - the upper bound of the time-saving interval is below zero (treatment is
    slower).
- `REVISE` when, with a sufficient sample:
  - time saving is positive but below `min_time_saving_percent`, or
    - accuracy loss is within tolerance but overhead is borderline.
- `ADOPT` when, with a sufficient sample:
  - median time saving meets or exceeds `min_time_saving_percent`, and
  - accuracy loss is within `max_accuracy_loss_percent`, and
  - collection overhead is within `max_overhead_percent`.

The outcome describes **human triage time and accuracy only**. Changes to
agent completion rate, runtime, or spend belong to the paired workflow
benchmark in #458 and are explicitly out of scope for this protocol.

## 9. Record format

Per case and per run, records capture:

- case identifier and arm (`baseline` / `treatment`);
- reviewer identifier (pseudonymized);
- order_in_pair slot;
- elapsed time from case open to diagnosis+evidence submission;
- correctness (matches frozen expected disposition);
- timeout flag;
- collection and rendering overhead (treatment arm);
- free-text notes on where the report helped and where the current commands
  were sufficient.

Failed launches, timeouts, and incomplete submissions are retained. Missing
data is unavailable, not zero.

## 10. Validation and CI

The deterministic checks (`verification-timeline-triage.py --self-test`)
validate: corpus coverage (all scenario types present), frozen expected
dispositions per case, record schema, and verdict paths. Ordinary CI stays
offline; no human study and no recurring paid evaluation is introduced by
this protocol.

## 11. Recording and follow-up

Results are recorded on issue #648 without opening a PR solely for status.
The four outcomes:

- `ADOPT` — open a separately scoped implementation issue for the smallest
  useful integration.
- `REVISE` — record what changed and re-pin the protocol as v2 before any
  further runs.
- `STOP` — retain the result; do not invest further in the timeline report.
- `INCONCLUSIVE` — state the specific gap; retain the current workflow.

## History

| Version | Change | When |
| --- | --- | --- |
| 1 | Frozen predeclared protocol, corpus, and adjudication machinery | Before timed runs (PR for #648) |
