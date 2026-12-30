# guardian-proxy: Transport v1 removal and migration

> **Status:** deprecation announced 2026-11-16 — removal target **v1.0.0**
> **Surface:** `guardian-proxy` (`crates/guardian-proxy`)

## What changes

The flat REST tool-call transport (`POST /mcp/tools/call`) predates the MCP
Streamable HTTP surface. Both mediate through the same `ProxyMediator` and the
same fail-closed policy, but keeping two ingress paths keeps two attack
surfaces, two response shapes, and two sets of client bugs alive.

Transport v1 is removed in **v1.0.0**. Until then it stays mounted and every
request announces the removal target:

- response header `deprecation: true`;
- `link: </mcp>; rel="successor-version"` when the binary is built with
  `mcp-surface`;
- one structured log line on the proxy's stderr:
  `{"event":"transport_v1_deprecated","route":"/mcp/tools/call","successor":"/mcp","removal_target":"1.0.0"}`.

The constant is `guardian_proxy::TRANSPORT_V1_REMOVAL_TARGET`, so the header,
the log line, and the docs cannot drift apart.

## Route mapping

| Transport v1 (removed in v1.0.0) | MCP Streamable HTTP |
| --- | --- |
| `POST /mcp/tools/call` with `{"tool": "...", "params": {...}}` | `POST /mcp` with an MCP `tools/call` request |
| governance decision in the response body | governance decision in the MCP response `content` |
| `x-do-harness-governance` response header | unchanged (still emitted) |
| bearer token in `ingress_token` | unchanged |

The body shape is the protocol change: v1 carried a bespoke JSON object, while
`/mcp` speaks JSON-RPC 2.0 and is served only for the modern protocol revision
(`mcp-surface`). A client that already speaks MCP needs no change beyond the
URL.

## Migrating

1. Point the client at `POST /mcp` instead of `POST /mcp/tools/call`.
2. Update the request body to an MCP `tools/call` request.
3. Keep the ingress bearer token and the upstream allowlist exactly as they are;
   mediation, audit, and metrics are shared.
4. Watch the proxy log: any line with `transport_v1_deprecated` is a client you
   have not migrated.

## Removal is a code gate, not a comment

`create_router_with_transport(state, false)` serves 404 for the v1 route while
`/mcp`, `/health`, and `/metrics` stay mounted. `server::tests` pins both
directions: the default router still serves v1, and the removal configuration
returns 404. When v1.0.0 is cut, the default flips to `false` and the removal
test becomes the production behaviour.

## Why not remove it now

The route is the documented ingress for adapters built before `mcp-surface`
existed, and it is exercised by the conformance fixtures. Removing it in a
minor release would break those clients without a migration window; the
deprecation notice, the successor link, and this guide are that window.

## Migrating from code-embedded policy to declarative policy

Before the declarative policy layer, governance lived in Rust: the default
build permitted well-formed calls (stub), and the `agt-governance` build
delegated to the external AGT agent mesh. Policy changes required a Rust
change, a rebuild, and a redeploy. A versioned YAML policy file
(`ProxyConfig.policy_file`) externalizes the same decision surface for review,
test, and shipping alongside application code.

### What changes

- **Startup:** when `policy_file` is set, `ProxyMediator` loads and validates
  the policy before serving; a missing or unparseable file fails mediator
  construction and the proxy serves degraded (`/health` 503, all calls
  denied). With no `policy_file`, the previous code-embedded defaults apply
  unchanged.
- **Decisions:** a loaded policy is evaluated first. Only an explicit policy
  `allow` reaches the governance gate (AGT when `agt-governance` is built,
  the well-formed-params check otherwise); `deny` stops, and `ask` maps to a
  deny (no interactive approval channel exists in the proxy). A call matching
  no rule is denied.
- **Evidence:** every audit record carries the policy file's SHA-256 digest
  (`policy_sha256`), bound into the chain hash, so a ledger proves which
  policy produced each decision.

### Migrating

1. Author a policy file from the schema reference in the crate README; start
   from `crates/guardian-proxy/guardian-policy.example.yaml`.
2. Set `policy_file` in the proxy config to the policy path.
3. Test the policy offline before deploying:
   `guardian-proxy policy test --policy <file> --fixtures <dir>` — fixture
   cases cover allow/deny/ask and exit non-zero on any mismatch.
4. Deploy the policy file alongside the service and ship changes to it like
   any other reviewed artifact; the audit ledger records its digest per
   decision.

Caller-based rules (`caller` patterns) rely on the
`X-Do-Harness-Caller-Id` request header, which is client-supplied on both
transports: run the proxy behind an authenticating gateway that strips
untrusted caller headers. The MCP surface reads the same header as the
deprecated flat route, so caller-specific rules behave identically on both;
a call without the header is unnamed.

## Migrating to request-scoped grants

A policy rule is static: `allow repo.merge_pull_request` describes a tool, not
the pull request an operator approved. Once a deployment mediates a privileged
write, that gap is the whole risk — an approval for `owner/repo` PR #123 at head
SHA `X` says nothing about PR #124, another repository, or a head that moved
after the approval.

### What changes

- **Configuration:** `ProxyConfig.grant_key_file` names a file holding the
  shared HMAC key (at least 32 bytes; surrounding whitespace is trimmed).
  Nothing else about the config changes, and a deployment that protects no tool
  keeps its previous behaviour.
- **Policy:** the policy file may declare `protected_tools`, one entry per
  protected tool pattern, mapping the call's arguments to the grant scope:

  <!-- example: id=guardian_proxy_grant_policy classification=illustrative reason="Protected-tool declaration reference; not executed" -->
  ```yaml
  version: 1
  protected_tools:
    - tool: "repo.merge_pull_request"
      action: "merge"
      principal: "ci-*"
      repository: "repository"
      resource: "number"
      revision: "sha"
      revision_enforcement: "upstream"
  rules:
    - action: allow
      tool: "repo.merge_pull_request"
  ```

- **Request:** the orchestrator or authenticating gateway adds an
  `x-do-harness-grant` header carrying a token it signs with the shared key.
  The token is `v1.<hex payload>.<hex HMAC-SHA256 over "v1.<hex payload>">`; the
  payload is the JSON grant (`principal`, `request_id`, `action`, `repository`,
  `resource`, optional `revision`, `expires_at`). `guardian-proxy grant sign`
  produces one.
- **Decision:** rules are evaluated first, exactly as before. Only an explicit
  `allow` reaches the grant check, which requires the grant's action,
  principal, repository, resource, approved revision and expiry to match the
  call about to be forwarded. A grant can therefore only narrow permission: a
  `deny` or `ask` rule, the governance gate, and the audit gate all still apply.
- **Principal and request:** the protection's `principal` pattern declares which
  verified principals may invoke the tool (default `"*"`), so an approval issued
  to anyone else is `grant principal rejected`. The gateway may also assert the
  request id in `x-do-harness-request-id`; when it does, it must equal the
  grant's `request_id`, because a grant belongs to exactly one request and a
  pair that disagrees is `grant context conflict`. The proxy keeps no grant
  registry: the signature is the authorization, and these two bindings keep a
  valid grant tied to the one request it was issued for.
- **Evidence:** the returned reason is a stable code (`grant missing`,
  `grant malformed`, `grant expired`, `grant context conflict`,
  `grant signature invalid`, `grant scope mismatch: <field>`,
  `grant argument unmapped: <field>`), and every decision records an opaque
  `correlation_id` in the audit record — bound into the chain hash like the
  policy digest, so older logs still verify. The token, the principal, and the
  request id never reach an audit field.
- **Observability:** `GET /health` reports `grants: enforced` when the loaded
  policy protects any tool, and `grants: off` otherwise.

### The trust boundary

The grant is trusted because of its signature, not because of the header. That
only holds while the proxy is reachable through the party that holds the key:
bind it to loopback behind the orchestrator, or set `ingress_token` so the
gateway is the only caller. A client that can reach the proxy directly cannot
mint a grant; it can, at most, replay one for the identical call it was issued
for, inside its expiry — which is precisely the call that was approved.

`X-Do-Harness-Caller-Id` is unchanged and still only a policy attribute: it feeds
`caller` rules, it never establishes a principal, and it cannot satisfy a
protected call's grant. Keep stripping it at the gateway so a client cannot even
claim a caller identity.

### Revision-sensitive writes

A protected tool that maps `revision` must declare
`revision_enforcement: "upstream"`: the upstream has to refuse the mutation when
the revision it is asked to write is no longer the approved one (a conditional
update). A preflight lookup is recognized and rejected at load time, because the
race between the check and the write stays open. When the head moves after the
approval, the proxy forwards the approved revision once and the upstream refuses
it; no mutation happens. A call that arrives with a different revision is denied
before contact (`grant scope mismatch: revision`).

### Enabling

1. Generate a key of at least 32 bytes and mount it where the proxy reads it
   (never in the policy file, which is a reviewed artifact).
2. Set `grant_key_file` in the proxy config.
3. Declare `protected_tools` in the policy and keep an `allow` rule for the
   tool; a protected tool with no matching rule is already denied.
4. Have the orchestrator sign a grant per approved request and send it in
   `x-do-harness-grant`, with an expiry short enough that a replayed token is
   worthless.
5. Check `/health` — `grants: enforced` — and exercise both transports: the MCP
   surface and the deprecated flat route read the same header and share one
   decision path.

### Disabling

Remove `protected_tools` from the policy **and** `grant_key_file` from the
config. Both are required: protection without a key could never verify a grant,
and a key with nothing protected would silently do nothing, so startup refuses
either half. Removing only the policy entry leaves `grant_key_file` set, which
fails closed with a configuration error rather than running unprotected by
accident. A deployment with neither field behaves exactly as it did before
grants existed.

Alternatively, keep protection but deny every protected call: a `deny` rule
placed before the tool's `allow` rule wins over any grant, and needs no
configuration change.
