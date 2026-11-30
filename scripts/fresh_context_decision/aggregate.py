"""Aggregation and decision-rule verdict for #499 recorded runs.

The distinct design (case) is the sampling unit; repeated runs of one design
are measurement repeats, not independent design cases. The verdict is
GO / NO_GO / INCONCLUSIVE computed from predeclared thresholds only, a single
impressive finding is never a criterion, and an unpinned threshold set (the
committed placeholder state) always yields INCONCLUSIVE.

A contributing repeat is a matched baseline/treatment pair: one run of each
arm sharing the same case_id and pair_index, with equal frozen snapshot /
model / client / tool / budget identity and opposite order_in_pair slots.
Pairs that violate this -- duplicated, unmatched, single-armed, same-order, or
identity-mismatched -- are excluded from the comparison and reported with a
reason. Incomplete or unresolved adjudication, missing/partial cost, and
unverified isolation evidence never contribute to a GO.
"""

import json
import math
from pathlib import Path

from .adjudicate import adjudicate_records
from .corpus import EXPERIMENT, canonical_json
from .record import COMPLETED_OUTCOMES, validate_run_record

THRESHOLD_KEYS = (
    "mwi_advantage_rate",
    "false_positive_tolerance_per_design",
    "regression_tolerance_rate",
    "max_review_time_minutes",
    "max_usage_cost_usd",
)
VERDICTS = ("GO", "NO_GO", "INCONCLUSIVE")


def wilson_interval(successes, total):
    """Wilson 95% binomial interval (same formula as #458 runner)."""
    z = 1.96
    ratio = successes / total
    scale = 1 + z * z / total
    center = (ratio + z * z / (2 * total)) / scale
    radius = z * math.sqrt(
        ratio * (1 - ratio) / total + z * z / (4 * total * total)
    ) / scale
    return [round(center - radius, 6), round(center + radius, 6)]


def pinned_thresholds(protocol):
    thresholds = protocol["thresholds"]
    if protocol.get("status") != "pinned":
        return None
    if any(thresholds.get(key) is None for key in THRESHOLD_KEYS):
        return None
    if protocol["sample"]["min_complete_designs"] is None:
        return None
    if protocol["sample"]["repeated_runs_per_design_per_arm"] is None:
        return None
    return thresholds


def _median(values):
    if not values:
        return None
    ordered = sorted(values)
    mid = len(ordered) // 2
    if len(ordered) % 2:
        return ordered[mid]
    return (ordered[mid - 1] + ordered[mid]) / 2


def validate_protocol(protocol):
    if protocol.get("protocol_version") != 1:
        raise ValueError("invalid protocol_version")
    if protocol.get("experiment") != EXPERIMENT:
        raise ValueError("invalid protocol experiment")
    thresholds = protocol["thresholds"]
    for key in THRESHOLD_KEYS:
        if key not in thresholds:
            raise ValueError("missing threshold %r" % key)
    sample = protocol["sample"]
    for key in ("repeated_runs_per_design_per_arm", "min_complete_designs"):
        if key not in sample:
            raise ValueError("missing sample parameter %r" % key)
    status = protocol.get("status")
    if status == "pinned":
        for key in ("pinned_at", "pinned_from"):
            value = protocol.get(key)
            if not (isinstance(value, str) and value.strip()):
                raise ValueError("pinned protocol requires %r" % key)
        for key in ("repeated_runs_per_design_per_arm", "min_complete_designs"):
            if type(sample[key]) is not int or sample[key] <= 0:
                raise ValueError("pinned protocol requires positive %r" % key)
        for key in THRESHOLD_KEYS:
            value = thresholds[key]
            if (isinstance(value, bool) or not isinstance(value, (int, float))
                    or not math.isfinite(value)):
                raise ValueError("invalid pinned threshold %r" % key)
            if value < 0:
                raise ValueError("threshold %r below zero" % key)
        if not (0.0 <= thresholds["mwi_advantage_rate"] <= 1.0):
            raise ValueError("mwi_advantage_rate out of [0, 1]")
    else:
        for key in ("repeated_runs_per_design_per_arm", "min_complete_designs"):
            value = sample[key]
            if value is not None and (type(value) is not int or value <= 0):
                raise ValueError("invalid sample parameter %r" % key)
    return protocol


def load_protocol(path):
    return validate_protocol(
        json.loads(Path(path).read_text(encoding="utf-8"))
    )


def _pair_identity(record):
    """Frozen identity tuple shared by a matched baseline/treatment pair."""
    ident = record["identities"]
    return (
        ident["repo_commit"],
        ident["model_version"],
        ident["client_version"],
        ident["adapter"],
        canonical_json(record["review"]["limits"]),
    )


def _adjudicated_for(adjudicated, record):
    for run in adjudicated.get(record["case_id"], {}).get("runs", []):
        if run["run_id"] == record["run_id"]:
            return run
    return None


def _treatment_contrib(record, adjudicated):
    """Return (contributes, reason) for a treatment run.

    A completed, fully-recorded, cleanly-adjudicated run contributes. Missing
    or partial cost and unresolved adjudication never contribute to a GO.
    """
    if record["review"]["outcome"] not in COMPLETED_OUTCOMES:
        return False, "incomplete outcome"
    coverage = record["usage"]["coverage"]
    if coverage != "full":
        return False, "missing cost" if coverage == "none" else "partial cost"
    if record["usage"]["provenance"] == "unavailable":
        return False, "missing cost"
    run = _adjudicated_for(adjudicated, record)
    if run is None or run.get("unresolved_findings", 0):
        return False, "unresolved adjudication"
    return True, None


def summarize_designs(adjudicated, records, corpus, required_repeats):
    """Summarize per-design completeness and treatment measurements."""
    record_map = {}
    for record in records:
        record_map.setdefault(record["case_id"], []).append(record)

    designs = []
    exclusions = []
    for case in corpus["cases"]:
        case_id = case["id"]
        buckets = {}
        for record in record_map.get(case_id, []):
            buckets.setdefault(record["pair_index"],
                               {"baseline": [], "treatment": []})
            buckets[record["pair_index"]][record["arm"]].append(record)

        contributed = []
        for pair_index in sorted(buckets):
            bucket = buckets[pair_index]
            baseline, treatment = bucket["baseline"], bucket["treatment"]

            def emit(reason):
                exclusions.append({"case_id": case_id,
                                   "pair_index": pair_index,
                                   "reason": reason})

            if (len(baseline) == 0) != (len(treatment) == 0):
                emit("single-armed")
                continue
            if len(baseline) != 1 or len(treatment) != 1:
                emit("duplicated")
                continue
            brec, trec = baseline[0], treatment[0]
            if _pair_identity(brec) != _pair_identity(trec):
                emit("identity-mismatch")
                continue
            if brec["order_in_pair"] == trec["order_in_pair"]:
                emit("same-order")
                continue
            contributed.append((brec, trec))

        good_pairs = []
        for brec, trec in contributed:
            if brec["review"]["outcome"] not in COMPLETED_OUTCOMES:
                exclusions.append({"case_id": case_id,
                                   "pair_index": trec["pair_index"],
                                   "reason": "incomplete outcome"})
                continue
            contrib, reason = _treatment_contrib(trec, adjudicated)
            if not contrib:
                exclusions.append({"case_id": case_id,
                                   "pair_index": trec["pair_index"],
                                   "reason": reason})
                continue
            good_pairs.append((brec, trec))

        baseline_good = [b for b, _ in good_pairs]
        treatment_good = [t for _, t in good_pairs]
        unit = {
            "case_id": case_id,
            "class": case["class"],
            "variant": case["variant"],
            "complete": len(good_pairs) >= required_repeats,
            "baseline_runs": sum(len(buckets[p]["baseline"]) for p in buckets),
            "treatment_runs": sum(len(buckets[p]["treatment"]) for p in buckets),
            "baseline_completed_runs": len(baseline_good),
            "treatment_completed_runs": len(treatment_good),
        }
        if unit["complete"]:
            baseline_runs = [_adjudicated_for(adjudicated, r)
                             for r in baseline_good]
            treatment_runs = [_adjudicated_for(adjudicated, r)
                              for r in treatment_good]
            unit["treatment_new_beyond"] = sorted({
                d for r in treatment_runs for d in r.get("new_beyond_baseline", [])
            })
            unit["baseline_confirmed"] = sorted({
                d for r in baseline_runs for d in r["confirmed_defects"]
            })
            unit["treatment_false_positives"] = sum(
                r.get("false_positives", 0) for r in treatment_runs)
            unit["treatment_unresolved"] = sum(
                r.get("unresolved_findings", 0) for r in treatment_runs)
            unit["treatment_duplicates"] = sum(
                r.get("duplicate_findings", 0) for r in treatment_runs)
            impl_treatment = [r for r in treatment_good if r["implementation"]["ran"]]
            impl_baseline = [r for r in baseline_good if r["implementation"]["ran"]]
            unit["implementation_runs"] = bool(impl_treatment and impl_baseline)
            unit["treatment_regression_seen"] = any(
                r["implementation"]["regression_seen"] for r in impl_treatment)
            unit["treatment_review_ms_recorded"] = all(
                r["timing_ms"]["review"] is not None for r in treatment_good)
            review_ms = [r["timing_ms"]["review"] for r in treatment_good]
            unit["treatment_review_median_min"] = (
                round(_median(review_ms) / 60000.0, 3) if review_ms else None)
            costs = [r["usage"]["currency_cost"] for r in treatment_good]
            unit["treatment_usage_costs"] = costs
            unit["treatment_usage_cost_usd"] = (
                round(sum(costs), 4) if costs else None)
            unit["treatment_usage_recorded"] = True
            unit["treatment_isolation_verified"] = all(
                r["identities"]["isolation_evidence"] == "verified"
                for r in treatment_good)
        designs.append(unit)
    return designs, exclusions


def decide(designs, protocol):
    """Compute the verdict from complete designs and pinned thresholds."""
    thresholds = pinned_thresholds(protocol)
    if thresholds is None:
        return {
            "verdict": "INCONCLUSIVE",
            "reasons": ["thresholds not pinned from #498 pilot feasibility data"],
        }
    n_required = protocol["sample"]["min_complete_designs"]
    complete = [d for d in designs if d["complete"]]
    n = len(complete)
    if n < n_required:
        return {
            "verdict": "INCONCLUSIVE",
            "reasons": ["insufficient sample: %d/%d complete designs" % (n, n_required)],
        }

    for unit in complete:
        if not unit["treatment_isolation_verified"]:
            return {
                "verdict": "INCONCLUSIVE",
                "reasons": ["isolation evidence missing for case %s" % unit["case_id"]],
            }
        if not unit["treatment_review_ms_recorded"]:
            return {
                "verdict": "INCONCLUSIVE",
                "reasons": ["review timing not recorded for case %s" % unit["case_id"]],
            }
        if not unit["treatment_usage_recorded"]:
            return {
                "verdict": "INCONCLUSIVE",
                "reasons": ["usage cost not recorded for case %s" % unit["case_id"]],
            }

    per_session_cap = thresholds["max_usage_cost_usd"]
    for unit in complete:
        for cost in unit["treatment_usage_costs"]:
            if cost > per_session_cap:
                return {
                    "verdict": "NO_GO",
                    "reasons": ["usage cost per session exceeds cap: %.4f USD > %.4f USD"
                                % (cost, per_session_cap)],
                }

    fp_tolerance = thresholds["false_positive_tolerance_per_design"] * n
    fp_total = sum(d["treatment_false_positives"] for d in complete)
    if fp_total > fp_tolerance:
        return {
            "verdict": "NO_GO",
            "reasons": ["false-positive tolerance exceeded: %d > %d" % (fp_total, fp_tolerance)],
        }

    regression_units = [d for d in complete if d["implementation_runs"]]
    if regression_units:
        regression_rate = sum(d["treatment_regression_seen"] for d in regression_units) / len(regression_units)
        if regression_rate > thresholds["regression_tolerance_rate"]:
            return {
                "verdict": "NO_GO",
                "reasons": ["regression tolerance exceeded: %.3f > %.3f"
                            % (regression_rate, thresholds["regression_tolerance_rate"])],
            }

    review_median = _median([d["treatment_review_median_min"] for d in complete])
    if review_median is not None and review_median > thresholds["max_review_time_minutes"]:
        return {
            "verdict": "NO_GO",
            "reasons": ["review time exceeds cap: %.3f min > %.3f min"
                        % (review_median, thresholds["max_review_time_minutes"])],
        }

    mwi = thresholds["mwi_advantage_rate"]
    advantage = sum(1 for d in complete if d["treatment_new_beyond"])
    rate = advantage / n
    low, high = wilson_interval(advantage, n)
    if rate >= mwi and low > 0:
        return {
            "verdict": "GO",
            "reasons": ["advantage rate %.3f >= mwi %.3f and lower bound %.3f > 0"
                        % (rate, mwi, low)],
        }
    if high < mwi:
        return {
            "verdict": "NO_GO",
            "reasons": ["effect below minimum worthwhile improvement: upper bound %.3f < %.3f"
                        % (high, mwi)],
        }
    return {
        "verdict": "INCONCLUSIVE",
        "reasons": ["effect estimate straddles threshold: rate %.3f, interval [%.3f, %.3f]"
                    % (rate, low, high)],
    }


def aggregate(records, corpus, protocol):
    """Full pipeline: validate, adjudicate, summarize, decide."""
    validated = []
    exclusions = []
    for record in records:
        try:
            validate_run_record(record)
            validated.append(record)
        except ValueError as exc:
            exclusions.append({"case_id": record.get("case_id"),
                               "pair_index": record.get("pair_index"),
                               "reason": "invalid record: %s" % exc})
    adjudicated = adjudicate_records(validated, corpus)
    required_repeats = protocol["sample"]["repeated_runs_per_design_per_arm"]
    if required_repeats is None:
        # Unpinned protocols remain reportable, but decide() stays INCONCLUSIVE.
        required_repeats = 1
    designs, pair_exclusions = summarize_designs(
        adjudicated, validated, corpus, required_repeats)
    exclusions.extend(pair_exclusions)
    verdict = decide(designs, protocol)
    total_usage = sum(d["treatment_usage_cost_usd"]
                      for d in designs if d["complete"])
    return {
        "schema_version": 1,
        "experiment": EXPERIMENT,
        "protocol_version": protocol["protocol_version"],
        "protocol_status": protocol.get("status"),
        "verdict": verdict["verdict"],
        "decision_reasons": verdict["reasons"],
        "designs": designs,
        "complete_design_count": sum(1 for d in designs if d["complete"]),
        "excluded_pairs": exclusions,
        "total_usage_cost_usd": round(total_usage, 4),
    }
