# Dependency checkpoints (dated)

> **Status:** active — reviewed at each checkpoint, not on every push
> **Recorded:** `plans/` · **Issues:** #568

Three supply-chain items depend on dates, not on a code change. They are
tracked here so a date passing is visible in the repository rather than only in
an open issue. A checkpoint that arrives with no decision is a failure of this
record, not a deferral.

## Checkpoints

| Date | Action | Evidence / command | Outcome recorded in |
| --- | --- | --- | --- |
| 2027-02-15 | Re-run the AGT GA watch and decide: migrate to `agentmesh` **or** remove the `agt-governance` feature (keeping fail-closed `guardian-proxy` mediation) | `bash scripts/check-agt-ga.sh`; `.github/workflows/agt-ga-watch.yml` runs it monthly and opens an issue only on `VERDICT=GA` | `plans/agt-governance-epic.md`, this table |
| 2027-02-15 | If neither path is possible, re-date the `RUSTSEC-2024-0449` ignore **with a reason**; never let it expire silently | `deny.toml` comment + `.cargo/audit.toml` comment | `plans/serde-yaml-migration.md`, `deny.toml`, `.cargo/audit.toml` |
| 2027-03-25 | Hard expiry recorded for `RUSTSEC-2024-0449` in `deny.toml`; the migration must have landed or the ignore must have been re-dated at the 2027-02-15 checkpoint | `cargo deny check advisories` | `deny.toml` |
| 2027-03-25 | Retire `RUSTSEC-2026-0543` (`chrono` unmaintained, disclosed 2026-09-14) by upgrading `rmcp` to a release that drops chrono; otherwise re-date the ignore with a reason | `cargo audit` / `cargo deny check advisories`; `cargo tree --all-features -i chrono` | `deny.toml`, `.cargo/audit.toml` |
| 2027-02-15 | Retire `RUSTSEC-2026-0620` (`curve25519-dalek` 4.1.3 AVX-512 arithmetic bug, disclosed 2026-11-29) with the `chore-agt-promotion` migration; the fix (>=5.1.0) is unreachable through the pinned `agent-governance` 3.2.2 | `cargo audit` / `cargo deny check advisories`; `cargo tree --all-features -i curve25519-dalek` | `deny.toml`, `plans/agt-governance-epic.md` |
| 2027-02-15 | Retire `RUSTSEC-2026-0649` / `RUSTSEC-2026-0650` / `RUSTSEC-2026-0659` (`serde_json` 1.0.149: `RawValue`-from-`Map` validation skip, a stack overflow on crafted `$serde_json::private::RawValue` payloads, and a non-UTF-8 error message from a direct bool-keyed map deserialization, all disclosed 2026-12-06, fix >= 1.0.156) with the `chore-agt-promotion` migration; the fix is unreachable while `agent-governance` 3.2.2 pins `serde_json` exactly | `cargo audit` / `cargo deny check advisories`; `cargo update -p serde_json --precise 1.0.156` refuses with the pin named | `deny.toml`, `.cargo/audit.toml`, `plans/invariants.json` |
| Monthly (already automated) | Confirm the vendored libSQL fork's advisory watch still runs and covers `vendor/libsql` (`do-harness-libsql`) | `.github/workflows/scheduled.yml` audit/`cargo deny` jobs; `plans/libsql-distribution.md` | `plans/libsql-distribution.md` |
| 2027-08-02 | macOS 15 hosted images begin deprecation and retire 2027-11-29, arm64 and Intel alike: move every Darwin `os:` and `runs-on:` label to the then-supported image (`macos-26`/`macos-latest`), and decide whether `x86_64-apple-darwin` stays a published target now that the cross-built slice is the only way to produce it | `gh api repos/actions/runner-images/issues/15456 --jq .title`; `grep -n 'macos' .github/workflows/release.yml .github/workflows/verify.yml` | `.github/workflows/release.yml`, `.github/workflows/verify.yml`, this table |

## Current state (2026-11-16)

- Workspace pins `agent-governance = "=3.2.2"`, retired upstream in favour of
  `agentmesh`. Latest live release at the 2026-10-14 review: `agentmesh` 4.0.0,
  still Public Preview (`VERDICT=NOT_GA`).
- Migrating is a breaking API change (`serde_yaml` → `agentmesh::policy_data`)
  and is gated by `chore-agt-promotion` in `plans/agt-governance-epic.md`,
  currently `hold`.
- `RUSTSEC-2024-0449` (`unsafe-libyaml` via `serde_yaml` 0.9) is unmaintained,
  not a reported vulnerability; it is ignored in `deny.toml` with the
  2027-03-25 revisit date and in `.cargo/audit.toml` (this repository only).
- The vendored libSQL fork is covered by the scheduled audit job; no separate
  action is pending.
- `RUSTSEC-2026-0543` (`chrono` 0.4.45 unmaintained, advisory 2026-09-14) is
  ignored for the same reason class: it is reachable only through `rmcp`'s
  `schemars` support in guardian-proxy's optional `mcp-surface` feature, and no
  default build links it. The ignore carries its own reason in `deny.toml` and
  `.cargo/audit.toml`, so a bare expiry cannot outlive the rationale.
- `RUSTSEC-2026-0620` (`curve25519-dalek` 4.1.3 scalar-multiplication
  arithmetic bug in the AVX-512 backend, advisory 2026-11-29) is ignored as
  upgrade-blocked, not as harmless: the only path is guardian-proxy's optional
  `agt-governance` feature through `agent-governance` = "=3.2.2", whose
  `ed25519-dalek` 2.x requires curve25519-dalek ^4, so the >=5.1.0 fix cannot
  be taken until the AGT SDK migrates to `agentmesh`. Retirement is bound to
  the `chore-agt-promotion` gate at the 2027-02-15 checkpoint.

## Disposition log

| Date | Advisory | Disposition | Evidence |
| --- | --- | --- | --- |
| 2026-11-30 | `RUSTSEC-2026-0097`, `RUSTSEC-2024-0449`, `RUSTSEC-2026-0543`, `RUSTSEC-2026-0620` | Moved from a hardcoded `--ignore` list in the shipped `do-harness helpers audit` helper to this repository's `.cargo/audit.toml`. The helper now passes only `--deny warnings`, so an adopting project without its own file gets the plain advisory verdict; `deny.toml` keeps the parallel cargo-deny list. No advisory is retired. | `cargo audit --deny warnings` green at the repo root, red in a subdirectory and in an unrelated fixture (`crates/do-harness/tests/audit_recovery.rs`) |

## Escalation

If the 2027-02-15 checkpoint cannot reach a decision, extend the ignore with a
new dated reason **in the same commit** that records why migration and removal
were both rejected. An undated ignore or a silently expired one is a red
supply-chain state, not a warning.
