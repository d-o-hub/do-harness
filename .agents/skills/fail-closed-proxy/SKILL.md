---
name: fail-closed-proxy
description: >
  Build fail-closed HTTP tool-call mediation (decide, audit, forward) with
  observability counters. Use when adding a proxy endpoint that must deny on
  invalid params, governance denial, or mediator error, forward only on allow,
  and expose audit/metrics evidence. Triggers: "proxy", "fail-closed",
  "tool-call mediation", "guardian", "audit log", "proxy metrics".
license: MIT
metadata:
  version: "0.1.0"
  tags: proxy fail-closed axum audit metrics mediation
---
## Guides
See references/heuristics.md for distilled heuristics.

# Fail-Closed Proxy Skill

## Purpose
Ship an HTTP sidecar that mediates tool calls with deny-by-default semantics
plus audit and metrics evidence. Decisions never depend on observability.

## Method: Decide-Audit-Forward
1. **Decide** via `ProxyMediator::decide(&call)`; on `Err`, convert to
   `Deny { reason: "mediator error: ..." }`. Never allow on error.
2. **Count** the decision (`allow`/`deny`, plus `mediator_errors` on `Err`)
   before any I/O.
3. **Audit**: append `Allow`/`Deny` to the hash-chained JSONL log. By default this is best-effort:
   on append failure increment `audit_write_failures` and keep the decision.
   With opt-in `audit_required` (needs `audit_log`), a failed append on an
   `Allow` instead refuses the call with `503` (`/mcp`: internal error), skips
   the upstream, increments `audit_refused`, and returns a generic message; a
   `Deny` is unchanged. One finite deadline (`AUDIT_DEADLINE`) bounds the
   append's admission, file lock, write and `fsync`, at most
   `AUDIT_MAX_IN_FLIGHT` appends are outstanding per log, and an unconfirmed
   append counts `audit_timeouts` once and is never retried.
4. **Forward** only on `Allow` via `POST` to upstream; map outcomes to status:
   `Deny` -> `403`, upstream send/read failure -> `502` +
   `upstream_failures`, body read -> `upstream_ok`.

## Routes
- `GET /health` — liveness probe (200 only while the mediator is initialized; 503 degraded). Also reports `audit` (`ok`/`failing`/`disabled`, the last write); with `audit_required` a failing last write returns 503 (`audit_failing`) and clears on the next successful write.
- `GET /metrics` — JSON snapshot of `ProxyMetrics` (bearer token when `metrics_token` is set).
- `POST /mcp/tools/call` — the deprecated flat mediation route; every response carries
  `Deprecation: true` and, with `mcp-surface`, `Link: </mcp>; rel="successor-version"`.
- `POST /mcp` — the MCP Streamable HTTP ingress, mounted at `/mcp` only with the
  `mcp-surface` feature (the flat route keeps precedence for its exact path).

Both mediation routes sit behind the optional `ingress_token` bearer check, applied
after routing so an unauthenticated request never reaches mediation, audit, or the
upstream; a rejected request moves no counter and writes no audit record. There is
intentionally no `POST /` alias.

## Counters (`ProxyMetrics`)
`allow`, `deny`, `mediator_errors`, `upstream_ok`, `upstream_failures`,
`audit_write_failures`, `audit_refused` (allowed calls refused under `audit_required`,
already counted in `allow`), `audit_timeouts` (appends that passed the deadline
without a confirmed write, counted once per decision), `stub_decisions` (decisions taken with `agt-governance`
off). Expose via `GET /metrics`; counters never change routing.

## State Sharing
- Hold `metrics: Arc<ProxyMetrics>` inside shared `AppState`.
- Build routers with `create_router_with_state(state)` so tests can clone the
  metrics handle before moving state in.
- Keep `AppState` in its own module when `server.rs` nears 450 LOC.

## Tests (at least these)
- `403` on invalid params (non-object `params`).
- `502` on unreachable upstream with `upstream_failures == 1`.
- Allow/deny counting plus `/metrics` snapshot keys.
- Audit chain: allow then deny appends verify via `AuditLog::verify`.
- `audit_required`: occupy the log path with a directory so appends really fail; assert `503`, no upstream hit, `audit_refused == 1`, a still-`403` deny, the default still forwarding, and `/health` recovering after the directory is removed.
- Stalled log: hold the log's exclusive `fs2` lock from the test as a second writer would, inject a short `with_audit_deadline`, and assert one deadline per call instead of a queue (`server/tests/audit_stall.rs`).

## Gotchas
- By default an audit failure must not flip the decision — count it, return the original. The only exception is opt-in `audit_required`, and only for an `Allow`: it turns a failed write into a refusal, never into an allow, so it can only make the proxy stricter.
- Validate `params`: non-object JSON is `Deny`, not a forwarded call.
- Never put upstream, transport or mediator error text in a client response (it can carry URLs with credentials, paths and stack traces): return a fixed phrase and log the detail with control characters escaped and the URL stripped. Policy-authored deny reasons are the exception, since they are written for the caller.
- `deny_unknown_fields` on config and call types for forward compatibility.
