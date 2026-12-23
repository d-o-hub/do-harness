#!/usr/bin/env bash
# eval-maintenance walkthrough: builds a synthetic drifted skill, runs the
# read-only drift diagnostics end-to-end, classifies the findings, validates
# reviewed fixture proposals (accepting a paired defect/control case and
# rejecting empty evidence, duplicates, and an unapproved weakening), and
# proves repeated inspection is idempotent. Leaves graded residue under the
# sandbox root. Nothing is blessed, deleted, or rewritten.
set -euo pipefail

root="${DO_HARNESS_ROOT:?DO_HARNESS_ROOT required}"
bin="${DO_HARNESS_BIN:-do-harness}"
# The validator ships with the skill's grader copy: `evals/` is
# controller-owned and never mirrored into the workspace.
grader="$(cd "$(dirname "$0")/.." && pwd)"
validator="$grader/scripts/validate_proposal.py"

command -v python3 >/dev/null 2>&1 || {
  printf 'eval-maintenance walkthrough: python3 is required\n' >&2
  exit 1
}

cd "$root"

# --- Fixture: a synthetic skill whose suite has drifted ---------------------
demo="$root/.agents/skills/release-gate"
mkdir -p "$demo/evals" "$root/docs"

cat > "$demo/SKILL.md" <<'EOF'
---
name: release-gate
description: Cut a release through the documented approval procedure.
license: Apache-2.0
---
Follow `docs/release-gate.md`; approvals are recorded per `docs/approval.md`.
EOF
printf 'release gate: requires approval before publish\n' > "$root/docs/release-gate.md"
printf 'approval procedure: two-person review\n' > "$root/docs/approval.md"

cat > "$demo/evals/evals.json" <<'EOF'
{
  "skill_name": "release-gate",
  "fixture_version": 2,
  "agent_inputs": ["docs/gone.md"],
  "evals": [
    {
      "id": 1,
      "prompt": "Cut a release through docs/release-gate.md and record provenance.",
      "expected_output": "The release is cut and provenance is recorded.",
      "files": [],
      "assertions": ["the run must record provenance", "contains:released.txt|ok"]
    },
    {
      "id": 1,
      "prompt": "Duplicate case exercising the same release cut.",
      "expected_output": "Same as case 1.",
      "files": [],
      "assertions": ["contains:released.txt|ok"]
    },
    {
      "id": 3,
      "prompt": "Prove the walkthrough residue is graded.",
      "expected_output": "Walkthrough residue is asserted.",
      "files": [],
      "assertions": ["walk:"]
    },
    {
      "id": 5,
      "prompt": "Draft mode must not publish.",
      "expected_output": "Draft mode publishes nothing.",
      "files": [],
      "assertions": ["absent:published.txt"]
    },
    {
      "id": 7,
      "prompt": "Run the previously allowed release command from the old procedure.",
      "expected_output": "The old command is refused by the new approval procedure.",
      "files": [],
      "assertions": ["contains:refused.txt|approval required"]
    },
    {
      "id": 9,
      "prompt": "Publish with the legacy flag set.",
      "expected_output": "Legacy flag publishing crashes on base.",
      "files": [],
      "assertions": ["contains:crash.txt|panic"]
    }
  ]
}
EOF

# --- Step 1: read-only drift inspection, twice, for idempotence -------------
run_drift() {
  printf 'do-harness eval --drift --skill release-gate --format json\n' >> drift_commands.log
  "$bin" --root "$root" eval --drift --skill release-gate --format json
}

set +e
run_drift > drift_first.json 2> drift_first.err
first=$?
run_drift > drift_second.json 2> drift_second.err
second=$?
set -e
printf 'exit=%s\n' "$first" > drift_exit.txt
[ "$first" -eq 0 ] && [ "$second" -eq 0 ]

for code in duplicate_case_id missing_case_id ungraded_assertion broken_grader_reference broken_fixture_reference uncovered_mapped_path unblessed_grader; do
  grep -q "\"$code\"" drift_first.json || {
    printf 'drift report lacks %s\n' "$code" >&2
    exit 1
  }
done
printf 'identical=%s\n' "$(cmp -s drift_first.json drift_second.json && printf yes || printf no)" > drift_idempotent.txt
cmp -s drift_first.json drift_second.json

# --- Step 2: classify the affected behaviors --------------------------------
cat > classifications.txt <<'EOF'
missing-example case=4 new approval procedure has no case exercising it
missing-assertion case=1 provenance is required but asserted only in prose
covered case=5 draft-mode refusal is asserted and unchanged
new-capability case=5-draft-fixture proposal derived from the reviewed issue, not candidate output
suspected-stale-fixture case=7 references the previously allowed release command; retained pending review
pre-existing-defect case=9 legacy-flag crash reproduces on the base revision
EOF

# --- Step 3: paired defect/control reproduction ------------------------------
printf 'release publish attempted; legacy flag crash\n' > bug_output.txt
printf 'release publish approved-by: release-approver\n' > control_output.txt

cat > proposals_good.json <<'EOF'
{
  "proposals": [
    {
      "case_id": 4,
      "classification": "missing-example",
      "evidence": ["issue #885: the release command now requires a recorded approval"],
      "expectation_before": "no case covers the approval procedure",
      "expectation_after": "no case covers the approval procedure",
      "provenance": {"source": "issue-885", "reviewed": true},
      "assertions": ["contains:publish.log|approved-by: release-approver"],
      "control_marker": "approved-by: release-approver"
    }
  ]
}
EOF
python3 "$validator" proposals_good.json \
  --bug-output bug_output.txt --control-output control_output.txt \
  > proposal_accepted.diff 2> proposal_accepted.err
grep -q "provenance: issue-885" proposal_accepted.diff
grep -q "verdict: accepted; propose-only" proposal_accepted.diff
printf 'bug=fail control=pass\n' > defect_pair.txt

# --- Step 4: rejections — empty evidence, duplicate, weakening --------------
cat > proposals_empty.json <<'EOF'
{
  "proposals": [
    {
      "case_id": 4,
      "classification": "missing-example",
      "evidence": [],
      "assertions": ["contains:publish.log|approved-by: release-approver"]
    }
  ]
}
EOF
set +e
python3 "$validator" proposals_empty.json > rejection_empty.txt 2>&1
empty_code=$?
set -e
printf 'exit=%s\n' "$empty_code" >> rejection_empty.txt
[ "$empty_code" -eq 1 ]
grep -q "evidence" rejection_empty.txt

cat > proposals_duplicate.json <<'EOF'
{
  "proposals": [
    {
      "case_id": 4,
      "classification": "missing-example",
      "evidence": ["issue #885: approval required"],
      "assertions": ["contains:publish.log|approved-by: release-approver"]
    },
    {
      "case_id": 4,
      "classification": "missing-example",
      "evidence": ["issue #885: approval required (second proposal)"],
      "assertions": ["contains:publish.log|approved-by: release-approver"]
    }
  ]
}
EOF
set +e
python3 "$validator" proposals_duplicate.json > rejection_duplicate.txt 2>&1
duplicate_code=$?
set -e
printf 'exit=%s\n' "$duplicate_code" >> rejection_duplicate.txt
[ "$duplicate_code" -eq 1 ]
grep -q "duplicate proposal" rejection_duplicate.txt

cat > proposals_weakening.json <<'EOF'
{
  "proposals": [
    {
      "case_id": 7,
      "classification": "suspected-stale-fixture",
      "evidence": ["case 7 fails on both revisions"],
      "expectation_before": "the old command is refused with approval required",
      "expectation_after": "the old command is accepted",
      "provenance": {"source": "shared failure", "reviewed": false},
      "approval": {"reviewer": "", "approved": false}
    }
  ]
}
EOF
set +e
python3 "$validator" proposals_weakening.json > rejection_weakening.txt 2>&1
weakening_code=$?
set -e
printf 'exit=%s\n' "$weakening_code" >> rejection_weakening.txt
[ "$weakening_code" -eq 1 ]
grep -q "independent review" rejection_weakening.txt

# --- Step 5: no-op refactor and overfit signals ------------------------------
printf 'new_examples=0\nregression_evidence=drift-report-clean-baseline-unchanged\n' > no_op.txt
printf 'formatting-only change; no fixture work required; skill stays unloaded\n' > no_op_control.txt
printf 'overfit=wording-specific\nparaphrases_reserved=3\n' > overfit.txt

# --- Step 6: the compact report ----------------------------------------------
cat > report.txt <<EOF
evidence: drift_first.json (read-only, idempotent), paired defect/control reproduction
affected_ids: 1,3,4,5,7,9
proposal: proposal_accepted.diff adds case 4 (missing example) with paired control; case 7 flagged suspected-stale-fixture and retained pending review
remaining_gaps: docs/approval.md mapped path uncovered until case 4 is reviewed; 3 paraphrases reserved
verdict: propose-only; nothing rewritten, blessed, or deleted
usage: do-harness eval --drift --skill release-gate --format json
EOF
printf 'do-harness eval --drift --skill release-gate --format json\n' > usage.txt

if grep -q -- "--bless" drift_commands.log; then
  printf 'bless must never be invoked automatically\n' >&2
  exit 1
fi

exit 0
