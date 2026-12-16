#!/usr/bin/env python3
"""release_failure_report.py — turn a red release run into a tracked issue.

`.github/workflows/release.yml` ends with a `report-failure` job that runs
`always()`. This helper decides what that job reports:

- a failed or timed-out job makes the run a **failure**, with the failing jobs
  and the steps that failed;
- warning annotations on the run's own checks make it a **warning** even when
  every job concluded green;
- a green run with no warnings writes nothing and exits 0.

A red release run cannot repair itself — `main` takes no direct push — so
without this, the only trace of a broken pipeline is a red badge nobody reads.
The observed defect this closes: the scheduled and release workflows ran red for
several consecutive days (2026-12-12 onward) and the release preflight for
v0.12.0 blocked every downstream job, with no issue to work from.

One issue per release: runs for the same subject (the release tag, or the
event and ref for a dry run) update the open issue instead of filing a second
one, so a retried pipeline reads as one thread. The issue carries the `ci` and
`release` labels, which this repository already maintains.

Usage:
    release_failure_report.py collect --repo OWNER/REPO --run-id ID \
        --run-url URL --head-sha SHA [--mode MODE] [--tag TAG] [--sha SHA] \
        [--event EVENT] [--ref REF] [--workflow NAME]
    release_failure_report.py --self-test

`collect` needs `GH_TOKEN` and the `gh` CLI, which every GitHub-hosted runner
already ships; `--self-test` needs neither and proves the rules hermetically.
`collect --dry-run` performs every read and prints the issue it would file,
which is how an operator checks the report against a real run without creating
anything.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess  # nosec B404 - the only child is `gh`, with a fixed argv
import sys
import tempfile
from pathlib import Path

from release_failure_report_core import (
    LABELS,
    RunContext,
    WarningAnnotation,
    _jobs_from_api,
    _ndjson,
    _warnings_from_annotations,
    classify,
    decide,
    render_body,
    run_self_test,
    title_for,
)


def _gh(args: list[str]) -> str:
    """Run `gh` and return stdout, failing loudly on a non-zero exit."""
    # `gh` is the fixed program and `args` are its subcommands and flags: no
    # shell is involved, so nothing here is word-split or interpreted.
    # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
    completed = subprocess.run(  # nosec B603 B607 - fixed `gh` argv, no shell
        ["gh", *args],
        capture_output=True,
        text=True,
        check=False,
    )
    if completed.returncode != 0:
        raise RuntimeError(
            f"gh {' '.join(args)} failed ({completed.returncode}): "
            f"{completed.stderr.strip()}"
        )
    return completed.stdout


def collect_warnings(repo: str, run_id: str, head_sha: str) -> list[WarningAnnotation]:
    """Warning annotations on this run's own check runs, and no others.

    Annotations hang off check runs, not off the run, and a commit carries the
    check runs of every workflow that touched it — so each candidate is kept
    only when its details URL names this run. `--paginate` with a `--jq` filter
    emits one JSON object per line, which keeps a many-page answer parseable.
    """
    if not head_sha:
        return []
    rows = _gh(
        [
            "api",
            "--paginate",
            f"repos/{repo}/commits/{head_sha}/check-runs",
            "--jq",
            ".check_runs[] | {id, details_url, annotations: (.output.annotations_count // 0)}",
        ]
    )
    marker = f"/runs/{run_id}/"
    warnings: list[WarningAnnotation] = []
    for row in _ndjson(rows):
        if marker not in (row.get("details_url") or ""):
            continue
        if not row.get("annotations"):
            continue
        annotations = json.loads(
            _gh(["api", f"repos/{repo}/check-runs/{row['id']}/annotations?per_page=100"])
        )
        warnings += _warnings_from_annotations(
            annotations if isinstance(annotations, list) else []
        )
    return warnings


def open_issues(repo: str, title: str) -> list[dict]:
    """Open issues whose title may carry this subject."""
    output = _gh(
        [
            "issue",
            "list",
            "--repo",
            repo,
            "--state",
            "open",
            "--search",
            f"in:title {title}",
            "--json",
            "number,title",
        ]
    )
    payload = json.loads(output)
    return payload if isinstance(payload, list) else []


def file_report(context: RunContext, title: str, body: str, dry_run: bool = False) -> None:
    """Create the issue, or comment on the open one that already tracks it."""
    action, number = decide(open_issues(context.repo, title), title)
    if dry_run:
        print(f"dry run: would {action}{'' if number is None else f' #{number}'}")
        print(title)
        print(body)
        return
    if action == "comment" and number is not None:
        _gh(
            [
                "issue",
                "comment",
                str(number),
                "--repo",
                context.repo,
                "--body",
                f"Another run reported this: {context.run_url}",
            ]
        )
        print(f"commented on issue #{number}")
        return

    with tempfile.NamedTemporaryFile("w", suffix=".md", delete=False) as handle:
        handle.write(body)
        body_path = handle.name
    base = [
        "issue",
        "create",
        "--repo",
        context.repo,
        "--title",
        title,
        "--body-file",
        body_path,
    ]
    try:
        try:
            url = _gh([*base, *[arg for label in LABELS for arg in ("--label", label)]]).strip()
        except RuntimeError as error:
            # A repository without these labels must still get its issue.
            print(f"warning: retrying without labels ({error})", file=sys.stderr)
            url = _gh(base).strip()
    finally:
        Path(body_path).unlink(missing_ok=True)
    print(f"opened {url}")


def close_resolved(context: RunContext, dry_run: bool) -> None:
    """Close the open issue a green run has fixed, or report that there is none."""
    title = title_for(context)
    action, number = decide(open_issues(context.repo, title), title, resolved=True)
    if action == "none" or number is None:
        print(f"{context.workflow}: run is green with no warnings and no open issue")
        return
    if dry_run:
        print(f"dry run: would close #{number} ({title})")
        return
    _gh(
        [
            "issue",
            "comment",
            str(number),
            "--repo",
            context.repo,
            "--body",
            f"Green again: {context.run_url}\n\nClosing as resolved.",
        ]
    )
    _gh(["issue", "close", str(number), "--repo", context.repo, "--reason", "completed"])
    print(f"closed issue #{number}")


def command_collect(args: argparse.Namespace) -> int:
    """Read the run and file it, or report that there is nothing to file."""
    context = RunContext(
        repo=args.repo,
        run_id=args.run_id,
        run_url=args.run_url,
        workflow=args.workflow,
        event=args.event,
        event_ref=args.ref,
        mode=args.mode,
        tag=args.tag,
        sha=args.sha,
    )
    payload = json.loads(
        _gh(["api", f"repos/{args.repo}/actions/runs/{args.run_id}/jobs?per_page=100"])
    )
    jobs = _jobs_from_api(payload)
    warnings = collect_warnings(args.repo, args.run_id, args.head_sha)
    severity = classify(jobs, warnings)
    if severity is None:
        close_resolved(context, args.dry_run)
        return 0
    title = title_for(context)
    body = render_body(context, severity, jobs, warnings)
    print(f"{severity}: {title}")
    file_report(context, title, body, dry_run=args.dry_run)
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Report a red release run as an issue.")
    parser.add_argument(
        "command",
        nargs="?",
        choices=["collect"],
        help="collect: read the run and file it",
    )
    parser.add_argument("--self-test", action="store_true", help="prove the rules hermetically")
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="read the run and print the report without filing it",
    )
    parser.add_argument("--repo", default=os.environ.get("REPO", ""))
    parser.add_argument("--run-id", default=os.environ.get("RUN_ID", ""))
    parser.add_argument("--run-url", default=os.environ.get("RUN_URL", ""))
    parser.add_argument("--head-sha", default=os.environ.get("HEAD_SHA", ""))
    parser.add_argument("--workflow", default=os.environ.get("WORKFLOW", "release"))
    parser.add_argument("--event", default=os.environ.get("EVENT_NAME", ""))
    parser.add_argument("--ref", default=os.environ.get("EVENT_REF", ""))
    parser.add_argument("--mode", default=os.environ.get("RELEASE_MODE", ""))
    parser.add_argument("--tag", default=os.environ.get("RELEASE_TAG", ""))
    parser.add_argument("--sha", default=os.environ.get("RELEASE_SHA", ""))
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.self_test:
        return run_self_test()
    if args.command != "collect":
        parser.print_usage(sys.stderr)
        return 2
    missing = [
        name
        for name, value in (
            ("--repo", args.repo),
            ("--run-id", args.run_id),
            ("--run-url", args.run_url),
        )
        if not value
    ]
    if missing:
        print(f"release_failure_report: missing {', '.join(missing)}", file=sys.stderr)
        return 2
    return command_collect(args)


if __name__ == "__main__":
    sys.exit(main())
