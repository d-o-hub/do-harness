// Advisory only. The caller supplies trusted, absolute paths outside event data.
import { execFile } from "node:child_process";
import { mkdir, rmdir, stat } from "node:fs/promises";
import { dirname, isAbsolute, join } from "node:path";

import { inside, scoped } from "./paths.mjs";

export const args = ["loc", "--strict", "--format", "json"];

export function verdict(code, output) {
  try {
    const rows = JSON.parse(output);
    if (!Array.isArray(rows) || !rows.length) return "unavailable";
    let failed = false;
    for (const row of rows) {
      if (
        !Number.isSafeInteger(row.lines) ||
        row.lines < 0 ||
        typeof row.path !== "string" ||
        !row.path ||
        typeof row.test_file !== "boolean" ||
        row.max !== 500 ||
        row.status !== (row.lines > 500 ? "fail" : row.lines >= 450 ? "warn" : "ok")
      )
        return "malformed";
      if (!row.test_file && row.status === "fail") failed = true;
    }
    if (failed && code === 1) return "loc exceeds 500 lines";
    if (!failed && code === 0) return "observed";
  } catch {
    return "malformed";
  }
  return "unavailable";
}

export async function observe({ bin, root, lock, timeout = 2000, signal }) {
  if (process.env.LOC_FEEDBACK_ACTIVE) return "recursive";
  if (![bin, root, lock].every((p) => typeof p === "string" && isAbsolute(p))) return "disabled";
  if (inside(root, lock) || inside(lock, root) || root === lock) return "disabled";
  const configStat = scoped(root, stat);
  const acquire = scoped(dirname(lock), mkdir);
  const release = scoped(dirname(lock), rmdir);
  try {
    if (!(await configStat(join(root, "do-harness.toml"))).isFile()) return "unavailable";
    await acquire(lock);
  } catch (error) {
    return error.code === "EEXIST" ? "busy" : "unavailable";
  }
  try {
    return await new Promise((resolve) => {
      execFile(
        bin,
        args,
        {
          cwd: root,
          timeout,
          signal,
          killSignal: "SIGKILL",
          maxBuffer: 512 * 1024,
          env: { ...process.env, LOC_FEEDBACK_ACTIVE: "1" },
        },
        (error, stdout) => {
          if (error?.name === "AbortError") return resolve("interrupted");
          if (error?.code === "ENOENT") return resolve("missing tool");
          if (error?.code === "ERR_CHILD_PROCESS_STDIO_MAXBUFFER") return resolve("output limit");
          if (error?.killed) return resolve("timeout");
          if (error && error.code !== 1) return resolve("unavailable");
          resolve(verdict(error?.code ?? 0, stdout));
        },
      );
    });
  } catch {
    return "unavailable";
  } finally {
    await release(lock);
  }
}
