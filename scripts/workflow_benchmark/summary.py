"""Aggregation helpers for workflow benchmark rows (kept under the LOC cap)."""
import math

from .usage import METRICS, coverage_status


def percentile(values, p):
    if not values:
        return None
    sorted_vals = sorted(values)
    rank = math.ceil(p * len(sorted_vals))
    index = max(0, min(rank - 1, len(sorted_vals) - 1))
    return sorted_vals[index]


def interval(successes, total):
    """Wilson 95% binomial interval: descriptive, not a paired causal estimate."""
    z = 1.96
    ratio = successes / total
    scale = 1 + z * z / total
    center = (ratio + z * z / (2 * total)) / scale
    radius = z * math.sqrt(ratio * (1 - ratio) / total + z * z / (4 * total * total)) / scale
    return [round(center - radius, 6), round(center + radius, 6)]


def aggregate_coverage(rows, metric):
    """Per-invocation coverage for one metric, or None when any row lacks it.

    Summary completeness is coverage of all eligible invocations, not the
    count of non-null case rows: a known subtotal over partial coverage is
    partial, never complete measurement."""
    observed = missing = invalid = eligible = 0
    for row in rows:
        coverage = row.get("usage_coverage")
        if not isinstance(coverage, dict) or not isinstance(coverage.get(metric), dict):
            return None
        entry = coverage[metric]
        if any(type(entry.get(key)) is not int or entry[key] < 0
               for key in ("observed", "eligible", "missing", "invalid")):
            return None
        observed += entry["observed"]
        eligible += entry["eligible"]
        missing += entry["missing"]
        invalid += entry["invalid"]
    return {"observed": observed, "eligible": eligible, "missing": missing,
            "invalid": invalid,
            "status": coverage_status(eligible, observed, missing, invalid)}


def summarize(rows):
    count = len(rows)
    success = sum(row["final_success"] for row in rows)
    first_passes = sum(r["first_attempt_pass"] for r in rows)
    repair_cycles = sum(r["repair_cycles"] for r in rows)
    attempts = sum(r["attempts"] for r in rows)
    verification_cost = sum(r["verification_cost"] for r in rows)

    elapsed_vals = [r["elapsed_ms"] for r in rows if r["elapsed_ms"] is not None]
    elapsed_summary = {
        "median": percentile(elapsed_vals, 0.50),
        "p95": percentile(elapsed_vals, 0.95),
    } if elapsed_vals else None

    verification_vals = [r["verification_ms"] for r in rows if r["verification_ms"] is not None]
    verification_summary = {
        "median": percentile(verification_vals, 0.50),
        "p95": percentile(verification_vals, 0.95),
    } if verification_vals else None

    has_context = any(r.get("context_bytes") is not None for r in rows)
    context_summary = {
        "total": sum(r.get("context_bytes") or 0 for r in rows)
    } if has_context else None

    usage_coverage = {metric: aggregate_coverage(rows, metric) for metric in METRICS}
    coverage_known = all(entry is not None for entry in usage_coverage.values())
    if not coverage_known:
        usage_coverage = None

    measured_tokens = [r["token_cost"] for r in rows if r["token_cost"] is not None]
    total_tokens = sum(measured_tokens) if measured_tokens else None
    if coverage_known:
        token_entry = usage_coverage["token_cost"]
        usage_status = {"complete": "measured", "partial": "partial",
                        "invalid": "partial" if token_entry["observed"] else "unavailable",
                        "unavailable": "unavailable",
                        "unmeasured": "unavailable"}[token_entry["status"]]
    elif len(measured_tokens) == count and count > 0:
        usage_status = "measured"
    elif measured_tokens:
        usage_status = "partial"
    else:
        usage_status = "unavailable"
    token_summary = {"total": total_tokens, "status": usage_status}

    measured_currency = [r["currency_cost"] for r in rows if r["currency_cost"] is not None]
    currency_total = round(sum(measured_currency), 4) if measured_currency else None

    # Cost per success charges every failed task's spend to the same metric;
    # zero successes is undefined, never zero, and partial coverage is labeled.
    if success > 0 and currency_total is not None:
        cost_value, cost_defined = round(currency_total / success, 6), True
    else:
        cost_value, cost_defined = None, False
    cost_per_success = {
        "value": cost_value, "defined": cost_defined,
        "usage_status": usage_coverage["currency_cost"]["status"] if coverage_known else None,
        "includes_failed_tasks": True,
    }

    build_vals = [r.get("build_ms") for r in rows if r.get("build_ms") is not None]
    build_summary = {
        "median": percentile(build_vals, 0.50),
        "p95": percentile(build_vals, 0.95),
    } if build_vals else None

    return {"scenario_count": count, "successes": success, "failures": count - success,
            "first_attempt_pass_rate": first_passes / count,
            "first_attempt_95_interval": interval(first_passes, count),
            "final_success_rate": success / count, "final_success_95_interval": interval(success, count),
            "regression_rate": sum(r["regression_seen"] for r in rows) / count,
            "attempts": attempts,
            "repair_cycles": repair_cycles,
            "verification_cost": verification_cost,
            "elapsed_ms": elapsed_summary,
            "verification_ms": verification_summary,
            "build_ms": build_summary,
            "context_bytes": context_summary,
            "token_cost": token_summary,
            "currency_cost": {"total": currency_total},
            "usage_coverage": usage_coverage,
            "cost_per_success": cost_per_success}
