// Run from the repository root with a built binary. Only writes to scratch trees.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { args, observe, verdict } from "./feedback.mjs";
import install from "./extension.mjs";

const bin = resolve(process.argv[2]);
const scratch = mkdtempSync(join(tmpdir(), "feedback "));
const lock = join(scratch, "lock");
const env = { ...process.env, DO_HARNESS_BIN: bin };
const fail = "loc exceeds 500 lines";
const ok = "observed";

function run(cwd, command, argv, status = 0) {
  const result = spawnSync(command, argv, { cwd, env, timeout: 60000, encoding: "utf8" });
  assert.equal(result.status, status, result.error?.message ?? result.stderr);
  return result.stdout;
}

function fixture(label, ext) {
  const root = join(scratch, label);
  mkdirSync(join(root, "src"), { recursive: true });
  writeFileSync(join(root, ".gitignore"), ".do-harness/\n");
  writeFileSync(join(root, "src", "base." + ext), "control\n");
  writeFileSync(
    join(root, "do-harness.toml"),
    `language = "generic"
[loc]
roots = ["src"]
exts = ["${ext}"]
[signal-sets]
feedback = ["loc"]
verification = ["loc"]
[[sensors]]
name = "loc"
argv = ["do-harness", "loc", "--strict"]
when-changed = ["src/**"]
inputs = ["src/**"]
`,
  );
  run(root, "git", ["init", "-q"]);
  run(root, "git", ["add", "."]);
  run(root, "git", [
    "-c",
    "user.name=fixture",
    "-c",
    "user.email=test@example.invalid",
    "commit",
    "-qm",
    "base",
  ]);
  return root;
}

function check(root, expected) {
  const status = expected === fail ? 1 : 0;
  assert.equal(verdict(status, run(root, bin, args, status)), expected);
}

function verify(root, changed, expected) {
  const argv = changed ? ["--set", "feedback", "--changed"] : ["--only", "loc"];
  const report = JSON.parse(
    run(root, bin, ["verify", ...argv, "--format", "json"], expected === fail ? 1 : 0),
  );
  assert.deepEqual(
    report.sensors.map((s) => [s.name, s.execution, s.ok]),
    [["loc", "ran", expected === ok]],
  );
  if (changed) {
    const advice = JSON.parse(run(root, bin, ["revalidate", ...argv, "--format", "json"]));
    assert.deepEqual(advice.selected, report.selection.selected);
    assert.deepEqual(advice.next_checks, ["verify --set feedback --changed"]);
  }
}

function handler(root) {
  Object.assign(process.env, { LOC_ROOT: root, LOC_LOCK: lock, LOC_BIN: bin });
  let callback;
  install({
    on(name, fn) {
      assert.equal(name, "tool_result");
      callback = fn;
    },
  });
  return async (expected, count = 1) => {
    const received = [];
    const previous = console.error;
    console.error = (line) => received.push(line);
    try {
      await Promise.all(
        Array.from({ length: count }, () =>
          callback({ toolName: "write", isError: false, input: { path: "ignored" } }, { cwd: root }),
        ),
      );
    } finally {
      console.error = previous;
    }
    assert.deepEqual(received, ["edit feedback: " + expected]);
  };
}

async function history() {
  for (const [rev, path, before, after] of [
    ["8ab05692f67f175ea0eb0d3ce3339c201bf06579", "cli/actions.rs", 535, 428],
    ["e651a3547b7723040868a0636a8be47d8e55b042", "main.rs", 505, 451],
  ]) {
    const root = fixture(rev, "rs");
    const hook = handler(root);
    for (const [suffix, expected, length] of [
      ["^", fail, before],
      ["", ok, after],
    ]) {
      const body = run(process.cwd(), "git", ["show", rev + suffix + ":crates/do-harness/src/" + path]);
      assert.equal(body.trimEnd().split("\n").length, length);
      writeFileSync(join(root, "src", "source.rs"), body);
      check(root, expected);
      await hook(expected);
      verify(root, true, expected);
    }
  }
  // PR #787 documents the intermediate length. Reverse just the module
  // extraction using the committed bodies, never execute historical code.
  const fix = "734aba9f96ed5876f457503f24d869db0ee06bc7";
  const source = (file) => run(process.cwd(), "git", ["show", fix + ":crates/do-harness/src/" + file]);
  const production = source("hook_script.rs");
  const tests = source("hook_script_tests.rs").split("\n").slice(2, -1);
  const inline = production.replace('#[path = "hook_script_tests.rs"]\nmod tests;', () =>
    ["mod tests {", ...tests.map((line) => line && "    " + line), "}"].join("\n"),
  );
  const root = fixture(fix, "rs");
  const hook = handler(root);
  for (const [body, lines, expected] of [
    [inline, 506, fail],
    [production, 215, ok],
  ]) {
    assert.equal(body.trimEnd().split("\n").length, lines);
    writeFileSync(join(root, "src/hook_script.rs"), body);
    if (expected === ok)
      writeFileSync(join(root, "src/hook_script_tests.rs"), source("hook_script_tests.rs"));
    check(root, expected);
    await hook(expected);
    verify(root, true, expected);
  }
}

const times = {};
async function sequence(ext, mode) {
  const root = fixture(mode + ext, ext);
  const hook = handler(root);
  const file = join(root, "src", "source ." + ext);
  const moved = join(root, "src", "- $(touch INJECTED) ; ." + ext);
  const rows = (n) => "// line\n".repeat(n);
  const edits = [
    [() => writeFileSync(file, rows(500)), ok],
    [() => writeFileSync(file, rows(501)), fail],
    [() => writeFileSync(file, rows(501)), fail],
    [() => writeFileSync(join(root, "README.md"), rows(600)), fail],
    [() => renameSync(file, moved), fail],
    [() => rmSync(moved), ok],
    [() => writeFileSync(file, rows(502)), fail],
  ];
  const stats = (times[mode] ??= { latency: [], first: [], wall: [], runs: 0, failures: 0 });
  const start = performance.now();
  let first;
  for (const [edit, expected] of edits) {
    const tick = performance.now();
    edit();
    if (mode !== "commit") {
      if (mode === "direct") check(root, expected);
      else await hook(expected);
      stats.runs++;
      if (expected === fail) {
        stats.failures++;
        first ??= performance.now() - start;
      }
    }
    stats.latency.push(performance.now() - tick);
  }
  verify(root, false, fail);
  stats.runs++;
  stats.failures++;
  const total = performance.now() - start;
  stats.wall.push(total);
  stats.first.push(first ?? total);
  assert.throws(() => readFileSync(join(root, "INJECTED")), { code: "ENOENT" });
}

async function failures() {
  const root = fixture("failures", "rs");
  const opts = { bin, root, lock };
  await handler(root)(ok, 8);
  assert.equal(await observe({ ...opts, bin: join(root, "absent") }), "missing tool");
  assert.equal(await observe({ ...opts, timeout: 1 }), "timeout");
  assert.equal(await observe({ ...opts, signal: AbortSignal.abort() }), "interrupted");
  process.env.LOC_FEEDBACK_ACTIVE = "1";
  assert.equal(await observe(opts), "recursive");
  delete process.env.LOC_FEEDBACK_ACTIVE;
  assert.deepEqual((await Promise.all([observe(opts), observe(opts)])).sort(), ["busy", ok]);
  assert.equal(verdict(0, "private garbage"), "malformed");
  assert.equal(verdict(0, "[]"), "unavailable");
  assert.equal(verdict(0, "[{}]"), "malformed");
  assert.equal(await observe({}), "disabled");
  rmSync(join(root, "src", "base.rs"));
  assert.equal(await observe(opts), "unavailable");
}

async function independence() {
  const root = fixture("independence", "rs");
  const input = join(scratch, "inventory.json");
  writeFileSync(
    input,
    JSON.stringify({ schema_version: 1, changed_paths: ["README.md"], changed_paths_complete: false }),
  );
  const plan = JSON.parse(
    run(root, bin, ["revalidate", "--set", "feedback", "--input", input, "--format", "json"]),
  );
  assert.equal(plan.scope, "full");
  assert.deepEqual(plan.next_checks, ["verify --set feedback"]);

  const set = ["--set", "verification", "--format", "json"];
  const gate = ["verify", ...set, "--strict"];
  const state = () => JSON.parse(run(root, bin, ["status", ...set], 1)).state;
  run(root, bin, gate);
  const path = join(root, "src", "base.rs");
  writeFileSync(path, "// violation\n".repeat(501));
  assert.equal(state(), "stale");
  const evidence = join(root, ".do-harness", "evidence.verification.json");
  const prior = readFileSync(evidence);

  // An unsupported route, a failed load and a host clearing its handlers.
  await assert.rejects(import("./absent-extension.mjs"), { code: "ERR_MODULE_NOT_FOUND" });
  const handlers = new Map();
  install({ on: (name, fn) => handlers.set(name, fn) });
  assert.equal(handlers.has("after_save"), false);
  handlers.clear();
  assert.equal(handlers.get("tool_result"), undefined);
  assert.deepEqual(readFileSync(evidence), prior);
  assert.deepEqual(JSON.parse(run(root, bin, gate, 1)).failed, ["loc"]);

  // A mandatory refusal survives an advisory handler and later permissive result.
  const denied = readFileSync(evidence);
  let callback;
  Object.assign(process.env, { LOC_ROOT: root, LOC_LOCK: lock, LOC_BIN: bin });
  install({
    on: (_, fn) => {
      callback = fn;
    },
  });
  const event = Object.freeze({ toolName: "edit", isError: true, deny: true });
  assert.equal(await callback(event, { cwd: root }), undefined);
  writeFileSync(path, "// corrected\n");
  await handler(root)(ok);
  assert.equal(event.deny, true);
  assert.deepEqual(readFileSync(evidence), denied);
  assert.notEqual(state(), "green");
}

try {
  if (process.argv.includes("--history") || process.argv.includes("--history-only")) await history();
  if (!process.argv.includes("--history-only")) {
    await failures();
    await independence();
    for (const ext of ["rs", "go", "ts", "txt"])
      for (const mode of ["commit", "direct", "hook"]) await sequence(ext, mode);
    for (const [mode, { latency, first, wall, runs, failures }] of Object.entries(times)) {
      latency.sort((a, b) => a - b);
      const sum = (list) => list.reduce((a, b) => a + b);
      const percentile = (p) => latency[Math.ceil(p * latency.length) - 1].toFixed(2);
      console.log(mode, {
        runs,
        failures,
        p50: percentile(0.5),
        p95: percentile(0.95),
        meanFirstMs: (sum(first) / first.length).toFixed(2),
        totalMs: sum(wall).toFixed(2),
      });
    }
  }
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
