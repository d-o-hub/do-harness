"""Acceptance tests for per-invocation usage accounting (#458 section A).

Coverage is counted per adapter invocation and per metric independently: a
later valid claim never clears an earlier missing observation, genuine zero is
an observation while missing data is not zero, an invalid claim taints only
the metrics it attempted to report, and checkpoint restarts preserve the
coverage counts. Summary completeness is coverage of all eligible
invocations, never the count of non-null case rows.
"""
import copy
import json
import sys
import tempfile
import unittest
from pathlib import Path

from .adopter import load_checkpoint, run_resume_case, save_checkpoint
from .runner import (CORPUS, benchmark, load_corpus, run_case,
                     workspace_digest, write_files)
from .summary import summarize
from .usage import METRICS, UsageAccumulator


def refusal_case():
    data = copy.deepcopy(load_corpus(CORPUS))
    return data, next(case for case in data["cases"] if case["id"] == "refusal")


def stub_command(lines):
    return [sys.executable, "-c", "\n".join(lines)]


class InvocationCoverageTests(unittest.TestCase):
    def test_partial_coverage_regular_run_counts_every_invocation(self):
        _, case = refusal_case()
        adapter = stub_command([
            "import json, sys",
            "attempt = json.load(sys.stdin)['attempt']",
            "if attempt != 2:",
            "    print(json.dumps({'token_cost': 100 * attempt, 'currency_cost': 0.001,",
            "                      'context_bytes': 64}))",
            "raise SystemExit(1)",
        ])
        budgets = {"max_attempts": 3, "wall_seconds": 30, "output_bytes": 65536}
        row = run_case(case, "control", adapter, budgets, [])
        self.assertEqual(row["invocations"], 3)
        self.assertEqual(row["token_cost"], 400)  # known subtotal, not complete cost
        self.assertEqual(row["usage_coverage"]["token_cost"],
                         {"observed": 2, "eligible": 3, "missing": 1, "invalid": 0,
                          "status": "partial"})
        self.assertEqual(row["usage_reason"], "partial usage coverage")
        self.assertEqual(row["usage_reasons"], {"no adapter output": 1})

    def test_partial_coverage_resumed_run_matches_regular_accounting(self):
        _, case = refusal_case()
        adapter = stub_command([
            "import json, sys",
            "attempt = json.load(sys.stdin)['attempt']",
            "if attempt != 2:",
            "    print(json.dumps({'token_cost': 100 * attempt, 'currency_cost': 0.001,",
            "                      'context_bytes': 64}))",
            "raise SystemExit(1)",
        ])
        budgets = {"max_attempts": 3, "wall_seconds": 30, "output_bytes": 65536}
        with tempfile.TemporaryDirectory() as directory:
            row = run_resume_case(case, "control", adapter, budgets, [], None, directory)
        self.assertEqual(row["invocations"], 3)
        self.assertEqual(row["token_cost"], 400)
        self.assertEqual(row["usage_coverage"]["token_cost"],
                         {"observed": 2, "eligible": 3, "missing": 1, "invalid": 0,
                          "status": "partial"})
        self.assertEqual(row["usage_reason"], "partial usage coverage")

    def test_genuine_zero_is_observed_while_missing_stays_null(self):
        _, case = refusal_case()
        zero_adapter = stub_command([
            "import json, sys; json.load(sys.stdin)",
            "print(json.dumps({'token_cost': 0, 'currency_cost': 0.0, 'context_bytes': 0}))",
            "raise SystemExit(10)",
        ])
        budgets = {"max_attempts": 2, "wall_seconds": 30, "output_bytes": 65536}
        observed = run_case(case, "control", zero_adapter, budgets, [])
        self.assertEqual(observed["token_cost"], 0)
        self.assertEqual(observed["usage_coverage"]["token_cost"]["status"], "complete")
        self.assertIsNone(observed["usage_reason"])
        self.assertEqual(observed["usage_provenance"]["token_cost"], "adapter-reported")
        silent_adapter = stub_command([
            "import json, sys; json.load(sys.stdin)",
            "raise SystemExit(10)",
        ])
        missing = run_case(case, "control", silent_adapter, budgets, [])
        self.assertIsNone(missing["token_cost"])
        self.assertEqual(missing["usage_coverage"]["token_cost"],
                         {"observed": 0, "eligible": 1, "missing": 1, "invalid": 0,
                          "status": "unavailable"})
        self.assertEqual(missing["usage_reason"],
                         "provider usage unavailable in adapter protocol")

    def test_model_only_payload_is_not_token_coverage(self):
        _, case = refusal_case()
        adapter = stub_command([
            "import json, sys; json.load(sys.stdin)",
            "print(json.dumps({'model': 'stub-1'}))",
            "raise SystemExit(10)",
        ])
        row = run_case(case, "control", adapter,
                      {"max_attempts": 2, "wall_seconds": 30, "output_bytes": 65536}, [])
        self.assertIsNone(row["token_cost"])
        self.assertEqual(row["usage_coverage"]["token_cost"],
                         {"observed": 0, "eligible": 1, "missing": 1, "invalid": 0,
                          "status": "unavailable"})
        self.assertEqual(row["adapter_models"], ["stub-1"])
        self.assertEqual(row["usage_reason"],
                         "provider usage unavailable in adapter protocol")

    def test_invalid_claim_taints_only_the_claimed_metrics(self):
        _, case = refusal_case()
        adapter = stub_command([
            "import json, sys; json.load(sys.stdin)",
            "print(json.dumps({'token_cost': True}))",
            "raise SystemExit(10)",
        ])
        row = run_case(case, "control", adapter,
                      {"max_attempts": 2, "wall_seconds": 30, "output_bytes": 65536}, [])
        self.assertEqual(row["usage_coverage"]["token_cost"],
                         {"observed": 0, "eligible": 1, "missing": 0, "invalid": 1,
                          "status": "invalid"})
        self.assertEqual(row["usage_coverage"]["currency_cost"]["status"], "unavailable")
        self.assertEqual(row["usage_reason"], "invalid adapter usage payload")
        self.assertEqual(row["usage_reasons"], {"invalid adapter usage payload": 1})


class CheckpointCoverageTests(unittest.TestCase):
    def _restored_state(self, case, root, usage):
        return {
            "schema_version": 2, "workflow": "control", "case_id": case["id"],
            "root": str(root), "initial": workspace_digest(root), "attempts": 1,
            "feedback": [], "sessions": 1, "wall_remaining": 20.0,
            "verification_seconds": 0.05, "checks": 2, "elapsed_seconds": 0.05,
            "build_ms": None, "usage": usage.to_state(), "reason": "attempt-budget",
            "first_attempt_pass": False, "regression_seen": False,  # nosec B105
            "unsupported_before_interaction": False,
        }

    def test_checkpoint_restart_preserves_usage_coverage(self):
        _, case = refusal_case()
        adapter = stub_command([
            "import json, sys; json.load(sys.stdin)",
            "print(json.dumps({'token_cost': 7, 'currency_cost': 0.0007,",
            "                  'context_bytes': 300, 'model': 'stub-resume-model'}))",
            "raise SystemExit(10)",
        ])
        budgets = {"max_attempts": 2, "wall_seconds": 30, "output_bytes": 65536}
        with tempfile.TemporaryDirectory() as directory:
            resume_root = Path(directory).resolve()
            root = resume_root / "adopter-resume-restored"
            write_files(root, case.get("files", {}))
            restored = UsageAccumulator()
            restored.record(json.dumps(
                {"token_cost": 420, "currency_cost": 0.0042, "context_bytes": 1500,  # nosec B105
                 "model": "stub-resume-model"}).encode())
            save_checkpoint(resume_root, self._restored_state(case, root, restored))
            row = run_resume_case(case, "control", adapter, budgets, [], None, resume_root)
        self.assertTrue(row["resumed"])
        self.assertEqual(row["invocations"], 2)
        self.assertEqual(row["token_cost"], 427)
        self.assertEqual(row["adapter_models"], ["stub-resume-model"])
        self.assertEqual(row["usage_coverage"]["token_cost"],
                         {"observed": 2, "eligible": 2, "missing": 0, "invalid": 0,
                          "status": "complete"})
        self.assertIsNone(row["usage_reason"])

    def test_checkpoint_without_coverage_schema_is_rejected(self):
        _, case = refusal_case()
        with tempfile.TemporaryDirectory() as directory:
            resume_root = Path(directory).resolve()
            root = resume_root / "adopter-resume-legacy"
            write_files(root, case.get("files", {}))
            state = self._restored_state(case, root, UsageAccumulator())
            del state["schema_version"]
            del state["usage"]
            save_checkpoint(resume_root, state)
            with self.assertRaises(ValueError):
                load_checkpoint(resume_root, "control", case["id"])

    def test_checkpoint_with_unbacked_usage_total_is_rejected(self):
        _, case = refusal_case()
        with tempfile.TemporaryDirectory() as directory:
            resume_root = Path(directory).resolve()
            root = resume_root / "adopter-resume-lying"
            write_files(root, case.get("files", {}))
            state = self._restored_state(case, root, UsageAccumulator())
            lying = state["usage"]
            lying["totals"]["token_cost"] = 5  # No invocation observed this claim.
            save_checkpoint(resume_root, state)
            with self.assertRaises(ValueError):
                load_checkpoint(resume_root, "control", case["id"])


class ModelIdentityTests(unittest.TestCase):
    def test_model_mismatch_marks_the_report_incomparable(self):
        data, case = refusal_case()
        data["cases"] = [case]
        adapter = stub_command([
            "import json, sys",
            "attempt = json.load(sys.stdin)['attempt']",
            "print(json.dumps({'token_cost': 5,",
            "                  'model': 'm-a' if attempt == 1 else 'm-b'}))",
            "raise SystemExit(10 if attempt > 1 else 0)",
        ])
        report = benchmark(data, baseline=adapter, treatment=adapter)
        row = report["workflows"]["control"]["cases"][0]
        self.assertTrue(row["model_mismatch"])
        self.assertEqual(row["adapter_models"], ["m-a", "m-b"])
        self.assertEqual(report["workflow_identity"]["control"]["model"],
                         {"identity": None, "provenance": "adapter-reported-mismatch"})
        self.assertIsNone(report["environment"]["external_model_version"])
        self.assertFalse(report["model_identity"]["comparable"])
        self.assertEqual(report["model_identity"]["arms"]["control"]["observed"],
                         ["m-a", "m-b"])

    def test_declared_model_mismatch_is_reported_not_silently_chosen(self):
        data, case = refusal_case()
        data["cases"] = [case]
        adapter = stub_command([
            "import json, sys; json.load(sys.stdin)",
            "print(json.dumps({'token_cost': 5, 'model': 'm-a'}))",
            "raise SystemExit(10)",
        ])
        report = benchmark(data, baseline=adapter, treatment=adapter,
                           model_version="pinned-model-x")
        self.assertEqual(report["workflow_identity"]["control"]["model"],
                         {"identity": None, "provenance": "adapter-reported-mismatch"})
        self.assertFalse(report["model_identity"]["arms"]["control"]["matches_declared"])
        self.assertFalse(report["model_identity"]["comparable"])
        self.assertIsNone(report["environment"]["external_model_version"])


def coverage_row(observed, eligible, token, currency, success):
    status = ("complete" if observed == eligible and eligible
              else "partial" if observed else "unavailable")
    return {"final_success": success, "first_attempt_pass": success,
            "regression_seen": False, "attempts": 1, "repair_cycles": 0,
            "verification_cost": 1, "elapsed_ms": 10, "verification_ms": 5,
            "token_cost": token, "currency_cost": currency, "context_bytes": None,
            "build_ms": None,
            "usage_coverage": {metric: {"observed": observed, "eligible": eligible,
                                        "missing": eligible - observed, "invalid": 0,
                                        "status": status}
                               for metric in METRICS}}


class SummaryCoverageTests(unittest.TestCase):
    def test_summary_completeness_counts_invocations_not_rows(self):
        rows = [coverage_row(1, 1, 12000, 0.012, True),
                coverage_row(0, 1, None, None, True),
                coverage_row(1, 1, 8000, 0.008, False)]
        summary = summarize(rows)
        self.assertEqual(summary["token_cost"]["total"], 20000)
        self.assertEqual(summary["token_cost"]["status"], "partial")
        self.assertEqual(summary["usage_coverage"]["token_cost"],
                         {"observed": 2, "eligible": 3, "missing": 1, "invalid": 0,
                          "status": "partial"})
        self.assertEqual(summary["usage_coverage"]["currency_cost"]["observed"], 2)
        cost = summary["cost_per_success"]
        self.assertTrue(cost["defined"])
        self.assertEqual(cost["value"], 0.01)
        self.assertEqual(cost["usage_status"], "partial")
        self.assertTrue(cost["includes_failed_tasks"])

    def test_zero_successes_make_cost_per_success_undefined(self):
        rows = [coverage_row(1, 1, 500, 0.005, False),
                coverage_row(1, 1, 500, 0.005, False)]
        cost = summarize(rows)["cost_per_success"]
        self.assertIsNone(cost["value"])
        self.assertFalse(cost["defined"])
        self.assertEqual(cost["usage_status"], "complete")

    def test_complete_invocation_coverage_reads_as_measured(self):
        rows = [coverage_row(1, 1, 50, 0.001, True),
                coverage_row(2, 2, 150, 0.003, True)]
        summary = summarize(rows)
        self.assertEqual(summary["token_cost"]["status"], "measured")
        self.assertEqual(summary["usage_coverage"]["token_cost"]["status"], "complete")
        self.assertEqual(summary["cost_per_success"]["usage_status"], "complete")

    def test_row_without_coverage_falls_back_to_row_level_status(self):
        rows = [{"final_success": True, "first_attempt_pass": True,  # nosec B105
                 "regression_seen": False, "attempts": 1, "repair_cycles": 0,
                 "verification_cost": 1, "elapsed_ms": 10, "verification_ms": 5,
                 "token_cost": 50, "currency_cost": 0.001, "context_bytes": None,  # nosec B105
                 "build_ms": None}]
        summary = summarize(rows)
        self.assertEqual(summary["token_cost"]["status"], "measured")
        self.assertIsNone(summary["usage_coverage"])
        self.assertTrue(summary["cost_per_success"]["defined"])
        self.assertEqual(summary["cost_per_success"]["value"], 0.001)
        self.assertIsNone(summary["cost_per_success"]["usage_status"])
