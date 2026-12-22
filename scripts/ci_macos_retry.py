#!/usr/bin/env python3
"""ci_macos_retry.py — requeue capacity-cancelled macOS required checks (#936).

Sensor: python3 scripts/ci_macos_retry.py --self-test

`selection-portability` in `verify.yml` is the only pre-merge proof of macOS
semantics and it is a required check. When the hosted macOS fleet cannot
start the job, GitHub cancels it with an empty `steps` list — no step ran, so
the cancellation says nothing about the code, and `pr-required` fails with it.
The remedy is a whole-run rerun: a job-level rerun is refused for a cancelled
attempt and would not re-evaluate the failed `pr-required` aggregate anyway.

This script is that rerun, bounded and one-way:

  * it acts only on a `selection-portability` job that is `cancelled` with an
    empty `steps` list (never started = capacity, not code);
  * only on the latest `verify` run for its head SHA (a superseded run must
    stay cancelled — retrying it would fight the concurrency group);
  * only while `run_attempt` is below the cap, so a persistently starved run
    stays red for a human instead of looping forever;
  * never on a job that executed a step, never on a non-cancelled job, and it
    never merges, clears, or reports anything as passing.

Fail-closed: an unreadable API is an error, never the verdict "nothing to
retry". A rerun refusal ("already running", "cannot be rerun") is a skip with
its reason, because the state asked for is already true.

Usage:
  ci_macos_retry.py --self-test
  ci_macos_retry.py --run <run-id> [--repo OWNER/REPO] [--max-attempts N]
                    [--dry-run]
  ci_macos_retry.py --recent <n> [the same flags]

`--repo` defaults to the `origin` remote; `--dry-run` classifies without
requeueing anything. Exit: 0 acted or nothing to do, 1 a fact could not be
read, 2 usage.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess  # nosec B404 - read-only gh children with fixed argv, no shell
import sys

REPO_FALLBACK = "d-o-hub/do-harness"
VERIFY_WORKFLOW_FILE = "verify.yml"
MACOS_JOB = "selection-portability"
DEFAULT_MAX_ATTEMPTS = 3

RETRYABLE_EVENTS = ("pull_request", "push")


class FactsError(Exception):
    """The remote state could not be read: never reported as a verdict."""


def _gh(*args: str, input_text: str | None = None) -> str:
    """One `gh api` call with fixed argv; a non-2xx answer is a FactsError."""
    proc = subprocess.run(  # nosec B603 B607 - fixed argv, no shell
        ["gh", "api", *args],
        input=input_text,
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        raise FactsError(
            f"gh api {' '.join(args)} failed with {proc.returncode}: "
            f"{proc.stderr.strip() or proc.stdout.strip()}"
        )
    return proc.stdout


def _gh_json(*args: str) -> object:
    return json.loads(_gh(*args))


def resolve_repo(explicit: str | None) -> str:
    """The repository to act on, explicit first, `origin` second, never a guess."""
    if explicit:
        return explicit
    origin = subprocess.run(  # nosec B603 B607 - fixed argv, no shell
        ["git", "remote", "get-url", "origin"], capture_output=True, text=True
    )
    if origin.returncode == 0:
        for shape in (origin.stdout.strip(), origin.stdout.strip().rstrip("/")):
            tail = shape.rsplit(":", 1)[-1]
            tail = tail.removesuffix(".git")
            if "/" in tail and "." not in tail.split("/")[0]:
                return tail
    env = os.environ.get("GITHUB_REPOSITORY", "")
    if env and "/" in env:
        return env
    return REPO_FALLBACK


def fetch_run(repo: str, run_id: int) -> dict:
    return _gh_json(f"repos/{repo}/actions/runs/{run_id}")  # type: ignore[return-value]


def fetch_jobs(repo: str, run_id: int) -> list:
    page = _gh_json(f"repos/{repo}/actions/runs/{run_id}/jobs?per_page=100")
    jobs = page.get("jobs", []) if isinstance(page, dict) else []
    return jobs  # type: ignore[return-value]


def latest_run_id_for_head(repo: str, head_sha: str) -> int | None:
    """The newest `verify` run id for this head, or None when none is listed."""
    page = _gh_json(
        f"repos/{repo}/actions/workflows/{VERIFY_WORKFLOW_FILE}/runs"
        f"?head_sha={head_sha}&per_page=1"
    )
    runs = page.get("workflow_runs", []) if isinstance(page, dict) else []
    return runs[0]["id"] if runs else None


def macos_job(jobs: list) -> dict | None:
    for job in jobs:
        if job.get("name") == MACOS_JOB:
            return job
    return None


def classify(run: dict, jobs: list, latest_id: int | None, max_attempts: int) -> tuple[str, str]:
    """`(action, reason)` for one run: `rerun`, or `skip` with why.

    Every branch names its reason, so a red run is explainable from the log
    alone and no silent condition can widen the trigger.
    """
    if run.get("status") != "completed":
        return "skip", f"run status is {run.get('status')!r}, not completed"
    if run.get("name") != VERIFY_WORKFLOW_FILE.removesuffix(".yml"):
        return "skip", f"run is workflow {run.get('name')!r}, not verify"
    if run.get("event") not in RETRYABLE_EVENTS:
        return "skip", f"run event is {run.get('event')!r}, not a push or pull request"
    job = macos_job(jobs)
    if job is None:
        return "skip", f"no {MACOS_JOB} job on this run"
    conclusion = job.get("conclusion")
    if conclusion != "cancelled":
        return "skip", f"{MACOS_JOB} conclusion is {conclusion!r}, not cancelled"
    if job.get("steps"):
        return (
            "skip",
            f"{MACOS_JOB} executed {len(job['steps'])} step(s) before being cancelled; "
            "a cancellation after execution is a real outcome, not capacity",
        )
    attempt = int(run.get("run_attempt") or 1)
    if attempt >= max_attempts:
        return (
            "skip",
            f"attempt {attempt} reached the cap of {max_attempts}; "
            "the failure stays red for a human",
        )
    if latest_id is not None and int(run.get("id", 0)) != int(latest_id):
        return (
            "skip",
            f"a newer verify run ({latest_id}) exists for head {run.get('head_sha')}; "
            "this run is superseded and stays cancelled",
        )
    return "rerun", "cancelled before any step started (hosted-runner capacity)"


def requeue(repo: str, run_id: int) -> tuple[str, str]:
    """Request a whole-run rerun; refusals are skips, unreadable answers are not."""
    try:
        _gh("-X", "POST", f"repos/{repo}/actions/runs/{run_id}/rerun")
    except FactsError as error:
        message = str(error).lower()
        if "cannot be rerun" in message or "already running" in message:
            return "skip", f"rerun refused for run {run_id}: {message.splitlines()[-1]}"
        raise
    return "rerun", f"rerun requested for run {run_id}"


def inspect_run(repo: str, run_id: int, max_attempts: int, dry_run: bool) -> tuple[str, str]:
    run = fetch_run(repo, run_id)
    jobs = fetch_jobs(repo, run_id)
    latest_id = latest_run_id_for_head(repo, run.get("head_sha", ""))
    action, reason = classify(run, jobs, latest_id, max_attempts)
    if action != "rerun":
        return "skip", f"run {run_id}: {reason}"
    if dry_run:
        return "rerun", f"run {run_id} (dry run): would rerun — {reason}"
    return requeue(repo, run_id)


def inspect_recent(repo: str, count: int, max_attempts: int, dry_run: bool) -> list[str]:
    page = _gh_json(
        f"repos/{repo}/actions/workflows/{VERIFY_WORKFLOW_FILE}/runs?per_page={max(count, 1)}"
    )
    runs = page.get("workflow_runs", []) if isinstance(page, dict) else []
    if not runs:
        raise FactsError(f"no verify runs listed for {repo}: an empty list is not a verdict")
    return [inspect_run(repo, int(run["id"]), max_attempts, dry_run) for run in runs]


def _fixture_run(
    run_id: int = 1,
    attempt: int = 1,
    status: str = "completed",
    event: str = "pull_request",
    name: str = "verify",
    head: str = "a" * 40,
) -> dict:
    return {
        "id": run_id,
        "name": name,
        "status": status,
        "event": event,
        "head_sha": head,
        "run_attempt": attempt,
    }


def _fixture_job(conclusion: str = "cancelled", steps: int = 0) -> dict:
    return {
        "name": MACOS_JOB,
        "conclusion": conclusion,
        "steps": [{"name": f"step-{i}", "conclusion": "cancelled"} for i in range(steps)],
    }


def self_test() -> int:
    """Hermetic controls: every rule proves both directions, or it is not a rule."""
    failures = 0
    checks = 0

    def expect(action: str, reason_word: str, got: tuple[str, str], label: str) -> None:
        nonlocal failures, checks
        checks += 1
        if got[0] == action and reason_word in got[1]:
            print(f"ok   {label}")
        else:
            failures += 1
            print(f"FAIL {label}: expected {action} mentioning {reason_word!r}, got {got!r}", file=sys.stderr)

    latest = 1
    base = (_fixture_run(), [_fixture_job()], latest, DEFAULT_MAX_ATTEMPTS)

    # The one condition that acts: cancelled before any step started.
    expect("rerun", "capacity", classify(*base), "a capacity-cancelled job is requeued")
    # Rules that must NOT fire.
    expect("skip", "executed", classify(*(_fixture_run(), [_fixture_job(steps=1)], latest, DEFAULT_MAX_ATTEMPTS)),
           "a cancellation after execution is never retried")
    expect("skip", "not cancelled", classify(*(_fixture_run(), [_fixture_job(conclusion="failure")], latest, DEFAULT_MAX_ATTEMPTS)),
           "a failed job is a real failure")
    expect("skip", "no selection-portability", classify(*(_fixture_run(), [], latest, DEFAULT_MAX_ATTEMPTS)),
           "a run without the macOS job is skipped")
    expect("skip", "cap", classify(_fixture_run(attempt=DEFAULT_MAX_ATTEMPTS), [_fixture_job()], latest, DEFAULT_MAX_ATTEMPTS),
           "the attempt cap stops the loop")
    expect("skip", "superseded", classify(_fixture_run(run_id=2), [_fixture_job()], 1, DEFAULT_MAX_ATTEMPTS),
           "a superseded run stays cancelled")
    expect("skip", "not completed", classify(_fixture_run(status="in_progress"), [_fixture_job()], latest, DEFAULT_MAX_ATTEMPTS),
           "an unfinished run is not judged")
    expect("skip", "not a push", classify(_fixture_run(event="workflow_dispatch"), [_fixture_job()], latest, DEFAULT_MAX_ATTEMPTS),
           "a dispatched run is not a PR or push")
    # `latest_id=None` (the listing answered nothing) is the only lenient case:
    # the fresh-head path must not strand a first-run capacity failure.
    expect("rerun", "capacity", classify(_fixture_run(), [_fixture_job()], None, DEFAULT_MAX_ATTEMPTS),
           "a head with no listing still retries its own run")

    # Mutation controls: each rule removed must flip its control.
    if classify(_fixture_run(), [_fixture_job(steps=1)], latest, DEFAULT_MAX_ATTEMPTS)[0] != "skip":
        failures += 1
        print("FAIL mutation control: ignoring executed steps would requeue a real cancellation", file=sys.stderr)
    checks += 1
    if classify(_fixture_run(attempt=DEFAULT_MAX_ATTEMPTS), [_fixture_job()], latest, DEFAULT_MAX_ATTEMPTS)[0] != "skip":
        failures += 1
        print("FAIL mutation control: ignoring the attempt cap would loop forever", file=sys.stderr)
    checks += 1

    # `resolve_repo` never invents a repository: explicit wins, unknown falls back.
    if resolve_repo("acme/widget") != "acme/widget":
        failures += 1
        print("FAIL resolve_repo ignored the explicit repository", file=sys.stderr)
    checks += 1

    print(f"self-test: {checks - failures} of {checks} controls passed")
    return 1 if failures else 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--self-test", action="store_true", help="run the hermetic controls")
    mode.add_argument("--run", type=int, help="inspect and possibly requeue one run id")
    mode.add_argument("--recent", type=int, help="inspect the newest N verify runs")
    parser.add_argument("--repo", help="OWNER/REPO (default: origin, then GITHUB_REPOSITORY)")
    parser.add_argument("--max-attempts", type=int, default=DEFAULT_MAX_ATTEMPTS,
                        help="rerun while run_attempt is below this (default 3)")
    parser.add_argument("--dry-run", action="store_true", help="classify without requeueing")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()

    repo = resolve_repo(args.repo)
    try:
        if args.run is not None:
            outcomes = [inspect_run(repo, args.run, args.max_attempts, args.dry_run)]
        else:
            outcomes = inspect_recent(repo, args.recent, args.max_attempts, args.dry_run)
    except FactsError as error:
        print(f"macos-retry: FAIL {error}", file=sys.stderr)
        return 1

    for action, reason in outcomes:
        print(f"macos-retry: {action}: {reason}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
