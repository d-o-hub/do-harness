Follow-up to #702: the "worth doing" findings from the same review.

## guardian-proxy
- **Upstream bodies are capped while streaming.** Both forwarding paths (`/mcp/tools/call` and `/mcp`) read the response chunk by chunk and abort once the running total passes 1 MiB. Before, a chunked response with no `Content-Length` was fully buffered and only measured afterwards, so memory was bounded only by the 30s timeout.
- **Upstream host check uses the HTTP client's own URL parser.** The hand-rolled split ignored `\`, so `http://169.254.169.254\@allowed.example/` passed the guard while the client dialled the metadata address. Tabs/newlines inside the host and percent-encoded hosts had the same gap. Hostname-only checks are unchanged: a name that *resolves* to a private address is still not caught (needs a connect-time resolver check, not in this PR).
- **Warning on exposed bind.** Starting on a non-loopback `bind` with no `ingress_token` prints a stderr warning. I chose warn rather than refuse so existing deployments keep starting; switching to refuse is a one-line change in `main.rs`.

## db
- **Concurrent first-run upgrades no longer clobber the backup.** Backup and migration run under a cross-process lock (a write transaction on a sibling `agent_state.db.lock`, since `File::lock` is above the 1.85 MSRV), staging names are unique, and the migration state is re-read inside the lock, so a late process sees a migrated DB and never overwrites the pre-migration `.bak`.
- Path validation and directory creation run on the blocking pool instead of sleeping on a runtime thread.
- `insert_dim_rates` is atomic when called directly; `count_where` rejects identifiers outside `[A-Za-z0-9_]` (reported as `DbError::Invariant`; no new public variant); an unexpected `journal_mode` result prints a one-time warning (`wal` and `memory` accepted).

## do-harness
- `workspace_verify` yields an "unjudged" result when a verifier child outlives 600s instead of stalling the whole run.
- Job worktree `git` calls run through the bounded executor (120s); cleanup failures print a warning naming the path.
- `sensor new` reports a failed byte-for-byte config restore (via atomic write) instead of swallowing it. The matching edit in `migrate` was dropped: that branch runs before anything is written.
- `task freshness` and context assembly load `do-harness.toml` through one helper (in `task/`, outside the contract-definition paths) that keeps the parse cause.
- `update_base`'s `thread::sleep` was reviewed and left alone: that path is synchronous on the main thread and blocks no async task.

## Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked --no-fail-fast` pass locally (the eval and `ci_parity` tests need `pyyaml` and `markdown-it-py`).
- New regression tests: chunked endless upstream cut off at the cap on both routes (returns well inside the client timeout); `\`, tab and percent-encoded metadata hosts denied; exposed-bind detection; four concurrent upgrades keep a version-1 `.bak` (failed 1 of 3 runs with the lock disabled, passed 6 of 6 with it); atomic `insert_dim_rates`; unsafe identifiers rejected; verifier and git timeouts; failed restore named in the error; malformed policy surfaces its cause.
- New timeout tests are Unix-only and gated at module level, so the Windows job does not compile their helpers (the cause of the Windows failure in #702). I could not run the Windows job locally.

## Compatibility
- A `*.db.lock` file now appears beside the state database during migration.
