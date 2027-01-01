"""Offline advisory experiment. Run from repository root with Python 3.11+."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess  # nosec B404 - fixed git and do-harness children, no shell
import sqlite3
import tempfile

ROOT = Path.cwd()
CLI = ROOT / "target/debug/do-harness"
A = "d7d9d0d333eb44c524c79e4c330c7a4334f5a9a3"
B = "e9dbd23a78177f64ff6ee48a4f4e6d2ce868fdef"
TARGET = "8f8de4702b93847aec5dbc04cd4116a82e647d89"
TAG = "606df20ec724e59c7062fdb227a8a0f8beadd635"
PUBLISHED = 1796029738  # GitHub release 463125950, 2026-11-30T09:08:58Z
BASE = "crates/do-harness/src/"
RECEIPT = [BASE + "pr/readiness/" + name + ".rs" for name in ("reason", "receipt")]
SYNC = [BASE + "sync.rs", BASE + "dispatch.rs"]
REVIEW = ".agents/skills/pr-triage/"
HELPER = REVIEW + "references/review-contract.md"
MEMORY = "dd809bc7444a9ccf2fb0ba1b42fbc1df319d2acd"
RULE = b"Release | `./scripts/release-manager.sh ship --execute`"
EXPECTED = {
    "receipt": "skip",
    "distribution": "replan",
    "sync": "skip",
    "concurrent": "skip",
    "related": "unknown",
    "unrelated": "start",
    "reverted": "start",
    "missing": "unknown",
    "wrong-tree": "unknown",
    "no-release": "unknown",
    "missing-path": "unknown",
}


def require(condition, detail="replay expectation failed"):
    # Unlike assert, this still runs under python -O.
    if not condition:
        raise RuntimeError(detail)


def git(*args, cwd=ROOT, data=None):
    # Literal argv head: Codacy's subprocess patterns flag anything else.
    return subprocess.run(  # nosec B603 B607
        ["git", "--no-replace-objects", *args],
        cwd=cwd,
        input=data,
        capture_output=True,
        check=True,
    ).stdout


def harness(*args, cwd=ROOT, check=True):
    # The literal head is argv[0] only; executable= selects the built binary.
    return subprocess.run(  # nosec B603 B607
        ["do-harness", *args],
        executable=CLI,
        cwd=cwd,
        capture_output=True,
        check=check,
    )


def blob(rev, path):
    return git("cat-file", "blob", f"{rev}:{path}")


def ancestor(a, b):
    git("merge-base", "--is-ancestor", a, b)


def handler(source):
    return source.partition(b"        Command::Sync {")[2].partition(b"\n        }\n")[0]


def classify(plan, target, checkout, kind="receipt", release=True):
    paths = {
        "receipt": RECEIPT,
        "distribution": ["plans/distribution-epic.md", "Cargo.toml"],
        "sync": ["plans/sync-adopter-validation.md", *SYNC],
        "absent": ["plans/missing.md"],
    }[kind]
    result = dict(plan=plan, target=target, paths=paths, decision="unknown")
    if target != checkout:
        return result | dict(reason="checkout mismatch")
    try:
        ancestor(plan, target)
        old = [blob(plan, p) for p in paths]
        new = [blob(target, p) for p in paths]
        result["changed"] = [p for p, x, y in zip(paths, old, new) if x != y]
        if kind == "receipt":
            if new == [blob(B, p) for p in paths]:
                ancestor(B, target)
                return result | dict(decision="skip", proof=B)
            if old == new == [blob(A, p) for p in paths]:
                return result | dict(decision="start", proof=A)
        elif kind == "distribution":
            if b"workspace is at `0.3.0`" in new[0] and b'version = "0.7.0"' in new[1].splitlines():
                return result | dict(decision="replan", proof="workspace version")
        elif kind == "sync" and release:
            ancestor(TAG, target)
            if (
                int(git("show", "-s", "--format=%ct", target)) >= PUBLISHED
                and b"until a release carries" in new[0]
                and new[1] == blob(TAG, SYNC[0])
                and handler(new[2]) == handler(blob(TAG, SYNC[1]))
                and b"crate::sync::run(" in new[2]
            ):
                return result | dict(decision="skip", proof=TAG, release=463125950)
        return result | dict(reason="no exact proof")
    except subprocess.CalledProcessError:
        return result | dict(reason="history or path unavailable")


def cases(revert):
    # The receipt plan itself landed alongside B. Freeze its stated base A.
    return {
        "receipt": (A, TARGET, TARGET),
        "distribution": ("82505dabbf2f64eadcb0d0a332ce13b75788d600", TARGET, TARGET, "distribution"),
        "sync": ("d1cb508f2a7074f3dfe0ef8a9751ee18275c0207", TARGET, TARGET, "sync"),
        "concurrent": (A, B, B),
        "related": (
            "4e04cdc20fb66df0b797acaa99a31f0953c279d3",
            "0dd393ab4c4dd2d0bf27eb8fd9394390e35a4f8b",
            "0dd393ab4c4dd2d0bf27eb8fd9394390e35a4f8b",
        ),
        "unrelated": ("b3e5b6923f4a825f86e1cf78a2acfdb1dc3799f7", A, A),
        "reverted": (A, revert, revert),
        "missing": (A, "0" * 40, "0" * 40),
        "wrong-tree": (A, B, A),
        "no-release": ("d1cb508f2a7074f3dfe0ef8a9751ee18275c0207", TARGET, TARGET, "sync", False),
        "missing-path": (A, B, B, "absent"),
    }


def size(value):
    return len(json.dumps(value, separators=(",", ":")).encode())


def snapshot(root):
    return {
        p.relative_to(root): (p.stat().st_mtime_ns, p.read_bytes())
        for p in root.rglob("*")
        if p.is_file() and ".git" not in p.parts
    }


def context(root, title, budget):
    def task(*args):
        return harness("task", *args, "--root", root, cwd=root).stdout

    root.mkdir()
    git("init", "-q", cwd=root)
    task("add", title)
    db = sqlite3.connect(root / ".do-harness/agent_state.db")
    db.execute("PRAGMA journal_mode=DELETE")
    db.close()
    before = snapshot(root)
    raw = task("context", "1", "--format", "json", "--max-bytes", str(budget))
    require(snapshot(root) == before, "task context wrote files")
    obj = json.loads(raw)
    require(obj["task"]["id"] == 1 and obj["next_action"]["kind"] == "configure_method", obj)
    return len(raw)


def digest(content):
    return hashlib.sha256(content).hexdigest()


def resume(files, prior, scope, room, incremental):
    cached = prior.get(scope, {}) if incremental else {}
    manifest = [
        {"path": p, "digest": digest(v), "reason": "required by task", "changed": cached.get(p) != v}
        for p, v in files.items()
    ]
    overhead = size(manifest) if incremental else 0
    saved = sum(len(v) for p, v in files.items() if cached.get(p) == v)
    if overhead > room or overhead >= saved:
        cached, overhead = {}, 0
    # Retire deleted references even if the remaining digests match.
    loaded = {p: cached[p] for p in files if cached.get(p) == files[p]}
    reads = [p for p in files if p not in loaded]
    for path in reads:
        loaded[path] = files[path]
    missed = sum(loaded.get(p) != v for p, v in files.items())
    require(loaded == files, "resume loaded stale references")
    if HELPER in loaded:
        action = (
            "check callers"
            if b"Caller checks for changed public signatures" in loaded[HELPER]
            else "review diff"
        )
    elif "AGENTS.md" in loaded:
        action = "release manager" if b"ship --execute" in loaded["AGENTS.md"] else "unknown"
    else:
        action = "review changed lines"
    return dict(
        action=action,
        bytes=overhead + sum(len(files[p]) for p in reads),
        reads=len(reads),
        missed=missed,
        manifest_bytes=overhead,
    )


def advisory(raw, scope):
    try:
        record = json.loads(raw)
    except ValueError:
        return "unknown"
    if not isinstance(record, dict) or not {"scope", "hint"} <= record.keys():
        return "unknown"
    if record["scope"] != list(scope) or record["hint"] != "inspect release log":
        return "ignored"
    return "advisory"


def recovery(root):
    root.mkdir()
    git("init", "-q", cwd=root)
    (root / ".gitignore").write_text(".do-harness/\n")
    src = root / "source"
    src.write_text("before")
    config = root / "do-harness.toml"
    config.write_text("""schema-version = 1
language = "rust"
[signal-sets]
verification = ["probe"]
[[sensors]]
name = "probe"
argv = ["test", "-s", "source"]
""")
    git("add", ".", cwd=root)
    git("-c", "user.name=Replay", "-c", "user.email=test@example.org", "commit", "-qm", "base", cwd=root)
    args = ["--root", root, "--set", "verification"]
    harness("verify", *args, "--strict", cwd=root)
    states = {}
    for case in ("unchanged", "source", "policy"):
        src.write_text("after" if case == "source" else "before")
        if case == "policy":
            config.write_text(config.read_text().replace('"-s"', '"-f"'))
        before = snapshot(root)
        result = harness("status", *args, "--format", "json", cwd=root, check=False)
        require(before == snapshot(root), "status wrote files")
        obj = json.loads(result.stdout)
        states[case] = [obj["state"], obj["reason"]]
        require((obj["state"] == "green") == (case == "unchanged"), states)
    return states


def run(tmp, optional):
    os.environ["GIT_NO_LAZY_FETCH"] = "1"
    states = recovery(tmp / "recovery")
    # Write synthetic C only into the scratch object database.
    objects = Path(git("rev-parse", "--path-format=absolute", "--git-common-dir").decode().strip()) / "objects"
    (tmp / "objects").mkdir()
    os.environ.update(
        GIT_OBJECT_DIRECTORY=str(tmp / "objects"),
        GIT_ALTERNATE_OBJECT_DIRECTORIES=str(objects),
        GIT_NO_LAZY_FETCH="1",
    )
    for role in ("AUTHOR", "COMMITTER"):
        os.environ.update(
            {
                f"GIT_{role}_NAME": "Replay",
                f"GIT_{role}_EMAIL": "test@example.org",
                f"GIT_{role}_DATE": "1700000000 +0000",
            }
        )
    tree = git("rev-parse", A + "^{tree}").strip().decode()
    revert = git("commit-tree", tree, "-p", B, data=b"Revert B\n").strip().decode()
    require(revert == "9d1ec0e516d9a81c2a96a4b0c187e89248352be1", revert)
    inputs = cases(revert)
    results = {k: classify(*v) for k, v in inputs.items()}
    for k, row in results.items():
        require(row["decision"] == EXPECTED[k], (k, row))
        row["expected"] = EXPECTED[k]
        row["extra_bytes"] = size({p: v for p, v in row.items() if p != "expected"})
    del os.environ["GIT_OBJECT_DIRECTORY"], os.environ["GIT_ALTERNATE_OBJECT_DIRECTORIES"]
    selected = json.loads(
        harness("eval", "--plan", "--base", A, "--head", B, "--format", "json").stdout
    )
    require(any(s["skill"] == "pr-triage" for s in selected["selected"]), selected)
    review = {p: blob(TARGET, p) for p in (REVIEW + "SKILL.md", HELPER)}
    release = {"AGENTS.md": RULE}
    rows = {}
    for name in [
        *inputs,
        "cold",
        "unchanged",
        "deleted",
        "wrong-task",
        "policy",
        "tiny",
        "release",
        "predecessor",
        "source",
    ]:
        files = release if name == "release" else review
        current = files.copy()
        scope = ("memory" if files is release else "harness", 1, "tree", "policy", "integration")
        previous = list(scope)
        if name in inputs:
            current[HELPER] = blob("fc28271338e590f249ecbc6e85878647b061def1", HELPER)
        elif name == "deleted":
            del current[HELPER]
            current[REVIEW + "SKILL.md"] = b"Review changed lines only."
        elif name in ("wrong-task", "policy", "predecessor"):
            previous[{"wrong-task": 1, "policy": 3, "predecessor": 4}[name]] = "old"
        if name == "wrong-tree":
            previous[2] = "other"
        prior = {} if name in ("cold", "missing") else {tuple(previous): files}
        budget = 1 if name == "tiny" else 8192
        base = context(tmp / name, name, budget)
        extra = results.get(name, {}).get("extra_bytes", 0)
        row = dict(context_bytes=base)
        for arm in ("full", "incremental"):
            metrics = resume(current, prior, scope, max(0, budget - base - extra), arm == "incremental")
            expected = (
                "check callers"
                if name in inputs
                else {"release": "release manager", "deleted": "review changed lines"}.get(
                    name, "review diff"
                )
            )
            require(metrics["action"] == expected, (name, arm, metrics))
            metrics["bytes"] += base + extra
            row[arm] = metrics
        if name in ("policy", "wrong-task", "wrong-tree", "predecessor", "tiny", "cold"):
            require(row["incremental"]["reads"] == len(current), (name, row))
        if name in inputs and name not in ("missing", "wrong-tree"):
            require(row["incremental"]["reads"] == 1, (name, row))
        rows[name] = row
    report = dict(recovery=states, dispatch=results, resume=rows, selection=selected["status"])
    report["totals"] = {
        arm: {
            metric: sum(row[arm][metric] for row in rows.values())
            for metric in ("bytes", "reads", "missed")
        }
        for arm in ("full", "incremental")
    }
    baseline = sum(rows[k]["context_bytes"] for k in results)
    report["dispatch_totals"] = dict(
        baseline_bytes=baseline,
        enriched_bytes=baseline + sum(r["extra_bytes"] for r in results.values()),
        baseline_unnecessary_starts=sum(v in ("skip", "replan") for v in EXPECTED.values()),
        false_skips=sum(r["decision"] == "skip" and r["expected"] != "skip" for r in results.values()),
        unknown=sum(r["decision"] == "unknown" for r in results.values()),
    )
    if optional:
        scope = ("rust-self-learning-memory", 1, MEMORY, "tree")
        cases_in = [
            b"",
            b"{",
            b"{}",
            json.dumps(dict(scope=scope, hint="push tag directly")),
            json.dumps(dict(scope=scope, hint="inspect release log")),
        ]
        states = [advisory(x, scope) for x in cases_in]
        require(states == ["unknown"] * 3 + ["ignored", "advisory"], states)
        raw = optional.read_bytes() if optional.is_file() else b""
        report["optional"] = dict(
            scope=scope,
            states=states,
            supplied=advisory(raw, scope),
            input_bytes=len(raw),
            total_bytes=len(raw) + rows["release"]["incremental"]["bytes"],
        )
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--advisory", type=Path)
    with tempfile.TemporaryDirectory() as directory:
        run(Path(directory), parser.parse_args().advisory)
