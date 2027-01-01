"""Corpus loading and validation for the verification timeline triage protocol.

Fail-closed: every case must carry a frozen expected disposition, and the
corpus must cover all three scenario types plus the clean-pass control.
"""
import json
from pathlib import Path

SCHEMA_VERSION = 1
EXPERIMENT = "verification-timeline-triage-v1"
REQUIRED_SCENARIOS = {"failed-then-pass", "stale-evidence", "blocked-missing", "clean-pass"}
VALID_DISPOSITIONS = {
    "blocking_check_identified",
    "stale_detected",
    "unresolved",
    "no_blocking_check",
}
VALID_EVIDENCE_TYPES = {"ci-explain", "task-context", "task-status"}


def load_corpus(path):
    """Load and validate the triage corpus. Raises ValueError on any defect."""
    data = json.loads(Path(path).read_text(encoding="utf-8"))
    if data.get("schema_version") != SCHEMA_VERSION:
        raise ValueError("invalid schema_version")
    if data.get("experiment") != EXPERIMENT:
        raise ValueError("invalid experiment")
    cases = data.get("cases")
    if not isinstance(cases, list) or not cases:
        raise ValueError("empty cases")
    ids = set()
    scenarios = set()
    for case in cases:
        cid = case.get("id")
        if not isinstance(cid, str) or not cid or cid in ids:
            raise ValueError("invalid or duplicate case id")
        ids.add(cid)
        scenario = case.get("scenario")
        if scenario not in REQUIRED_SCENARIOS:
            raise ValueError(f"invalid scenario: {scenario}")
        scenarios.add(scenario)
        disposition = case.get("expected_disposition")
        if disposition not in VALID_DISPOSITIONS:
            raise ValueError(f"invalid expected_disposition: {disposition}")
        checks = case.get("expected_blocking_checks")
        if not isinstance(checks, list) or any(not isinstance(c, str) for c in checks):
            raise ValueError("invalid expected_blocking_checks")
        artifact = case.get("expected_passing_artifact")
        if artifact is not None and not isinstance(artifact, str):
            raise ValueError("invalid expected_passing_artifact")
        evidence = case.get("evidence_type")
        if evidence not in VALID_EVIDENCE_TYPES:
            raise ValueError(f"invalid evidence_type: {evidence}")
        if not isinstance(case.get("description"), str) or not case["description"]:
            raise ValueError("missing description")
    missing = REQUIRED_SCENARIOS - scenarios
    if missing:
        raise ValueError(f"missing scenario types: {missing}")
    return data


def load_protocol(path):
    """Load and validate the pinned protocol thresholds."""
    data = json.loads(Path(path).read_text(encoding="utf-8"))
    if data.get("status") != "pinned":
        raise ValueError("protocol is not pinned")
    thresholds = data.get("thresholds", {})
    for key in ("min_time_saving_percent", "max_accuracy_loss_percent",
                "max_overhead_percent"):
        value = thresholds.get(key)
        if not isinstance(value, (int, float)) or value < 0:
            raise ValueError(f"invalid threshold: {key}")
    sample = data.get("sample", {})
    for key in ("reviewer_count", "repeated_runs_per_case_per_arm",
                "min_complete_cases"):
        value = sample.get(key)
        if not isinstance(value, int) or value < 1:
            raise ValueError(f"invalid sample field: {key}")
    return data
