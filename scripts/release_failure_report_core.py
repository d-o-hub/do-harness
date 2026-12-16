#!/usr/bin/env python3
"""release_failure_report_core — the decision and rendering rules behind a report.

`release_failure_report.py` talks to the API and files the issue; this module
holds everything that can be decided and proved without a network: what counts
as a failure, which subject a run belongs to, the dedupe title, and the issue
body. Splitting the two keeps each file inside the repository's 500-line ceiling
and, more importantly, keeps the rules in one place that `--self-test` can
exercise without a token.

Nothing here reads the environment, spawns a process, or writes an issue: a
caller passes the facts it already holds.
"""

from __future__ import annotations

import json
import sys
from dataclasses import dataclass, field

FAILURE_CONCLUSIONS = ("failure", "timed_out")
LABELS = ("ci", "release")
WARNING_LEVEL = "warning"
SETUP_HINT = (
    "docs/releasing.md records the modes, the tag boundary and the recovery "
    "paths; a deterministic preflight failure needs a forward fix, not a rerun."
)


@dataclass
class Job:
    """One job of the run, reduced to the fields the report reads."""

    name: str
    conclusion: str | None
    failed_steps: list[str] = field(default_factory=list)


@dataclass
class WarningAnnotation:
    """One warning annotation attached to a check run of the run."""

    path: str
    line: int | None
    message: str


@dataclass
class RunContext:
    """The facts the workflow already holds, passed through the environment."""

    repo: str
    run_id: str
    run_url: str
    workflow: str
    event: str
    event_ref: str
    mode: str
    tag: str
    sha: str

    def subject(self) -> str:
        """Stable dedupe key: the tag when the run names one, else the ref."""
        if self.tag:
            return f"{self.workflow} {self.tag}"
        return f"{self.workflow} {self.event} {self.event_ref}".strip()


def classify(jobs: list[Job], warnings: list[WarningAnnotation]) -> str | None:
    """Return `failure`, `warning`, or None when there is nothing to report.

    A failed or timed-out job outranks warnings: the issue then leads with what
    broke instead of the annotation that preceded it.
    """
    if any(_is_failure(job) for job in jobs):
        return "failure"
    if warnings:
        return "warning"
    return None


def _is_failure(job: Job) -> bool:
    return (job.conclusion or "") in FAILURE_CONCLUSIONS


def failing_jobs(jobs: list[Job]) -> list[Job]:
    return [job for job in jobs if _is_failure(job)]


def title_for(context: RunContext) -> str:
    """The dedupe title. Same subject, same title, one open issue."""
    return f"release ci: {context.subject()} needs attention"


def render_body(
    context: RunContext,
    severity: str,
    jobs: list[Job],
    warnings: list[WarningAnnotation],
) -> str:
    """Render the issue body: what broke, what warned, where to look."""
    lines = [
        f"`{context.workflow}` reported **{severity}** for "
        f"`{context.subject()}`.",
        "",
        f"- Run: {context.run_url}",
        f"- Event: `{context.event}` on `{context.event_ref}`",
    ]
    if context.mode:
        lines.append(f"- Mode: `{context.mode}`")
    if context.tag:
        lines.append(f"- Release tag: `{context.tag}`")
    if context.sha:
        lines.append(f"- Payload commit: `{context.sha}`")
    lines.append("")

    broken = failing_jobs(jobs)
    if broken:
        lines += ["## Failing jobs", ""]
        for job in broken:
            lines.append(f"- `{job.name}` — {job.conclusion}")
            for step in job.failed_steps:
                lines.append(f"  - failed step: {step}")
        lines.append("")

    if warnings:
        lines += ["## Warnings", ""]
        for warning in warnings:
            location = warning.path or "unknown location"
            if warning.line:
                location = f"{location}:{warning.line}"
            lines.append(f"- `{location}` — {warning.message}")
        lines.append("")

    lines += [
        "## What to do",
        "",
        "Read the run link above, fix the cause on a branch, and let the next run "
        "prove it. A rerun that reproduces the same deterministic failure is not a "
        "fix.",
        "",
        SETUP_HINT,
        "",
        "<!-- release-ci-issue -->",
    ]
    return "\n".join(lines)


def decide(existing: list[dict], title: str, resolved: bool = False) -> tuple[str, int | None]:
    """Pick the action for an open issue with this title.

    A red run comments on the open issue instead of filing a second one; the run
    that turns the pipeline green closes it, because a fixed release must not
    leave a stale defect behind.
    """
    for issue in existing:
        if issue.get("title", "").strip() == title:
            return ("close" if resolved else "comment"), int(issue["number"])
    return ("none", None) if resolved else ("create", None)


def _jobs_from_api(payload: dict) -> list[Job]:
    jobs = []
    for raw in payload.get("jobs", []):
        failed = [
            step.get("name", "")
            for step in raw.get("steps", [])
            if (step.get("conclusion") or "") in FAILURE_CONCLUSIONS
        ]
        jobs.append(
            Job(
                name=raw.get("name", "unnamed"),
                conclusion=raw.get("conclusion"),
                failed_steps=failed,
            )
        )
    return jobs


def _warnings_from_annotations(annotations: list[dict]) -> list[WarningAnnotation]:
    warnings = []
    for raw in annotations:
        if raw.get("annotation_level") != WARNING_LEVEL:
            continue
        warnings.append(
            WarningAnnotation(
                path=raw.get("path", ""),
                line=raw.get("start_line"),
                message=(raw.get("message") or "").strip(),
            )
        )
    return warnings


def _ndjson(text: str) -> list[dict]:
    """Parse `gh --jq` output, which is one JSON value per line."""
    rows = []
    for line in text.splitlines():
        line = line.strip()
        if not line:
            continue
        value = json.loads(line)
        if isinstance(value, dict):
            rows.append(value)
    return rows


def _fixture_jobs() -> list[Job]:
    return [
        Job("resolve", "success"),
        Job("preflight", "failure", ["Verify the tagged commit"]),
        Job("build", "skipped"),
    ]


def _fixture_warnings() -> list[WarningAnnotation]:
    return [
        WarningAnnotation(
            path="scripts/check-coverage.sh",
            line=305,
            message="escape sequence treated as plain '.'",
        )
    ]


def _fixture_context() -> RunContext:
    return RunContext(
        repo="acme/widget",
        run_id="42",
        run_url="https://example.invalid/acme/widget/actions/runs/42",
        workflow="release",
        event="workflow_dispatch",
        event_ref="main",
        mode="tagged",
        tag="v1.2.3",
        sha="0" * 40,
    )


def run_self_test() -> int:
    """Hermetic proof of every rule, with no network and no token."""
    failures: list[str] = []
    cases = 0

    def expect(label: str, condition: bool, detail: str = "") -> None:
        nonlocal cases
        cases += 1
        if not condition:
            failures.append(f"{label}: {detail}")

    jobs = _fixture_jobs()
    warnings = _fixture_warnings()
    context = _fixture_context()

    expect("a failed job is a failure", classify(jobs, []) == "failure")
    expect("failures outrank warnings", classify(jobs, warnings) == "failure")
    expect("warnings alone are a warning", classify([Job("build", "success")], warnings) == "warning")
    expect("green and quiet is nothing", classify([Job("build", "success")], []) is None)
    expect("timed out is a failure", classify([Job("build", "timed_out")], []) == "failure")
    expect("skipped is not a failure", classify([Job("attest", "skipped")], []) is None)

    broken = failing_jobs(jobs)
    expect("only the failing job is named", [job.name for job in broken] == ["preflight"])

    body = render_body(context, "failure", jobs, warnings)
    expect("body names the failing job", "`preflight` — failure" in body, body)
    expect("body names the failed step", "failed step: Verify the tagged commit" in body, body)
    expect("body links the run", context.run_url in body, body)
    expect("body lists the warning", "scripts/check-coverage.sh:305" in body, body)
    expect("body names the tag", "v1.2.3" in body, body)
    expect("body omits no-failure section", "## Failing jobs" in body, body)

    warning_body = render_body(context, "warning", [Job("build", "success")], warnings)
    expect("a warning body drops the jobs section", "## Failing jobs" not in warning_body)
    expect("a warning body still lists the warning", "## Warnings" in warning_body)

    # A workflow without a resolve job has no mode; the line is then absent
    # rather than claiming `unknown`, so a non-release run reads honestly.
    no_mode = render_body(
        RunContext(**{**context.__dict__, "mode": ""}), "failure", jobs, warnings
    )
    expect("an unknown mode is omitted", "Mode:" not in no_mode, no_mode)

    title = title_for(context)
    expect("title names the tag", "v1.2.3" in title, title)
    dry_run = RunContext(**{**context.__dict__, "tag": "", "event_ref": "main"})
    expect("a dry run names the ref", "main" in title_for(dry_run), title_for(dry_run))
    expect(
        "the same subject dedupes",
        title_for(context) == title_for(RunContext(**{**context.__dict__, "run_id": "43"})),
    )
    other = RunContext(**{**context.__dict__, "tag": "v1.2.4"})
    expect("a different tag does not dedupe", title_for(context) != title_for(other))

    expect("no open issue means create", decide([], title) == ("create", None))
    expect(
        "an open issue with the title means comment",
        decide([{"number": 7, "title": title}], title) == ("comment", 7),
    )
    expect(
        "another release's issue is not reused",
        decide([{"number": 7, "title": title_for(other)}], title) == ("create", None),
    )
    expect(
        "a green run closes the open issue",
        decide([{"number": 7, "title": title}], title, resolved=True) == ("close", 7),
    )
    expect(
        "a green run with no issue writes nothing",
        decide([], title, resolved=True) == ("none", None),
    )

    annotations = [
        {"annotation_level": "warning", "path": "a.rs", "start_line": 3, "message": "careful"},
        {"annotation_level": "failure", "path": "b.rs", "start_line": 9, "message": "broke"},
        {"annotation_level": "notice", "path": "c.rs", "start_line": 1, "message": "note"},
    ]
    kept = _warnings_from_annotations(annotations)
    expect("only warnings become warnings", len(kept) == 1, str(kept))
    expect("the warning keeps its location", kept[0].path == "a.rs" and kept[0].line == 3)

    paged = _ndjson('{"id": 1}\n\n[1, 2]\n{"id": 2, "details_url": "/runs/42/job/9"}\n')
    expect("paged output yields one row per object", [row["id"] for row in paged] == [1, 2], str(paged))
    expect("a row keeps its details url", paged[1]["details_url"] == "/runs/42/job/9", str(paged))
    expect("the body keeps its dedupe marker", "<!-- release-ci-issue -->" in body)

    if failures:
        print(f"release_failure_report self-test FAILED: {len(failures)} of {cases} case(s)")
        for failure in failures:
            print(f"  {failure}", file=sys.stderr)
        return 1
    print(f"release_failure_report self-test OK: {cases} case(s) proved")
    return 0
