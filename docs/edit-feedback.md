# Edit feedback pilot (#755 and #754)

## Decision

Keep the existing native LOC check and use it manually at a logical edit
boundary. All three historical cases already fail it. The optional hook found
no extra violations over direct execution, repeated the same warning on an
unrelated edit and added a wait. No policy change, new sensor, automatic
installation or approval is proposed. Owner approval for adoption is pending.

## Offline replay

From the repository root, build with `cargo build --locked -p do-harness`.
Run `node benchmarks/edit-feedback/replay.mjs target/debug/do-harness --history`
with Node 24, Git and local history. Use the .exe path on Windows. Omit
`--history` for a shallow checkout. Git supplies only source bytes, never
commands or historical configuration. The harness and test policy are current.
The fixture creates disposable repositories and removes them after the run.

| Source | Parent | Fix | Production file | Before → after |
| --- | --- | --- | --- | --- |
| PR #629 | 1143d09 | 8ab0569 | crates/do-harness/src/cli/actions.rs | 535 → 428 |
| PR #787 | reconstructed | 734aba9 | crates/do-harness/src/hook_script.rs | 506 → 215 |
| PR #17 | 3ab3102 | e651a35 | crates/do-harness/src/main.rs | 505 → 451 |

The author of PR #629 explicitly confirms the failure. The same maintainer
reports the independent 506-line violation and split in PR #787. The oversized
intermediate file was never committed. The fixture reverses the extraction
using the pinned test body without its two-line file header, restoring the
inline module shape of 6c6faf9. It checks both reported lengths. PR #17 crossed the documented
500-line invariant in a separate change. Its next revision removed code,
including evidence functionality. This is a boundary replay, not proof that
the author intended a LOC repair. Only the first two have explicit confirmation.
The full fix hashes are pinned in replay.mjs. Neither a retry nor another
file from the same edit counts as an independent finding.

All three oversized files failed and all corrected controls passed with the native command, the
hook and the selected feedback set. Four exactly 500-line controls passed.
Incremental detection was zero. A 501-line file, an identical rewrite, an
unrelated README edit while the violation remained, a rename with shell
metacharacters, deletion and a new 502-line file complete each sequence.
The fixtures use explicit LOC roots and extensions for Rust, Go, TypeScript
and plain text. They exercise source discovery without compiling the inputs.

## Timing

One Linux x86-64 run on f0deb64 with a debug binary, Node 24.19.0 and four
seven-edit sequences. Times are milliseconds. The commit comparison runs
the LOC portion of pre-commit via `verify --only loc` once per sequence.
Every route ends with this same check. Counts include those four final runs.
First failure is the mean from sequence start. Edit latency includes the
file operation and any synchronous observation. Wall time sums all four
sequences excluding setup. The hook row uses a scripted event dispatcher
and the real CLI. It excludes client startup and provider time.

| Route | Runs | Failing runs | First failure | Edit p50 | Edit p95 | Wall |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Commit only | 4 | 4 | 6306 | 0.02 | 0.06 | 25224 |
| Direct | 32 | 24 | 64 | 22.89 | 43.07 | 23877 |
| Hook | 32 | 24 | 199 | 97.62 | 124.04 | 26075 |

Each early route saw 20 failing observations, including 12 repeat reports
on unchanged violations. All eight clean observations passed. The hook
added about 75 ms at the median. Debug verification time varied enough to
reverse the wall-time ordering of two routes. These fixed traces measure
neither saved human rework nor token savings. A second run during concurrent
compilation had identical detection counts and median direct and hook edit
latencies of 98 and 119 ms respectively. The ordering of time to first failure
reversed under load (279 ms direct, 259 ms hooked).

## Optional client smoke test

Tested on Linux with Pi 1.12.0 and Oh My Pi 19.9.1. Pi's packaged
`docs/extensions.md` describes `tool_result` as “Fired after tool execution
finishes”. [Oh My Pi's pinned extension guide](https://github.com/can1357/oh-my-pi/blob/v19.9.1/docs/extensions.md)
calls it “post-exec” and documents provider `streamSimple`. Both versions
accepted `-e` and delivered the scripted write. The smoke test checks the
actual 501-line file and the bounded failure diagnostic. No remote model is
needed. The test provider issues a write and belongs only in scratch space.

For an isolated reproduction install `@earendil-works/pi-coding-agent@1.12.0`
and `@oh-my-pi/pi-coding-agent@19.9.1` in a temporary prefix. Supply the
absolute path to that prefix's node_modules and Bun 1.5.0 as the last two
arguments to `node benchmarks/edit-feedback/hosts.mjs target/debug/do-harness MODULES BUN`.
This optional test starts real clients with disposable homes. Client offline
flags do not guarantee network isolation. The ordinary replay needs neither
client nor npm dependencies.

For a trusted session explicitly load only `-e /absolute/path/extension.mjs`
with either pinned client. Keep feedback.mjs and paths.mjs beside it outside
untrusted trees. Set LOC_BIN to an absolute trusted executable, LOC_ROOT to the exact
working directory and LOC_LOCK to an unused directory name under a private
existing parent outside the checkout. Use one lock per worktree. Only opt in
after checking that feedback declares the standard `do-harness loc --strict`
sensor and that its scope is cheap. Use an unprivileged, credential-free
environment. The wrapper invokes only that native query with JSON output.
It never dispatches repository argv, interpolates event paths or records
evidence. The full feedback set here also includes check and clippy.

Successful write/edit events arriving within 75 ms share a scan. Concurrent
scans defer with “busy”. After a hard interruption confirm no scan is alive
before removing a leftover empty lock directory. A later event rescans.
The wrapper caps output at 512 KiB per stream and runtime at two seconds.
“observed” describes only that scan. Missing diagnostics, failed loading,
client overrides, timeout, malformed output, busy and unsupported events
all require manual fallback. No delivery is claimed for shell writes,
other tools or bypasses. Codex, other clients, Windows and macOS remain
untested. The failure and override matrix uses a fake host, separate from
the two observed write routes. This recipe cannot block an action.

## Manual fallback and evidence

Review the policy, inspect `do-harness revalidate --set feedback --changed`
and run `do-harness verify --set feedback --changed` or the cheap native
`do-harness loc --strict` directly. Revalidation only advises. The replay
compares selection and next checks (#727, 2d47643) and requires full scope
for incomplete inventory. #745 added diagnostics in 93f5039. A tracked
symlink could also invalidate a sensor identity (0fa0cce). Matching top-level
fingerprints alone cannot establish freshness. No result cache is used.

Leave Git hooks and CI independent. Always require current
`do-harness verify --set verification --strict` and green
`do-harness status --set verification` for completion.
