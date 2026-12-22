#!/usr/bin/env python3
"""The release preflight must install every tool the verification workflow does.

`release.yml` runs the full `--set release` sensor pack on the tagged commit.
Its install step therefore has to cover at least everything `verify.yml`
installs, because the release set is a superset of the verification set: a
requirement added only to `verify.yml` passes every pull request and then fails
the tag preflight (`sdk-python-test` failed v0.5.0 with `No module named
pytest` for exactly that reason).

The comparison is on the *requirements* a step installs — pip requirement
files, editable specs, and bare distributions, plus the globally installed npm
linters — not on the flags around them, so rewording a command does not fail
the gate but dropping a requirement does.

The self-test controls prove the comparison can fail: a synthesized pair where
the release step is missing one requirement is rejected, and the same pair with
the requirement restored passes.
"""

import pathlib
import re
import subprocess  # nosec B404 - temporary-repository git, fixed argv
import sys
import unittest

import yaml

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
VERIFY = REPO_ROOT / ".github/workflows/verify.yml"
RELEASE = REPO_ROOT / ".github/workflows/release.yml"
REPORTER = REPO_ROOT / "scripts/release_failure_report.py"

# pip flags that take no value and install nothing.
_PIP_FLAGS = {
    "--disable-pip-version-check",
    "--no-cache-dir",
    "--quiet",
    "-q",
    "--upgrade",
    "-U",
    "--user",
    "--break-system-packages",
}


def _run_blocks(workflow: dict) -> list[str]:
    blocks = []
    for job in (workflow.get("jobs") or {}).values():
        for step in job.get("steps") or []:
            run = step.get("run")
            if isinstance(run, str):
                blocks.append(run)
    return blocks


def _pip_requirements(blocks: list[str]) -> set[str]:
    """Every pip requirement named by a `python -m pip install` invocation."""
    found: set[str] = set()
    for block in blocks:
        for line in block.splitlines():
            words = line.split()
            if "pip" not in words or "install" not in words:
                continue
            index = words.index("install")
            tokens = words[index + 1 :]
            position = 0
            while position < len(tokens):
                token = tokens[position].strip("'\"")
                if token in _PIP_FLAGS:
                    position += 1
                    continue
                if token in {"-r", "--requirement", "-e", "--editable", "-c", "--constraint"}:
                    position += 1
                    if position >= len(tokens):
                        break
                    value = tokens[position].strip("'\"")
                    prefix = {
                        "-r": "req",
                        "--requirement": "req",
                        "-e": "editable",
                        "--editable": "editable",
                        "-c": "constraint",
                        "--constraint": "constraint",
                    }[token]
                    found.add(f"{prefix}:{value}")
                    position += 1
                    continue
                if token.startswith("-"):
                    # An unknown value-taking flag: skip it and its value.
                    position += 2
                    continue
                found.add(f"dist:{token}")
                position += 1
    return found


def _npm_globals(blocks: list[str]) -> set[str]:
    found: set[str] = set()
    for block in blocks:
        for line in block.splitlines():
            words = line.split()
            if "npm" in words and "install" in words and ("-g" in words or "--global" in words):
                for token in words[words.index("install") + 1 :]:
                    if not token.startswith("-"):
                        found.add(token.strip("'\""))
    return found


def compare(verify_workflow: dict, release_workflow: dict) -> list[str]:
    """Requirements `release_workflow` installs but `verify_workflow` needs."""
    verify_blocks = _run_blocks(verify_workflow)
    release_blocks = _run_blocks(release_workflow)
    missing = sorted(_pip_requirements(verify_blocks) - _pip_requirements(release_blocks))
    missing += sorted(_npm_globals(verify_blocks) - _npm_globals(release_blocks))
    return missing


def _workflow(install_line: str) -> dict:
    return {
        "jobs": {
            "gate": {
                "steps": [
                    {"name": "install", "run": install_line},
                    {"name": "sensors", "run": "do-harness verify --set release"},
                ]
            }
        }
    }


class ReleaseToolingParity(unittest.TestCase):
    def test_release_preflight_installs_every_verification_requirement(self):
        verify = yaml.safe_load(VERIFY.read_text(encoding="utf-8"))
        release = yaml.safe_load(RELEASE.read_text(encoding="utf-8"))
        missing = compare(verify, release)
        self.assertEqual(
            missing,
            [],
            "release.yml does not install requirements that verify.yml installs, "
            "so the tag preflight fails a sensor the pull request gate passed: "
            + ", ".join(missing),
        )

    def test_control_detects_a_missing_requirement(self):
        verify = _workflow("python3 -m pip install yamllint -r scripts/requirements-docs.txt")
        release = _workflow("python3 -m pip install yamllint")
        self.assertEqual(compare(verify, release), ["req:scripts/requirements-docs.txt"])

    def test_control_detects_a_missing_editable_extra(self):
        verify = _workflow("python3 -m pip install -e 'integrations/sdk-python[test]'")
        release = _workflow("python3 -m pip install yamllint")
        self.assertEqual(compare(verify, release), ["editable:integrations/sdk-python[test]"])

    def test_control_detects_a_missing_npm_global(self):
        verify = _workflow("npm install -g markdownlint-cli2")
        release = _workflow("npm install -g yamllint")
        self.assertEqual(compare(verify, release), ["markdownlint-cli2"])

    def test_control_passes_when_the_requirement_is_restored(self):
        verify = _workflow("python3 -m pip install yamllint -r scripts/requirements-docs.txt")
        release = _workflow(
            "python3 -m pip install --disable-pip-version-check -r scripts/requirements-docs.txt yamllint"
        )
        self.assertEqual(compare(verify, release), [])


# --- the body composition and the completion receipt -------------------------
#
# Two step contracts only a red tag run otherwise reveals: `release` must compose
# the body with the composer from the workflow ref, and `release-complete` must
# read the jobs its probes are gated on before the probes. Both were wrong on
# v0.12.0 (run 50041664742): the payload's composer rejected a `|` inside a
# Consumer-Impact action cell that the workflow ref already escapes, which no
# recovery dispatch could bypass, and the receipt reported "verify-published is
# skipped, not success" about a `release` job that had failed. The helpers read
# the steps as text, so either regression fails the pull request that makes it.

_SCRIPT_REFERENCE = re.compile(
    r"((?:control-plane/)?scripts/release-(?:notes|impact-matrix)\.sh)"
)
_SCRIPT_BINDING = re.compile(r"^(notes|matrix)=(\S+)$")
_SCRIPT_CALL = re.compile(r'bash "\$(notes|matrix)" (.+)$')
# The jobs `verify-published` and `verify-windows-npm` run behind, in the order
# the receipt has to read them.
GATE_PREREQUISITES = ("attest", "publish", "registry-validation", "release", "npm-publish")
GATE_PROBES = ("verify-published", "verify-windows-npm")


def _logical_lines(run: str) -> list[str]:
    """The run block's shell lines, with backslash continuations joined."""
    lines: list[str] = []
    buffer = ""
    for line in run.splitlines():
        stripped = line.strip()
        if stripped.endswith("\\"):
            buffer += stripped[:-1].strip() + " "
            continue
        lines.append((buffer + stripped).strip())
        buffer = ""
    if buffer:
        lines.append(buffer.strip())
    return lines


def composition_problems(run: str) -> list[str]:
    """Why a compose step would not follow a composer fix on the workflow ref."""
    problems: list[str] = []
    if 'payload="$(pwd)"' not in run:
        problems.append("the step never names the payload root")
    lines = _logical_lines(run)
    bound: dict[str, str] = {}
    calls = 0
    for line in lines:
        binding = _SCRIPT_BINDING.match(line)
        if binding:
            name, path = binding.groups()
            bound[name] = path
            if not path.startswith("control-plane/"):
                problems.append(f"the {name} script comes from the payload tree")
        # The payload-presence guard is deliberately payload-relative: it is how
        # a tag cut before the matrix keeps its original notes format.
        if line.startswith("if [ -f scripts/"):
            continue
        for reference in _SCRIPT_REFERENCE.findall(line):
            if not reference.startswith("control-plane/") and not binding:
                problems.append(f"{reference} comes from the payload tree")
        call = _SCRIPT_CALL.search(line)
        if not call:
            continue
        calls += 1
        if call.group(2).split()[0] == "check":
            continue
        if '--root "$payload"' not in line:
            problems.append(f"the {call.group(1)} call is not scoped to the payload root")
    for name in ("notes", "matrix"):
        if name not in bound:
            problems.append(f"the step never binds the {name} script")
    if calls == 0:
        problems.append("the step invokes no release script")
    return problems


def gate_problems(needs: list[str], run: str) -> list[str]:
    """Why a completion gate would report a skip instead of the failing job."""
    problems: list[str] = []
    checked = re.findall(r'require_success "([a-z-]+)"', run)
    for job in (*GATE_PREREQUISITES, *GATE_PROBES):
        if job not in needs:
            problems.append(f"{job} is not a needs entry")
        if job not in checked:
            problems.append(f"{job} is not required")
    for prerequisite in GATE_PREREQUISITES:
        for probe in GATE_PROBES:
            if (
                prerequisite in checked
                and probe in checked
                and checked.index(prerequisite) > checked.index(probe)
            ):
                problems.append(f"{probe} is checked before {prerequisite}")
    return problems


def _step_run(workflow: dict, job: str, step: str) -> str:
    for candidate in workflow["jobs"][job]["steps"]:
        if candidate.get("name") == step:
            return candidate["run"]
    raise AssertionError(f"job {job} has no step named {step!r}")


class ReleaseComposition(unittest.TestCase):
    def setUp(self):
        self.release = yaml.safe_load(RELEASE.read_text(encoding="utf-8"))

    def test_the_release_composes_from_the_control_plane(self):
        run = _step_run(self.release, "release", "Compose release notes")
        self.assertEqual(
            composition_problems(run),
            [],
            "the notes composer does not follow the workflow ref, so a composer "
            "fix cannot repair an already-pushed tag",
        )

    def test_control_detects_a_payload_composer(self):
        run = (
            'payload="$(pwd)"\n'
            "bash scripts/release-notes.sh compose v1.2.3 generated.md "
            'release-notes.md "" impact.md --root "$payload"\n'
        )
        problems = composition_problems(run)
        self.assertTrue(
            any("comes from the payload tree" in problem for problem in problems),
            problems,
        )

    def test_control_detects_a_call_without_the_payload_root(self):
        run = (
            'payload="$(pwd)"\n'
            "notes=control-plane/scripts/release-notes.sh\n"
            "matrix=control-plane/scripts/release-impact-matrix.sh\n"
            'bash "$notes" compose v1.2.3 generated.md release-notes.md "" impact.md\n'
        )
        problems = composition_problems(run)
        self.assertTrue(
            any("not scoped to the payload root" in problem for problem in problems),
            problems,
        )

    def test_the_completion_gate_names_the_failing_prerequisite(self):
        job = self.release["jobs"]["release-complete"]
        run = _step_run(
            self.release, "release-complete", "Require every enabled channel to be proved"
        )
        self.assertEqual(
            gate_problems(list(job["needs"]), run),
            [],
            "the receipt reads a probe before the job it is gated on, so a "
            "failure there is reported as a skip",
        )

    def test_control_detects_the_probe_read_first(self):
        run = (
            'require_success "verify-published" "$VERIFY_PUBLISHED"\n'
            'require_success "verify-windows-npm" "$VERIFY_WINDOWS"\n'
            'require_success "release" "$RELEASE"\n'
        )
        problems = gate_problems(["verify-published", "verify-windows-npm", "release"], run)
        self.assertTrue(
            any("verify-published is checked before release" in problem for problem in problems),
            problems,
        )
        self.assertTrue(any("not a needs entry" in problem for problem in problems), problems)


# --- the release control plane (scripts/release_identity.py) -----------------
#
# `resolve` decides which commit a release run may act on, and `receipt` decides
# whether a release is finished. Both consume remote facts, so the cases below
# drive the real functions against temporary Git refs and captured API shapes:
# a same-name branch and tag, an annotated tag, a moved main, an unreadable API.
# A wrong answer here publishes the wrong commit or reports an incomplete
# release as finished, and neither is observable from a green build.

import subprocess  # nosec B404 - temporary-repository git children, fixed argv
import sys
import tempfile
import unittest.mock

sys.path.insert(0, str(REPO_ROOT / "scripts"))

import release_identity as ri  # noqa: E402


def _git(cwd, *args):
    # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
    subprocess.run(  # nosec B603 B607 - temporary-repository git, fixed argv
        ["git", *args], cwd=cwd, check=True, capture_output=True, text=True
    )


class Refs:
    """A temporary repository plus a bare remote carrying its refs."""

    def __init__(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)
        self.work = self.root / "work"
        self.remote = self.root / "remote.git"
        self.work.mkdir()
        _git(self.work, "init", "--initial-branch=main")
        _git(self.work, "config", "user.email", "release@example.invalid")
        _git(self.work, "config", "user.name", "Release Test")
        _git(self.work, "config", "commit.gpgsign", "false")
        (self.work / "file").write_text("one\n", encoding="utf-8")
        _git(self.work, "add", "file")
        _git(self.work, "commit", "-m", "one")
        self.main = self._rev("HEAD")
        _git(self.work, "init", "--bare", str(self.remote))
        _git(self.work, "remote", "add", "origin", str(self.remote))
        _git(self.work, "push", "origin", "main")

    def _rev(self, ref):
        # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
        return subprocess.run(  # nosec B603 B607 - temporary-repository git
            ["git", "rev-parse", ref],
            cwd=self.work,
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()

    def commit(self, message):
        (self.work / "file").write_text(message + "\n", encoding="utf-8")
        _git(self.work, "commit", "-am", message)
        _git(self.work, "push", "origin", "main")
        return self._rev("HEAD")

    def lightweight_tag(self, tag, ref="HEAD"):
        _git(self.work, "tag", tag, ref)
        _git(self.work, "push", "origin", f"refs/tags/{tag}")

    def annotated_tag(self, tag, ref="HEAD"):
        _git(self.work, "tag", "-a", tag, "-m", tag, ref)
        _git(self.work, "push", "origin", f"refs/tags/{tag}")

    def branch_named(self, name, ref="HEAD"):
        _git(self.work, "branch", name, ref)
        _git(self.work, "push", "origin", f"refs/heads/{name}")

    def refs(self):
        return ri.GitRefs(str(self.remote), cwd=str(self.work))

    def close(self):
        self.tmp.cleanup()


class Api:
    """A GitHub API stub with the four read shapes the resolver consumes."""

    def __init__(self, green=(), releases=None, statuses=None, runs=None,
                 commits=None, runner_sha=None):
        self.green = set(green)
        self.releases = dict(releases or {})
        self.commit_statuses = list(statuses or [])
        self.runs = dict(runs or {})
        self.commits = dict(commits or {})
        self.runner_sha = runner_sha

    def green_main_push(self, sha):
        return sha in self.green

    def release(self, tag):
        return self.releases.get(tag)

    def commit_sha(self, ref):
        if ref in self.commits:
            return self.commits[ref]
        raise ri.FactsError(f"commit for {ref} does not exist")

    def statuses(self, ref):
        return self.commit_statuses

    def run(self, run_id):
        if run_id in self.runs:
            return self.runs[run_id]
        raise ri.FactsError(f"workflow run {run_id} does not exist")


RUN_URL = "https://github.com/acme/widget/actions/runs/42"


def _complete_release(tag, sha):
    return {
        "tag": tag,
        "sha": sha,
        "status": "success",
        "context": f"release/verified/{tag}",
        "target": RUN_URL,
        "run": {
            "conclusion": "success",
            "head_sha": sha,
            "path": ".github/workflows/release.yml",
        },
        "release": {"draft": False, "immutable": True, "assets": ri.expected_assets(tag)},
    }


class ReleaseIdentity(unittest.TestCase):
    def setUp(self):
        self.facts = Refs()
        self.addCleanup(self.facts.close)

    def resolve(self, api, **overrides):
        args = {
            "repo": "acme/widget",
            "event": "workflow_dispatch",
            "event_ref": "refs/heads/main",
            "event_sha": self.facts.main,
            "tag": "",
            "candidate_sha": "",
            "publish": False,
        }
        args.update(overrides)
        return ri.resolve(refs=self.facts.refs(), api=api, **args)

    def test_candidate_requires_the_green_current_main_commit(self):
        facts = self.resolve(Api(green=[self.facts.main]), candidate_sha=self.facts.main, tag="v1.2.3")
        self.assertEqual(facts["mode"], "candidate")
        self.assertEqual(facts["release_sha"], self.facts.main)
        self.assertEqual(facts["release_tag"], "v1.2.3")

    def test_a_superseded_candidate_names_the_recovery(self):
        """A candidate `main` moved past is a scheduling outcome, not a defect.

        The refusal has to say so: an operator reading a red `tag-candidate`
        otherwise re-runs the stale candidate or re-points the tag by hand
        (#765).
        """
        with self.assertRaises(ri.Refusal) as caught:
            ri.require_main("0" * 40, self.facts.refs(), Api(green=[self.facts.main]))
        message = str(caught.exception)
        self.assertIn("no longer current", message)
        self.assertIn("needs no action", message)

    def test_require_main_passes_for_the_current_green_tip(self):
        ri.require_main(self.facts.main, self.facts.refs(), Api(green=[self.facts.main]))

    def test_the_workflow_annotates_the_superseded_refusal(self):
        """The annotation must match the message the script emits.

        If the refusal text changes and this pattern does not, the warning
        silently stops firing and the red run reads as a build failure again.
        """
        workflow = RELEASE.read_text(encoding="utf-8")
        self.assertIn('*"no longer current"*', workflow)
        self.assertIn("Superseded candidate", workflow)

    def test_candidate_refuses_a_moved_main(self):
        with self.assertRaises(ri.Refusal):
            self.resolve(Api(green=[self.facts.main]), candidate_sha="0" * 40, tag="v1.2.3")

    def test_candidate_refuses_an_ungated_commit(self):
        with self.assertRaises(ri.Refusal):
            self.resolve(Api(green=[]), candidate_sha=self.facts.main, tag="v1.2.3")

    def test_candidate_refuses_an_existing_tag(self):
        self.facts.lightweight_tag("v1.2.3")
        with self.assertRaises(ri.Refusal):
            self.resolve(Api(green=[self.facts.main]), candidate_sha=self.facts.main, tag="v1.2.3")

    def test_candidate_refuses_a_guessed_tag_shape(self):
        for tag in ("1.2.3", "v1.2", "v1.2.3-rc1", "v1.2.3 "):
            with self.assertRaises(ri.Refusal):
                self.resolve(Api(green=[self.facts.main]), candidate_sha=self.facts.main, tag=tag)

    def test_dispatch_must_run_on_main(self):
        with self.assertRaises(ri.Refusal):
            self.resolve(Api(), event_ref="refs/heads/release/next")

    def test_dry_run_captures_the_event_commit_and_never_publishes(self):
        facts = self.resolve(Api())
        self.assertEqual(facts["mode"], "dry-run")
        self.assertEqual(facts["release_sha"], self.facts.main)
        self.assertEqual(facts["release_tag"], "")
        with self.assertRaises(ri.Refusal):
            self.resolve(Api(), publish=True)

    def test_recovery_refuses_a_missing_tag(self):
        with self.assertRaises(ri.Refusal):
            self.resolve(Api(), tag="v1.2.3")

    def test_a_branch_sharing_a_tags_name_never_resolves_the_tag(self):
        self.facts.branch_named("v9.9.9")
        with self.assertRaises(ri.Refusal):
            self.resolve(Api(), tag="v9.9.9")
        self.assertIsNotNone(self.facts.refs().commit_of_ref("refs/heads/v9.9.9"))

    def test_an_annotated_tag_resolves_to_its_commit(self):
        self.facts.annotated_tag("v1.2.3")
        # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
        tag_object = subprocess.run(  # nosec B603 B607 - temporary-repository git
            ["git", "rev-parse", "refs/tags/v1.2.3"],
            cwd=self.facts.work,
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
        self.assertNotEqual(tag_object, self.facts.main)
        facts = self.resolve(Api(), tag="v1.2.3")
        self.assertEqual(facts["mode"], "tagged")
        self.assertEqual(facts["release_sha"], self.facts.main)

    def test_a_tag_push_compares_the_tag_with_the_pushed_commit(self):
        self.facts.annotated_tag("v1.2.3")
        # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
        tag_object = subprocess.run(  # nosec B603 B607 - temporary-repository git
            ["git", "rev-parse", "refs/tags/v1.2.3"],
            cwd=self.facts.work,
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
        facts = self.resolve(
            Api(),
            event="push",
            event_ref="refs/tags/v1.2.3",
            event_sha=tag_object,
        )
        self.assertEqual(facts["release_sha"], self.facts.main)
        moved = self.facts.commit("two")
        with self.assertRaises(ri.Refusal):
            self.resolve(
                Api(),
                event="push",
                event_ref="refs/tags/v1.2.3",
                event_sha=moved,
            )

    def test_a_tag_push_cannot_name_a_candidate(self):
        self.facts.lightweight_tag("v1.2.3")
        with self.assertRaises(ri.Refusal):
            self.resolve(
                Api(),
                event="push",
                event_ref="refs/tags/v1.2.3",
                event_sha=self.facts.main,
                candidate_sha=self.facts.main,
            )

    def test_an_unreadable_remote_is_not_a_verdict(self):
        refs = ri.GitRefs("/nonexistent/repository.git", cwd=str(self.facts.work))
        with self.assertRaises(ri.FactsError):
            ri.resolve(
                "acme/widget",
                "workflow_dispatch",
                "refs/heads/main",
                self.facts.main,
                "v1.2.3",
                self.facts.main,
                False,
                refs,
                Api(green=[self.facts.main]),
            )
        with self.assertRaises(ri.FactsError):
            ri.require_main(self.facts.main, refs, Api(green=[self.facts.main]))

    def test_existing_release_must_be_immutable_and_exactly_asseted(self):
        self.facts.lightweight_tag("v1.2.3")
        complete = _complete_release("v1.2.3", self.facts.main)["release"]
        state = self.resolve(Api(releases={"v1.2.3": complete}), tag="v1.2.3")
        self.assertEqual(state["mode"], "tagged")
        for broken in (
            {**complete, "draft": True},
            {**complete, "immutable": False},
            {**complete, "assets": complete["assets"] - {"checksums.txt"}},
        ):
            with self.assertRaises(ri.Refusal):
                self.resolve(Api(releases={"v1.2.3": broken}), tag="v1.2.3")

    def test_the_installer_assets_are_version_scoped(self):
        """#863 adds the installer to releases cut from v0.14.0 on.

        A published Release is immutable, so a recovery dispatch for an older
        tag must keep classifying that tag against the asset set it shipped
        with: widening the set unconditionally would refuse every recovery of
        v0.13.0 and older as "differently asseted".
        """
        legacy = ri.expected_assets("v0.13.0")
        current = ri.expected_assets("v0.14.0")
        self.assertNotIn("install.sh", legacy)
        self.assertNotIn("install.sh.sha256", legacy)
        self.assertIn("install.sh", current)
        self.assertIn("install.sh.sha256", current)
        self.assertIn("checksums.txt", current)
        # Exactly one archive per target plus the manifest, in both cases: the
        # installer is an addition, never a replacement.
        self.assertEqual(len(legacy), len(ri.TARGETS) + 1)
        self.assertEqual(len(current), len(ri.TARGETS) + 1 + len(ri.INSTALLER_ASSETS))
        # The suffix still follows the target: a zip only where the platform needs one.
        self.assertIn("do-harness-v0.14.0-x86_64-pc-windows-msvc.zip", current)
        self.assertIn("do-harness-v0.14.0-x86_64-unknown-linux-musl.tar.gz", current)
        # An unparseable tag answers about the wrong release, so it never
        # degrades to "no installer assets".
        with self.assertRaises(ri.Refusal):
            ri.expected_assets("0.14.0")

    def test_the_release_workflow_publishes_a_consistent_installer(self):
        """The staged installer is the tree's, and both digests come from it.

        A digest computed from one copy and uploaded from another is the defect
        this guards: the consumer would verify bytes the release never shipped.
        """
        workflow = RELEASE.read_text(encoding="utf-8")
        self.assertIn("cp scripts/install.sh dist/install.sh", workflow)
        self.assertIn("sha256sum do-harness-* install.sh > checksums.txt", workflow)
        self.assertIn("sha256sum install.sh > install.sh.sha256", workflow)
        self.assertIn("dist/install.sh dist/install.sh.sha256", workflow)

    def test_require_main_refuses_a_moved_or_ungated_main(self):
        refs = self.facts.refs()
        ri.require_main(self.facts.main, refs, Api(green=[self.facts.main]))
        with self.assertRaises(ri.Refusal):
            ri.require_main(self.facts.main, refs, Api(green=[]))
        self.facts.commit("two")
        with self.assertRaises(ri.Refusal):
            ri.require_main(self.facts.main, self.facts.refs(), Api(green=[self.facts.main]))

    def test_receipt_requires_a_complete_verified_release(self):
        complete = _complete_release("v1.2.3", self.facts.main)
        self.assertEqual(ri.receipt("acme/widget", "v1.2.3", Api()), None)
        self.assertEqual(
            ri.receipt(
                "acme/widget",
                "v1.2.3",
                Api(
                    releases={"v1.2.3": complete["release"]},
                    commits={"v1.2.3": complete["sha"]},
                    statuses=[
                        {
                            "context": complete["context"],
                            "state": complete["status"],
                            "creator": {"login": ri.VERIFIED_BY},
                            "target_url": complete["target"],
                        }
                    ],
                    runs={"42": complete["run"]},
                ),
            ),
            "v1.2.3",
        )

    def test_receipt_refuses_every_incomplete_shape(self):
        complete = _complete_release("v1.2.3", self.facts.main)
        status = {
            "context": complete["context"],
            "state": "success",
            "creator": {"login": ri.VERIFIED_BY},
            "target_url": complete["target"],
        }
        cases = {
            "draft": {"releases": {"v1.2.3": {**complete["release"], "draft": True}}},
            "mutable": {"releases": {"v1.2.3": {**complete["release"], "immutable": False}}},
            "asset drift": {
                "releases": {
                    "v1.2.3": {
                        **complete["release"],
                        "assets": complete["release"]["assets"] - {"checksums.txt"},
                    }
                }
            },
            "no status": {"releases": {"v1.2.3": complete["release"]}},
            "foreign status": {
                "releases": {"v1.2.3": complete["release"]},
                "statuses": [{**status, "creator": {"login": "someone"}}],
            },
            "red status": {
                "releases": {"v1.2.3": complete["release"]},
                "statuses": [{**status, "state": "failure"}],
            },
            "a run of another workflow": {
                "releases": {"v1.2.3": complete["release"]},
                "statuses": [status],
                "runs": {"42": {**complete["run"], "path": ".github/workflows/auto-release.yml"}},
            },
            "failed run": {
                "releases": {"v1.2.3": complete["release"]},
                "statuses": [status],
                "runs": {"42": {**complete["run"], "conclusion": "failure"}},
            },
        }
        for label, overrides in cases.items():
            overrides.setdefault("commits", {"v1.2.3": complete["sha"]})
            if label == "a run of another workflow":
                with self.assertRaises(ri.FactsError):
                    ri.receipt("acme/widget", "v1.2.3", Api(**overrides))
                continue
            api = Api(**overrides)
            self.assertEqual(ri.receipt("acme/widget", "v1.2.3", api), None, label)

    def test_receipt_accepts_a_dispatched_run_whose_head_is_the_dispatch_ref(self):
        """A `workflow_dispatch` run reports the dispatched ref, not the release
        commit, so a receipt must not compare them — every candidate and recovery
        receipt would be rejected as soon as `main` advanced."""
        complete = _complete_release("v1.2.3", self.facts.main)
        api = Api(
            releases={"v1.2.3": complete["release"]},
            commits={"v1.2.3": complete["sha"]},
            statuses=[
                {
                    "context": complete["context"],
                    "state": "success",
                    "creator": {"login": ri.VERIFIED_BY},
                    "target_url": complete["target"],
                }
            ],
            runs={"42": {**complete["run"], "head_sha": "1" * 40, "event": "workflow_dispatch"}},
        )
        self.assertEqual(ri.receipt("acme/widget", "v1.2.3", api), "v1.2.3")

    def test_receipt_treats_a_malformed_target_as_unreadable(self):
        complete = _complete_release("v1.2.3", self.facts.main)
        api = Api(
            releases={"v1.2.3": complete["release"]},
            commits={"v1.2.3": complete["sha"]},
            statuses=[
                {
                    "context": complete["context"],
                    "state": "success",
                    "creator": {"login": ri.VERIFIED_BY},
                    "target_url": "https://example.invalid/not-a-run",
                }
            ],
        )
        with self.assertRaises(ri.FactsError):
            ri.receipt("acme/widget", "v1.2.3", api)

    def test_a_403_is_not_read_as_an_absent_release(self):
        def forbidden(*_args, **_kwargs):
            # Constructs a captured result only; no child process is spawned.
            return subprocess.CompletedProcess(  # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
                args=[], returncode=1, stdout="", stderr="gh: Forbidden (HTTP 403)"
            )

        api = ri.GithubApi("acme/widget")
        with unittest.mock.patch.object(ri.subprocess, "run", forbidden):
            with self.assertRaises(ri.FactsError):
                api.release("v1.2.3")

    def test_a_404_is_an_absent_release(self):
        def missing(*_args, **_kwargs):
            # Constructs a captured result only; no child process is spawned.
            return subprocess.CompletedProcess(  # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
                args=[], returncode=1, stdout="", stderr="gh: Not Found (HTTP 404)"
            )

        api = ri.GithubApi("acme/widget")
        with unittest.mock.patch.object(ri.subprocess, "run", missing):
            self.assertIsNone(api.release("v1.2.3"))
            self.assertEqual(ri.validate_existing_release(api, "v1.2.3"), "absent")


# --- in-tree packaging metadata must stay build state -------------------------
#
# pip builds a local project *in place* — editable and non-editable alike since
# pip 21.3 — so installing the SDK writes `.egg-info/` beside `pyproject.toml`
# (https://pip.pypa.io/en/stable/topics/local-project-installs/). The release
# preflight stamps the artifact with `git status --porcelain`, which reports an
# unclassified path as an uncommitted change and refuses the candidate: v0.8.0
# failed exactly that way on
# `?? integrations/sdk-python/do_harness_sdk.egg-info/`. The classification is
# `.gitignore`'s job, and this test proves every project either workflow
# installs from the tree generates metadata git ignores — derived from the
# workflows themselves, so changing an install target keeps the proof honest.


def _editable_paths(blocks: list[str]) -> set[str]:
    """Project paths a workflow installs from the tree in editable mode."""
    paths: set[str] = set()
    for requirement in _pip_requirements(blocks):
        if not requirement.startswith("editable:"):
            continue
        spec = requirement[len("editable:") :]
        paths.add(spec.split("[", 1)[0].rstrip("/"))
    return paths


def _unignored_metadata(paths: set[str], is_ignored) -> list[str]:
    """Projects whose in-tree packaging metadata git does not ignore.

    `is_ignored(relative_path)` answers "would git ignore this path?". The probe
    names a metadata entry inside the project directory, which is the shape
    setuptools' in-place `egg_info` writes.
    """
    probe = "_metadata_probe_.egg-info/PKG-INFO"
    return sorted(path for path in paths if not is_ignored(f"{path}/{probe}"))


def _git_ignores(relative: str, root: pathlib.Path = REPO_ROOT) -> bool:
    """Whether git's own rules ignore `relative` under `root`."""
    # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
    result = subprocess.run(  # nosec B603 B607 - fixed argv, `git` as the rest of the tooling resolves it
        ["git", "-C", str(root), "check-ignore", "--quiet", relative],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        check=False,
    )
    return result.returncode == 0


def _inside_work_tree(root: pathlib.Path = REPO_ROOT) -> bool:
    # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
    result = subprocess.run(  # nosec B603 B607 - fixed argv, `git` as the rest of the tooling resolves it
        ["git", "-C", str(root), "rev-parse", "--is-inside-work-tree"],
        capture_output=True,
        text=True,
        check=False,
    )
    return result.returncode == 0 and result.stdout.strip() == "true"


class PackagingMetadataIsBuildState(unittest.TestCase):
    def test_every_editable_install_generates_ignored_metadata(self):
        verify = yaml.safe_load(VERIFY.read_text(encoding="utf-8"))
        release = yaml.safe_load(RELEASE.read_text(encoding="utf-8"))
        paths = _editable_paths(_run_blocks(verify)) | _editable_paths(_run_blocks(release))
        self.assertTrue(
            paths,
            "no editable install found in verify.yml/release.yml; the gate would pass vacuously",
        )
        if not _inside_work_tree():
            self.skipTest("not a git work tree; the ignore probe needs one")
        unignored = _unignored_metadata(paths, _git_ignores)
        self.assertEqual(
            unignored,
            [],
            "an editable install writes `.egg-info/` into the checkout and .gitignore "
            "does not classify it as build state, so the release payload assertion "
            "will read it as an uncommitted change: "
            + ", ".join(unignored),
        )

    def test_the_release_failure_reporter_proves_its_rules(self):
        """A job that only fires on a red run is exercised here instead.

        `release.yml`'s `report-failure` job cannot run on a green pipeline, so
        its decision rules (failure vs warning vs nothing, the dedupe title and
        the rendered body) are proved by the helper's own hermetic self-test.
        Wiring it here rather than as its own script-routed sensor keeps the
        portability ratchet (`plans/baselines.json` sensors.shell-routed-sensors)
        monotonic: this suite already runs, so the proof costs no new wrapper.
        """
        # The interpreter and the reporter path are both computed, so the
        # argv is not a literal; nothing here reaches a shell.
        # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
        completed = subprocess.run(  # nosec B603 - fixed argv, no shell
            [sys.executable, str(REPORTER), "--self-test"],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(
            completed.returncode,
            0,
            f"the reporter self-test failed:\n{completed.stdout}\n{completed.stderr}",
        )
        self.assertIn("self-test OK", completed.stdout)

    def test_control_detects_unignored_packaging_metadata(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            # nosemgrep: python.lang.security.audit.dangerous-subprocess-use-audit.dangerous-subprocess-use-audit
            subprocess.run(  # nosec B603 B607 - fixed argv, `git` as the rest of the tooling resolves it
                ["git", "-C", tmp, "-c", "init.defaultBranch=main", "init", "--quiet"],
                check=True,
                capture_output=True,
            )
            (root / ".gitignore").write_text("__pycache__/\n", encoding="utf-8")
            paths = {"integrations/sdk-python"}
            self.assertEqual(
                _unignored_metadata(paths, lambda rel: _git_ignores(rel, root)),
                ["integrations/sdk-python"],
            )
            (root / ".gitignore").write_text("*.egg-info/\n", encoding="utf-8")
            self.assertEqual(
                _unignored_metadata(paths, lambda rel: _git_ignores(rel, root)),
                [],
            )


# --- the release tooling's children stay annotated ---------------------------
#
# The Codacy gate is zero *new* issues, and the Python patterns that fire on a
# child process are the ones this repository suppresses inline rather than by
# excluding the file (`plans/release-reliability.md`, "Static-analysis gate"):
# Bandit `B404` on the import, `B603`/`B607` on the call, and Opengrep's
# `dangerous-subprocess-use-audit` when the argv is not a literal. A call that
# loses one of them turns the pull request red only after the push, which is
# what happened to the reporter self-test below: the argv stopped being a
# literal and the `# nosec` alone no longer covered the call. Everything this
# pull request added to the release tooling is checked here, so the next edit
# surfaces in the `release-tooling-parity` sensor instead of in Codacy.

RELEASE_TOOLING = (
    REPORTER,
    REPORTER.parent / "release_failure_report_core.py",
    pathlib.Path(__file__).resolve(),
)

_SPAWNING = tuple(
    f"subprocess.{name}(" for name in ("run", "Popen", "call", "check_output", "check_call")
)


class ReleaseToolingAnnotations(unittest.TestCase):
    def test_every_spawned_child_carries_its_suppression(self):
        """A new `subprocess` call is where the gate would go red."""
        for path in RELEASE_TOOLING:
            lines = path.read_text(encoding="utf-8").splitlines()
            for number, line in enumerate(lines, start=1):
                if line.lstrip().startswith("#"):
                    continue
                if not any(token in line for token in _SPAWNING):
                    continue
                with self.subTest(file=path.name, line=number):
                    self.assertIn(
                        "# nosec",
                        line,
                        f"{path.name}:{number} spawns a child without `# nosec B603`",
                    )
                    window = "\n".join(lines[max(0, number - 4) : number - 1]) + line
                    self.assertIn(
                        "nosemgrep",
                        window,
                        f"{path.name}:{number} passes a computed argv without "
                        "`# nosemgrep: python.lang.security.audit."
                        "dangerous-subprocess-use-audit.dangerous-subprocess-use-audit`",
                    )

    def test_every_subprocess_import_carries_its_suppression(self):
        """The import is the finding, so the import carries the annotation."""
        for path in RELEASE_TOOLING:
            lines = path.read_text(encoding="utf-8").splitlines()
            for number, line in enumerate(lines, start=1):
                stripped = line.lstrip()
                if not stripped.startswith(("import subprocess", "from subprocess")):
                    continue
                with self.subTest(file=path.name, line=number):
                    self.assertIn(
                        "nosec B404",
                        line,
                        f"{path.name}:{number} imports subprocess without `# nosec B404`",
                    )


if __name__ == "__main__":
    unittest.main()
