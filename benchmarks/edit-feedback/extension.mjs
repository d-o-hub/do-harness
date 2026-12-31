// Explicitly loaded in a trusted, single-worktree session. No event paths.
import { observe } from "./feedback.mjs";

export default function install(pi) {
  const { LOC_BIN: bin, LOC_ROOT: root, LOC_LOCK: lock } = process.env;
  let batch;
  pi.on("tool_result", async (event, ctx) => {
    if (event.isError || !["write", "edit"].includes(event.toolName)) return;
    if (ctx.cwd !== root) {
      console.error("edit feedback: deferred (workspace)");
      return;
    }
    // Await delivery even in hosts that exit immediately after the final turn.
    batch ??= new Promise((resolve) => setTimeout(resolve, 75)).then(async () => {
      batch = undefined;
      const result = await observe({ bin, root, lock }).catch(() => "unavailable");
      console.error("edit feedback: " + result);
    });
    await batch;
  });
}
