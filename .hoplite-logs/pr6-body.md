Follow-up to the review thread: the "client errors echo internal detail" item.

## Problem
Client responses carried text that came from the upstream, the HTTP stack or the mediator:
- `upstream unreachable: {e}` embedded the request URL, **including any credentials in the configured upstream** (`http://user:pw@host/...`), plus the connection error.
- `mediator error: {e}`, serde errors from a malformed upstream result (`invalid tools/call result: ...`), and the startup error (`governance unavailable: <cause>`, which can name policy file paths).
- On `/mcp`, the upstream's own JSON-RPC error **message and `data`** were relayed verbatim.
- The unauthenticated `GET /health` returned the startup error in its `error` field when degraded.

## Change
Clients now get fixed phrases; the detail goes to the server log.

| Where | Client sees |
| --- | --- |
| upstream can't be reached | `upstream unreachable` |
| upstream body can't be read | `upstream read failed` |
| upstream JSON-RPC error | `upstream error` with the upstream's **code kept**; message and `data` dropped |
| mediator error | `mediator error` |
| governance never initialized (including `/health`) | `governance unavailable` |
| serialization / malformed upstream result (`/mcp`) | `internal error` |

Logging (`client_error.rs`): `guardian-proxy: <phrase>: <detail>` on stderr.
- Control characters are escaped, so an upstream-controlled message cannot forge extra log lines.
- Transport errors are logged **without their URL** and with their cause chain, so the new log line does not itself leak the credentials the response used to.

Unchanged on purpose:
- Policy-authored deny reasons are written for the caller and are still returned as written. The mediator-error text that used to be mixed into them is not.
- A successful upstream response body is still passed through as before. This PR covers error text, not response content.
- The size-limit and audit-refusal messages were already fixed phrases.

The one judgment call: dropping the upstream's JSON-RPC `message`/`data` loses debugging help for MCP clients, in exchange for not relaying upstream internals. The code is kept, so clients can still tell invalid-params from not-found. Relaying the message again would be a one-line change in `mcp/forward.rs`.

## Docs
`README.md` (new "Generic client errors" bullet) and the `fail-closed-proxy` skill (gotcha) describe the rule and its exceptions.

## Verification
- `cargo test -p guardian-proxy --locked` and clippy `-D warnings` pass with default features, `mcp-surface`, `agt-governance` and `agt-governance,mcp-surface`. (The `agt-governance` run caught a test that hard-coded the stub mediator's deny wording; fixed.)
- New tests assert the fixed phrase **and** that distinctive secrets, paths and addresses are absent: unreachable upstream with credentials and a path in its URL, a truncated upstream body, a degraded router (call and `/health`), an upstream JSON-RPC error with a stack-trace message and `data`, a malformed `tools/list` result, and, as a control, deny reasons still returned. Unit tests cover URL stripping and log-line escaping.
- Mutation check: against the previous `server.rs`, `mcp.rs` and `forward.rs`, 7 of the 8 route tests fail; the 8th is the control.
- Sensors `loc`, `skills`, `skills-docs`, `docs-*`, `check-agt`, `check-mcp`, `commitlint`, `contract-first`, `artifact-versions` and `repo-links` pass locally.

## Compatibility
- Clients or monitors that parsed the old error text will see shorter messages. The phrases keep the old prefixes (`upstream unreachable`, `governance unavailable`, `mediator error`).
- `/health` keeps its `error` key when degraded; only the value changes.
- No config, metrics or API changes.
