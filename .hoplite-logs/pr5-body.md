Follow-up to the review thread: the first of the deferred guardian-proxy items. Decision (from the maintainer): opt-in, default unchanged.

## Problem
A failed audit append only alerts and increments `audit_write_failures`; the decision stands. Anyone who can fill the disk or lock the log gets allowed calls with no audit record.

## Change
New `audit_required` option, **off by default**, so existing deployments behave exactly as before.

With `audit_required = true`:
- An **allowed** call whose decision could not be recorded is refused before the upstream is contacted: `503` on `POST /mcp/tools/call`, an internal error with the same message on `POST /mcp`.
- The client sees only `audit unavailable; call refused`. The path and I/O error stay in the existing stderr alert.
- The refusal is counted in a new `audit_refused` metric (already included in `allow`, which counts decisions).
- A **denied** call is unchanged: it is already refused, so it is still a `403`.
- It requires `audit_log`; `audit_required` without one fails at startup instead of silently doing nothing.

`GET /health` now always reports `audit`: `ok`, `failing` (the last write failed) or `disabled`. Only with `audit_required` does a failing last write also return `503` (`status: "audit_failing"`). It is the last write rather than a latch, so it recovers by itself once a write succeeds. Every allowed call still attempts a write, so the next request is the probe; an idle proxy with a failing disk stays red until traffic arrives.

Housekeeping: the recording code moved from `server.rs` to `audit_gate.rs` (`server.rs` was at 445 lines).

## Docs
`README.md`, `guardian-proxy.example.toml` and the `fail-closed-proxy` skill (method step, gotchas, routes, counters, suggested tests) now describe the opt-in exception. The skill's rule that audit failure must not flip the decision still holds by default, and the exception can only make the proxy stricter.

## Verification
- `cargo test -p guardian-proxy --locked` and with `--features mcp-surface`, and clippy `-D warnings` in both configurations: pass.
- The append failure is real, not mocked: a directory occupies the log path, and removing it is the recovery.
- New tests: refused before the upstream with zero upstream hits and `audit_refused == 1`; the message leaks no path or I/O detail; a denied call stays `403` with no extra refusal; the default still forwards when the write fails (control); `/health` goes red then recovers after the next good write; `/health` stays `200` for a failing log when not required; `audit_required` without `audit_log` is rejected; the option defaults to off; and the same refusal and default on the MCP route.
- Mutation check: with the refusal disabled, both refusal tests fail.
- Sensors `skills`, `skills-docs`, `docs-*`, `loc`, `contract-first`, `artifact-versions`, `check-agt`, `check-mcp` and `commitlint` pass locally (`skills-docs` needs `markdown-it-py` and `pyyaml` for the system Python).

## Compatibility
- Behaviour is unchanged unless `audit_required = true`.
- `/health` bodies gain an `audit` field (additive).
- `/metrics` gains `audit_refused`. `MetricsSnapshot` denies unknown fields, so a client that deserializes it strictly with an older copy of that type would reject the new field.
- `ProxyConfig` gains a field; the crate is `publish = false`.
- Turning it on makes an unwritable audit log an availability problem. That is the point, but it means a full disk now stops allowed traffic.
