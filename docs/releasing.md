# Releasing

Releases are cut from `main` by tagging a commit whose
`[workspace.package].version` is that tag: the tag must equal the version, and the
preflight fails otherwise. In the ordinary case the tag is created *for* you —
`auto-release.yml` derives the next version from the conventional commits, opens a
release pull request, and tags it once that pull request is merged (see "Cutting a
release"). Nothing publishes unless the tagged commit passes the full release set
(verification plus `coverage` and `powerset`) and every build target dogfoods green.

## One-time setup

- **Enable release immutability** (repository **Settings → General → Releases →
  *Enable release immutability***). It is a repository toggle with no REST field,
  so it cannot be set from CI, and it applies to **future** releases only —
  `v0.1.2` and earlier stay mutable. With it on, publishing locks the release
  assets and the associated tag, and GitHub mints a **release attestation**
  (`gh release verify <tag>`, see "Verifying a download"). The workflow needs no
  change: `gh release create` with assets already creates a draft, uploads every
  asset, and only then publishes, which is the sequence the immutability guidance
  asks for.
- **crates.io publishes through Trusted Publishing (OIDC); there is no publish
  secret.** Each published crate — `do-harness-libsql`, `do-harness-types`,
  `do-harness-db`, `do-harness` — needs a GitHub publisher with repository
  `d-o-hub/do-harness` and workflow filename `release.yml`, under the crate's
  **Settings → Trusted Publishing** page on <https://crates.io>. Leave
  *environment* empty: the `publish` job declares none, and an environment
  recorded here but absent from the job fails the exchange. All four crates are
  configured, verified on 2026-11-11 through the crates.io trusted-publishing
  API; the three workspace crates also published through the `v0.4.3` release
  run, and `do-harness-libsql` through the `v0.4.5` run — see the next item. The
  job takes
  `id-token: write`, exchanges its OIDC token with
  `rust-lang/crates-io-auth-action`, and passes the short-lived token to
  `cargo publish` through `CARGO_REGISTRY_TOKEN` for that step only. The
  exchange is repository-scoped and runs before the per-crate skip probe, so a
  missing publisher does **not** fail at the exchange: the crate is skipped
  while its version is current and fails only when it must upload a new one.
  Adding a crate is a one-time bootstrap plus trust setup; the full sequence is
  under "Adding a publishable crate" below.
- **`do-harness-libsql` has a trusted publisher, first exercised by `0.9.31`.**
  The fork `0.9.30` was published manually on 2026-10-15 because OIDC cannot
  create a name. Its publisher — repository `d-o-hub/do-harness`, workflow
  `release.yml`, no environment — was recorded the same day and is listed by the
  crates.io trusted-publishing API (config id 25968, verified 2026-11-11 with
  `GET https://crates.io/api/v1/trusted_publishing/github_configs?crate=<name>`
  and an authenticated token). `0.9.31` contains no source change over `0.9.30`;
  the `v0.4.5` release run `43270254771` (sha `6dfdb33`) published it through
  that publisher on 2026-11-12, and crates.io records `trustpub_data` naming
  this repository, the workflow and the run. If a fresh name ever needs the same
  bootstrap, publish once with
  `cargo publish --locked --manifest-path vendor/libsql/Cargo.toml --no-default-features --features core`,
  then configure trust.
- npm Trusted Publisher setup is per existing package. If a package has not
  been published yet, perform a one-time authenticated bootstrap publish first;
  npm exposes its **Settings → Trusted Publisher** page only afterward.
- **Windows ships through GitHub Releases, not an npm platform package.**
  `do-harness-win32-x64` is rejected by npm's registry name screening (HTTP
  403, "Package name triggered spam detection"), so no Windows package exists
  on npm. The wrapper therefore downloads the release binary on first run:
  the shim fetches `do-harness-v<version>-x86_64-pc-windows-msvc.zip` and
  `checksums.txt` from the matching release, verifies the zip's SHA-256
  (fails closed on a mismatch or a missing entry), and caches the extracted
  `do-harness.exe` under `%LOCALAPPDATA%\do-harness`; there is no
  `postinstall` script. `integrations/npm/lib/platform.js` records the
  unavailable package so the shim can distinguish this case and still fall
  back to release guidance when the fetch is disabled
  (`DO_HARNESS_NO_DOWNLOAD=1`) or fails. The meta package is still published:
  its Windows pin is inert elsewhere (npm filters an `optionalDependency` by
  `os`/`cpu` before fetching) and a Windows `npm install` succeeds silently,
  leaving the shim to download or print the actionable error. Revisit only if
  npm clears the name; a coordinated rename is the fallback.
- **Bootstrap is done for `do-harness` (2026-09-17).** A package must exist
  before npm exposes its Trusted Publisher, and OIDC cannot create a new name,
  so the first publish of any *new* package needs one authenticated publish.
  Bootstrap publish first, then configure its Trusted Publisher:
  `do-harness@0.1.1` was bootstrapped and configured with
  `npm trust github do-harness --file release.yml --repo d-o-hub/do-harness
  --allow-publish`, so every later release publishes through OIDC. Before that
  bootstrap the CI job failed with `404 Not Found - PUT
  https://registry.npmjs.org/<pkg>` — npm's answer when no trust relationship
  exists for the name, not an authentication error. Do not read that 404 as a
  broken OIDC setup. On a 2FA account the bootstrap takes a one-time password:
  `scripts/publish-npm.sh --dist <dir> --otp <code>` (the code is passed to npm
  as `--otp` and never logged). The browser flow
  (`npm publish --auth-type=web`) also works — it prints
  `https://www.npmjs.com/auth/cli/<uuid>` — but the approval URL expires
  quickly, so prefer `--otp` for a scripted bootstrap.
- **Repeat this for every new package name** (e.g. if the Windows name is ever
  cleared): bootstrap-publish it, then
  `npm trust github <pkg> --file release.yml --repo d-o-hub/do-harness
  --allow-publish`. `npm trust` requires an interactive 2FA challenge and
  writes `createPackage` + `createStagedPackage`; `npm trust list <pkg>`
  verifies what the registry holds.
- **A trusted publisher created after 2026-09-03 allows `npm stage publish`
  only unless direct publishing was granted.** npm's docs: configurations from
  before that date keep their old behaviour, configurations after it default to
  staged publishing, and "Allowed actions" must additionally permit
  `npm publish`. A release therefore fails with
  `403 Forbidden - PUT https://registry.npmjs.org/<pkg> - OIDC permission
  denied for this action` — which reads like a credential problem but is a
  missing permission on the action — until each package's connection is granted
  direct publishing (`npm trust github <pkg> --file release.yml --repo
  d-o-hub/do-harness --allow-publish`, or the package's **Trusted publishing →
  Allowed actions** setting). The grant is per package name and takes an
  interactive 2FA challenge. Measured on the v0.1.2 tag for all five published
  packages.
- **A tag run executes the workflow file from the tagged commit; a dispatched
  recovery executes the file from `main` and the payload from the tag.** A
  `release.yml` fix therefore applies to an already-pushed tag without moving it:
  `gh workflow run release.yml -f tag=<tag>` runs the fixed file against the
  tagged commit, reusing an existing immutable Release and skipping crates.io and
  npm versions that are already published. `gh run rerun` cannot do this — it
  replays the old file identically.
  A fix that lives in the *tagged tree* is different: the preflight verifies that
  exact commit, so a source fix merged only to `main` keeps failing every
  dispatched run (the v0.7.0 preflight failed this way — a coverage-sensor litter
  failure in tagged code that no `verification` run on `main` could see). That is
  a deterministic payload failure: land the fix and release the next patch
  instead of re-cutting, and record the incident in
  `plans/release-reliability.md`. Re-cutting (delete, re-create on the fixed
  commit, push) stays the remedy only for a tag that has not published anything
  yet; once crates.io, npm, or an immutable Release exists, a published version
  cannot be replaced, only followed by a new one.
- Trusted publishing requires Node >= 22.14.0 and npm >= 11.5.1; the release
  job pins Node 24 and checks both versions. npm generates provenance
  automatically for these public GitHub Actions publishes. After a successful
  migration, revoke unused publish tokens and enable npm's **require
  two-factor authentication and disallow tokens** setting.
  See [`docs/provenance-trust-model.md`](provenance-trust-model.md) for the exact
  trust boundaries and claims proven by provenance artifacts.
- **`actions/setup-node` exports a fake credential, and it silently defeats
  OIDC.** With `registry-url` set, the action always runs
  `core.exportVariable('NODE_AUTH_TOKEN', process.env.NODE_AUTH_TOKEN || 'XXXXX-XXXXX-XXXXX-XXXXX')`
  and writes `//registry.npmjs.org/:_authToken=${NODE_AUTH_TOKEN}` into a temp
  `.npmrc`. Any publisher that reads `NODE_AUTH_TOKEN` and branches on it being
  non-empty sees that placeholder, takes the token path, and never reaches the
  OIDC exchange — while also sending the literal string to the registry as
  Bearer auth (`401 Unauthorized`). `scripts/publish-npm.sh` therefore treats
  this exact value as unset *and* clears it, so the temp `.npmrc` interpolates
  empty. `check-npm-sequence.sh` enforces both halves. Do not "fix" a 401 here
  by setting a token: a token in a job holding `id-token: write` is the defect.
- For `cargo binstall` support, no extra setup is needed: the CLI manifest
  declares `[package.metadata.binstall]`, and the release assets match the
  cargo-binstall defaults (`do-harness-v<version>-<target>.tar.gz` containing
  `do-harness-v<version>-<target>/do-harness`). QuickInstall is disabled on
  supply-chain grounds; `compile` remains as the last-resort strategy.

## Cutting a release

The ordinary path is automatic. A push to `main` first runs the strict ordinary
`main` signal set; the scheduled and final release gates add coverage and the
feature-powerset checks. Only the successful workflow run for the exact current
`main` commit can start `auto-release.yml`.
After at least three release-worthy commits since the last published release,
it derives the next version from the conventional commits and opens — or refreshes — a
`chore(release): vX.Y.Z` pull request that applies it. A maintainer may dispatch
the workflow with `force=true` to release a smaller batch, but the exact main
commit must still have a successful main gate.

The bump pull request is opened by `github-actions[bot]`, so GitHub queues its
`pull_request` workflows as `action_required` until a maintainer approves them:
the pull request then shows `BLOCKED` with no failing check. Approve them with
`bash scripts/approve-release-runs.sh --branch release/vX.Y.Z` (`--dry-run` prints
the plan). It approves only held runs on the current head of a `release/*`
branch, only for the `verify` and `semver` workflows, and only when the triggering
actor is `github-actions[bot]`; any other held run is the human review that gate
exists for, and is reported rather than approved.

Refreshing means the branch *and the body* are brought up to date (the body carries
the derived version, the bump class, the basis tag, and the commit count, so it must
not age), and any open automation-owned `release/v<major>.<minor>.<patch>` pull
request that no longer matches the current derivation is closed with a comment
naming the surviving proposal. The sweep matches that full shape only, so a
differently-shaped human branch (`release/v2-docs`) is never touched; a branch named
exactly like a derivation (`release/v1.2.3`) is treated as the workflow's own,
because that ref is the one it force-pushes and deletes itself. Merging that pull
request puts the version on `main`; the next successful main gate's `ship` job
dispatches a candidate release, and `release.yml` creates the tag only after
strict preflight and every native build pass. Two paths stay deliberate: the
override, when the derived version is not the one you want, and the recovery,
when a release fails halfway.

`do-harness release` is the single source of truth for the derivation and the
bump. `status` reports it, `next` emits it as JSON, `eligible` applies the batch
threshold, and `prepare <version>` applies it to everything the `[release]` table
declares — the workspace version, the intra-workspace requirement pins in the
member manifests, the npm manifests, the SDK version files, the install snippets,
the lock, and the man page. `auto-release.yml` runs these same commands, so the
gate exercises the commit it is about to release.

`release self-test` is the control: fast and hermetic — no network, no real cargo,
and no scratch checkout that a release would ship from — it covers the bump table,
the rename hold, the pending-release gate, the batch threshold, the managed
surfaces (with the vendored `libsql` alias asserted untouched), the declared lock
and man steps, and every refusal class. It runs in this repository and in an
adopter's, which is the reason the rule lives in the binary rather than in a
script. The real-path assertion `cargo metadata --locked` used to sit in a scratch
`git worktree`; it now happens where it matters, because the release pull request
`prepare` opens is gated by the ordinary suite, so a stale lock fails the release
before the tag. Version strings are validated as plain `MAJOR.MINOR.PATCH` before
they can reach a manifest — this pipeline does not publish pre-release or build
metadata — the git ref is validated before use, and a `git log` failure fails the
run instead of being reported as a zero-commit range. The derivation is hermetic — it never reads the network — so
the one fact it cannot compute for itself arrives as an input: `--published
<tag[,tag]>` names the tags that have a published release, and a basis tag missing
from that list derives `bump=pending-release` rather than a version, because the
missing step is finishing that release. An absent flag means *not told* and leaves
the derivation as it was; a present-but-empty list means *nothing has published* and
blocks every bump. The two are different facts and stay apart: `auto-release.yml`
always passes the flag, and a failing `gh release list` fails its step instead of
deriving from a guess. The highest applicable bump for the range determines the
version. The batch threshold controls when to open a proposal.

| Commits since the last tag | Bump |
|---|---|
| any range while the version is `0.0.x` (a breaking change included) | patch |
| `!` subject or a `BREAKING CHANGE:`/`BREAKING-CHANGE:` footer | major at >= 1.0, minor at 0.x |
| `feat` | minor (except the `0.0.x` rule above) |
| `fix`, `perf` | patch |
| a subject that is not a conventional commit | patch |
| docs, chore, test, refactor, ci, build, style, revert | nothing on its own |
| a merge commit | nothing — the log is read with `--no-merges`, so a merge subject is never classified |
| a rename of a shipped surface (an exported CLI command file, sensor/config-key bundle, or published artifact path) with no `Rename-Confirmed:` trailer and no breaking marker in the range | `held-rename`: auto-release proposes nothing until a human confirms; once confirmed it is breaking → major at >= 1.0, minor at 0.x |
| the same rename confirmed by a `Rename-Confirmed:` trailer or a `!`/`BREAKING CHANGE:` marker | breaking → major at >= 1.0, minor at 0.x |
| an internal rename (tests, docs, plans, examples, scripts, vendor) | nothing on its own |

The derivation is also shipped in the binary: `do-harness release status` reports
the same facts as `key=value` lines, `do-harness release next --format json` as
one JSON object, `do-harness release eligible <release_worthy> <bump> [--force]`
answers the batch-threshold question the workflow asks next, and
`do-harness release prepare <version>` applies the version to whatever the
`[release]` table of `do-harness.toml` declares — the workspace version,
dependency pins, package manifests, SDK version files, install snippets, plus an
optional lockfile refresh and generated-artifact command. The table is optional
and additive: a repository without it gets a refusal naming the missing
declaration rather than a guessed file list, and a config written before the
table existed parses unchanged. That is the surface adopters get — the policy
above, with no script to fork. The shell reference this was ported from is
retired; what holds the policy now is `release self-test` in the binary plus
`crates/do-harness/tests/release_derive.rs` and
`crates/do-harness/tests/release_prepare.rs`, which pin each case to the answer it
must produce instead of to a second implementation.

Under [SemVer 2.0.0 §4](https://semver.org/spec/v2.0.0.html), version zero is
initial development. This project uses `0.(y+1).0` for features and breaking
changes once it reaches `0.1.0`. The proposal flags breaking changes declared
in the commit range. Document the upgrade steps in the **Breaking changes**
section of the release notes. The move from `0.0.x` to `0.1.0` remains a
deliberate decision, as does the declaration of a stable public API at `1.0.0`.

For example, a feature and a fix after `v0.4.8` derive `v0.5.0`. A fix-only
range derives `v0.4.9`. Editing the version in
the release pull request overrides it, because `ship` dispatches whatever version
is on `main`. The override is a property of the open pull request, not of the branch:
a later push to `main` re-derives and force-pushes the branch, discarding the
edit, so merge an overridden proposal before new commits land.
### Ambiguous changes: renames

A rename can be read as either a breaking change or a harmless move depending on
who reviews it, and a `refactor` or `fix` subject will not say which. The safe
default (issue #606) is to treat a rename of a **shipped surface** as ambiguous
until a human confirms it. Git's own rename detection (`git log -M`) over the
same commit range as the bump finds the candidates; internal files (tests, docs,
plans, examples, scripts, tooling, vendored code) are never considered. A
candidate is classed by what moved, not by what the subject claims:

- **Shipped surfaces:** the exported CLI command tree
  (`crates/do-harness/src/commands/` and `crates/do-harness/src/cli/`), the
  sensor/config-key schema (`do-harness.toml` and `crates/types/`), and
  published artifacts (the workspace and member manifests, `integrations/npm/`,
  `man/do-harness.1`, `completions/`).
- **Unconfirmed rename** → `bump=held-rename`: auto-release opens no release
  pull request, retires any stale proposal, and `ship` refuses to tag until the
  rename is confirmed. A range that already derives as breaking is not held —
  the rename then ships under the breaking bump.
- **Confirmation** is a commit-level signal the hermetic derivation can see: a
  `Rename-Confirmed:` trailer anywhere in the range, or a `!` breaking subject /
  `BREAKING CHANGE:` footer on the renaming commit itself. Confirmed renames are
  breaking: they force the major (minor at 0.x) bump exactly as a `!` subject
  would. The `rename-confirmed` GitHub label exists for pull-request review (see
  issue #606); the derivation itself reads commits, because it never touches the
  network.
- To unblock a held release, push a commit adding `Rename-Confirmed:` to the
  commit that performed the rename (or to a follow-up review commit); the next
  main gate re-derives and proposes the breaking bump.

The shipped-surface list lives in `shipped_surface_path` in
`crates/do-harness/src/release/derive/scan.rs` — extend it there when a new
surface becomes public.
When tracking issue #607 lands its per-artifact versioning document
(`docs/versioning.md`), this policy moves there under "Ambiguous changes".

### What the automation does

The derivation itself is `do-harness release next|eligible`, built in the job
that runs it — the workflow releases the tree it gates on. A repository that
wants the same derivation without the CLI copies
`scripts/release-derive.sh`, the standalone port documented in
`docs/adoption.md` ("Deriving the next version without the CLI"); its parity
with the CLI is pinned by `crates/do-harness/tests/release_derive_script.rs`.

- `prepare` derives the basis from the tags first, then asks
  `scripts/release_identity.py receipt` whether *that basis* is finished. A
  release is finished only when its completion receipt exists: an immutable,
  non-draft GitHub Release carrying exactly the five archives plus
  `checksums.txt`, and a `release/verified/<tag>` commit status from
  `github-actions[bot]` whose target is a successful `release.yml` run of this
  repository at the tag's commit. A finished basis is passed to
  `do-harness release next` as `--published`; a proved-unfinished basis is passed
  as the present-but-empty list, so the derivation holds instead of proposing on
  top of it; an unreadable or contradictory receipt fails the step rather than
  guessing. `gh release list` is no longer the input: a Release with an empty or
  halved asset set is not a completed release.
  A bump of `none` opens no pull request.
  A bump of `pending` — `main` carries a version that has no tag — means the missing
  step is a tag rather than a bump, so it goes straight to `ship`. A bump of
  `pending-release` — the basis tag exists but its release has no completion
  receipt — derives no version at all, and it now also covers a version already on
  `main` and merely waiting for its tag: tagging that while the previous release
  is unfinished would put a second unreleased version ahead of an unfinished one.
  `ship` prints the operator recovery command instead of retrying, so the missing
  step is a receipt rather than a new version. `v0.3.2` was once proposed while
  `v0.3.1` had no npm package and no Release for exactly this reason.
  A bump of `held-rename` — a shipped-surface rename since the last tag awaits
  human confirmation — also proposes nothing; it resolves into a breaking bump
  once a `Rename-Confirmed:` trailer or breaking marker lands (see "Ambiguous
  changes: renames"). Otherwise it
  applies the version with `do-harness release prepare`, pushes `release/vX.Y.Z`,
  and opens the pull request with the derived basis in its body. The branch and the
  body are refreshed after each successful main gate, and a still-open
  automation-owned `release/v*` pull request whose version no longer matches the
  current derivation is closed with a comment naming the surviving proposal.
- `ship` starts the pipeline with
  `gh workflow run release.yml -f tag=vX.Y.Z -f candidate_sha=<green main SHA>`
  and creates nothing itself: the tag is written by `release.yml`'s `tag-candidate`
  job, *after* strict preflight and all five native builds pass, and only while
  `candidate_sha` is still the current green `main` commit. It verifies that main
  has not advanced since the green gate, and manual dispatch also looks up a
  successful `verify.yml` **push** run for the exact SHA. An existing tag is never
  retried automatically: `ship` prints the operator recovery command, because a
  deterministic preflight failure cannot be fixed by running the same payload
  again.
  A tag pushed with `GITHUB_TOKEN` triggers no push workflow of its own, and
  `workflow_dispatch` is the one event that always creates a run when it is sent
  with `GITHUB_TOKEN`.
- A maintainer merges the release pull request. A pull request opened with
  `GITHUB_TOKEN` starts its checks in an **approval required** state, so that click
  is the one step the automation cannot take for itself; give the workflow a
  fine-grained PAT or a GitHub App installation token and it becomes zero-touch.
- A failed main gate does not start a repair workflow. Formatting and
  generated-document drift are already gated on every pull request (`fmt` and
  `docs-sync` are ordinary sensors in the `verification` set), so they cannot
  reach `main` through a green gate; a failure that does reach `main` is code,
  test, security, or dependency work and stays a human repair.
- The release pipeline serializes per tag. `release.yml`'s workflow-level
  concurrency group is `release-<tag>`, with a unique `dry-run-<run id>` group for
  a dispatch that names no tag — keyed to the tag being released rather than to the
  triggering ref, because a tag push runs under `refs/tags/vX.Y.Z` while a
  candidate or recovery dispatch runs under the default branch, and the two must
  not race over the same tag, Release, or receipt. That
  group and the two job-level publish groups (`crates-io-publish-…`,
  `npm-publish-…`) set `queue: max`, because GitHub's default concurrency behaviour
  cancels an already-*pending* run: without it, a burst of releases could silently
  discard a waiting publication before it started. `queue: max` (up to 100 pending
  runs, first-in-first-out) is incompatible with `cancel-in-progress: true`, which is
  why every group keeps `cancel-in-progress: false`.

The flow needs no new secret: `prepare` takes `contents: write` to push the release
branch, `pull-requests: write` to close a superseded proposal, and read-only
`actions`/`statuses` for the receipt it reads; `ship` takes `contents: read` and
`actions: write` only (dispatch), plus `statuses: read` for the receipt. Tag
creation lives in `release.yml`'s `tag-candidate` — the only job with
`contents: write`, and only in candidate mode — and the completion status is
written by `release-complete`, the only job with `statuses: write`.

### Release modes, the tag boundary, and the receipt

`release.yml` resolves its mode from the remote before it touches anything
(`scripts/release_identity.py resolve`) and prints the decision:

| trigger | mode | release commit | writes |
|---|---|---|---|
| `v*` tag push | `tagged` | the tag's peeled commit, which must equal the pushed commit | nothing before publication |
| dispatch with `tag` + `candidate_sha` | `candidate` | `candidate_sha`: current `main`, with a successful `verify.yml` push run, and not yet tagged | creates `refs/tags/<tag>` after preflight and every build |
| dispatch with `tag` | `tagged` (recovery) | the existing tag's peeled commit; the dispatch must run on `main` | nothing: an existing Release is reused only when it is immutable with exactly the expected assets |
| dispatch with neither | `dry-run` | the dispatched commit | nothing, and `publish=true` is refused |

Every payload checkout — preflight, build, registry validation, the Release, npm
packaging, the Windows smoke, the SDK pack — uses that resolved commit, while the
control-plane scripts (`release_identity.py`, `release-notes.sh`,
`release-impact-matrix.sh`) come from the workflow source, so a pipeline fix
applies to an older tag without changing the payload. Preflight additionally asserts
`git rev-parse HEAD` equals it, refuses a dirty tree, and requires the recorded
evidence to name it: green evidence for another commit proves nothing about this
payload. The `resolve` → `tag-candidate` → `tag-ready` chain keeps three
boundaries apart — deciding a tag, writing it, and publishing behind it — and
`release` publishes only after the crate registry installation succeeded, so npm
packages the Release's own immutable assets rather than a same-run rebuild.

The last job is `release-complete`. It requires `verify-published`,
`verify-windows-npm`, and every *enabled* SDK channel to be proved from the
consumer's side (a skipped channel is accepted only while its `PUBLISH_*`
variable is off), then posts `release/verified/<tag>` on the release commit with
this run as its target. It reads those results in dependency order, `attest`
through `npm-publish` first: both probes are gated on `npm-publish`, so reading
them first reports a *skip* for a job that never ran and hides the one that
failed. `receipt` reads that status; without it, `auto-release`
keeps the next derivation held and `plans/release-reliability.md` records the
missing step.

### Publication journal and partial-release recovery

The completion receipt says whether a release finished; it cannot say what a
failed run already published. A release pipeline can stop with the crates on
crates.io, no `GitHub` Release, one npm platform package published, and a
registry that has not caught up yet, and the operator then has to reconstruct
that from job logs. Parsing logs is fragile across reruns, which is why the run
records a **publication journal** instead (#881).

The journal is one versioned JSON document per attempt, scoped to the
repository, the tag, the resolved release commit, the workflow run, and the
attempt. It records ten stages in publication order — `preflight`, `build`,
`tag-verification`, `crate-publication`, `registry-check`, `release-assets`,
`npm-platform`, `npm-meta`, `consumer-check`, `receipt` — each with a status
(`pending`, `verified`, `failed`, `skipped`, `unknown`), the timestamps, the
identities and digests the stage was expected to produce, the evidence it
observed, and a redacted failure reason. The contract is bounded and strict:
schema version `1`, at most 96 KiB, at most 12 entries per evidence map, values
of at most 200 characters, RFC 3339 UTC timestamps, one record per stage in
publication order, evidence behind every `verified` stage, and a reason behind
every `failed` or `skipped` one. A sanitized example, including a partially
published run, is
[tests/fixtures/release-journal/journal-partial.json](../tests/fixtures/release-journal/journal-partial.json).

Recording is per stage, so a job records what it proved and a job that never ran
leaves its stage absent:

<!-- example: id=releasing_journal_record classification=illustrative reason="Record one publication stage into the release journal" -->
```bash
do-harness release journal record --file .do-harness/release-journal.json \
  --repository "$GITHUB_REPOSITORY" --tag "$RELEASE_TAG" --sha "$RELEASE_SHA" \
  --run "$GITHUB_RUN_ID" --attempt "$GITHUB_RUN_ATTEMPT" --mode "$RELEASE_MODE" \
  --stage crate-publication --status verified \
  --expected widget-core=1.2.3 --expected widget-cli=1.2.3 \
  --evidence published=2
```

The first record establishes the scope; every later one inherits it, and a flag
that disagrees with the recorded scope is refused rather than silently rewriting
which attempt the file describes. A reason is redacted before it is written — a
credential prefix or an unbroken long token becomes `[redacted]`, while the
commit the reason names survives — and `do-harness release journal check` refuses
a journal that leaks one anyway. The journal is uploaded as a workflow artifact
with `if: always()`, which is what preserves the partial record when a later job
fails.

The preflight is the one stage `release.yml` writes itself, and it writes it with
`jq` rather than with the payload's binary. That step runs with `always()`, and
executing code built from the checked-out release commit after a failed
verification is a privileged execution of untrusted code — CodeQL reports it as
cache poisoning, and it is right. The record is a plain value, so the contract is
enforced where it is read: `release journal check` and `release recovery` both
refuse a shape that drifted, which is the only place the verdict matters.

#### Recovering a partial release

Recovery is read-only until an operator acts on it, and it never runs from the
journal alone:

1. Download the `release-journal` artifact for the failed run. An absent journal
   is not a failure — every stage then reads as `unknown`, and nothing is
   retried.
2. Collect the authoritative remote state into one observation file: the tag's
   peeled commit, the `GitHub` Release (its immutability flag and every asset
   digest), the versions each crate registry serves, the versions each npm
   package serves, and any `release/verified/<tag>` commit status. The pipeline
   owns that network I/O; the tooling stays offline.
3. Reconcile:

<!-- example: id=releasing_recovery_reconcile classification=illustrative reason="Reconcile a journal against observed remote state" -->
```bash
do-harness release recovery --journal .do-harness/release-journal.json \
  --observed release-observation.json --format json
```

The report names each stage's verdict, the `first_unverified` stage, a
`decision`, and whether a retry is allowed:

| decision | meaning | what to do |
|---|---|---|
| `complete` | every stage is proved and the receipt names this release commit | nothing; the release finished |
| `retry` | the first unverified stage is merely invisible and attempts remain under `--max-attempts` | dispatch the recovery run; it skips what the registries already serve |
| `forward-fix` | a stage failed, or the attempt bound is spent | land a fix and cut the next patch; never re-run a failing stage hoping for a different result |
| `stop` | remote state contradicts the journal, or proves nothing | read the named conflict and resolve it by hand |

Reconciliation is what keeps a rerun from writing twice: a crate or npm package
the registry already serves reconciles to `confirmed` from that evidence even
when the journal recorded a failure, and a stage the journal never reached reads
as `unknown` rather than as a success.

The refusals are deliberate and every one stops the recovery with exit `1`:

- a tag that points at a commit other than the journal's release commit — a
  recovery never moves a tag, and a stale or forged journal cannot pull one;
- a registry version that differs from the expected one, because a published
  version is immutable;
- a release asset whose digest does not match the journal's;
- a release that is not immutable, whose assets therefore prove nothing;
- a completion receipt bound to another commit, or a receipt context that is not
  `release/verified/<tag>`;
- a `dry-run` journal claiming completion, which a dry run never can.

`authorizes_publication` is always `false`. The journal is evidence of intent,
never of fact, so a repair still publishes through the ordinary pipeline — the
same publication order, the same immutable-asset sequence, the same receipt
contract — and the only thing the tooling authorizes is a bounded retry for a
stage that is invisible rather than broken.

### A candidate that `main` has moved past

A candidate release is tagged only while its commit is still the tip of `main`.
When another pull request merges during the ~40 minutes a build takes, the
`tag-candidate` job stops with:

```
release_identity: main advanced to <head>;
the candidate <sha> is no longer current
```

That is the pipeline working, not a broken build: every artifact the run
produced describes the superseded commit, and `docs/releasing.md` derives the
release from the *tagged* commit, so tagging it would publish a release that
the changelog does not describe. The job fails on purpose — nothing is tagged,
nothing is published.

**Recovery is automatic.** Every push to `main` re-derives the next version and
dispatches its own candidate; the merge that superseded this run already did.
Do not re-run the failed workflow, and never create or move the tag by hand
against an older commit: a hand-made tag publishes artifacts that no verify run
on the current tip vouches for. The run's warning annotation says the same
(`Superseded candidate`), and searching the log for `no longer current` is the
quickest way to tell this case apart from a genuine preflight or build failure.

The practical rule: keep `main` quiet for the length of the build. If a merge
has to land, expect the in-flight candidate to be discarded and let the new tip
run instead — the release is derived, so the next candidate is always the right
one.

### A red run files its own issue

`main` takes no direct push, so a broken release run cannot repair itself, and a
red badge is not a work item. The `report-failure` job therefore runs after
every other job (`if: always()`) and files one issue through
`scripts/release_failure_report.py`:

- a **failure** issue when any job concluded `failure` or `timed_out`, naming the
  failing jobs and the steps that failed;
- a **warning** issue when every job passed but the run carries `warning`
  annotations on its own checks — the case where a green build still had
  something to say;
- nothing at all for a green run with no warnings, which is the ordinary
  outcome — and a green run **closes** the issue an earlier red run opened for
  the same release, so a fixed pipeline leaves no stale defect behind.

One issue per release: the title carries the workflow and the tag (or the event
and ref for a dry run), so a retried pipeline comments on the open issue
instead of filing a second one, and a later release gets its own. The issue is
labelled `ci` and `release`; if a repository lacks those labels the helper
retries without them rather than losing the report.

The job is the only one in `release.yml` holding `issues: write`, and it reads
nothing but the run's own jobs and annotations. Its decision rules are proved
without a network by `python3 scripts/release_failure_report.py --self-test`,
which the `release-tooling-parity` sensor runs on every pull request and in the
release preflight: a workflow path that only fires on a red run would otherwise
never be exercised, and proving it inside a suite that already runs keeps the
portability ratchet (`sensors.shell-routed-sensors`) monotonic instead of
introducing one more script wrapper. `python3 scripts/release_failure_report.py collect --dry-run
--repo <owner/repo> --run-id <id> --run-url <url>` performs every read and prints
the report it would file, which is how an operator checks one against a real run
without creating anything.

### Preflight hermeticity: the payload is a commit, not a workspace

The preflight asserts the payload is clean twice, and both gates are needed:

1. **Before anything runs** (`Assert the payload is clean`) — the checkout is
   the committed tree.
2. **After the installs and before `cargo build`** (`Assert the install steps
   left the checkout clean`) — the build stamps the artifact with
   `git status --porcelain` (`crates/do-harness/build.rs`), so any path a
   prerequisite step creates is read as uncommitted intent and the candidate is
   refused as `-dirty`.

The first gate cannot see the second's failure, and the reason is the ignore
file rather than the writer: `git status --porcelain` does not list ignored
paths ("Ignored files are not listed unless `--ignored` is used", git-status(1)),
so the question is not *did a step write?* but *was what it wrote classified as
build state?*.

That is how v0.8.0 failed, with the SDK install as the producer:

- pip builds a local project **in place** — editable *and* non-editable alike
  since pip 21.3 — and "certain build backends (eg: `setuptools`) will litter
  the project directory with secondary build artifacts (eg: `.egg-info`
  directories)" (pip, [*Local project installs*](https://pip.pypa.io/en/stable/topics/local-project-installs/)).
  The `--use-deprecated=out-of-tree-build` fallback that would have restored
  the temporary copy was removed in pip 22.1, so there is no install flag to
  turn to.
- setuptools runs `egg_info` for every build and develop path, and `--egg-base`
  "defaults to the current directory" when no `package_dir` is set, so the
  metadata lands beside `pyproject.toml` (setuptools,
  [*egg_info*](https://setuptools.pypa.io/en/latest/deprecated/commands.html)).
- a job's steps "are executed on the same runner" and "you can share data from
  one step to another" ([GitHub Actions](https://docs.github.com/en/actions/get-started/understand-github-actions)),
  so the install and the build cannot be isolated from each other inside one
  job.

The repair is the classification, never the marker: `*.egg-info/`. with
`__pycache__/`, `node_modules/`, `.pytest_cache/`, `dist/` and `sdk-dist/`, is
build state and `.gitignore` says so. Two gates keep it that way — the install
gate above runs in `verify.yml` on the pull request as well as in the preflight,
and `scripts/tests/test_release_tooling_parity.py` derives every in-tree install
target from both workflows and proves git ignores the metadata each generates
(`git check-ignore`), with a control that fails when the pattern is removed. A
new in-tree writer therefore goes red on the PR that introduces it, naming the
paths, instead of going red on a tag with no step named.

A recovery dispatch for a tag whose release run failed before publication reuses
this same path: fix the producer on `main`, then dispatch
`gh workflow run release.yml --ref main -f tag=<tag>`.

### Releasing by hand

For the normal manual override, dispatch `auto-release.yml` on `main` with
`force=true`; it still requires a successful `verify.yml` **push** run for that
exact commit and opens the same reviewed release PR. To release a version that is
already on `main`, dispatch `release.yml` as a candidate — it tags only after the
proof, so nothing is created before it passes:

<!-- example: id=releasing_manual_dispatch classification=illustrative reason="Manual release and recovery dispatch commands" -->
```bash
gh workflow run auto-release.yml --ref main -f force=true
gh workflow run release.yml --ref main -f tag=vX.Y.Z -f candidate_sha=<green-main-sha>
```

For a tag that already exists, dispatch the recovery path, which never moves the
tag and never clobbers its Release:

<!-- example: id=releasing_manual_recovery classification=illustrative reason="Recovery dispatch for an existing tag" -->
```bash
gh workflow run release.yml --ref main -f tag=vX.Y.Z
```

Two rules decide between them. A **workflow-only** failure (a pinned action, a
runner image, a missing tool) is recoverable by dispatch, because the payload is
unchanged and the pipeline is not. A **deterministic payload** failure (a sensor,
a test, a scan) is not: the same tree fails the same way, so land a forward fix
and release the next patch — the tag is never re-cut for a version that has
already published, and `plans/release-reliability.md` records the incident.

An untagged `release.yml` dispatch is a build-and-dogfood dry run. It never
publishes crates or npm packages and never tags, so registry versions cannot get
ahead of their GitHub Release.

Regenerate the checked-in CLI artifacts before tagging: `cargo run -q -p
do-harness --bin do-harness -- completions <shell>` for each shell in
`completions/` and `do-harness man man` for the man page. `completions_sync.rs`
and `man_sync.rs` compare the committed copies against the CLI and fail otherwise;
the man guard normalises only the build fingerprint, so a page still announcing
an older semver fails there too. A version bump needs only the man page: the
completions change when the CLI surface does, and `prepare` regenerates the page.

1. Apply the version to every managed manifest — `[workspace.package].version` in
   `Cargo.toml`, `Cargo.lock`, `integrations/npm/package.json`, the five
   `integrations/npm/platforms/*/package.json`, the generated man page, and the
   pinned `--version vX.Y.Z` install snippets in `README.md` and
   `docs/adoption.md` — and merge that change to `main`.
   `do-harness release prepare <version>` does the whole set, and the
   release preflight enforces it afterwards
   (`scripts/check-package-contract.sh`, plus the `docs-pins` sensor for the
   snippets).
2. Tag the merge commit and push the tag:

   <!-- example: id=releasing_tag_commands classification=illustrative reason="Git tag creation and push commands" -->
   ```bash
   git tag v0.3.0 <merge-commit>
   git push origin v0.3.0
   ```

3. The `release` workflow runs — on that tag push, on a candidate dispatch
   (which creates the tag itself after the proof), or on a recovery dispatch:
   - `resolve` — decides the mode and the exact release commit from the remote,
     and refuses a candidate whose SHA is not the current green `main` or whose
     tag already exists (`scripts/release_identity.py resolve`).
   - `preflight` — asserts `HEAD` is that commit and the tree is clean, asserts
     tag == version, compares the published Rust API
     surfaces with `scripts/check-rust-api-compatibility.sh` (including the
     known empty API of the v0.1.2 binary-only `do-harness` baseline), checks
     package contents with `scripts/check-package-contract.sh`, and runs
     `verify --set release --format json --strict` on the tagged commit.
     The release set is verification plus `coverage` and `powerset`, so the 70%
     line threshold and feature combinations gate the tag; it includes
     `crates/do-harness/tests/release_contract.rs`. It also requires the recorded
     evidence to name the resolved commit.
   - `build` — Linux static-musl (x86_64/aarch64) and macOS (x86_64/arm64)
     tarballs plus a Windows x86_64 zip. Every row whose binary the runner can
     execute is dogfooded with `init && verify`; the x86_64 Darwin binary is
     cross-built on the arm64 macOS image, because GitHub's last Intel macOS
     image (`macos-15-intel`) retires 2027-11-29, and it is proved by its Mach-O
     architecture instead of by running it.
   - `attest` — every mode except dry run: downloads the five named archives and
     attests their build provenance. The build matrix holds no signing
     credential, so a dry run provably writes nothing.
   - `tag-candidate` — candidate mode only: re-proves that the SHA is still the
     current green `main` commit and creates `refs/tags/<tag>` without force.
   - `tag-ready` — read-only, every mode: proves `refs/tags/<tag>^{commit}` is the
     release commit. Nothing publishes before this.
   - `publish` — publishes the fork, then the three harness crates to crates.io in dependency order,
     authenticating with a short-lived token exchanged from its OIDC identity.
   - `registry-validation` — installs the exact published CLI outside the
     checkout with a fresh Cargo home on musl and Windows, verifies the fixed
     dependency's provenance and exercises database teardown. It gates the
     binary and npm publications; it cannot undo immutable crates.io versions.
   - `npm-publish` — packages the assets downloaded from the GitHub Release
     (never a same-run rebuild) and publishes the available platform packages,
     then the `do-harness` meta package. It runs *after* `release`, so a new
     wrapper is never visible before the versioned ZIP it fetches. It skips `UNAVAILABLE_PKGS` (currently
      `do-harness-win32-x64`, which npm refuses) and **still publishes the meta
      package**: an unavailable pin is inert because npm filters an
      `optionalDependency` by `os`/`cpu` before fetching it, and withholding the
      meta package would break `npx do-harness` for every Linux/macOS user. A
      trusted publisher whose permissions lack `npm publish` fails the job at
      the first package instead, naming the package and the remedy. See
      "Windows has no platform package on npm" above.
   - `release` — publishes the tarballs, the Windows zip, `checksums.txt`, and
     from `v0.14.0` on the installer (`install.sh` plus its `install.sh.sha256`
     digest companion) only after the crate registry installation succeeded. It
     creates the Release on a proved `404` and otherwise *reuses* a verified
     immutable one with exactly the expected asset set; `--clobber` and
     `gh release edit` are gone, because an immutable Release cannot change and
     a mutable one is refused before the write. The expected set is
     version-scoped: an older tag is classified against the assets it shipped
     with, so a recovery dispatch for `v0.13.0` is not refused for missing an
     installer that release never carried.
   - `verify-published` and `verify-windows-npm` — consumer-side proof: the
     Release's assets and attestation, the installer, crates.io, npm, and the
     published Windows wrapper from an empty binary cache.
   - `release-complete` — posts the `release/verified/<tag>` commit status, which
     is the receipt `auto-release` reads before deriving a version on top of it.

   A dry run (`workflow_dispatch` with no inputs) builds and dogfoods every
   target and writes nothing.

### Verifying a download

Three checks, each answering a different question:

<!-- example: id=releasing_verify_download classification=illustrative reason="Download verification commands" -->
```bash
gh release download v0.2.1 --repo d-o-hub/do-harness
sha256sum -c checksums.txt                       # is the download intact?
gh release verify v0.2.1 --repo d-o-hub/do-harness
gh release verify-asset v0.2.1 \
  do-harness-v0.2.1-x86_64-unknown-linux-musl.tar.gz --repo d-o-hub/do-harness
gh attestation verify do-harness-v0.2.1-x86_64-unknown-linux-musl.tar.gz \
  --repo d-o-hub/do-harness                      # who built it, from which commit?
```

`checksums.txt` is generated in the `release` job from the artifacts it just
downloaded, so it travels from the same origin as the files it protects: it
detects a corrupt or truncated download, not a substituted asset. It names the
installer too, so `sha256sum -c checksums.txt` covers `install.sh` when that
release carries one.

### Verifying and running the installer

From `v0.14.0` on, the Release carries the installer the website advertises
instead of leaving `curl | sh` to fetch whatever `main` serves at that moment
(#863): `install.sh` is the script from the released tree, `checksums.txt` names
it like any other asset, and `install.sh.sha256` is the standalone companion a
consumer or the website reads. Both digests are cut from the same staged copy in
one step, and `verify-published` fails a companion that disagrees with the
manifest rather than trusting either side.

<!-- example: id=releasing_verify_installer classification=illustrative reason="Installer asset verification" -->
```bash
tag=v0.14.0
gh release download "$tag" --repo d-o-hub/do-harness --pattern install.sh
sha256sum -c install.sh.sha256                 # is this the bytes the Release names?
sh install.sh --version "$tag"                 # prints that tag, or exits non-zero
```

An older release (before `v0.14.0`) has no installer asset; fetch
`scripts/install.sh` at that release's tag instead of from a branch tip.

`gh release verify` checks the **release attestation** that GitHub mints when an
immutable release is published — it binds the tag, its commit, and the release
assets — and `gh release verify-asset` checks one local file against it. Both exit
1 for a release published before immutability was enabled (`v0.1.2` answers `no
attestations for tag v0.1.2`), so a passing run also proves the release is
immutable rather than merely present.

`gh attestation verify` checks the **build attestation** created by
`actions/attest-build-provenance` in the `attest` job that follows the build
matrix (and never runs in a dry run): signed through Sigstore with a token
minted for that job, stored against the artifact's digest, and verified against
this repository's `release.yml`, its ref, and its commit. The registry channels
carry their own evidence (npm attestations, crates.io Trusted Publishing);
`docs/provenance-trust-model.md` states what each one proves and what it does
not.

### Verifying a published release

The `release` job's `needs` order publication, so a GitHub Release never claims a
version that is missing on crates.io or npm. What no job could prove is what a
*consumer* sees. `scripts/verify-published.sh` answers that, and the
`verify-published` job runs it after `release` and `npm-publish`.

It checks, and fails when any of these is not true: the tag agrees with the
workspace version of the tree it was cut from; the GitHub Release exists; every
asset its `checksums.txt` names is present and matches, and no asset on the
Release is unlisted (the `install.sh.sha256` companion is exempt from being
listed because it is derived from the manifest, but it must still agree with it
exactly); npm serves the version with SLSA provenance; the three
version-tracking crates (`do-harness`, `do-harness-db`, `do-harness-types`) carry
it; the binary that `scripts/install.sh --version <tag>` installs reports it; and
the archive verifies against its build provenance
(`gh attestation verify`).

`gh release verify` is required by the release workflow, so a mutable or
unattested GitHub Release cannot be called complete. `dist-tags.latest` remains
advisory because a backfill deliberately keeps `latest` ahead of the version
being published.

The script is hermetic: the job gathers the facts (GitHub Release, crates.io, the
installer and the attestations answer once; npm is polled for up to five minutes
because the registry can serve a just-published version a little after
`npm publish` reports success, and each fact still degrades to `missing` when the
query never succeeds) and the script judges them, so `--self-test`
reproduces the whole policy without a release or a network. An absent fact is
`missing`, never "fine", and every digest comparison rejects an empty value first —
two empty strings compare equal, which is how a gate like this passes vacuously.

The job is blocking and passes `--require-immutable`; a missing fact or failed
consumer check reddens the release. `--report-only` remains available for a
diagnostic run by hand, but it is not used by the release workflow.

### Release notes

The `release` job routes every published body through `scripts/release-notes.sh`,
which composes it into `release-notes.md` and then refuses a body that is missing
a section. The shape is fixed:

| Section | Content |
|---|---|
| opening | one paragraph: what `do-harness` is, and what this version ships |
| `## Breaking changes` | the migration steps, or an explicit `None.` — never silence |
| `## Install` | every channel, pinned to the tag |
| `## Verify the download` | `checksums.txt`, plus what each registry attests |
| `## Requirements` | platforms, MSRV, Node version |
| `## Known limitations` | what this release does not do yet |
| `## Changes` | the merged pull requests, grouped by conventional-commit type |

The header above `## Changes` comes from one of two files, both of them reviewed
in this repository:

- `docs/releases/<tag>.md` — the curated header for a single release. Use it
  whenever the release has a highlight, a known blocker, or a migration step; it
  must name the version, which the check enforces.
- `.github/release-notes-template.md` — the fallback, with `{{TAG}}` and
  `{{VERSION}}` substituted.

`release-notes.sh compose <tag> <generated> <out>` writes the header above the
change list, and `release-notes.sh check <tag> <out>` fails the release when a
required section is missing or empty, a placeholder survived substitution, the
curated header does not name the version, or the composer lost a pull request.

The release pull request seeds `docs/releases/v<next>.md` as a byte-identical copy
of the template, so the header is reviewed alongside the version bump and lands in
the tagged commit the `release` job composes from. An untouched stub publishes
exactly the template body; edit it in the pull request to describe the release —
a highlight, a known blocker, a migration step. `release-notes.sh seed <tag>
[<out>]` writes the stub by hand, for a release cut without the automation or into
a scratch path for comparison, and never overwrites an existing header — which
protects the edit from the seeding step itself, not from the branch refresh: a
later push to `main` re-derives the version and force-pushes the release branch,
discarding a header edited in the pull request just as it discards a version
override. Re-apply the edit, or merge the proposal before new commits land.
That last one matters: a silently dropped change is worse than a badly
categorized one. A release can therefore not ship a bare commit dump — the shape
`v0.1.1` shipped.

The change list is GitHub's generated changelog (the merged pull requests since
the previous tag). `release-notes.sh` regroups its bullets by the
conventional-commit type in each pull-request title — `feat` → Features, `fix` →
Fixes, `perf` → Performance, `docs` → Documentation, `refactor` → Refactors,
`test` → Tests, `chore`/`ci`/`build`/`style` → Maintenance, a `!` subject →
Breaking changes, anything else → Other changes — instead of by label. No pull
request in this repository carries a label (0 of 74 merged between `v0.1.1` and
`v0.1.2`), so the label categories in `.github/release.yml` put every entry in one
catch-all bucket. Commit subjects are already enforced by the commitlint sensor,
which is why they are the grouping that exists.

Preview the body without publishing:

<!-- example: id=releasing_generate_notes classification=illustrative reason="Release notes generation script commands" -->
```bash
gh api --method POST repos/d-o-hub/do-harness/releases/generate-notes \
  -f tag_name=v0.2.1 -f previous_tag_name=v0.2.0 -f target_commitish=main \
  -f configuration_file_path=.github/release.yml --jq .body > generated-notes.md
bash scripts/release-impact-matrix.sh matrix v0.2.1 --previous v0.2.0 --out impact-matrix.md
bash scripts/release-notes.sh compose v0.2.1 generated-notes.md release-notes.md "" impact-matrix.md
bash scripts/release-notes.sh check v0.2.1 release-notes.md
bash scripts/release-notes.sh --self-test
```

The generated side needs `gh api` access; the composer and the check are offline
and hermetic, so they run in CI as the `release-notes` sensor.

The job calls `gh api …/releases/generate-notes` with `previous_tag_name` (from
`git describe` on the tag's parent) and `configuration_file_path`, then publishes
with `gh release create --notes-file`. Two behaviours are measured, not assumed:

- **For a tag that already exists, the configuration resolves from the tagged
  commit.** Generating notes for `v0.1.2` (tagged before `.github/release.yml`
  landed) ignored the file, and passing `configuration_file_path` explicitly
  answered `Could not find a configuration file at .github/release.yml`; the same
  call for a tag that does not exist yet resolves it from the default branch. The
  config therefore has to be on the commit you tag, and a release that predates
  it cannot be retrofitted — `gh release edit` takes literal notes, not generated
  ones.
- `exclude` still filters by label, which is the one input this repository does
  not maintain on pull requests; the published grouping comes from commit
  subjects instead (above), so nothing depends on it.

Anything release-specific (a highlight, a known blocker, a migration step)
belongs in the curated header — `docs/releases/<tag>.md` for one release — or
goes in afterwards with `gh release edit <tag> --notes-file <file>`.

## crates.io publishing

The publish job runs on a tag push, and on `workflow_dispatch` with
`publish=true` — the bootstrap and re-run path for a version whose tag already
exists. It is idempotent: a version already present on crates.io is skipped, so
a partially failed run can be re-run safely. Publish order is `do-harness-libsql` → `do-harness-types` → `do-harness-db` → `do-harness`;
each step retries while the registry index catches up.

The fork has its own version (`vendor/libsql/Cargo.toml`, currently 0.9.31,
which contains no source change over 0.9.30),
independent of `[workspace.package].version`. Its versioned path dependency
is normalized to a registry dependency in `do-harness-db`; no `[patch]` is
needed by consumers. Preserve upstream licensing and provenance on updates.

### Adding a publishable crate

Before introducing or publishing a new publishable crate, run the pre-publish
name check described in
[.agents/skills/crates-io-name-check/SKILL.md](../.agents/skills/crates-io-name-check/SKILL.md).
Paste the terminal output (`curl` API status and `cargo search` results) into
the release PR or pre-publish record to confirm availability and naming
appropriateness before the first publish. Adding a crate is otherwise a
one-time sequence; every later release is OIDC-only.

1. **Add it to the publish list.** Add a `publish <crate> "$version" <manifest>`
   call to the `release.yml` publish step in dependency order — dependencies
   before dependents. The step stops on the first real failure.
2. **Bootstrap once with an API token.** From a maintainer machine that has run
   `cargo login` (credentials in `~/.cargo/credentials.toml`), run
   `cargo publish --locked --manifest-path <manifest>`. OIDC cannot create a
   new crate name; this is the only step that needs a local token.
3. **Configure the trusted publisher.** On <https://crates.io>, open the crate
   → **Settings → Trusted Publishing** → GitHub, and set repository
   `d-o-hub/do-harness`, workflow filename `release.yml`, and an empty
   environment. The `publish` job declares no environment; a value recorded
   here but absent from the job fails the exchange.
4. **Prove it with a new version.** The next release must actually upload a new
   version of the crate. A skipped `already on crates.io` line is not
   verification, and a successful OIDC exchange is not per-crate proof: the
   exchange is repository-scoped and runs before the skip probe.
5. **Keep the credentials out of CI.** The job exchanges and revokes a
   short-lived token per run; a `CARGO_REGISTRY_TOKEN` repository secret
   defeats the OIDC model. Revoke the bootstrap token, or keep it only for
   manual recovery.

**Credentials:** CI never reads `~/.cargo/credentials.toml` or any other local
cargo login. `cargo login` is for the one-time bootstrap above and for manual
recovery publishes, not for routine releases.

The CLI crate embeds repository files through symlinked assets
(`crates/do-harness/assets/compliance.md` → `docs/compliance.md`,
`crates/do-harness/assets/methods.json` → `plans/methods.json`). `cargo
package` dereferences symlinks, so the published crate contains regular files
and the canonical sources never drift. The greenfield crate scaffold is stored
as `templates/crate/Cargo.toml.template` because cargo excludes nested
packages (any subdirectory with a `Cargo.toml`) from a package.

Validate packaging locally before tagging:

<!-- example: id=releasing_cargo_publish_dry_run classification=illustrative reason="Cargo publish dry-run command" -->
```bash
cargo publish --dry-run -p do-harness-types
# db and do-harness depend on the crates above being on crates.io; once
# published, their dry runs work too.
```

**Every embedded file must live inside the crate.** `cargo package` refuses
paths outside the package root, so `include_str!("../../../.config/nextest.toml")`
compiles and passes tests locally while the published tarball cannot build:
`cargo publish` fails with `error: couldn't read …: No such file or directory`
during tarball verification. Measured on the v0.1.2 tag, where the CLI crate
failed eight attempts after two others had published. External files are
symlinked into `crates/do-harness/assets/` (`compliance.md`, `methods.json`,
`nextest.toml`), which `cargo package` dereferences;
`crates/do-harness/tests/embedded_assets.rs` fails when any include path
resolves outside the crate.

**The tag preflight installs every tool its sensor set runs.** The `verification`
set's sensors need `cargo-deny` (deps), `cargo-audit` (audit), `cargo-nextest`
(test), `shellcheck`, and `cargo-semver-checks` (API compatibility). The
preflight lists them explicitly; adding a sensor that needs a new tool means
adding it there too. Measured on the v0.1.2 tag: a preflight without
`cargo-nextest` failed `verify --strict` with
`error: no such command: nextest` and skipped the whole release.

### Release Preflight Compatibility Checks

Release preflight runs focused contract checks before publication:

1. **Rust public APIs:** `scripts/check-rust-api-compatibility.sh` compares
   `do-harness-types` and `do-harness-db` with their latest crates.io versions.
   Published `do-harness` v0.1.2 has no library target; the checker represents
   its empty Rust API with a committed baseline fixture. That fallback is pinned
   to v0.1.2 and fails closed for any other no-library baseline. The CLI is
   covered by the separate contract test below.
2. **Package contents:** `scripts/check-package-contract.sh` checks required
   package files, rejects local state and build output, and confirms
   `guardian-proxy` remains unpublished. The libSQL policy also rejects reverting
   to upstream registry `libsql` or relying on another workspace override.
3. **CLI and evidence:** `crates/do-harness/tests/release_contract.rs` checks
   command and option availability, exit-code classes, JSON stdout, evidence v3/v4,
   previous-release configuration fixtures, and unknown-field rejection.

#### Local reproduction

Install the pinned API checker, then run the same preflight checks locally:

<!-- example: id=releasing_local_repro classification=illustrative reason="Local preflight reproduction commands" -->
```bash
 cargo install cargo-semver-checks --version 0.50.0 --locked
 bash scripts/check-rust-api-compatibility.sh
 bash scripts/check-package-contract.sh
 cargo test -p do-harness --test release_contract
```

#### Deliberate breaking changes

A deliberate pre-1.0 contract break follows the normal reviewed version-change
process: update the corresponding fixture in the same PR and document the break
and migration guidance in the release notes. No waiver mechanism is added.

The API compatibility check also runs on every pull request, not only after a
merge, because a break that lands green and turns `main` red never appears in
review. At 0.x the minor is the major bump, so a break is satisfied by the
version-change PR itself (`cargo-semver-checks` documents "1.2.3 to 2.0.0 or
0.5.2 to 0.6.0" for a major-required lint). The offline half of that gate is
`do_harness_types::workflow::tests::published_event_payloads_are_pinned`: it
fails in a checkout, without the network, when a released event payload gains,
loses, or renames a field.

### Source-distribution validation

Versions through 0.2.1 used a workspace-local libSQL patch that is removed by
Cargo packaging. Their registry source installations do not include the
teardown fix, so direct affected users on those versions to tested prebuilt
artifacts. 0.3.0 is the first release whose source installs carry the fix, and
its registry validation passed on musl and Windows. `--locked` selects packaged
versions; it is not a replacement for publishing fixed dependency code.

Before publication, validate actual normalized archives against an isolated
directory registry (Cargo source replacement, with no manifest patches).
These scripts require Python 3.12 and the pinned Rust toolchain; Linux musl
checks also require the Rust musl target and `musl-gcc`:

<!-- example: id=releasing_source_dist_test classification=illustrative reason="Source distribution validation script commands" -->
```bash
python scripts/test_source_distribution.py
python scripts/check_source_distribution.py --target x86_64-unknown-linux-musl \
  --prebuilt target/x86_64-unknown-linux-musl/release/do-harness
```

After publication, validate the actual registry install:

<!-- example: id=releasing_registry_check classification=illustrative reason="Registry source distribution validation script command" -->
```bash
python scripts/check_source_distribution.py --mode registry \
  --target x86_64-unknown-linux-musl
# On Windows, use --target x86_64-pc-windows-msvc.
```

Both modes use a fresh Cargo home and a working directory outside the checkout.
They inspect normalized manifests, reject unpatched or non-registry libSQL
implementations, and compare the connection-source SHA-256 with the committed
policy. They record compiler/LLVM, target, artifact and dependency versions,
registry identity and source digest. The shared smoke test runs 32 cycles of
real temporary databases through separate write/read CLI processes, verifying
persistence on reopen and successful teardown. The optional `--prebuilt` runs
the same smoke test against the checkout binary. A successful smoke test alone
does not prove the fix: allocation history can mask the original bug.

The release matrix validates packaged source and prebuilt binaries on every
target. Post-publish musl and Windows registry checks must pass before the
GitHub Release or npm packages are published. PR CI also exercises the
packaged path on those two platforms. Logs are retained as workflow artifacts.

For 0.3.0, Rust library consumers must upgrade do-harness crates together and
use `do_harness_db::Connection` or alias `do-harness-libsql` as `libsql`.
The public types come from a different crate identity; upstream `libsql` types
cannot be mixed with them. CLI behavior and database formats are unchanged.

## npm publishing

`integrations/npm/` holds the meta package (`do-harness`, a zero-policy
launcher) and five platform package templates. The npm-publish job downloads
the build artifacts, stages each platform package with its binary, and
publishes platform-first so the meta package's pinned `optionalDependencies`
resolve. Versions already on npm are skipped, so a partial run can be re-run.

The publisher protects the registry's `latest` dist-tag. It reads the current
`dist-tags.latest` and, when the version being published is older than it — an
out-of-order recovery publish — publishes that version under `--tag backfill`
instead. `npm publish` applies its `tag` (default `latest`) to the submitted
package, so an unguarded late publish would reset `latest` to the older version
rather than leave it on the newest release. The guard is pinned by
`scripts/publish-npm.sh --self-test` (the `publish-npm` sensor), which also pins
the fail-closed half: a registry query that errors, or a packument with no usable
`latest`, fails the run instead of being read as a first publish and silently
taking `latest`. The staging and version patching are exercised by the
`publish-npm.sh --dist … --dry-run` step in `verify.yml`.

The publisher's `UNAVAILABLE_PKGS` list names platform packages the registry
refuses. They are skipped with an explicit log line, and the meta package
publishes regardless — an unavailable pin is **inert**: npm filters an
`optionalDependency` by its `os`/`cpu` before fetching it, so a Linux/macOS
install never requests the Windows package (verified: clean install, clean
`npm ls`), and on Windows the missing package is skipped quietly while the shim
exits with release-zip guidance. Withholding the meta package instead made
`npx do-harness` return 404 for every Linux/macOS user, breaking the primary
install path documented in `README.md`. Before the list existed the loop
aborted on the 403, so every tag push ended with a red `npm-publish` job that
looked like a release failure while actually being the documented decision.
Keep `UNAVAILABLE_PKGS` in step with `UNAVAILABLE_PACKAGES` in
`integrations/npm/lib/platform.js`; the skill's `check-npm-sequence.sh --root .`
fails if the two disagree or if the meta publish is gated on the list again.

Committed `integrations/npm/**/package.json` versions are placeholders for
local tooling: `scripts/publish-npm.sh` patches the meta version and all five
`optionalDependencies` pins to the workspace version in the staging directory,
so a stale committed value can never be published.

The publisher probes each exact version in live and `--dry-run` modes, so a
partial rerun validates only the unpublished packages and never re-attempts an
immutable version.

Every package carries a README and a LICENSE, including the five platform
packages. npm includes those two files automatically *only* when the staged
package root holds one — its `package.json` docs list them among the files
"always included, regardless of settings", so the `files` allowlist neither
adds nor removes them — and the platform payload is assembled from a manifest
plus a binary. The shared text lives in `integrations/npm/platforms/README.md`
and `integrations/npm/LICENSE`; `scripts/publish-npm.sh` copies both into each
staged package and refuses to publish a stage that lost one. Before that
contract, the registry served `ERROR: No README data found!` for all five
platform packages and their `"license": "MIT"` shipped no licence text, while
the meta package — whose stage already copied both — looked correct.

`npm publish` writes to the registry and, because provenance is automatic in
GitHub Actions, to Sigstore's transparency log. Both fail transiently for
reasons the payload cannot influence: v0.11.0 lost four consecutive
`npm-publish` attempts to `TLOG_CREATE_ENTRY_ERROR … (500) unexpected result
from transparency log` and to `E409 Cannot publish over previously staged
version`. The publisher therefore

- retries a publish whose log matches a transient signature
  (`TLOG_CREATE_ENTRY_ERROR`, a transparency-log 5xx, `E500`/`E502`/`E503`/`E504`,
  connection resets), up to three attempts;
- treats `E409 … Cannot publish over previously staged version` as published,
  because it means an earlier attempt already claimed the version — the
  exact-version probe 404s during that window, since the public packument lags
  a publish ("Your package is being processed and may take a few minutes to
  become available");
- still fails closed on a permission denial (`OIDC permission denied`) and on
  any other error, and never disables provenance to get past a transient one.

Retrying is the documented recovery (npm/cli#10078 tracks the transparency-log
race). With it, one `npm-publish` run completes instead of needing a dispatch
re-run per package.

If the registry rejects a new platform package with HTTP 403
`Package name triggered spam detection`, treat it as a registry policy block,
not a release bug:

1. Leave the blocked platform package unpublished; the meta package still
   publishes, and its pin on the blocked name stays inert on other platforms.
2. Ask npm Support (<https://www.npmjs.com/support>, `support@npmjs.com`) to
   review the exact name, including its purpose and repository.
3. After clearance, rerun `scripts/publish-npm.sh`; it skips live siblings and
   publishes the platform package before the meta package. Remove the name from
   `UNAVAILABLE_PKGS` and `UNAVAILABLE_PACKAGES` at the same time.
4. Rename only if Support cannot clear the name, and only as a coordinated
   change across `integrations/npm/lib/platform.js`, the platform manifest, the
   meta `optionalDependencies`, the publisher target table, tests, and docs.
   Prefer the `@d-o-hub` scope or a sufficiently distinct name; never unpublish
   the live siblings.

`npm publish --dry-run` does not perform the registry's name-similarity check,
so a passing dry run is not proof that a new name will be accepted
([npm/cli#9188](https://github.com/npm/cli/issues/9188)).

The bootstrap -> configure -> OIDC order is executable, not prose:
`.agents/skills/npm-github-publish/scripts/check-npm-sequence.sh --root .`
validates the publisher order, the meta `optionalDependencies`, the platform
map, and this runbook's step order. Run `--self-test` to confirm each check can
still fail.

Validate the assembly locally without a token:

<!-- example: id=releasing_npm_local_assembly classification=illustrative reason="npm package assembly test script" -->
```bash
dist=$(mktemp -d)
for target in x86_64-unknown-linux-musl aarch64-unknown-linux-musl \
    x86_64-apple-darwin aarch64-apple-darwin; do
  name="do-harness-v0.2.1-${target}"
  mkdir -p "$dist/pkg/$name"
  cp target/release/do-harness "$dist/pkg/$name/do-harness"
  tar -czf "$dist/${name}.tar.gz" -C "$dist/pkg" "$name"
done
name="do-harness-v0.2.1-x86_64-pc-windows-msvc"
mkdir -p "$dist/pkg/$name"
cp target/release/do-harness "$dist/pkg/$name/do-harness.exe"
(cd "$dist/pkg" && zip -qr "$dist/${name}.zip" "$name")
bash scripts/publish-npm.sh --dist "$dist" --dry-run
```

The wrapper shim resolves the platform package relative to itself and execs
the binary with inherited stdio; `node --test integrations/npm/test/*.test.mjs`
covers resolution, arg passthrough, exit-code propagation, and the
missing/unsupported-platform diagnostics.

## Install channels

| Channel | Command | Windows |
|---------|---------|---------|
| npx (zero install) | `npx do-harness init` | yes (first-run download, fail-closed checksum verification) |
| npm dev dependency | `npm install -D do-harness && npx do-harness verify` | yes (same wrapper path) |
| Prebuilt installer | `curl -fsSL .../scripts/install.sh \| sh -s -- --version v0.2.1` | yes (Git Bash) |
| Release zip | unzip `do-harness-v<version>-x86_64-pc-windows-msvc.zip` | yes |
| cargo-binstall | `cargo binstall do-harness` | yes |
| crates.io source build | `cargo install do-harness --version 0.3.0 --locked` | yes |
| Vendored source | `cargo install --path vendor/do-harness/crates/do-harness` | yes |

Windows has no platform package on npm: the `do-harness-win32-x64` name is
blocked at the registry (HTTP 403 name screening). The npm rows above still
work on Windows because the wrapper downloads the release binary on first run
(fail-closed SHA-256 verification against the release `checksums.txt`, cached
under `%LOCALAPPDATA%\do-harness`); see docs/adoption.md#windows. Use the
installer, the release zip, or a cargo channel for fully offline installs.

For git hooks with an npm install, point `DO_HARNESS_BIN` at
`node_modules/.bin/do-harness` (the shim forwards arguments to the platform
binary) or install the CLI onto `PATH` with the shell installer.

## Rollback

Two different situations, and only the first is a rewrite:

**Before the release is published.** No immutable release exists yet, so the tag
can still be deleted or re-pointed and the tagged run can simply be re-run. Prefer
`gh workflow run release.yml -f tag=<tag>` when the fix is in the workflow rather
than in the tagged tree: a dispatch runs the current file against the tagged
commit, so nothing has to move. Re-pointing the tag is the heavier remedy, and it
is what `v0.1.2` did — its tag was pushed three times while the build matrix was
fixed. (Adding a `v*` tag ruleset that blocks tag updates would break exactly that
recovery, which is why the immutability setting is preferred over one.)

**After the release is published.** With immutable releases enabled, the assets
and the tag are locked: an asset cannot be added, replaced, or deleted, the tag
cannot move, and the tag name cannot be reused — even if the release is deleted
first. The title, the notes, and the pre-release/latest flags stay editable, so
`gh release edit <tag> --notes-file <file>` remains a valid fix for a body that
turned out wrong. Everything else is superseded, never rewritten:

| channel | recovery for a bad published version |
|---|---|
| GitHub Release | fix the notes; anything else waits for a new patch release |
| crates.io | `cargo yank --version <v>` (reversible by `--undo`) and publish a patch |
| npm | within 72h `npm unpublish do-harness@<v>`; afterwards `npm deprecate do-harness@<v> "superseded by <new>"`, then publish a patch |

Each recovery ends with a new version, so the fix follows "Cutting a release"
from step 1. A yanked or deprecated version stays installable for anyone who
already pinned it, which is why the superseding release is the real fix.

## SDK publishing

The release manager bumps both `do-harness-sdk` versions with the CLI.
`scripts/check-sdk-pack.sh --dist DIR` builds the Python wheel and source
distribution under `DIR/python` and the npm tarball under `DIR/npm`. It checks
that every package version matches the CLI before retaining the artifacts.

Both SDKs require the CLI's JSON envelopes to advertise `sdk_schema_version == 1`
and fail closed on any other value; bump the paired `SCHEMA_VERSION` in each
wrapper in the same release that changes the envelope shape.

Configure each registry before enabling its publish job in `release.yml`.

1. For PyPI, create a pending trusted publisher for `do-harness-sdk` with the
   repository owner and name, workflow `release.yml`, and environment
   `sdk-pypi`. Set the repository Actions variable `PUBLISH_SDK_PYPI=true`.
2. For npm, publish the first validated SDK tarball from an authorized maintainer
   account. Then configure the package's trusted publisher for this repository,
   workflow `release.yml`, and environment `sdk-npm`. Set the repository Actions
   variable `PUBLISH_SDK_NPM=true`.

The workflow builds the artifacts after the matching GitHub Release succeeds.
Each registry job downloads those artifacts and authenticates through GitHub
OIDC. A tagged recovery run can retry either registry after configuration. It
skips versions already present, and an older npm recovery version uses the
`backfill` dist-tag to preserve `latest`.

## Consumer Impact Matrix

Every GitHub Release body carries a **Consumer Impact Matrix**: a table that
tells each consumer group what the release does to it. The release job derives
it automatically with `scripts/release-impact-matrix.sh matrix <tag>` and
`release-notes.sh compose` places it between the curated header and the change
list, so no manual paste is involved and a release cannot ship without one
(`release-notes.sh check` refuses a body whose `## Consumer Impact` section is
missing or empty).

The matrix uses the same previous tag as the changelog. Changed paths can
affect several consumer groups. The adoption contract includes the config
parser, migrations, doctor checks, and scaffolded config templates. It uses
the definitions in [Versioning](versioning.md#contract-bump-rules).
Changes to the dependency lockfile feed the shipped binary and npm rows.
Documentation-only commits can mark the guides row as updated.

Include one line per required action in the pull request body. Use
`Consumer-Impact: <group> | <action>`, where the group is `cli`, `npm`,
`packs`, `guides`, or `contract`. For example, an adoption change can use
`Consumer-Impact: contract | Run do-harness migrate --write`. The release
workflow reads the PR bodies and includes these instructions in the **Action
required** column. Path and commit classification supplies the default wording
when a PR supplies no action. The action itself is free text: a pipe or an
angle bracket in it is escaped for the table cell, so
`Consumer-Impact: cli | run release next|eligible|prepare` reads literally
instead of ending the row. An entry that names no published group, or carries
no ` | ` separator, still fails the run before the body exists.

The composer and the matrix run from the control plane, with the payload named
through `--root`: the curated header, the artifact versions and the change range
stay the tagged tree's, and a fix to the composition itself reaches an
already-pushed tag. A tag cut before the matrix was introduced has no
`scripts/release-impact-matrix.sh` in its payload and keeps its original notes
format.

A payload-side composer was the v0.12.0 blocker: the tagged copy rejected a `|`
inside a Consumer-Impact action cell that the workflow ref already escapes, so
every recovery dispatch of that tag failed at `Compose release notes` with
`release-impact-matrix: invalid Consumer-Impact entry` (run 50041664742). With
the composer on the control plane, `gh workflow run release.yml -f tag=v0.12.0`
from a fixed `main` composes that tag's body and finishes a publication a
payload-only defect had blocked.

## Adopting this workflow in another repository

The automation described above is a working system, but it is *this*
repository's: the version lives in `[workspace.package].version`, five native
targets are built, three registries are published to, and `auto-release.yml`
calls a `do-harness` binary that only exists once this project has been installed.
Copying it into another repository therefore means rewriting it, and #916
records what that costs: about three thousand lines of YAML to adapt by hand and
five decisions — version source, build artifacts, publish destinations, the CLI
bootstrap, and the consumer groups — each of which fails silently when it is
wrong.

`do-harness release scaffold` generates that adaptation instead:

<!-- example: id=releasing_scaffold classification=illustrative reason="Adopting the release workflow in another repository" -->
```bash
do-harness release scaffold --dry-run   # what it found, and what it would write
do-harness release scaffold            # write the workflows, the runbook, and [release]
```

It reads the checkout rather than asking questions. The version source is the
first of `[workspace.package].version`, `[package].version`, a `VERSION` file, a
`package.json` `version`, or a Python `__version__` — a repository that keeps a
second copy is reported (`also detected:`) rather than silently decided, and
`--version-source` picks a different one. The build matrix is the five Cargo
triples this project ships, or `wasm32-unknown-unknown` when a manifest declares
a `cdylib`. Publish destinations follow from what can be published: a `[package]`
that does not opt out means crates.io, a `package.json` without `"private": true`
means npm, a Python project means PyPI, and a `GitHub` Release is always
published. `--target` and `--publish` replace any of those.

Four surfaces come out of it:

| Surface | What it does |
| --- | --- |
| `.github/workflows/release.yml` | A `v*.*.*` tag builds every artifact, packages it, then publishes; each publish job waits on the build whose artifacts it uploads. |
| `.github/workflows/auto-release.yml` | A push to `main` derives the next version, applies the batch threshold, applies the version, and opens the bump pull request. |
| `plans/release-workflow.md` | The runbook: what to pin, which secrets to hold, how a tag becomes a release, and what was left out. |
| `do-harness.toml` | The `[release]` table — created when absent, appended when the policy file has none, untouched when it already declares one. |

The version source it detects is written as a `[release]` target, so the adopter
gets the whole chain rather than a workflow that cannot find the version: a
single-crate manifest uses `cargo-package-version`, a `VERSION` file uses
`file-version` (`release prepare` rewrites the file, `release next` derives from
it), and a workspace keeps `cargo-workspace-version`.

Three rules make the output safe to adopt:

- **It names no repository.** Every identity is a `github.repository`,
  `github.ref_name`, or `github.event.repository.name` expression evaluated at
  run time. The one exception is the install line in `auto-release.yml`: it
  fetches the released binary, which is what removes the bootstrap problem —
  the adopter does not have to build the harness from source to gate a release
  with it.
- **It never restates the policy.** `auto-release.yml` calls `release next`,
  `release eligible`, and `release prepare`; the bump table, the patch-under-`0.1`
  rule, the rename hold, and the three-commit batch threshold stay in the binary.
  An adopter inherits the rules, not a copy that can drift.
- **An existing file is reported, never replaced.** These files are meant to be
  edited. A second run prints `unchanged` for identical content and `skipped`
  for edited content; `--force` is what overwrites, and `--dry-run` reports the
  same plan while writing nothing.

Two things are deliberately not generated. The consumer impact matrix stays
manual, because which consumers a change reaches is a property of the adopter,
and the actions are pinned to tags rather than commit SHAs, because a generator
that runs offline cannot resolve a SHA — pinning is the runbook's first step and
`do-harness verify --only action-pins` reports every reference that is still a
tag. `release scaffold --self-test` proves detection, rendering, and the write
rules hermetically, in any repository and without network access.

### What the generated chain covers, and what stays yours

The generator was reviewed against #682's acceptance list on an adopting Cargo
workspace: `crates/do-harness/tests/adoption_fixture.rs` renders it after an
`init` adoption, and `crates/do-harness/tests/release_scaffold.rs` asserts the
job graph below. Each step is **generated** (the emitted workflow does it),
**delegated** (the runbook hands it to the adopter), or **missing** (absent on
purpose):

| Step | Status | Where it comes from |
| --- | --- | --- |
| Derive the next version | generated | `auto-release.yml` calls `release next` and `release eligible`; the bump table, the patch-under-`0.1` rule, and the batch threshold stay in the binary |
| Propose the release pull request | generated | `auto-release.yml` runs `release prepare` and opens the bump pull request |
| Merge that pull request | delegated | a human merges it; neither generated workflow contains `gh pr merge` or an auto-merge trigger |
| Tag the merged commit | delegated | no generated job tags its own merge — that loops. `release.yml` acts on a pushed `v*.*.*` tag |
| Publish the configured channels | generated | `publish-crates-io`, `publish-github-release`, `publish-npm`, and `publish-pypi` follow detection or `--publish` |
| Order crates.io before the Release | generated | `publish-github-release` needs the crates.io publish and its registry wait, so the Release cannot precede it |
| Verify from the consumer side | generated | `consumer-check` installs the crate, the Release assets, and the npm package as a consumer would |
| Write the completion receipt | generated | `receipt` posts the `release/verified/<tag>` commit status, and it needs `consumer-check` |
| Record a partial publication | generated | every job records its stage in the journal (#951) and uploads it with `always()`; a publication that stopped before the Release, or a consumer installation that failed, ends with no receipt and `release recovery` reconciles it |
| Name no repository | generated | every identity is a `github.*` expression; the one `d-o-hub/do-harness` install line is the tool's own install surface, allowlisted by `helpers repo-links` |
| Immutable action references | delegated | the generator writes tag refs such as `actions/checkout@v4`, because resolving a 40-hex commit needs the network. Pinning is the runbook's first step, and `verify --only action-pins` names every reference that is still a tag |
| `yamllint` + `actionlint` + `action-pins` on the generated tree | delegated | the emitted YAML is block-style and lints clean; the adopter runs the three checks on its own tree, where its pins and its edits live |
| The consumer impact matrix | missing on purpose | which groups a change reaches is the adopter's property; the runbook says to add the section by hand |
| Registry grants and secrets | outside | #583's accounts are the adopter's; the fixture publishes to stubs and never contacts a registry |

Write behaviour is checked as two separate invocations rather than one:
`a_run_writes_the_workflows_the_runbook_and_the_release_table` runs `release
scaffold` with no flags and asserts the four surfaces exist afterwards, while
`a_dry_run_reports_the_plan_and_writes_nothing` runs `--dry-run` and asserts the
same plan is printed as `would create …` with neither the workflow nor
`do-harness.toml` on disk. The no-argument invocation writes; `--dry-run` is the
opt-out, not a preview of a staged commit. The boundary decision behind that,
and behind the two delegated rows above, is recorded in
[`plans/distribution-epic.md`](../plans/distribution-epic.md).

Two rows above are delegated rather than generated, and both were accepted as
deliberate deviations from #682's acceptance list on 2026-12-30 rather than
left as open work: **Immutable action references** stay tags, because resolving
a 40-hex commit needs the network and the generator runs offline, and the
**safe write default** stays the two-invocation sequence, because the accepted
plan is the documented first step of adoption. An adopter whose policy requires
SHAs pins them in the runbook's first step and gates with
`verify --only action-pins`.

The chain is proven offline rather than by a real publication:
`crates/do-harness/tests/release_publication_chain.rs` drives
`release journal record`, `release journal check`, and `release recovery`
through the stage sequence the generated workflow records, with authored
observation files standing in for the registry, the Release, and the commit
status. The successful control proves the whole chain; a publication that
stopped before the Release and a failed consumer installation both end without
a receipt; and the retry skips the artifacts the journal already verified. The
graph keeps the inversions those incidents paid for: the Release waits on the
registry, the receipt waits on the consumer check, and nothing in the chain tags
or merges on its own.

