Markdown-only change to `plans/open-work.md`, opened mainly to exercise the docs-only CI rule added in #704.

- Moves #702, #703 and #704 into "Recently closed".
- Adds a queue row for the guardian-proxy residuals from the review that were deliberately not fixed because each changes a documented contract and needs a decision: a failed audit write still lets an allowed call through; caller identity comes from a client-supplied header; client errors echo upstream detail; the audit log has no rotation and records parameters unredacted.

## What this PR should show in CI
Every changed file is Markdown under `plans/`, so the `changes` job should report `heavy=false`:
- `msrv`, `windows-tests`, `windows` and `selection-portability` are **skipped**;
- `source-distribution` and `verify` still run (the Linux job runs the docs sensors and the full test suite);
- `pr-required` still **passes**, logging "skipped for a docs-only change" for the four gated jobs.

If `pr-required` fails here, the skip handling in `verify.yml` needs a fix.

## Verification
Local docs sensors pass (`docs-sync`, `docs-examples`, `docs-links`, `docs-pins`, `repo-links`, `commitlint`, `contract-first`, `artifact-versions`). The CI behaviour above is verified in this PR's own checks.
