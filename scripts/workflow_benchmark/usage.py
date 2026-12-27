"""Per-invocation usage accounting shared by the regular and resume paths.

A row's usage totals are known subtotals over the invocations whose claims
validated; the coverage counts state how many eligible adapter invocations
those subtotals actually cover, so partial coverage can never be presented as
complete measurement. A genuine zero is an observation; missing data is not
zero. All counts are per invocation and per metric independently.
"""
import json
import math

METRICS = ("token_cost", "currency_cost", "context_bytes")
USAGE_CAPS = {"token_cost": 10**12, "currency_cost": 10**9, "context_bytes": 10**12}
MAX_MODEL_LEN = 128
REASON_INVALID = "invalid adapter usage payload"
REASON_UNAVAILABLE = "provider usage unavailable in adapter protocol"
REASON_NO_OUTPUT = "no adapter output"
REASON_PARTIAL = "partial usage coverage"
REASON_FIXTURE = "unmeasured-fixture"
_INTEGER_FIELDS = {"token_cost", "context_bytes"}


def parse_adapter_claim(raw_output):
    """Validate an adapter's JSON usage claim; reject booleans and unbounded
    numbers fail-closed. Returns ``(usage|None, reason|None, claimed)`` where
    ``claimed`` lists the usage metrics the payload attempted to report."""
    try:
        obj = json.loads(raw_output)
    except (ValueError, TypeError):
        return None, REASON_UNAVAILABLE, ()
    if not isinstance(obj, dict):
        return None, REASON_UNAVAILABLE, ()
    claimed = tuple(name for name in METRICS if name in obj)
    usage = {}
    for name in METRICS:
        if name not in obj:
            continue
        value = obj[name]
        if (isinstance(value, bool) or not isinstance(value, (int, float))
                or (name in _INTEGER_FIELDS and type(value) is not int)
                or value < 0 or value > USAGE_CAPS[name]
                or (isinstance(value, float) and not math.isfinite(value))):
            return None, REASON_INVALID, claimed
        usage[name] = float(value) if name == "currency_cost" else int(value)
    model = obj.get("model")
    if model is not None:
        if isinstance(model, bool) or not isinstance(model, str):
            return None, REASON_INVALID, claimed
        model = model.strip()
        if not model or len(model) > MAX_MODEL_LEN:
            return None, REASON_INVALID, claimed
        usage["model"] = model
    if not usage:
        return None, REASON_UNAVAILABLE, claimed
    return usage, None, claimed


def parse_adapter_usage(raw_output):
    """Backwards-compatible two-tuple view of :func:`parse_adapter_claim`."""
    usage, reason, _ = parse_adapter_claim(raw_output)
    return usage, reason


def coverage_status(eligible, observed, missing, invalid):
    """Coverage status from per-invocation counts, fail-closed on any invalid."""
    if eligible == 0:
        return "unmeasured"
    if invalid:
        return "invalid"
    if missing == 0:
        return "complete"
    return "partial" if observed else "unavailable"


def _valid_total(metric, value):
    if value is None:
        return True
    if metric == "currency_cost":
        return (not isinstance(value, bool) and isinstance(value, (int, float))
                and math.isfinite(value) and value >= 0)
    return type(value) is int and 0 <= value <= USAGE_CAPS[metric]


def _count_map(value):
    return (isinstance(value, dict)
            and set(value) == {"observed", "missing", "invalid"}
            and all(type(value[key]) is int and value[key] >= 0
                    for key in ("observed", "missing", "invalid")))


class UsageAccumulator:
    """Per-invocation usage accounting for one case row (either run path)."""

    def __init__(self):
        self.invocations = 0
        self.counts = {metric: {"observed": 0, "missing": 0, "invalid": 0}
                       for metric in METRICS}
        self.reasons = {}
        self.totals = {metric: None for metric in METRICS}
        self.models = []

    def record(self, raw_output):
        """Record one eligible adapter invocation's claim (or its absence)."""
        self.invocations += 1
        if not raw_output:
            self._reason(REASON_NO_OUTPUT)
            for metric in METRICS:
                self.counts[metric]["missing"] += 1
            return
        usage, reason, claimed = parse_adapter_claim(raw_output)
        if usage is None:
            self._reason(reason)
            for metric in METRICS:
                if reason == REASON_INVALID and metric in claimed:
                    self.counts[metric]["invalid"] += 1
                else:
                    self.counts[metric]["missing"] += 1
            return
        incomplete = False
        for metric in METRICS:
            if metric in usage:
                self.counts[metric]["observed"] += 1
                self.totals[metric] = (self.totals[metric] or 0) + usage[metric]
            else:
                incomplete = True
                self.counts[metric]["missing"] += 1
        if incomplete:
            self._reason(REASON_UNAVAILABLE)
        model = usage.get("model")
        if model and model not in self.models:
            self.models.append(model)

    def _reason(self, reason):
        self.reasons[reason] = self.reasons.get(reason, 0) + 1

    def coverage(self):
        """Per-metric coverage; eligible counts every adapter invocation."""
        result = {}
        for metric in METRICS:
            counts = self.counts[metric]
            result[metric] = {
                "observed": counts["observed"], "eligible": self.invocations,
                "missing": counts["missing"], "invalid": counts["invalid"],
                "status": coverage_status(self.invocations, counts["observed"],
                                          counts["missing"], counts["invalid"]),
            }
        return result

    def primary_reason(self, fixture):
        """The row-level usage reason: never cleared by a later valid claim."""
        if fixture or self.invocations == 0:
            return REASON_FIXTURE
        if any(counts["invalid"] for counts in self.counts.values()):
            return REASON_INVALID
        if all(counts["missing"] == 0 for counts in self.counts.values()):
            return None
        if self.counts["token_cost"]["observed"] == 0:
            return REASON_UNAVAILABLE
        return REASON_PARTIAL

    def to_state(self):
        """Serializable checkpoint state (schema version 2)."""
        return {"invocations": self.invocations, "counts": self.counts,
                "reasons": self.reasons, "totals": self.totals,
                "models": list(self.models)}

    @classmethod
    def from_state(cls, state):
        """Validate and restore checkpoint state; reject lies fail-closed."""
        if (not isinstance(state, dict)
                or set(state) != {"invocations", "counts", "reasons", "totals", "models"}
                or type(state["invocations"]) is not int or state["invocations"] < 0
                or not isinstance(state.get("counts"), dict)
                or set(state["counts"]) != set(METRICS)
                or any(not _count_map(state["counts"][metric]) for metric in METRICS)
                or not isinstance(state["reasons"], dict)
                or any(not isinstance(key, str) or not key
                       or type(value) is not int or value < 0
                       for key, value in state["reasons"].items())
                or not isinstance(state["models"], list)
                or any(not isinstance(model, str) or not model
                       for model in state["models"])
                or not isinstance(state["totals"], dict)
                or set(state["totals"]) != set(METRICS)
                or any(not _valid_total(metric, state["totals"][metric])
                       for metric in METRICS)):
            raise ValueError("invalid usage accumulator state")
        counts = state["counts"]
        for metric in METRICS:
            row = counts[metric]
            if row["observed"] + row["missing"] + row["invalid"] != state["invocations"]:
                raise ValueError("usage coverage does not account for every invocation")
            if row["observed"] == 0 and state["totals"][metric] is not None:
                raise ValueError("usage total without an observed claim")
            if row["observed"] > 0 and state["totals"][metric] is None:
                raise ValueError("observed usage claim without a total")
        accumulator = cls()
        accumulator.invocations = state["invocations"]
        accumulator.counts = {metric: dict(counts[metric]) for metric in METRICS}
        accumulator.reasons = dict(state["reasons"])
        accumulator.totals = dict(state["totals"])
        accumulator.models = list(state["models"])
        return accumulator


def arm_models(rows):
    """Every observed model identity across an arm's rows, insertion order."""
    observed = []
    for row in rows:
        for model in row.get("adapter_models") or ():
            if model not in observed:
                observed.append(model)
    return observed


def model_identity(observed, declared):
    """Per-arm model identity: a mismatch is reported, never silently first."""
    consistent = len(observed) <= 1
    if consistent and not observed:
        if declared is not None:
            return {"identity": declared, "provenance": "operator-supplied"}
        return {"identity": None, "provenance": "unavailable"}
    if consistent and (declared is None or observed[0] == declared):
        return {"identity": observed[0], "provenance": "adapter-reported"}
    return {"identity": None, "provenance": "adapter-reported-mismatch"}


def models_comparable(arm_observed, declared):
    """True when every arm is internally consistent, arms agree, and the
    observed identity matches the operator's declaration."""
    flat = [model for observed in arm_observed.values() for model in observed]
    if len(set(flat)) > 1:
        return False
    if declared is not None and flat and flat[0] != declared:
        return False
    return all(len(observed) <= 1 for observed in arm_observed.values())
