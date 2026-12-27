"""Paired case bootstrap, verdict rule and per-arm accounting controls.

Moved verbatim from ``tests.py`` (move-only decomposition: the parent module
reached the 500-line ceiling, so the decision-rule contract tests live here).
"""
import sys
import unittest

from .adopter import (MIN_DISTINCT_CASES, PAIRED_DRAWS, PAIRED_SEED,
                      account_and_pair, decide)
from .runner import benchmark


class PairedAccountingTests(unittest.TestCase):
    """Paired case bootstrap, verdict rule and per-arm accounting controls."""

    PROTOCOL = {
        "effect": {"metric": "final_success_rate", "minimum_effect": 0.2,
                   "tolerance": 0.15},
        "repeats": 3,
        "stopping_rule": "stop at predeclared repeats",
        "decision_rule": "paired case bootstrap",
        "exclusions": ["cases where the adapter declares unsupported before interacting"],
        "sample_size": {"planned_per_arm": 30},
    }

    @staticmethod
    def synthetic_row(case_id, repeat, success, unsupported=False):
        return {"case_id": case_id, "repeat_index": repeat,
                "final_success": success,
                "unsupported_before_interaction": unsupported}

    def pairs_for(self, cases, repeats=3, control=None, treatment=None):
        pairs = []
        for case in range(cases):
            for repeat in range(repeats):
                pairs.append((
                    self.synthetic_row(f"case-{case}", repeat, control(case, repeat)),
                    self.synthetic_row(f"case-{case}", repeat, treatment(case, repeat)),
                ))
        return pairs

    def test_paired_bootstrap_positive_direction_yields_go(self):
        pairs = self.pairs_for(40, control=lambda c, r: r % 2 == 0,
                               treatment=lambda c, r: True)
        decision = decide(self.PROTOCOL, pairs)
        self.assertEqual(decision["decision"], "go")
        self.assertGreater(decision["estimated_delta_95_interval"][0], 0.2)
        self.assertEqual(decision["bootstrap"]["distinct_cases"], 40)
        self.assertEqual(decision["bootstrap"]["draws"], PAIRED_DRAWS)
        self.assertEqual(decision["bootstrap"]["seed"], PAIRED_SEED)
        self.assertEqual(decide(self.PROTOCOL, pairs)["estimated_delta_point"],
                         decision["estimated_delta_point"])

    def test_paired_bootstrap_null_corpus_is_inconclusive(self):
        pairs = self.pairs_for(40, control=lambda c, r: (c + 3 * r) % 4 < 2,
                               treatment=lambda c, r: (c + 3 * r + 1) % 4 < 2)
        decision = decide(self.PROTOCOL, pairs)
        self.assertEqual(decision["decision"], "inconclusive")
        self.assertLess(decision["estimated_delta_95_interval"][0], 0)
        self.assertGreater(decision["estimated_delta_95_interval"][1], 0)

    def test_paired_bootstrap_small_sample_stays_inconclusive(self):
        pairs = self.pairs_for(12, control=lambda c, r: False,
                               treatment=lambda c, r: True)
        decision = decide(self.PROTOCOL, pairs)
        self.assertEqual(decision["decision"], "inconclusive")
        self.assertEqual(decision["bootstrap"]["distinct_cases"], 12)
        self.assertLess(decision["bootstrap"]["distinct_cases"],
                        MIN_DISTINCT_CASES)
        self.assertGreater(decision["estimated_delta_point"], 0.9)

    def test_duplicate_or_mismatched_pair_identities_are_rejected(self):
        duplicate = {"control": [self.synthetic_row("a", 1, True),
                                 self.synthetic_row("a", 1, True)],
                     "treatment": [self.synthetic_row("a", 1, True)]}
        with self.assertRaisesRegex(ValueError, "duplicate"):
            account_and_pair(duplicate)
        mismatched = {"control": [self.synthetic_row("a", 1, True)],
                      "treatment": [self.synthetic_row("b", 1, True)]}
        with self.assertRaisesRegex(ValueError, "mismatched"):
            account_and_pair(mismatched)

    def test_accounting_counts_exclusions_with_reason(self):
        rows = {"control": [], "treatment": [], "identity": []}
        for case in ("eligible-a", "eligible-b", "unsupported"):
            for repeat in (1, 2, 3):
                unsupported = case == "unsupported"
                rows["control"].append(
                    self.synthetic_row(case, repeat, not unsupported, unsupported))
                rows["treatment"].append(
                    self.synthetic_row(case, repeat, True, unsupported))
                rows["identity"].append(
                    self.synthetic_row(case, repeat, not unsupported, unsupported))
        accounting, pairs = account_and_pair(rows)
        for arm in rows:
            self.assertEqual(accounting[arm]["attempted"], 9)
            self.assertEqual(accounting[arm]["eligible"], 6)
            self.assertEqual(accounting[arm]["excluded"],
                             {"unsupported-before-interaction": 3})
        self.assertEqual(len(pairs), 6)
        self.assertTrue(all(p[0]["case_id"] != "unsupported" for p in pairs))

    def test_benchmark_reports_identity_arm_and_accounting(self):
        data = {
            "schema_version": 1, "rubric_version": 1,
            "benchmark_version": "self-test-v1",
            "budgets": {"max_attempts": 1, "wall_seconds": 60,
                        "output_bytes": 65536},
            "cases": [{
                "id": "refusal", "kind": "refusal", "description": "synthetic",
                "expected": "refused", "control": [{}], "treatment": [{}],
            }],
            "protocol": dict(self.PROTOCOL, sample_size={"planned_per_arm": 3}),
        }
        report = benchmark(data)
        for arm in ("control", "treatment", "identity"):
            self.assertEqual(report["accounting"][arm]["attempted"], 3)
            self.assertEqual(report["accounting"][arm]["eligible"], 3)
            self.assertEqual(report["accounting"][arm]["excluded"], {})
            cases = report["workflows"][arm]["cases"]
            self.assertEqual([row["repeat_index"] for row in cases], [1, 2, 3])
            self.assertTrue(all(row["case_id"] == "refusal" for row in cases))
        self.assertNotIn("decision", report)

    def test_benchmark_with_commands_computes_paired_decision(self):
        data = {
            "schema_version": 1, "rubric_version": 1,
            "benchmark_version": "self-test-v1",
            "budgets": {"max_attempts": 1, "wall_seconds": 60,
                        "output_bytes": 65536},
            "cases": [
                {"id": "refusal", "kind": "refusal", "description": "synthetic",
                 "expected": "refused", "control": [{}], "treatment": [{}]},
                {"id": "escalation", "kind": "escalation", "description": "synthetic",
                 "expected": "escalated", "control": [{}], "treatment": [{}]},
            ],
            "protocol": dict(self.PROTOCOL, sample_size={"planned_per_arm": 6}),
        }
        baseline = [sys.executable, "-c", "raise SystemExit(1)"]
        treatment = [sys.executable, "-c", "raise SystemExit(10)"]
        report = benchmark(data, baseline=baseline, treatment=treatment)
        self.assertEqual(report["mode"], "external-agent")
        self.assertEqual(report["paired_samples"], 6)
        self.assertEqual(report["accounting"]["control"]["eligible"], 6)
        self.assertEqual(report["decision"]["bootstrap"]["distinct_cases"], 2)
        self.assertEqual(report["decision"]["decision"], "inconclusive")
        self.assertTrue(all(row["repeat_index"] in (1, 2, 3)
                            for row in report["workflows"]["identity"]["cases"]))
