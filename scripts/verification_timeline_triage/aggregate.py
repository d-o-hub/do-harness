"""Aggregation and verdict computation for the verification timeline triage.

Computes per-arm statistics (sample counts, correctness, timeouts, median
triage time, collection overhead) and applies the predeclared decision rule.
Human triage time and accuracy are reported separately from agent metrics.
"""
import json
import math
from pathlib import Path
import statistics

VALID_ARMS = {"baseline", "treatment"}


def _median(values):
    return statistics.median(values) if values else None


def _percent_change(baseline, treatment):
    """Percent reduction from baseline to treatment; None when undefined."""
    if baseline is None or treatment is None or baseline <= 0:
        return None
    return (baseline - treatment) / baseline * 100.0


def _wilson_interval(successes, total, z=1.96):
    """Wilson score interval for a proportion."""
    if total == 0:
        return (0.0, 0.0)
    p = successes / total
    denom = 1.0 + z * z / total
    centre = (p + z * z / (2 * total)) / denom
    margin = (z * math.sqrt(p * (1 - p) / total + z * z / (4 * total * total))) / denom
    return (max(0.0, centre - margin), min(1.0, centre + margin))


def load_record(path):
    """Load and validate a single run record."""
    data = json.loads(Path(path).read_text(encoding="utf-8"))
    required = ("case_id", "arm", "reviewer_id", "order_in_pair",
                "elapsed_seconds", "correct", "timed_out")
    for field in required:
        if field not in data:
            raise ValueError(f"missing record field: {field}")
    if data["arm"] not in VALID_ARMS:
        raise ValueError(f"invalid arm: {data['arm']}")
    if not isinstance(data["elapsed_seconds"], (int, float)) or data["elapsed_seconds"] < 0:
        raise ValueError("invalid elapsed_seconds")
    if not isinstance(data["correct"], bool):
        raise ValueError("invalid correct")
    if not isinstance(data["timed_out"], bool):
        raise ValueError("invalid timed_out")
    overhead = data.get("overhead_seconds")
    if overhead is not None and (not isinstance(overhead, (int, float)) or overhead < 0):
        raise ValueError("invalid overhead_seconds")
    return data


def aggregate(records, corpus, protocol):
    """Compute per-arm statistics and the predeclared verdict."""
    thresholds = protocol["thresholds"]
    sample = protocol["sample"]
    case_ids = {c["id"] for c in corpus["cases"]}
    expected = {c["id"]: c for c in corpus["cases"]}

    arms = {"baseline": [], "treatment": []}
    errors = []
    for record in records:
        if record["case_id"] not in case_ids:
            errors.append(f"unknown case_id: {record['case_id']}")
            continue
        arms[record["arm"]].append(record)

    stats = {}
    for arm, rows in arms.items():
        completed = [r for r in rows if not r["timed_out"]]
        correct = [r for r in completed if r["correct"]]
        elapsed = [r["elapsed_seconds"] for r in completed]
        overheads = [r["overhead_seconds"] for r in completed
                     if r.get("overhead_seconds") is not None]
        stats[arm] = {
            "attempted": len(rows),
            "completed": len(completed),
            "timed_out": len(rows) - len(completed),
            "correct": len(correct),
            "correctness_rate": (len(correct) / len(completed)
                                 if completed else None),
            "correctness_wilson": (_wilson_interval(len(correct), len(completed))
                                   if completed else None),
            "median_elapsed_seconds": _median(elapsed),
            "median_overhead_seconds": _median(overheads) if overheads else None,
            "distinct_cases": len({r["case_id"] for r in completed}),
        }

    baseline = stats["baseline"]
    treatment = stats["treatment"]
    complete_cases = min(baseline["distinct_cases"], treatment["distinct_cases"])

    time_saving = _percent_change(
        baseline["median_elapsed_seconds"],
        treatment["median_elapsed_seconds"],
    )
    accuracy_loss = None
    if (baseline["correctness_rate"] is not None
            and treatment["correctness_rate"] is not None):
        accuracy_loss = ((baseline["correctness_rate"]
                          - treatment["correctness_rate"]) * 100.0)
    overhead_pct = None
    if (treatment["median_overhead_seconds"] is not None
            and treatment["median_elapsed_seconds"] is not None
            and treatment["median_elapsed_seconds"] > 0):
        overhead_pct = (treatment["median_overhead_seconds"]
                        / treatment["median_elapsed_seconds"] * 100.0)

    min_saving = thresholds["min_time_saving_percent"]
    max_acc_loss = thresholds["max_accuracy_loss_percent"]
    max_overhead = thresholds["max_overhead_percent"]
    min_cases = sample["min_complete_cases"]

    reasons = []
    if errors:
        reasons.append(f"record errors: {errors}")
    if complete_cases < min_cases:
        reasons.append(
            f"insufficient sample: {complete_cases} complete cases "
            f"< {min_cases} required"
        )

    if reasons:
        verdict = "INCONCLUSIVE"
    elif accuracy_loss is not None and accuracy_loss > max_acc_loss:
        verdict = "STOP"
        reasons.append(
            f"accuracy loss {accuracy_loss:.1f}% > {max_acc_loss}% tolerance"
        )
    elif overhead_pct is not None and overhead_pct > max_overhead:
        verdict = "STOP"
        reasons.append(
            f"overhead {overhead_pct:.1f}% > {max_overhead}% tolerance"
        )
    elif time_saving is not None and time_saving < 0:
        verdict = "STOP"
        reasons.append(f"treatment is slower ({time_saving:.1f}%)")
    elif time_saving is None:
        verdict = "INCONCLUSIVE"
        reasons.append("time saving is undefined (missing median)")
    elif time_saving < min_saving:
        verdict = "REVISE"
        reasons.append(
            f"time saving {time_saving:.1f}% < {min_saving}% threshold"
        )
    else:
        verdict = "ADOPT"
        reasons.append(
            f"time saving {time_saving:.1f}% >= {min_saving}%, "
            f"accuracy loss {accuracy_loss:.1f}% <= {max_acc_loss}%, "
            f"overhead {overhead_pct:.1f}% <= {max_overhead}%"
        )

    return {
        "experiment": protocol["experiment"],
        "protocol_version": protocol["protocol_version"],
        "verdict": verdict,
        "reasons": reasons,
        "complete_cases": complete_cases,
        "arms": stats,
        "comparison": {
            "median_time_saving_percent": (round(time_saving, 2)
                                           if time_saving is not None else None),
            "accuracy_loss_percent": (round(accuracy_loss, 2)
                                      if accuracy_loss is not None else None),
            "overhead_percent": (round(overhead_pct, 2)
                                 if overhead_pct is not None else None),
        },
        "thresholds": thresholds,
        "note": ("Human triage time and accuracy only; agent completion "
                 "rate, runtime, and spend are out of scope (#458)."),
    }
