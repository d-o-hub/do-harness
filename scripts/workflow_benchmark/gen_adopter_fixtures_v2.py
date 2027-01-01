#!/usr/bin/env python3
"""Deterministically generate the adopter-v2 corpus and its fixtures.

Writes under ``benchmarks/fixtures/adopter-v2/``:

- ``pinned-logger``: Rust multi-module crate (extended v2 checks with
  capacity-flush, level-filter, JSON-escape, stale-evidence, and compat
  targets on top of the v1 modules).
- ``pinned-api-router``: Node project (extended v2 tests with cache-eviction,
  stale-cache, content-type, method-405, normalize-edge, and query-forwarding
  targets on top of the v1 suites).
- ``pinned-go-service``: Go HTTP service (new in v2) with regression and
  per-case target tests.
- ``manifest.json``: each repository's whole-tree SHA-256 digest.

Also writes ``benchmarks/adopter-v2.json``: 32 distinct cases across Rust,
Go, and Node covering the #458 behavior classes. The original v1 corpus and
fixtures remain untouched for reproducibility.

Regenerating is byte-deterministic: ``--check`` verifies the committed trees
and corpus match a fresh generation.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import tempfile

from adopter_templates_rust import (
    RUST_CARGO_LOCK,
    RUST_CARGO_TOML,
    RUST_CHECKS,
    RUST_FORMAT,
    RUST_LEVEL,
)
from adopter_templates_rust_v2 import (
    RUST_CHECKS_V2_APPEND,
    RUST_LIB_V2,
    RUST_SINK_V2,
)
from adopter_templates_node import (
    NODE_BUILD_CHECK,
    NODE_PACKAGE_JSON,
    NODE_ROUTER,
    NODE_TESTS,
    NODE_TYPES_DTS,
    NODE_VALIDATE,
)
from adopter_templates_node_v2 import (
    NODE_CACHE_NO_QUERY,
    NODE_TESTS_V2_APPEND,
    NODE_TESTS_V2_OUTPUT,
)
from adopter_templates_go import GO_HANDLER, GO_MAIN, GO_MOD, GO_ROUTER, GO_STORE
from adopter_templates_go_tests import GO_TESTS
from adopter_v2_cases import build_cases

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "benchmarks/fixtures/adopter-v2"
MANIFEST = FIXTURES / "manifest.json"
CORPUS = ROOT / "benchmarks/adopter-v2.json"


def _strip(text):
    return text[1:] if text.startswith("\n") else text


def _build_rust_checks_v2():
    """Concatenate v1 checks with the v2 target modules."""
    return _strip(RUST_CHECKS) + RUST_CHECKS_V2_APPEND


def _build_node_tests_v2():
    """Replace the v1 output block with the v2 extended output."""
    base = _strip(NODE_TESTS)
    base = base.replace(
        'import { normalize } from "../src/validate.js";',
        'import { normalize, validate } from "../src/validate.js";',
    )
    marker = 'console.log(\n  JSON.stringify({\n    regression,\n    multifile,\n    editAfterGreen,\n  })\n);'
    if marker in base:
        base = base.replace(marker, "")
    return base + NODE_TESTS_V2_APPEND + NODE_TESTS_V2_OUTPUT


def _repos():
    return {
        "pinned-logger": {
            "Cargo.toml": _strip(RUST_CARGO_TOML),
            "Cargo.lock": _strip(RUST_CARGO_LOCK),
            "src/lib.rs": _strip(RUST_LIB_V2),
            "src/format.rs": _strip(RUST_FORMAT),
            "src/level.rs": _strip(RUST_LEVEL),
            "src/sink.rs": _strip(RUST_SINK_V2),
            "tests/checks.rs": _build_rust_checks_v2(),
        },
        "pinned-api-router": {
            "package.json": _strip(NODE_PACKAGE_JSON),
            "src/router.js": _strip(NODE_ROUTER),
            "src/validate.js": _strip(NODE_VALIDATE),
            "src/cache.js": _strip(NODE_CACHE_NO_QUERY),
            "types/router.d.ts": _strip(NODE_TYPES_DTS),
            "scripts/build-check.js": _strip(NODE_BUILD_CHECK),
            "tests/run.js": _build_node_tests_v2(),
        },
        "pinned-go-service": {
            "go.mod": _strip(GO_MOD),
            "cmd/service/main.go": _strip(GO_MAIN),
            "internal/router/router.go": _strip(GO_ROUTER),
            "internal/handler/handler.go": _strip(GO_HANDLER),
            "internal/store/store.go": _strip(GO_STORE),
            "tests/service_test.go": _strip(GO_TESTS),
        },
    }


def digest_tree(root):
    """Whole-tree SHA-256 over every file's bytes, sorted by relative path."""
    files = {}
    for path in sorted(root.rglob("*")):
        if path.is_file():
            files[path.relative_to(root).as_posix()] = hashlib.sha256(
                path.read_bytes()
            ).hexdigest()
    return hashlib.sha256(json.dumps(files, sort_keys=True).encode()).hexdigest()


def generate_fixtures(root):
    manifest = {"repos": {}, "seed": 4582}
    for name, files in _repos().items():
        repo = root / name
        repo.mkdir(parents=True, exist_ok=True)
        for rel, text in files.items():
            path = repo / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        manifest["repos"][name] = digest_tree(repo)
    manifest["manifest_sha256"] = hashlib.sha256(
        json.dumps(manifest["repos"], sort_keys=True).encode()
    ).hexdigest()
    return manifest


def build_corpus():
    return {
        "schema_version": 1,
        "benchmark_version": "adopter-v2",
        "rubric_version": 1,
        "seed": 4582,
        "family": "realistic-adopter",
        "description": (
            "Realistic adopter workflow corpus v2: pinned synthetic Rust, Go, "
            "and Node fixture repositories with real build/test configuration. "
            "32 distinct cases across the #458 behavior classes. Supersedes "
            "adopter-v1 (7 cases) for the 30-case minimum; v1 remains pinned "
            "for reproducibility. Default budgets keep the 30s/120s CI caps."
        ),
        "budgets": {"max_attempts": 2, "wall_seconds": 30, "output_bytes": 65536},
        "profiles": {
            "experimental-pilot": {
                "wall_seconds": 600,
                "max_attempts": 3,
                "output_bytes": 262144,
                "recorded_from": (
                    "manual pilot cold builds on 2026-11-21: tiny rust crate "
                    "~4s cold, incremental ~1s; node suite ~0.2s; go suite ~0.5s"
                ),
                "max_authorized": {
                    "wall_seconds": 900,
                    "max_attempts": 4,
                    "output_bytes": 524288,
                },
            }
        },
        "protocol": {
            "design": "paired comparison; arms differ by exactly one declared feature",
            "identity_arm": True,
            "repeats": 3,
            "counterbalancing": "alternating per-case pair order (control first on even case index)",
            "effect": {
                "metric": "final_success_rate",
                "minimum_effect": 0.2,
                "tolerance": 0.15,
            },
            "sample_size": {
                "planned_per_arm": 96,
                "note": "32 distinct cases x 3 repeats; descriptive paired sample",
            },
            "exclusions": [
                "cases where the adapter declares unsupported before interacting"
            ],
            "stopping_rule": (
                "stop at predeclared repeats; no outcome peeking; resolve "
                "ambiguity with the predeclared tolerance"
            ),
            "decision_rule": (
                "go only if the treatment advantage's 95% confidence interval "
                "lies entirely above max(tolerance, minimum_effect); no-go if "
                "the interval favors control (upper bound below zero); "
                "otherwise inconclusive"
            ),
        },
        "fixtures": {
            "root": "benchmarks/fixtures/adopter-v2",
            "manifest": "manifest.json",
        },
        "cases": build_cases(),
    }


def generate(root, corpus_path):
    manifest = generate_fixtures(root)
    (root / "manifest.json").write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + "\n"
    )
    corpus = build_corpus()
    corpus_path.write_text(json.dumps(corpus, indent=2, sort_keys=True) + "\n")
    return manifest, corpus


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", type=Path, default=FIXTURES)
    parser.add_argument("--corpus", type=Path, default=CORPUS)
    parser.add_argument("--check", action="store_true",
                        help="verify committed fixtures and corpus match a fresh generation")
    args = parser.parse_args()
    args.target.mkdir(parents=True, exist_ok=True)
    if args.check:
        if not (args.target / "manifest.json").exists() or not args.corpus.exists():
            print("fixtures: manifest.json or corpus missing", file=sys.stderr)
            return 1
        with tempfile.TemporaryDirectory() as directory:
            fresh_manifest, fresh_corpus = generate(
                Path(directory), Path(directory) / "corpus.json"
            )
        committed_manifest = json.loads((args.target / "manifest.json").read_text())
        committed_corpus = json.loads(args.corpus.read_text())
        if committed_manifest != fresh_manifest or committed_corpus != fresh_corpus:
            print("fixtures: committed tree or corpus drifted from generator",
                  file=sys.stderr)
            return 1
        print("fixtures: manifest and corpus match fresh generation")
        return 0
    manifest, corpus = generate(args.target, args.corpus)
    for name in _repos():
        print(f"wrote {args.target / name}")
    print(f"wrote {args.target / 'manifest.json'}")
    print(f"wrote {args.corpus}")
    print(f"cases: {len(corpus['cases'])}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
