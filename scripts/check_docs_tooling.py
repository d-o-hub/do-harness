#!/usr/bin/env python3
"""check_docs_tooling.py — the repository's Python documentation-tooling suites.

The skill-catalog drift gate is native now (`do-harness skills docs`, #799), and
the documentation contract's three checks are native too (`do-harness docs
sync|links|examples`). What remains here is the test surface of the Python
`scripts/doc_tools` implementation those commands replaced: `scripts/docs.py`
still ships for configs that name it and `verify.yml` replays its `sync --check`
to keep the generated-docs diff artifact, so its parity suites keep running.

Policy, shared with every repository script through `scripts/lib.sh`: a missing
markdown-it-py is a FAIL when the repository requires tools (`CI=true` or
`DO_HARNESS_REQUIRE_TOOLS=1`) and a SKIP otherwise. The SKIP marker starts its
line because the sensor runner matches trimmed line starts.

Exit codes: 0 when every suite passes, 1 when a suite fails or the tools are
missing under the fail-closed policy.
"""

import importlib.util
import os
import pathlib
import subprocess  # nosec B404
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]

INSTALL_HINT = "python3 -m pip install -r scripts/requirements-docs.txt"


def require_tools() -> bool:
    """True when a missing tool is a hard failure in this run."""
    return os.environ.get("CI") == "true" or os.environ.get("DO_HARNESS_REQUIRE_TOOLS") == "1"


def installed(module: str) -> bool:
    """True when this interpreter can find the module."""
    return importlib.util.find_spec(module) is not None


def docs_parser_available() -> bool:
    """True when markdown-it-py and a TOML parser are installed."""
    return installed("markdown_it") and (installed("tomllib") or installed("tomli"))


def run_suites() -> list[str]:
    """Run the suites from the repository root; name the steps that failed."""
    # Both argv lists stay fully literal: Codacy's Opengrep engine reports a
    # `subprocess` call built from variables. `python3` is what the sensor uses
    # to start this script, and unittest fails on a suite missing from the tree.
    tests = subprocess.run(  # nosec B603 B607
        [
            "python3",
            "-m",
            "unittest",
            "scripts/test_doc_tools.py",
            "scripts/tests/test_examples.py",
            "scripts/tests/test_doc_impact.py",
            "scripts/tests/test_ci_workflow_costs.py",
            "scripts/tests/test_docs_review_benchmark.py",
        ],
        cwd=ROOT,
        check=False,
    )
    benchmark = subprocess.run(  # nosec B603 B607
        ["python3", "scripts/docs-review-benchmark.py"], cwd=ROOT, check=False
    )
    failures = []
    if tests.returncode != 0:
        failures.append("unit suites")
    if benchmark.returncode != 0:
        failures.append("review-packet benchmark")
    return failures


def main() -> int:
    if not docs_parser_available():
        if require_tools():
            print(
                "FAIL: python3 and markdown-it-py are required when CI=true or "
                f"DO_HARNESS_REQUIRE_TOOLS=1 (install: {INSTALL_HINT}).",
                file=sys.stderr,
            )
            return 1
        print(
            "SKIP: python3/markdown-it-py not installed; the documentation-tooling "
            f"suites are skipped (install: {INSTALL_HINT})"
        )
        return 0

    failures = run_suites()
    if failures:
        print(
            "check_docs_tooling FAIL: "
            + ", ".join(failures)
            + " failed (the native gates are `do-harness skills docs` and "
            "`do-harness docs sync|links|examples`).",
            file=sys.stderr,
        )
        return 1

    print("check_docs_tooling OK: the documentation-tooling suites passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
