Fixes the five highest-risk findings from a review of the workspace.

## guardian-proxy
- **Default-deny for unmediated MCP methods.** Custom methods were forwarded upstream with no policy check, audit or metrics. They are now refused with JSON-RPC `-32601` (HTTP 404); the denial is audited and counted, and the upstream is never contacted. `tools/list` and mediated `tools/call` are unchanged.
- **Audit chain binds `seq` and `created_at`.** New records carry `chain_version: 2` and hash both fields. Verification also requires contiguous `seq` from 1, and rejects a pre-binding record after a bound one (no downgrade). Existing logs still verify, and new records can be appended to them. Truncating the newest records still cannot be detected without an external anchor; that is out of scope here.

## do-harness
- **`gh` calls are bounded.** `gh::output`/`try_output` run through one shared runner (120s, kills the process tree, drains pipes concurrently) with `GH_PROMPT_DISABLED=1`. `feedback submit` reuses it instead of its own copy, so its gh timeout grows from 10s to 120s.
- **No silent state loss.** Feedback receipts and PR sweep state are written atomically (`util::write_atomic`); a corrupt file is now an error instead of being replaced with empty state. If saving a receipt fails after the issue is created, a warning names the issue URL.
- **Repairs report real outcomes.** A repair is not run when its pre-run receipt save fails. Only an in-time exit 0 counts as applied; other outcomes go to the new `repairs_failed` receipt field, which defaults to empty so older receipts still load.

## Verification
- `cargo fmt --all -- --check` passes, and `cargo clippy --workspace --all-targets --locked -- -D warnings` is clean.
- `cargo test --workspace --locked` passes, plus guardian-proxy with `--features mcp-surface` (112 tests). The eval and `ci_parity` tests need the Python `pyyaml` and `markdown-it-py` packages locally.
- New regression tests cover: a custom method denied without upstream contact; edited timestamp, renumbered seq, seq gap and downgrade all rejected; legacy log plus new appends verifies; gh timeout kills a stalled child; corrupt receipts and sweep state are left untouched; a failing repair is not reported applied; an unsaveable receipt blocks the repair.
