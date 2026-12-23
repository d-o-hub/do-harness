#!/usr/bin/env python3
"""Validate a fixture-proposal file for the eval-maintenance skill.

Reads a proposals JSON document, checks it against the fixture policy, and
prints an accepted proposal as a unified diff with its provenance. Rejects
empty evidence, duplicate proposals, unknown classifications, unapproved
expectation changes, and defect proposals whose paired control does not
discriminate. Read-only: it never edits evals.json, never blesses, and never
deletes a case.

Usage: validate_proposal.py PROPOSALS_JSON [--bug-output FILE] [--control-output FILE]

Exit codes: 0 accepted, 1 rejected, 2 usage error.
"""

from __future__ import annotations

import difflib
import json
import sys
from pathlib import Path

CLASSIFICATIONS = {
    "covered",
    "missing-example",
    "missing-assertion",
    "new-capability",
    "suspected-stale-fixture",
    "pre-existing-defect",
    "behavior-preserving-refactor",
}


def fail(message: str) -> int:
    print(f"rejected: {message}", file=sys.stderr)
    return 1


def check_proposal(proposal: dict, index: int, seen_ids: set, rejections: list) -> None:
    label = f"proposal[{index}]"
    case_id = proposal.get("case_id")
    if not isinstance(case_id, int) or case_id < 1:
        rejections.append(f"{label}: case_id must be a positive integer")
        return
    if case_id in seen_ids:
        rejections.append(f"{label}: duplicate proposal for case {case_id}")
        return
    seen_ids.add(case_id)

    classification = proposal.get("classification")
    if classification not in CLASSIFICATIONS:
        allowed = ", ".join(sorted(CLASSIFICATIONS))
        rejections.append(
            f"{label} (case {case_id}): unknown classification {classification!r}; allowed: {allowed}"
        )
        return

    evidence = proposal.get("evidence")
    if not isinstance(evidence, list) or not evidence or any(
        not isinstance(item, str) or not item.strip() for item in evidence
    ):
        rejections.append(
            f"{label} (case {case_id}): empty or missing evidence; cite the reviewed source"
        )
        return

    before = proposal.get("expectation_before", "")
    after = proposal.get("expectation_after", "")
    if after != before:
        approval = proposal.get("approval") or {}
        if not approval.get("approved") or not approval.get("reviewer", "").strip():
            rejections.append(
                f"{label} (case {case_id}): changing an expectation requires independent review; "
                "record approval.reviewer and approval.approved"
            )
            return

    if classification in ("missing-example", "new-capability", "pre-existing-defect"):
        assertions = proposal.get("assertions")
        if not isinstance(assertions, list) or not assertions:
            rejections.append(
                f"{label} (case {case_id}): a new fixture needs graded assertions; an empty check measures nothing"
            )


def check_pairing(proposal: dict, index: int, bug_output: Path, control_output: Path, rejections: list) -> None:
    """A defect fixture must fail on the known bug and pass on the control."""
    label = f"proposal[{index}]"
    case_id = proposal.get("case_id")
    marker = proposal.get("control_marker", "")
    if not isinstance(marker, str) or not marker:
        return
    for path in (bug_output, control_output):
        if not path.is_file():
            rejections.append(
                f"{label} (case {case_id}): paired defect/control fixture is missing {path}"
            )
            return
    bug = path_text(bug_output)
    control = path_text(control_output)
    if marker in bug:
        rejections.append(
            f"{label} (case {case_id}): the fixture passes on the known bug, so it does not guard the defect"
        )
    if marker not in control:
        rejections.append(
            f"{label} (case {case_id}): the fixture fails on the valid control, so it measures nothing"
        )


def path_text(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8")
    except OSError:
        return ""


def accepted_diff(proposals: list) -> str:
    out = []
    for proposal in proposals:
        before = proposal.get("expectation_before", "")
        after = proposal.get("expectation_after", "")
        provenance = proposal.get("provenance", {})
        source = provenance.get("source", "unreviewed")
        out.append(f"--- case {proposal['case_id']} expectation (provenance: {source})")
        out.append(f"+++ case {proposal['case_id']} proposal")
        out.extend(
            difflib.unified_diff(
                before.splitlines(keepends=True),
                after.splitlines(keepends=True),
                fromfile="before",
                tofile="after",
                n=1,
            )
        )
    return "".join(line if line.endswith("\n") else line + "\n" for line in out)


def main(argv: list[str]) -> int:
    if len(argv) < 2:
        print(__doc__, file=sys.stderr)
        return 2
    proposal_path = Path(argv[1])
    flags = dict(zip(argv[2::2], argv[3::2]))
    try:
        document = json.loads(proposal_path.read_text(encoding="utf-8"))
    except OSError as err:
        return fail(f"cannot read {proposal_path}: {err}")
    except json.JSONDecodeError as err:
        return fail(f"{proposal_path} is not valid JSON: {err}")

    proposals = document.get("proposals") if isinstance(document, dict) else None
    if not isinstance(proposals, list) or not proposals:
        return fail("no proposals; nothing to validate")

    rejections: list[str] = []
    seen_ids: set[int] = set()
    for index, proposal in enumerate(proposals):
        if not isinstance(proposal, dict):
            rejections.append(f"proposal[{index}]: not an object")
            continue
        check_proposal(proposal, index, seen_ids, rejections)
        if "control_marker" in proposal:
            bug_output = Path(flags.get("--bug-output", "bug_output.txt"))
            control_output = Path(flags.get("--control-output", "control_output.txt"))
            check_pairing(proposal, index, bug_output, control_output, rejections)

    if rejections:
        for rejection in rejections:
            print(f"rejected: {rejection}", file=sys.stderr)
        print(f"verdict: rejected ({len(rejections)} rejection(s))")
        return 1

    print(accepted_diff(proposals), end="")
    print("verdict: accepted; propose-only — apply after independent review")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
