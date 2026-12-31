// Optional smoke test. Use isolated installations at the pins in docs/edit-feedback.md.
import { scoped } from "./paths.mjs";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const bin = resolve(process.argv[2]);
const modules = resolve(process.argv[3]);
const scratch = mkdtempSync(join(tmpdir(), "hosts-"));
const write = scoped(scratch, writeFileSync);
const read = scoped(scratch, readFileSync);
const makeDir = scoped(scratch, mkdirSync);
const readModule = scoped(modules, readFileSync);
function file(name) {
  return fileURLToPath(new URL(name, import.meta.url));
}
try {
  for (const [pkg, version, runtime, cli] of [
    ["@earendil-works/pi-coding-agent", "1.12.0", process.execPath, "dist/bundle/cli.js"],
    ["@oh-my-pi/pi-coding-agent", "19.9.1", resolve(process.argv[4]), "dist/cli.js"],
  ]) {
    const dir = join(modules, pkg);
    assert.equal(JSON.parse(readModule(join(dir, "package.json"))).version, version);
    const cwd = join(scratch, version);
    makeDir(join(cwd, "src"), { recursive: true });
    write(
      join(cwd, "do-harness.toml"),
      'language = "generic"\n[loc]\nroots = ["src"]\nexts = ["txt"]\n' +
        '[signal-sets]\nfeedback = ["loc"]\n[[sensors]]\nname = "loc"\nargv = ["do-harness","loc","--strict"]\n',
    );
    const result = spawnSync(
      runtime,
      [
        join(dir, cli),
        "--offline",
        "-e",
        file("provider.fixture.ts"),
        "-e",
        file("extension.mjs"),
        "--model",
        "fixture/fixture",
        "--no-session",
        "--tools",
        "write",
        "-p",
        "test",
      ],
      {
        cwd,
        timeout: 30000,
        encoding: "utf8",
        env: {
          HOME: join(scratch, "home"),
          PATH: process.env.PATH,
          LOC_ROOT: cwd,
          LOC_BIN: bin,
          LOC_LOCK: join(scratch, "lock"),
        },
      },
    );
    assert.equal(result.status, 0, "client unavailable");
    assert.equal(read(join(cwd, "src/new.txt"), "utf8"), "x\n".repeat(501));
    assert.match(result.stderr, /edit feedback: loc exceeds 500 lines/);
    console.log(pkg, version, "observed violation");
  }
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
