"""Deterministic self-tests for the verification timeline triage machinery."""
import json
import tempfile
import unittest
from pathlib import Path

from . import aggregate as agg
from . import corpus as corp

ROOT = Path(__file__).resolve().parents[2]
CORPUS_PATH = ROOT / "benchmarks/verification-timeline-triage-v1/cases.json"
PROTOCOL_PATH = ROOT / "benchmarks/verification-timeline-triage-v1/protocol.json"


def _record(case_id, arm, elapsed, correct, timed_out=False, overhead=None,
            reviewer="r1", order=1):
    return {
        "case_id": case_id,
        "arm": arm,
        "reviewer_id": reviewer,
        "order_in_pair": order,
        "elapsed_seconds": elapsed,
        "correct": correct,
        "timed_out": timed_out,
        "overhead_seconds": overhead,
    }


class CorpusTests(unittest.TestCase):
    def test_committed_corpus_loads(self):
        data = corp.load_corpus(CORPUS_PATH)
        self.assertEqual(len(data["cases"]), 7)
        scenarios = {c["scenario"] for c in data["cases"]}
        self.assertEqual(scenarios, corp.REQUIRED_SCENARIOS)

    def test_committed_protocol_loads(self):
        protocol = corp.load_protocol(PROTOCOL_PATH)
        self.assertEqual(protocol["status"], "pinned")
        self.assertEqual(protocol["thresholds"]["min_time_saving_percent"], 20)

    def test_missing_scenario_fails_closed(self):
        data = json.loads(CORPUS_PATH.read_text())
        data["cases"] = [c for c in data["cases"] if c["scenario"] != "clean-pass"]
        with tempfile.NamedTemporaryFile(mode="w", suffix=".json", delete=False) as f:
            json.dump(data, f)
            path = f.name
        with self.assertRaises(ValueError):
            corp.load_corpus(path)

    def test_invalid_disposition_fails_closed(self):
        data = json.loads(CORPUS_PATH.read_text())
        data["cases"][0]["expected_disposition"] = "bogus"
        with tempfile.NamedTemporaryFile(mode="w", suffix=".json", delete=False) as f:
            json.dump(data, f)
            path = f.name
        with self.assertRaises(ValueError):
            corp.load_corpus(path)

    def test_unpinned_protocol_fails_closed(self):
        data = json.loads(PROTOCOL_PATH.read_text())
        data["status"] = "draft"
        with tempfile.NamedTemporaryFile(mode="w", suffix=".json", delete=False) as f:
            json.dump(data, f)
            path = f.name
        with self.assertRaises(ValueError):
            corp.load_protocol(path)


class AggregateTests(unittest.TestCase):
    def setUp(self):
        self.corpus = corp.load_corpus(CORPUS_PATH)
        self.protocol = corp.load_protocol(PROTOCOL_PATH)
        self.case_ids = [c["id"] for c in self.corpus["cases"]]

    def _full_records(self, baseline_elapsed, treatment_elapsed,
                      baseline_correct=True, treatment_correct=True,
                      overhead=None):
        records = []
        for cid in self.case_ids:
            for order in (1, 2):
                records.append(_record(cid, "baseline", baseline_elapsed,
                                       baseline_correct, order=order))
                records.append(_record(cid, "treatment", treatment_elapsed,
                                       treatment_correct, overhead=overhead,
                                       order=order))
        return records

    def test_insufficient_sample_is_inconclusive(self):
        records = [_record(self.case_ids[0], "baseline", 100, True),
                   _record(self.case_ids[0], "treatment", 50, True, overhead=5)]
        report = agg.aggregate(records, self.corpus, self.protocol)
        self.assertEqual(report["verdict"], "INCONCLUSIVE")
        self.assertTrue(any("insufficient" in r for r in report["reasons"]))

    def test_adopt_when_time_saving_meets_threshold(self):
        records = self._full_records(200, 120, overhead=10)
        report = agg.aggregate(records, self.corpus, self.protocol)
        self.assertEqual(report["verdict"], "ADOPT")
        self.assertGreaterEqual(
            report["comparison"]["median_time_saving_percent"], 20)

    def test_revise_when_time_saving_below_threshold(self):
        records = self._full_records(200, 180, overhead=10)
        report = agg.aggregate(records, self.corpus, self.protocol)
        self.assertEqual(report["verdict"], "REVISE")

    def test_stop_when_treatment_is_slower(self):
        records = self._full_records(100, 200, overhead=10)
        report = agg.aggregate(records, self.corpus, self.protocol)
        self.assertEqual(report["verdict"], "STOP")

    def test_stop_when_accuracy_loss_exceeds_tolerance(self):
        records = self._full_records(200, 100, baseline_correct=True,
                                     treatment_correct=False, overhead=5)
        report = agg.aggregate(records, self.corpus, self.protocol)
        self.assertEqual(report["verdict"], "STOP")
        self.assertTrue(any("accuracy" in r for r in report["reasons"]))

    def test_stop_when_overhead_exceeds_tolerance(self):
        records = self._full_records(200, 100, overhead=50)
        report = agg.aggregate(records, self.corpus, self.protocol)
        self.assertEqual(report["verdict"], "STOP")
        self.assertTrue(any("overhead" in r for r in report["reasons"]))

    def test_timeouts_are_counted_not_dropped(self):
        records = self._full_records(200, 100, overhead=5)
        records.append(_record(self.case_ids[0], "treatment", 300,
                               False, timed_out=True))
        report = agg.aggregate(records, self.corpus, self.protocol)
        self.assertEqual(report["arms"]["treatment"]["timed_out"], 1)
        self.assertEqual(report["arms"]["treatment"]["attempted"], 15)

    def test_unknown_case_id_is_an_error(self):
        records = self._full_records(200, 100, overhead=5)
        records.append(_record("nonexistent", "baseline", 100, True))
        report = agg.aggregate(records, self.corpus, self.protocol)
        self.assertEqual(report["verdict"], "INCONCLUSIVE")
        self.assertTrue(any("unknown" in r for r in report["reasons"]))

    def test_empty_records_is_inconclusive(self):
        report = agg.aggregate([], self.corpus, self.protocol)
        self.assertEqual(report["verdict"], "INCONCLUSIVE")

    def test_record_schema_validation(self):
        with tempfile.NamedTemporaryFile(mode="w", suffix=".json", delete=False) as f:
            json.dump({"case_id": "x"}, f)
            path = f.name
        with self.assertRaises(ValueError):
            agg.load_record(path)


if __name__ == "__main__":
    unittest.main()
