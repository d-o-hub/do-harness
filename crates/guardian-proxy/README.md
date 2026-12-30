# guardian-proxy

Optional fail-closed guardian proxy — adjacent to `do-harness` dev harness, not part of it.

- **Off by default:** no `agent-governance` dep unless `agt-governance` is enabled; no `rmcp` dep unless `mcp-surface` is enabled.
- **Fail-closed:** `ProxyMediator::decide` returns `Deny` on invalid params or governance denial, never allow on error.
- **Declarative policy:** optional versioned YAML policy file (`ProxyConfig.policy_file`) loaded at startup — allow/deny/ask rules over tool name, caller identity, and parameter matchers. Loaded policies fail closed (degraded mode) on parse errors or a missing file; unset keeps the code-embedded defaults. A `policy test --fixtures <dir>` subcommand evaluates allow/deny/ask cases offline. Policy decisions are bound to the audit chain by SHA-256 digest.
- **Request-scoped grants (opt-in):** a policy file may declare `protected_tools` — tool patterns plus the arguments that carry their repository, resource and approved revision. A protected call is forwarded only when the request also carries a grant the orchestrator signed for exactly that scope, in the `x-do-harness-grant` header (`v1.<hex payload>.<hex HMAC-SHA256>`). The proxy verifies it with the shared key in `ProxyConfig.grant_key_file` (at least 32 bytes, surrounding whitespace trimmed) and binds the grant's action, principal, repository, resource, approved revision and expiry to the exact call it forwards — the principal against the pattern the protection declares, and the request id against the `x-do-harness-request-id` the gateway asserts (a grant belongs to one request, so a mismatched pair is a conflict) — so a policy `allow` for "merge a pull request" can no longer authorize a different repository, pull request, or head SHA. A grant only narrows: rules decide first, so `deny`/`ask`, governance and the audit gate are untouched and a perfect grant cannot lift them. Every failure mode fails closed before upstream contact — missing, malformed, conflicting (two distinct header values), expired (inclusive: valid until `t` means expired at `t`) or unverifiable — and an unusable configuration refuses startup instead of running unprotected (a protected tool without a key, a key with nothing protected, an unusable argument mapping, a duplicated pattern, or a revision mapping whose `revision_enforcement` is not `upstream`). The trust boundary is the gateway: the header is trusted because of its signature, so the proxy must be reachable only through the orchestrator that holds the key (loopback `bind`, or `ingress_token`); the legacy `X-Do-Harness-Caller-Id` header stays a policy attribute and never establishes a principal or satisfies a grant. `guardian-proxy grant sign` produces a token, and every decision records an opaque `correlation_id` in the audit ledger (echoed as `x-do-harness-correlation-id` on the flat route) while the token, principal and request id stay out of every audit field. `GET /health` reports `grants: enforced|off`.
- **MCP surface (`mcp-surface`, off by default):** `POST /mcp` is a Streamable HTTP MCP ingress for protocol `2026-07-28` built on the official `rmcp` SDK. It serves `server/discover`, forwards `tools/list`, mediates `tools/call` (decide → audit → metrics → forward only on allow) and denies every other method by default with JSON-RPC `-32601`, auditing the denial without contacting the upstream. Stateless with JSON responses; requires `MCP-Protocol-Version`/`Mcp-Method`/`Mcp-Name` headers; `Host` is restricted to loopback and `Origin` is validated against `allowed_origins` (loopback default); bodies are capped at 1 MiB; modern protocol only (no sessions or `initialize`).
- **Transport v1 (deprecated):** `axum` HTTP proxy (`GET /health`, `GET /metrics`, `POST /mcp/tools/call`) with fail-closed mediation via `ProxyMediator::decide` and `reqwest` forwarding to `ProxyConfig.upstream`; invalid params or governance denial returns `403`, upstream unreachable returns `502`. There is no `POST /` alias. Request bodies and upstream responses are capped at 1 MiB (upstream bodies are read in chunks and cut off at the cap, so a response without `Content-Length` is never held whole), and upstream requests carry a 30s timeout. The flat tool-call route is retired with `chore-mcp-promotion`: responses carry `Deprecation: true` and, with `mcp-surface`, `Link: </mcp>; rel="successor-version"`.
- **Ingress auth (opt-in):** when `ProxyConfig.ingress_token` is set, `POST /mcp` and `POST /mcp/tools/call` require `Authorization: Bearer <token>`; other credentials get `401` with a `WWW-Authenticate: Bearer` challenge, before mediation, audit, or upstream contact. Unset leaves the ingress open (the loopback-sidecar default); starting on a non-loopback `bind` with no token prints a warning. `GET /health` stays unauthenticated and `GET /metrics` keeps its own `metrics_token`; both tokens survive a degraded startup.
- **SSRF guard:** upstreams are validated at startup — link-local/metadata (`169.254.0.0/16`, `metadata.google.internal`, IPv6 `fe80::/10`) are always rejected; loopback/private hosts need `allow_private_upstreams = true`; a non-empty `upstream_allowlist` must contain the host. The host is parsed with the same WHATWG parser the HTTP client uses, so `\`, tabs/newlines and percent-encoding cannot make the guard and the connection disagree. Hostnames are also vetted at connect time: the upstream client resolves through a guarded resolver that rejects the whole answer when any resolved address is link-local/metadata/shared-address, or private/loopback without `allow_private_upstreams`, so a name that merely *resolves* to such an address is refused before a connection is made. IP-literal upstreams skip DNS and rely on the startup check; an `HTTP(S)_PROXY` in the environment moves resolution to the proxy, outside this guard.
- **Degraded mode:** if mediator initialization fails the process serves a degraded router instead of exiting: `/health` returns `503` and every tool call is denied.
- **Generic client errors:** failures that come from the upstream, the HTTP stack or the mediator reach clients as fixed phrases only — `upstream unreachable`, `upstream read failed`, `upstream error` (with the upstream's JSON-RPC code kept, its message and `data` dropped), `mediator error`, `governance unavailable` (also in the `/health` body, which is unauthenticated) and `internal error`. The detail goes to stderr as `guardian-proxy: <phrase>: <detail>`, with control characters escaped so an upstream cannot forge log lines and the request URL removed from transport errors, since a configured upstream may carry credentials. Policy-authored deny reasons are still returned as written, and a successful upstream response body is still passed through unchanged.
- **Governance mode reporting:** `GET /health` carries the compiled governance mode in its `governance` field — `enforced` with `agt-governance`, `stub` without — alongside `status`, matching the `X-Do-Harness-Governance` header on tool-call responses. A default build therefore never reads as enforcement, including while degraded.
- **Audit v1:** optional hash-chained JSONL decision log (`ProxyConfig.audit_log`, `AuditLog::open/append/verify`, `SHA-256(prev|" |payload)`); every `Allow`/`Deny` appended best-effort by default, so a failed append never changes the decision; when a declarative policy is loaded its SHA-256 digest is recorded on every record (`policy_sha256`) and bound into the chain hash, so an audit ledger proves which policy produced each decision; records carry `chain_version: 2`, which also binds `seq` and `created_at` into the hash, and verification requires contiguous `seq` and rejects a pre-binding record after a bound one (older logs still verify); appends take an exclusive file lock and `fsync`, so concurrent proxy processes share one chain; tamper detected on reopen via `chain_hash`/`prev_hash` check; append failures raise a stderr alert and increment `audit_write_failures`, and one finite deadline (`AUDIT_DEADLINE`, 5 s) bounds each append's admission, file lock, write and `fsync`, with at most `AUDIT_MAX_IN_FLIGHT` appends outstanding per log so a stalled filesystem cannot queue work per call; an unconfirmed append increments `audit_timeouts` once, is never retried, and — under `audit_required` — refuses the allowed call exactly as a failed write does. Opt-in `audit_required = true` (needs `audit_log`; startup fails otherwise) makes an *allowed* call fail closed when its audit write fails: the proxy answers `503` on the flat route, or an internal error with the same generic message on `/mcp`, never contacts the upstream, and counts it in `audit_refused` (already included in `allow`). A denied call is unaffected, and client responses never carry the path or I/O detail, which stay in the stderr alert. `GET /health` always reports `audit` as `ok`, `failing` (the last write failed) or `disabled`; with `audit_required` a failing last write also returns `503` with `status: "audit_failing"`. The flag is the last write, not a latch, and every allowed call still attempts a write, so the next successful append clears it once the disk recovers.
- **Metrics v1:** in-memory counters (`ProxyMetrics`: `allow`, `deny`, `mediator_errors`, `upstream_ok`, `upstream_failures`, `audit_write_failures`, `audit_refused`, `audit_timeouts`, `stub_decisions`) exposed as JSON at `GET /metrics` (bearer token required when `metrics_token` is set); counters never affect decisions. Every tool-call response carries `X-Do-Harness-Governance: enforced|stub`.

Run:

<!-- example: id=guardian_proxy_commands classification=illustrative reason="Guardian proxy cargo commands" -->
```bash
cargo check -p guardian-proxy
cargo check -p guardian-proxy --features agt-governance
cargo test -p guardian-proxy
cargo test -p guardian-proxy --features mcp-surface
cp crates/guardian-proxy/guardian-proxy.example.toml guardian-proxy.toml
cargo run -p guardian-proxy -- --config guardian-proxy.toml
cargo run -p guardian-proxy -- --verify-audit guardian-audit.jsonl
cargo run -p guardian-proxy -- policy test \
  --policy crates/guardian-proxy/guardian-policy.example.yaml \
  --fixtures crates/guardian-proxy/tests/fixtures/policy
# Sign the grant one approved merge carries (the orchestrator's side).
cargo run -p guardian-proxy -- grant sign \
  --key-file guardian-grant.key \
  --principal ci-bot --request-id req-42 --action merge \
  --repository acme/widget --resource 123 --revision a1b2c3d \
  --expires-at 1767225600
```

## Policy schema (v1)

Policies are YAML files with `version`, `rules`, and an optional
`protected_tools` list. Rules are evaluated in file order: the first matching
rule decides, and a call matching no rule is denied by default. Every field is
validated; unknown fields are rejected, and an unusable protected-tool mapping
fails the load rather than a live call.

<!-- example: id=guardian_policy_schema classification=illustrative reason="Policy schema reference; not executed" -->
```yaml
version: 1
protected_tools:          # optional; tools that also need a signed grant
  - tool: "repo.merge_pull_request"   # glob pattern
    action: "merge"                   # grant action; defaults to `tool`
    principal: "ci-*"                 # accepted principals; defaults to "*"
    repository: "repository"          # dotted argument path holding the repo
    resource: "number"                # dotted argument path holding the resource
    revision: "sha"                   # optional, revision-sensitive writes only
    revision_enforcement: "upstream"  # required with `revision`; only "upstream"
rules:
  - action: deny          # allow | deny | ask
    tool: "fs.remove"     # glob pattern; "*" matches anything
    caller: "*"           # glob over caller identity; default "*"
    params:               # optional; every key must match
      path: "/etc/*"      # string expectations are globs
    reason: "never remove system files"
```

- `tool` and `caller` are glob patterns (`*` matches any run of characters).
- `params` values: string expectations are globs against string parameters;
  any other value compares for exact JSON equality. An absent parameter key
  never matches.
- `action: ask` means the call needs human approval: the runtime (which has
  no interactive approval channel) maps it to a deny; `policy test` reports
  it as `ask`.
- A call matching no rule is denied (`no policy rule matched (default deny)`).
- `protected_tools` names the tools that additionally require a request-scoped
  grant. Patterns are globs, and the first declaration that covers a tool
  decides (an exact duplicate is rejected at load time). The action, repository,
  resource and (when mapped) approved revision in that grant must equal the
  exact arguments the proxy forwards; a string argument is taken as written and
  a number as its JSON text, so a pull request number carried as `123` binds to
  the grant's `"123"`. A mapped argument the call does not carry is
  `grant argument unmapped: <field>`, never a pass. `principal` names the
  verified principals the deployment accepts for this tool (`*` wildcards,
  default `"*"`), so a grant issued to anyone else is
  `grant principal rejected`. The denials carry stable reasons — `grant
  missing`, `grant malformed`, `grant expired`, `grant context conflict`,
  `grant signature invalid`, `grant principal rejected`, `grant scope mismatch:
  <field>`, `grant argument unmapped: <field>` — so a log or a dashboard key
  does not move when the wording does.
- `revision_enforcement` must be `upstream`: the upstream itself has to refuse
  the mutation once the approved revision has moved. `preflight` is recognized
  and rejected, because a lookup before the write leaves the race between the
  check and the mutation open.

### Policy test fixtures

Each file in the fixture directory is JSON or YAML:

<!-- example: id=guardian_policy_fixture classification=illustrative reason="Fixture format reference; not executed" -->
```json
{
  "name": "deny-etc",
  "request": {"tool": "fs.remove", "params": {"path": "/etc/passwd"}, "caller": "ci"},
  "expected": "deny"
}
```

A fixture that exercises a protected tool declares the trusted context the
transport would establish, and pins the clock so an expiry boundary is
reproducible:

<!-- example: id=guardian_policy_grant_fixture classification=illustrative reason="Grant fixture format reference; not executed" -->
```json
{
  "name": "allow-granted-merge",
  "now": 1700000000,
  "grant": {
    "principal": "ci-bot",
    "request_id": "req-42",
    "action": "merge",
    "repository": "acme/widget",
    "resource": "123",
    "revision": "a1b2c3d",
    "expires_at": 1700000060
  },
  "request": {
    "tool": "repo.merge_pull_request",
    "params": {"repository": "acme/widget", "number": 123, "sha": "a1b2c3d"}
  },
  "expected": "allow"
}
```

- `now` is the evaluation clock in unix seconds, required as soon as a fixture
  declares a `grant`: a grant valid until `t` is expired at `t`, and that
  boundary is only reproducible against a fixed clock.
- The declared `grant` counts as signature-verified, exactly as the transport
  would establish it, and the same post-signature checks still run: an empty
  field is `grant malformed`, a passed expiry `grant expired`.
- `request_id` is the id the trusted gateway asserted for the request (the
  `x-do-harness-request-id` header); when declared it must equal the grant's,
  and a disagreement is `grant context conflict`.
- `expected` is `allow`, `deny`, or `ask`; any mismatch or unreadable fixture
  makes the command exit non-zero. `reason`, when present, pins the expected
  denial/ask reason, so a fixture fails if the stable reason moves.
- A request's `caller` is only populated on the HTTP transport from the
  `X-Do-Harness-Caller-Id` header (client-supplied — strip/replace it at an
  authenticating gateway in front of the proxy). It never satisfies a grant:
  the shipped fixtures pin that a spoofed caller still denies a protected call.

See `plans/agt-governance-epic.md` for promotion criteria and
`plans/mcp-conformance-epic.md` for the MCP conformance decision and slices.
