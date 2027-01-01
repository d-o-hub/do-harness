// Run from the repository root with a built binary. Only writes to scratch trees.
import { scoped } from "./paths.mjs";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { args, observe, verdict } from "./feedback.mjs";
import install from "./extension.mjs";

const bin = resolve(process.argv[2]);
const scratch = mkdtempSync(join(tmpdir(), "feedback "));
const move = scoped(scratch, renameSync, 2);
const write = scoped(scratch, writeFileSync);
const read = scoped(scratch, readFileSync);
const makeDir = scoped(scratch, mkdirSync);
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
  makeDir(join(root, "src"), { recursive: true });
  write(join(root, ".gitignore"), ".do-harness/\n");
  write(join(root, "src", "base." + ext), "control\n");
  write(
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
      write(join(root, "src", "source.rs"), body);
      check(root, expected);
      await hook(expected);
      verify(root, true, expected);
    }
  }
  // PR #787 documents the intermediate length. Reverse just the module
  // extraction using the committed bodies, never execute historical code.
  const fix = "734aba9f96ed5876f457503f24d869db0ee06bc7";
  function source(file) {
    return run(process.cwd(), "git", ["show", fix + ":crates/do-harness/src/" + file]);
  }
  const production = source("hook_script.rs");
  const tests = source("hook_script_tests.rs").split("\n").slice(2, -1);
  const inline = production.replace('#[path = "hook_script_tests.rs"]\nmod tests;', () =>
    ["mod tests {", ...tests.map((line) => line && "    " + line), "}"].join("\n"),
  );
  const root = fixture(fix, "rs");
  const hook = handler(root);
  // False positive: the caller awaits history() inside the top-level try.
  // eslint-disable-next-line security-node/detect-unhandled-async-errors
  for (const [body, lines, expected] of [
    [inline, 506, fail],
    [production, 215, ok],
  ]) {
    assert.equal(body.trimEnd().split("\n").length, lines);
    write(join(root, "src/hook_script.rs"), body);
    if (expected === ok)
      write(join(root, "src/hook_script_tests.rs"), source("hook_script_tests.rs"));
    check(root, expected);
    try {
      await hook(expected);
    } catch (error) {
      throw new Error("Hook mismatch for reconstructed case at " + lines + " lines", { cause: error });
    }
    verify(root, true, expected);
  }
}

function sum(list) {
  return list.reduce((a, b) => a + b);
}

function percentile(sorted, p) {
  return sorted[Math.ceil(p * sorted.length) - 1].toFixed(2);
}

const times = new Map();
async function sequence(ext, mode) {
  const root = fixture(mode + ext, ext);
  const hook = handler(root);
  const file = join(root, "src", "source ." + ext);
  const moved = join(root, "src", "- $(touch INJECTED) ; ." + ext);
  function rows(n) {
    return "// line\n".repeat(n);
  }
  const edits = [
    [() => write(file, rows(500)), ok, false],
    [() => write(file, rows(501)), fail, false],
    [() => write(file, rows(501)), fail, true],
    [() => write(join(root, "README.md"), rows(600)), fail, true],
    [() => move(file, moved), fail, true],
    [() => rmSync(moved), ok, false],
    [() => write(file, rows(502)), fail, false],
  ];
  if (!times.has(mode))
    times.set(mode, { latency: [], first: [], wall: [], runs: 0, failures: 0, clean: 0, repeated: 0 });
  const stats = times.get(mode);
  const start = performance.now();
  let first;
  for (const [edit, expected, repeated] of edits) {
    const tick = performance.now();
    edit();
    if (mode !== "commit") {
      if (mode === "direct") check(root, expected);
      else await hook(expected);
      stats.runs++;
      if (expected === fail) {
        stats.failures++;
        if (repeated) stats.repeated++;
        first ??= performance.now() - start;
      } else {
        stats.clean++;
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
  assert.throws(() => read(join(root, "INJECTED")), { code: "ENOENT" });
}

async function failures() {
  const root = fixture("failures", "rs");
  const opts = { bin, root, lock };
  assert.throws(() => read(join(scratch, "..", "outside")), RangeError);
  assert.equal(await observe({ ...opts, lock: join(root, "bad-lock") }), "disabled");
  await handler(root)(ok, 8);
  assert.equal(await observe({ ...opts, bin: join(root, "absent") }), "missing tool");
  // Node treats the fixed first argument ("loc") as a script in the fixture.
  write(join(root, "loc"), "setTimeout(() => {}, 10000)\n");
  assert.equal(await observe({ ...opts, bin: process.execPath, timeout: 100 }), "timeout");
  assert.equal(await observe({ ...opts, signal: AbortSignal.abort() }), "interrupted");
  const marker = join(root, "started");
  write(
    join(root, "loc"),
    `require("fs").writeFileSync(${JSON.stringify(marker)}, "ready");\nsetTimeout(() => {}, 10000)\n`,
  );
  const controller = new AbortController();
  const interrupted = observe({ ...opts, bin: process.execPath, signal: controller.signal });
  let started = false;
  for (let attempt = 0; attempt < 100 && !started; attempt++) {
    try {
      read(marker);
      started = true;
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
      await new Promise((done) => setTimeout(done, 10));
    }
  }
  assert.equal(read(marker, "utf8"), "ready");
  controller.abort();
  assert.equal(await interrupted, "interrupted");
  write(join(root, "loc"), "console.log('private garbage')\n");
  assert.equal(await observe({ ...opts, bin: process.execPath }), "malformed");
  write(join(root, "loc"), "process.exit(2)\n");
  assert.equal(await observe({ ...opts, bin: process.execPath }), "unavailable");
  write(join(root, "loc"), "console.log('x'.repeat(600 * 1024))\n");
  assert.equal(await observe({ ...opts, bin: process.execPath }), "output limit");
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
  write(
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
  function state() {
    return JSON.parse(run(root, bin, ["status", ...set], 1)).state;
  }
  run(root, bin, gate);
  const path = join(root, "src", "base.rs");
  write(path, "// violation\n".repeat(501));
  assert.equal(state(), "stale");
  const evidence = join(root, ".do-harness", "evidence.verification.json");
  const prior = read(evidence);

  // An unsupported route, a failed load and a host clearing its handlers.
  await assert.rejects(import("./absent-extension.mjs"), { code: "ERR_MODULE_NOT_FOUND" });
  const handlers = new Map();
  install({ on: (name, fn) => handlers.set(name, fn) });
  assert.equal(handlers.has("after_save"), false);
  handlers.clear();
  assert.equal(handlers.get("tool_result"), undefined);
  assert.deepEqual(read(evidence), prior);
  assert.deepEqual(JSON.parse(run(root, bin, gate, 1)).failed, ["loc"]);

  // A mandatory refusal survives an advisory handler and later permissive result.
  const denied = read(evidence);
  let callback;
  Object.assign(process.env, { LOC_ROOT: root, LOC_LOCK: lock, LOC_BIN: bin });
  install({
    on: (_, fn) => {
      callback = fn;
    },
  });
  const event = Object.freeze({ toolName: "edit", isError: true, deny: true });
  assert.equal(await callback(event, { cwd: root }), undefined);
  write(path, "// corrected\n");
  await handler(root)(ok);
  assert.equal(event.deny, true);
  assert.deepEqual(read(evidence), denied);
  assert.notEqual(state(), "green");
}

try {
  if (process.argv.includes("--history") || process.argv.includes("--history-only")) await history();
  if (!process.argv.includes("--history-only")) {
    await failures();
    await independence();
    for (const ext of ["rs", "go", "ts", "txt"])
      for (const mode of ["commit", "direct", "hook"]) await sequence(ext, mode);
    for (const [mode, { latency, first, wall, runs, failures, clean, repeated }] of times) {
      latency.sort((a, b) => a - b);
      const detected = { runs, detected: failures, clean, repeated };
      assert.deepEqual(
        detected,
        mode === "commit"
          ? { runs: 4, detected: 4, clean: 0, repeated: 0 }
          : { runs: 32, detected: 24, clean: 8, repeated: 12 },
      );
      console.log(mode, "detection", detected);
      console.log(mode, "timing", {
        p50: percentile(latency, 0.5),
        p95: percentile(latency, 0.95),
        meanFirstMs: (sum(first) / first.length).toFixed(2),
        totalMs: sum(wall).toFixed(2),
      });
    }
  }
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
