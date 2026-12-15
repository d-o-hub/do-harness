# Threat model: guardian-proxy

`crates/guardian-proxy` is an optional, off-by-default HTTP sidecar that
mediates tool calls. This model covers its HTTP surface and audit log.

## Assets

- **Decision integrity** — an allow must never be a fail-open error.
- **Audit chain** — the JSONL log must be tamper-evident.
- **Upstream reachability** — the proxy must not become an SSRF pivot.
- **Local resources** — request/response bodies and timeouts must be bounded.

## Trust boundaries

1. Caller → proxy (`POST /mcp/tools/call` legacy flat route and `POST /mcp`
   MCP Streamable HTTP when `mcp-surface` is enabled): untrusted JSON body and
   headers.
2. Proxy → upstream (`ProxyConfig.upstream`): operator-configured, must pass
   the SSRF policy at construction.
3. Proxy → audit file: local filesystem, possibly multiple processes.
4. Operator → `/metrics`: observability data may reveal tool names.

## Threats and mitigations

| Threat | Mitigation | Evidence |
|---|---|---|
| SSRF to cloud metadata | Link-local, cloud-metadata aliases, and RFC 6598 shared-address space (`100.64.0.0/10`, which hosts Alibaba Cloud metadata at `100.100.100.200`) are always rejected, whatever the opt-in; loopback/private need `allow_private_upstreams`; optional exact-host allowlist | `is_always_denied` in `crates/guardian-proxy/src/proxy.rs` |
| Fail-open on mediation error | Only an explicit `Allow` is forwarded; policy/runtime errors map to 403 | `tool_call_handler`, `ProxyMediator::decide` |
| Unauthenticated ingress (any local process, or a port-forwarded client) | Optional `ingress_token` bearer check applied by one layer to the mediation routes before mediation, audit, and the `rmcp` transport | `require_ingress_auth`, `AppState::ingress_authorized`, `server/tests/auth.rs` |
| Governance unavailability hidden | Mediator init failure serves a degraded router: `/health` 503, all calls denied | `AppState::degraded`, `create_router_degraded` |
| Stub mistaken for enforcement | Startup banner, `X-Do-Harness-Governance: enforced\|stub` header, `stub_decisions` counter | `main.rs`, `server.rs`, `metrics.rs` |
| Oversized request/response DoS | 1 MiB ingress limit (`DefaultBodyLimit`) and bounded upstream reads | `server.rs` |
| Hung upstream pins a task | 30s `reqwest` client timeout | `state.rs` |
| Audit chain forked across processes | Exclusive advisory file lock held across the backwards tail read, sequence allocation, append and `fsync` | `audit_log.rs` (`fs2` lock, `tail::read_tail`) |
| Stalled audit append pins allowed and denied calls | One finite deadline (`AUDIT_DEADLINE`) covers admission, the file lock, the append and its `fsync`; at most `AUDIT_MAX_IN_FLIGHT` appends are outstanding per log, and a worker keeps its slot until it actually exits; an unconfirmed append is never retried and never treated as permission | `audit_gate::record_audit`, `AuditLog::append_within`, `server/tests/audit_stall.rs` |
| Audit append failure silent | Best-effort append never changes the decision, but failures raise a stderr alert and increment `audit_write_failures` | `record_audit` |
| Metrics disclosure | Optional bearer token via `metrics_token`; bind loopback in the example config | `metrics_handler`, example config |
| DNS rebinding / cross-origin browser abuse (MCP) | `Host` is restricted to loopback by default; `Origin` is validated against `allowed_origins` (loopback defaults; requests without `Origin` pass) | rmcp `StreamableHttpServerConfig`, `ProxyConfig.allowed_origins` |
| Header/body divergence (routing vs execution) | SEP-2243 `Mcp-Method`/`Mcp-Name` headers are validated against the body; a duplicated routing header or a header/body mismatch is rejected with `-32020` before mediation | rmcp `transport/common/mcp_headers.rs`, `mcp/tests/security.rs` |
| Protocol version confusion | Only `2026-07-28` is served; unsupported versions get `-32022` with the supported list and header/body version mismatches are rejected | `McpIngress::supported_protocol_versions`, `mcp/tests/security.rs` |
| Tool side effects before policy (MCP) | `tools/call` runs decide → audit → metrics and forwards only on `Allow`; denials return a caller-visible tool error and never reach upstream | `McpIngress::call_tool`, `mcp/tests.rs` |
| Oversized or batched MCP payloads | The Streamable HTTP endpoint caps bodies at 1 MiB and accepts one JSON-RPC message per POST | `StreamableHttpServerConfig::with_max_request_body_bytes`, `tests/mcp_conformance.rs` |

## Residual risks

- Inbound HTTP is plain by default: deploy behind a TLS terminator or bind to
  loopback when remote clients are untrusted.
- The SSRF check is syntactic host matching, not DNS resolution; a hostname
  that resolves to a private address is not detected. `upstream_allowlist`
  mitigates by pinning known hosts.
- The advisory file lock protects cooperation between proxy instances; a local
  attacker with write access to the audit file is outside this model (the hash
  chain detects tampering on the next read).
- The append path decodes only the bytes of the final record, so it cannot see
  a malformed UTF-8 byte earlier in the file, which the whole-file decode in
  `AuditLog::open`/`verify` does detect. Anchoring an append and verifying the
  log are deliberately different reads: the tail read only positions the write,
  and `verify` remains the authority on the file's contents.
- A timed-out append may still land after the caller was answered: the record
  says the policy decision was taken, not that the tool call ran, and a later
  successful append must not be read as this call's receipt.
- A blocking filesystem call cannot be aborted, so a worker stalled inside one
  keeps its slot (`AUDIT_MAX_IN_FLIGHT`) and process shutdown waits for it.
  Recovery is bounded per caller, not per thread: callers stop waiting at the
  deadline, and the log resumes with the chain intact once the syscall returns.
- The `AgentMeshClient` (pre-GA AGT) exposes a boolean allow today; the typed
  error channel exists so a future error surface can be denied explicitly.
- The mediation ingress is open unless `ingress_token` is set (the loopback
  default), and `/health` is always unauthenticated; bind loopback and
  terminate TLS in front of any remote deployment.
- An empty `allowed_origins` disables Origin validation; the loopback default
  is intentional, and non-browser clients that omit `Origin` always pass.
- `Mcp-Param-*` mirror headers required by `x-mcp-header` tool schemas are not
  forwarded; tools that demand them fail closed at the upstream and surface as
  a JSON-RPC error.
- SSE upstream responses are scanned for the final JSON-RPC message, not
  streamed, so intermediate notifications are dropped (the result is kept).
