Follow-up to #702/#703: the connect-time address check for hostnames, plus three housekeeping items from the same review.

## Connect-time private-address check (guardian-proxy)
`validate_upstream` only judges the configured *text*, so a hostname that resolves to a metadata or private address (for example `http://api.example.com` with an A record of `169.254.169.254`) passed it. The upstream client now resolves through a guarded resolver (`reqwest::dns::Resolve`) that vets every address a name resolves to:
- link-local, cloud-metadata and shared-address (`100.64.0.0/10`) answers are always refused;
- loopback/private answers are refused unless `allow_private_upstreams` is set;
- one bad address rejects the **whole** answer, so a name cannot steer the client onto a different address by mixing good and bad records;
- the vetted addresses are the ones dialled, so a second resolution cannot swap them (no rebinding window);
- it reuses the same range predicates as the startup check, on the normalized address, so an IPv4-mapped IPv6 answer is judged as the IPv4 it dials.

Both forwarding paths (`/mcp/tools/call` and `/mcp`) use the one client, so both are covered. A refused connection surfaces as the existing `502` / upstream-unreachable error with a message naming the offending address.

Known limits, also in the README:
- IP-literal upstreams skip DNS and stay covered by the startup check.
- If `HTTP(S)_PROXY` is set in the environment, reqwest hands the hostname to the proxy and resolution happens there, outside this guard. I did not change proxy behaviour, since that could break deployments that need an egress proxy.

## Housekeeping
- **`plans/open-work.md`**: #695 moves to "Recently closed" (fixed by #701); the date is refreshed.
- **`AGENTS.md`** (version 0.4.0 → 0.4.1, required by the guide-version sensor): drops the retired `dsh-bundle` job name and lists the jobs that exist (`source-distribution`, `msrv`, sharded `windows-tests`, `windows`, `selection-portability`, aggregated by `pr-required`).
- **Docs-only CI runs**: a new `changes` job treats a PR as docs-only **only** when every changed file is Markdown under `docs/` or `plans/`, or a root-level file (`README.md`, `LICENSE`, ...). Then `msrv`, `windows-tests`, `windows` and `selection-portability` are skipped. The Linux `verify` job still runs the docs sensors and the full test suite. It fails closed: any other path (including `.json` under `plans/` and templates under `crates/`), an empty diff, a git error, or a non-PR event runs everything. `pr-required` accepts a skip for those four jobs only when the classifier said docs-only, and fails if `changes` itself did not succeed.

## Verification
- `cargo test -p guardian-proxy --locked` and with `--features mcp-surface`, plus `cargo clippy --all-targets -D warnings` in both configurations: pass.
- New tests: address-range table (metadata/shared denied even with the opt-in; private needs it; public passes; IPv4-mapped), mixed and empty DNS answers rejected, and a real client against a local listener: `localhost` is refused **and the listener sees no connection**; with the opt-in the same request succeeds.
- `actionlint` and `yamllint` pass on `verify.yml`; the repo sensors for workflows (`action-pins`, `workflow-shell`, `ci-concurrency-guardrails`, `ci-workflow-costs`), `contract-first`, `artifact-versions`, `docs-*`, `loc` and `fmt` pass, as do the `action_pins`, `ci_parity`, `canonical_freshness`, `adoption_contracts` and `ci_explain*` test targets. `markdownlint` reports a warning because the tool is not installed locally; it warns identically on the unmodified tree.
- The path rule was checked locally against representative file lists (docs-only, mixed, `plans/*.json`, template markdown, `docs/../` tricks).
- **Not verified end to end:** this PR edits the workflow, so it is itself a full run and does not exercise the skip path. The first docs-only PR after merge will; if `pr-required` misbehaves there, it fails closed (red), not green.

## Compatibility
- No public API change in `guardian-proxy` (it is `publish = false`); the added `ProxyMediator::allow_private_upstreams()` is a new accessor.
- Behaviour change: an upstream hostname that resolves to a private/loopback address now fails to connect unless `allow_private_upstreams = true`. Hostname upstreams that previously worked only because the check was textual will need that setting (or an IP-literal/allowlisted public name).
