#!/usr/bin/env python3
"""Verification timeline triage decision machinery (issue #648).

Runs deterministic checks only: corpus validation and verdict aggregation
over recorded runs. No model, network, or human study is ever invoked;
timed comparison runs are explicit opt-in human-study work.
"""
import argparse
import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))

from verification_timeline_triage import aggregate as aggregate_mod
from verification_timeline_triage import corpus as corpus_mod
from verification_timeline_triage import tests as tests_mod

DEFAULT_CORPUS = ROOT.parent / "benchmarks" / "verification-timeline-triage-v1"
DEFAULT_PROTOCOL = DEFAULT_CORPUS / "protocol.json"
DEFAULT_CASES = DEFAULT_CORPUS / "cases.json"


def check_corpus(args):
    try:
        data = corpus_mod.load_corpus(args.cases)
        protocol = corpus_mod.load_protocol(args.protocol)
    except (ValueError, KeyError, OSError) as exc:
        print("verification-timeline-triage: invalid corpus: %s" % exc,
              file=sys.stderr)
        return 2
    summary = {
        "schema_version": corpus_mod.SCHEMA_VERSION,
        "experiment": corpus_mod.EXPERIMENT,
        "case_count": len(data["cases"]),
        "scenarios": sorted({c["scenario"] for c in data["cases"]}),
        "protocol_status": protocol["status"],
        "all_dispositions_frozen": True,
    }
    print(json.dumps(summary, sort_keys=True))
    return 0


def aggregate_records(args):
    try:
        protocol = corpus_mod.load_protocol(args.protocol)
        corpus = corpus_mod.load_corpus(args.cases)
        records = []
        for path in sorted(Path(args.records).glob("*.json")):
            records.append(aggregate_mod.load_record(path))
        report = aggregate_mod.aggregate(records, corpus, protocol)
    except (ValueError, KeyError, OSError) as exc:
        print("verification-timeline-triage: aggregation failed: %s" % exc,
              file=sys.stderr)
        return 2
    print(json.dumps(report, sort_keys=True))
    return 0


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true",
                        help="run the deterministic self-test suite")
    sub = parser.add_subparsers(dest="command")
    check = sub.add_parser("check-corpus")
    check.add_argument("--cases", type=Path, default=DEFAULT_CASES)
    check.add_argument("--protocol", type=Path, default=DEFAULT_PROTOCOL)
    agg = sub.add_parser("aggregate")
    agg.add_argument("--records", type=Path, required=True)
    agg.add_argument("--cases", type=Path, default=DEFAULT_CASES)
    agg.add_argument("--protocol", type=Path, default=DEFAULT_PROTOCOL)
    args = parser.parse_args(argv)
    if args.self_test:
        result = unittest.TextTestRunner().run(
            unittest.defaultTestLoader.loadTestsFromModule(tests_mod)
        )
        return int(not result.wasSuccessful())
    if args.command == "check-corpus":
        return check_corpus(args)
    if args.command == "aggregate":
        return aggregate_records(args)
    parser.print_help()
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
