
use builtin;
use str;

set edit:completion:arg-completer[do-harness] = {|@words|
    fn spaces {|n|
        builtin:repeat $n ' ' | str:join ''
    }
    fn cand {|text desc|
        edit:complex-candidate $text &display=$text' '(spaces (- 14 (wcswidth $text)))$desc
    }
    var command = 'do-harness'
    for word $words[1..-1] {
        if (str:has-prefix $word '-') {
            break
        }
        set command = $command';'$word
    }
    var completions = [
        &'do-harness'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand version 'Print CLI version information'
            cand verify 'Run computational sensors'
            cand check 'Run computational sensors'
            cand migrate 'Migrate do-harness.toml to the current configuration schema'
            cand list 'List sensor names'
            cand ls 'List sensor names'
            cand revalidate 'Report which scenarios, sensors, and checks an observed change invalidates, without running anything'
            cand explain 'Explain which sensors the current change selects, without running them'
            cand lint 'Lint the feedforward guides (AGENTS.md and skills) against the sensors'
            cand status 'Report verification evidence freshness without running sensors'
            cand sync 'Refresh `origin/main` and reconcile the local `main` branch'
            cand latest-main 'Refresh `origin/main` and reconcile the local `main` branch'
            cand pr 'Deterministic PR analysis (read-only; works in any git repository)'
            cand skills 'Inspect and select skills by progressive disclosure'
            cand init-db 'Apply pending database migrations'
            cand seed 'Seed invariants from plans/invariants.json'
            cand init 'Scaffold a harness workspace in a target directory'
            cand setup 'Configure optional web pack dependencies and environment after `init`'
            cand task 'Inspect and export task state'
            cand trace 'Record and list interaction traces'
            cand distill 'Extract a heuristic from a resolved trace into a skill. Review output against the anti-AI-slop checklist (.agents/skills/skill-creator/references/anti_ai_slop.md)'
            cand errors 'Inspect and clear fail-fast error signatures'
            cand loc 'Report line-of-code state for the 500-LOC invariant'
            cand split 'Extract a large top-level item into a sibling module'
            cand helpers 'Run the shipped helper sensors natively (commitlint/deps/audit/magic-numbers)'
            cand eval 'Validate skill structure and benchmark skill evals'
            cand hook 'Manage git hooks that run `do-harness verify`'
            cand doctor 'Run diagnostic checks on binary resolution and git hook health'
            cand metrics 'Report harness trends: sensor stats, strikes, eval pass-rate history'
            cand report 'Export recorded sensor executions (durations, exit codes, failures)'
            cand timeline 'Render an offline timeline of saved verification attempts (issue #647)'
            cand sensor 'Scaffold and validate a new sensor entry'
            cand learn 'Draft skill/guide updates from sensors that keep firing (never applies them)'
            cand overlap 'Rank skill pairs by guidance overlap (Tier-2 distinctiveness advisory)'
            cand maintenance 'Prune old beats and compact the state database'
            cand cleanup 'Reclaim build output, checkout worktrees, or orphaned checkouts'
            cand release 'Release tooling: derive the next version, compose, validate, and seed the `GitHub` Release body, and record or reconcile the publication journal'
            cand docs 'Verify the CLI-generated documentation blocks; `--write` rewrites them'
            cand invariants 'Guard the architecture decision record (`plans/invariants.json`)'
            cand compliance 'Print compliance mapping to OWASP Agentic Top 10, NIST AI RMF, and EU AI Act'
            cand audit-chain 'Recompute workflow event hash chain and report first divergence'
            cand dora 'Derive DORA deployment metrics from git history (deterministic, read-only)'
            cand ci-explain 'Explain a CI run''s failures and cancellations with local repro commands'
            cand ci 'Explain a CI run''s failures and cancellations with local repro commands'
            cand completions 'Generate shell completions'
            cand man 'Generate man page documentation'
            cand feedback 'Manage impact-gated feedback and issue proposals'
            cand job 'Run and inspect explicitly invoked unattended jobs'
            cand design-review 'Run an opt-in fresh-context design review (works in any git repository)'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;version'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;verify'= {
            cand --format 'Output format'
            cand --set 'Run only the sensors in this development signal set'
            cand --since 'Run only sensors applicable to the committed range `merge-base(<REF>, HEAD)..HEAD`; combine with `--changed` to union committed and uncommitted paths'
            cand --only 'Run only the named sensor (repeatable or comma-separated)'
            cand --exclude 'Exclude named sensors from the run'
            cand --jobs 'Maximum workspace concurrency with `--workspaces`; otherwise the maximum sensors in flight (overrides `jobs` in do-harness.toml)'
            cand --workspaces 'Select workspace directories or configs matching this root-relative glob'
            cand --unchanged 'Reuse recorded passing beats for sensors whose declared inputs are unchanged: `warn` (default) executes and advises, `skip` reuses without executing (requires --record), `run` always executes'
            cand --task 'Scope records and fail-fast strikes to this task id (or ''global'')'
            cand --evidence 'Write a machine-readable evidence artifact to path'
            cand --approver 'Approver identity recorded with `--bless` (defaults to `DO_HARNESS_APPROVER` or the git user email)'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --fail-fast 'Halt at the first failing sensor'
            cand --simulate 'Print the execution plan and exit without spawning a sensor or writing evidence (a pre-flight for agents and CI cost checks)'
            cand --changed 'Run only sensors applicable to the working-tree change'
            cand --record 'Persist beats and error signatures into the state database'
            cand --global 'Record unscoped beats in the global namespace'
            cand --strict 'Enforce strong evidence: exit non-zero on skips or missing timing/exit codes'
            cand --bless 'Lower or initialize blessed findings baselines from this run (requires --record; a bless never raises a baseline)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;check'= {
            cand --format 'Output format'
            cand --set 'Run only the sensors in this development signal set'
            cand --since 'Run only sensors applicable to the committed range `merge-base(<REF>, HEAD)..HEAD`; combine with `--changed` to union committed and uncommitted paths'
            cand --only 'Run only the named sensor (repeatable or comma-separated)'
            cand --exclude 'Exclude named sensors from the run'
            cand --jobs 'Maximum workspace concurrency with `--workspaces`; otherwise the maximum sensors in flight (overrides `jobs` in do-harness.toml)'
            cand --workspaces 'Select workspace directories or configs matching this root-relative glob'
            cand --unchanged 'Reuse recorded passing beats for sensors whose declared inputs are unchanged: `warn` (default) executes and advises, `skip` reuses without executing (requires --record), `run` always executes'
            cand --task 'Scope records and fail-fast strikes to this task id (or ''global'')'
            cand --evidence 'Write a machine-readable evidence artifact to path'
            cand --approver 'Approver identity recorded with `--bless` (defaults to `DO_HARNESS_APPROVER` or the git user email)'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --fail-fast 'Halt at the first failing sensor'
            cand --simulate 'Print the execution plan and exit without spawning a sensor or writing evidence (a pre-flight for agents and CI cost checks)'
            cand --changed 'Run only sensors applicable to the working-tree change'
            cand --record 'Persist beats and error signatures into the state database'
            cand --global 'Record unscoped beats in the global namespace'
            cand --strict 'Enforce strong evidence: exit non-zero on skips or missing timing/exit codes'
            cand --bless 'Lower or initialize blessed findings baselines from this run (requires --record; a bless never raises a baseline)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;migrate'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --diff 'Preview the required changes without writing (the default)'
            cand --write 'Apply the changes; refuses conflicts it cannot resolve'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;list'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --sets 'List development signal-set names instead of sensors'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;ls'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --sets 'List development signal-set names instead of sensors'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;revalidate'= {
            cand --set 'Report scope for this development signal set (default: all sensors)'
            cand --input 'Typed revalidation input file (JSON, schema version 1): paths an external trigger observed as changed, and whether that inventory is provably complete'
            cand --since 'Observe the committed range `merge-base(<REF>, HEAD)..HEAD`'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --changed 'Observe working-tree changes'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;explain'= {
            cand --set 'Explain this development signal set (default: all sensors)'
            cand --since 'Select by the committed range `merge-base(<REF>, HEAD)..HEAD`'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --changed 'Select by working-tree change instead of listing everything'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;lint'= {
            cand --format 'Output format'
            cand --only 'Report only this check; repeatable. An unknown name is a usage error that lists the valid checks, so this help does not repeat them and cannot drift from the linter''s own table'
            cand --max-warnings 'Fail when the warning count exceeds this budget'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --strict 'Fail on any warning (a zero warning budget)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;status'= {
            cand --set 'Check evidence for this development signal set'
            cand --evidence 'Read evidence from this file instead of the default artifact'
            cand --since 'Require evidence for the committed range `merge-base(<REF>, HEAD)..HEAD`'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;sync'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --switch 'Check out `main` first when the current branch is clean'
            cand --read-only 'Query the advertised `origin/main` without fetching or switching'
            cand --reset-diverged 'Back up and hard-reset a diverged `main` onto `origin/main` (implies switching to `main`; refuses a dirty worktree)'
            cand --status 'Include verification evidence freshness (no sensors run)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;latest-main'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --switch 'Check out `main` first when the current branch is clean'
            cand --read-only 'Query the advertised `origin/main` without fetching or switching'
            cand --reset-diverged 'Back up and hard-reset a diverged `main` onto `origin/main` (implies switching to `main`; refuses a dirty worktree)'
            cand --status 'Include verification evidence freshness (no sensors run)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;pr'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand no-effect 'Report the prospective merge impact of a PR or revision range'
            cand review 'Emit the semantic residual: changed units evidence could not prove'
            cand ready 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations'
            cand readiness 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations'
            cand check 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations'
            cand approve-runs 'Approve the held workflow runs of a release pull request; anything outside the release policy (branch, workflow, actor) is listed and left for human review'
            cand checks 'Classify a pull request''s CI checks and commit statuses; fail closed on unknown'
            cand waivers 'Classify patch-coverage residue: waivable classes and lines needing tests'
            cand disposition 'Record a structured disposition for a review, thread, comment, or finding'
            cand findings 'Collect and classify findings (annotations, code scanning, artifacts) and track issues'
            cand sweep 'Orchestrate a deterministic, sequential PR sweep (read-only by default)'
            cand explain 'Explain one operation''s effective repository rule, read-only and without any `gh` call: `merge` currently resolves `author_policy` only'
            cand update-base 'Update a pull request''s branch to the latest base without overwriting author work (default is read-only; `--execute` acts only on an authorized own/known-bot head)'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;pr;no-effect'= {
            cand --base 'Base revision (local mode; requires --head)'
            cand --head 'Head revision (local mode; requires --base)'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --no-fetch 'Do not fetch the commits the proof needs'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;pr;review'= {
            cand --base 'Base revision (local mode; requires --head)'
            cand --head 'Head revision (local mode; requires --base)'
            cand --view 'Review payload view'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --recompute 'Ignore the cached report and recompute from scratch'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;pr;ready'= {
            cand --expected-receipt 'Re-validate a previously issued authorization receipt (the full `pr ready --format json` report file). The snapshot is recomputed'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;pr;readiness'= {
            cand --expected-receipt 'Re-validate a previously issued authorization receipt (the full `pr ready --format json` report file). The snapshot is recomputed'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;pr;check'= {
            cand --expected-receipt 'Re-validate a previously issued authorization receipt (the full `pr ready --format json` report file). The snapshot is recomputed'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;pr;approve-runs'= {
            cand --branch 'Release branch to approve (must match `release/*`)'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --dry-run 'List the runs that would be approved without approving anything'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;pr;checks'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;pr;waivers'= {
            cand --base 'Base revision (local mode; requires --head)'
            cand --head 'Head revision (local mode; requires --base)'
            cand --patch 'Patch file (unified diff) instead of a revision range'
            cand --lcov 'Measured lcov report to classify'
            cand --since 'Previous lcov report: also report the changed lines covered since'
            cand --strip-prefix 'Prefix stripped from `SF:` paths (a CI checkout path)'
            cand --format 'Output format; `text` prints the paste-ready review comment'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;pr;disposition'= {
            cand --decision 'Decision for the item (fixed, non-actionable, or waived)'
            cand --head 'Full head commit SHA to bind the disposition to'
            cand --reason 'Concrete rationale for the decision'
            cand --evidence 'Optional evidence SHA (required if decision is fixed)'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;pr;findings'= {
            cand --issues 'Issue creation mode: `plan` (preview only) or `create`'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;pr;sweep'= {
            cand --pr 'Sweep only this pull request number'
            cand --wait 'Wait bound (seconds) for CI and post-merge verification'
            cand --author-policy 'Who this sweep may merge: `owned` (default) or `owned-or-external-green`. Overrides `[pr] author_policy`'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --all 'Sweep every open pull request'
            cand --dry-run 'Read-only inventory and report (the default)'
            cand --execute 'Authorize owned/bot branch updates and auto-merge disarm'
            cand --merge 'Also authorize eligible merges and closures (requires --execute)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;pr;explain'= {
            cand --author-policy 'Who `pr sweep` may merge: `owned` (default) or `owned-or-external-green`. Overrides `[pr] author_policy`'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;pr;update-base'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --execute 'Execute the update (default is a read-only report)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;pr;help'= {
            cand no-effect 'Report the prospective merge impact of a PR or revision range'
            cand review 'Emit the semantic residual: changed units evidence could not prove'
            cand ready 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations'
            cand approve-runs 'Approve the held workflow runs of a release pull request; anything outside the release policy (branch, workflow, actor) is listed and left for human review'
            cand checks 'Classify a pull request''s CI checks and commit statuses; fail closed on unknown'
            cand waivers 'Classify patch-coverage residue: waivable classes and lines needing tests'
            cand disposition 'Record a structured disposition for a review, thread, comment, or finding'
            cand findings 'Collect and classify findings (annotations, code scanning, artifacts) and track issues'
            cand sweep 'Orchestrate a deterministic, sequential PR sweep (read-only by default)'
            cand explain 'Explain one operation''s effective repository rule, read-only and without any `gh` call: `merge` currently resolves `author_policy` only'
            cand update-base 'Update a pull request''s branch to the latest base without overwriting author work (default is read-only; `--execute` acts only on an authorized own/known-bot head)'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;pr;help;no-effect'= {
        }
        &'do-harness;pr;help;review'= {
        }
        &'do-harness;pr;help;ready'= {
        }
        &'do-harness;pr;help;approve-runs'= {
        }
        &'do-harness;pr;help;checks'= {
        }
        &'do-harness;pr;help;waivers'= {
        }
        &'do-harness;pr;help;disposition'= {
        }
        &'do-harness;pr;help;findings'= {
        }
        &'do-harness;pr;help;sweep'= {
        }
        &'do-harness;pr;help;explain'= {
        }
        &'do-harness;pr;help;update-base'= {
        }
        &'do-harness;pr;help;help'= {
        }
        &'do-harness;skills'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand suggest 'Rank skills by relevance to a query using metadata only'
            cand drift 'Check manifest-managed shared skills against their pinned digests'
            cand docs 'Check that `docs/skills.md` documents exactly the skills in the tree and that relative links in skill entry points resolve; `--fix` rebuilds the catalog table'
            cand refresh-validator 'Replace only the installed skill-creator structure validator'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;skills;suggest'= {
            cand --query 'Task description to match against skill metadata'
            cand --limit 'Maximum number of candidates to return'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;skills;drift'= {
            cand --manifest 'Manifest to read; defaults to `.agents/skills-manifest.toml`'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --strict 'Fail (exit 2) when no manifest exists instead of passing with "nothing to check"'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;skills;docs'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --fix 'Rebuild the catalog table from skill frontmatter, keeping stated purposes and leaving new rows empty for the author to fill'
            cand --commands 'Validate documented `do-harness` invocations against the compiled Clap tree. Covers skill files, their referenced examples, and reverse completeness for `docs/cli.md`'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;skills;refresh-validator'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;skills;help'= {
            cand suggest 'Rank skills by relevance to a query using metadata only'
            cand drift 'Check manifest-managed shared skills against their pinned digests'
            cand docs 'Check that `docs/skills.md` documents exactly the skills in the tree and that relative links in skill entry points resolve; `--fix` rebuilds the catalog table'
            cand refresh-validator 'Replace only the installed skill-creator structure validator'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;skills;help;suggest'= {
        }
        &'do-harness;skills;help;drift'= {
        }
        &'do-harness;skills;help;docs'= {
        }
        &'do-harness;skills;help;refresh-validator'= {
        }
        &'do-harness;skills;help;help'= {
        }
        &'do-harness;init-db'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --check 'Report pending migrations and exit non-zero when any are pending'
            cand --dry-run 'Report pending migrations without applying them (exit 0)'
            cand -y 'Skip the interactive confirmation prompt'
            cand --yes 'Skip the interactive confirmation prompt'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;seed'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --prune 'Delete invariants no longer present in plans/invariants.json'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;init'= {
            cand --language 'Language pack to scaffold (default: detect from the repository)'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --force 'Overwrite existing files'
            cand --no-seed 'Do not seed invariants'
            cand --minimal 'Minimal setup without extra skills'
            cand --no-gitignore 'Skip creating/modifying .gitignore'
            cand --inspect 'Inspect repository and report candidate signals without writing files'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;setup'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand web 'Bootstrap the web audit pack: check the playwright/@axe-core/playwright/ lighthouse peer dependencies, install what is missing, and patch `do-harness.toml` with the `WEB_AUDIT_*` environment block'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;setup;web'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -y 'Skip the interactive install prompt and install missing dependencies'
            cand --yes 'Skip the interactive install prompt and install missing dependencies'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;setup;help'= {
            cand web 'Bootstrap the web audit pack: check the playwright/@axe-core/playwright/ lighthouse peer dependencies, install what is missing, and patch `do-harness.toml` with the `WEB_AUDIT_*` environment block'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;setup;help;web'= {
        }
        &'do-harness;setup;help;help'= {
        }
        &'do-harness;task'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand ready 'Print the deterministic readiness projection (read-only, #753)'
            cand claim 'Atomically claim a task for one worker (cooperative, opt-in)'
            cand release 'Release the caller''s own claim with its fencing token'
            cand recover 'Explicitly recover an abandoned claim; the old token becomes stale'
            cand claims 'List claims, active first, in stable task order'
            cand dep 'Manage dependency edges between tasks'
            cand barrier 'Record an integration barrier receipt after combined predecessor work was verified in the integration checkout'
            cand export 'Write the task list to plans/tasks.json or specified output'
            cand import 'Validate plans/tasks.json against the state database'
            cand list 'Print tasks from the state database'
            cand show 'Show details for a specific task'
            cand context 'Assemble a bounded, read-only resume context for a task'
            cand add 'Add a task in `pending` state'
            cand advance 'Advance the task''s subtask pointer'
            cand done 'Mark a task done once its sensor-gated subtasks have passed'
            cand fail 'Mark a task failed'
            cand remove 'Remove or cancel a task'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;task;ready'= {
            cand --format 'Output format'
            cand --revision 'Integrated revision the barrier evidence must be bound to; defaults to the workspace HEAD'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;claim'= {
            cand --owner 'Opaque worker identity (session id, host, or human-chosen name)'
            cand --scope 'Declared write scope (path glob). Conservative hint: claims with overlapping or undeclared scopes are refused while another claim is active'
            cand --revision 'Integrated revision the barrier evidence must be bound to; defaults to the workspace HEAD'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;release'= {
            cand --claim 'Opaque claim token printed by `task claim`'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;recover'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;claims'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;dep'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand add 'Declare that a task must not start before another task is done'
            cand remove 'Remove a dependency edge'
            cand list 'List every dependency edge in stable order'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;task;dep;add'= {
            cand --on 'Predecessor task id'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --barrier 'Require an integration barrier receipt: combined predecessor work must be verified in the integration checkout before this task may start or complete'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;dep;remove'= {
            cand --on 'Predecessor task id'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;dep;list'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;dep;help'= {
            cand add 'Declare that a task must not start before another task is done'
            cand remove 'Remove a dependency edge'
            cand list 'List every dependency edge in stable order'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;task;dep;help;add'= {
        }
        &'do-harness;task;dep;help;remove'= {
        }
        &'do-harness;task;dep;help;list'= {
        }
        &'do-harness;task;dep;help;help'= {
        }
        &'do-harness;task;barrier'= {
            cand --revision 'Exact integrated revision the verification ran against'
            cand --predecessor 'Accepted predecessor revision, `<task-id>=<revision>`. Repeatable'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;export'= {
            cand -o 'Output file path or - for stdout'
            cand --output 'Output file path or - for stdout'
            cand --format 'Output format (json/text)'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --stdout 'Write directly to stdout instead of file'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;import'= {
            cand --file 'Snapshot file (defaults to plans/tasks.json under the root)'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --check 'Exit non-zero when the snapshot and database drift'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;list'= {
            cand --status 'Filter tasks by status (pending, `in_progress`, completed, failed)'
            cand --method 'Filter tasks by method name'
            cand --parent 'Filter tasks by parent ID'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;show'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;context'= {
            cand --format 'Output format'
            cand --max-bytes 'Maximum rendered bytes; task identity and the next action always survive, so a very small budget is a floor, not a truncation'
            cand --dispatch-check 'Opt-in obsolete-assignment detection (#744): compare the task''s declared paths at a planning revision against a target revision. Format: `<planning-sha>:<target-sha>:<path1,path2,...>`. Read-only; only exact evidence still valid at the target justifies a skip'
            cand --prior-context 'Opt-in incremental skill context (#890): a prior context scope (repository, task, worktree, policy) the caller still holds. Unchanged skill references are omitted; changed or unknown ones are always included. Format: `<repo>:<task-id>:<worktree>:<policy>`'
            cand --advisory-file 'Opt-in advisory recommendation fixture (#890): a local JSON file with `scope` and `hint` fields. Advisory provenance is shown separately; suggestions are never executed'
            cand --peer-summary 'Opt-in peer findings summary (#890 optional): a local JSON file with redacted peer findings. Detail reads are caller-requested'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;add'= {
            cand --method 'Name of HTN method defined in plans/methods.json'
            cand --parent 'Parent task id'
            cand --precondition 'Recorded precondition guard'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;advance'= {
            cand --claim 'Claim token; required when the task is actively claimed'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --dry-run 'Perform dry run without state changes'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;done'= {
            cand --claim 'Claim token; required when the task is actively claimed'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --dry-run 'Perform dry run without state changes'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;fail'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;remove'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;task;help'= {
            cand ready 'Print the deterministic readiness projection (read-only, #753)'
            cand claim 'Atomically claim a task for one worker (cooperative, opt-in)'
            cand release 'Release the caller''s own claim with its fencing token'
            cand recover 'Explicitly recover an abandoned claim; the old token becomes stale'
            cand claims 'List claims, active first, in stable task order'
            cand dep 'Manage dependency edges between tasks'
            cand barrier 'Record an integration barrier receipt after combined predecessor work was verified in the integration checkout'
            cand export 'Write the task list to plans/tasks.json or specified output'
            cand import 'Validate plans/tasks.json against the state database'
            cand list 'Print tasks from the state database'
            cand show 'Show details for a specific task'
            cand context 'Assemble a bounded, read-only resume context for a task'
            cand add 'Add a task in `pending` state'
            cand advance 'Advance the task''s subtask pointer'
            cand done 'Mark a task done once its sensor-gated subtasks have passed'
            cand fail 'Mark a task failed'
            cand remove 'Remove or cancel a task'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;task;help;ready'= {
        }
        &'do-harness;task;help;claim'= {
        }
        &'do-harness;task;help;release'= {
        }
        &'do-harness;task;help;recover'= {
        }
        &'do-harness;task;help;claims'= {
        }
        &'do-harness;task;help;dep'= {
            cand add 'Declare that a task must not start before another task is done'
            cand remove 'Remove a dependency edge'
            cand list 'List every dependency edge in stable order'
        }
        &'do-harness;task;help;dep;add'= {
        }
        &'do-harness;task;help;dep;remove'= {
        }
        &'do-harness;task;help;dep;list'= {
        }
        &'do-harness;task;help;barrier'= {
        }
        &'do-harness;task;help;export'= {
        }
        &'do-harness;task;help;import'= {
        }
        &'do-harness;task;help;list'= {
        }
        &'do-harness;task;help;show'= {
        }
        &'do-harness;task;help;context'= {
        }
        &'do-harness;task;help;add'= {
        }
        &'do-harness;task;help;advance'= {
        }
        &'do-harness;task;help;done'= {
        }
        &'do-harness;task;help;fail'= {
        }
        &'do-harness;task;help;remove'= {
        }
        &'do-harness;task;help;help'= {
        }
        &'do-harness;trace'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand add 'Record a trace of an executed command and its resolution'
            cand list 'Print traces for a session'
            cand find 'Find recorded traces by a literal fragment of a command, error, or resolution'
            cand sessions 'List distinct trace session identifiers'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;trace;add'= {
            cand --session 'Session identifier grouping related traces'
            cand --task 'Owning task id'
            cand --command 'The command that was executed'
            cand --error-diff 'Error diff or failure output captured'
            cand --resolution-steps 'Steps taken to resolve the failure'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;trace;list'= {
            cand --session 'Session identifier'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;trace;find'= {
            cand --query 'Literal text to match; `%` and `_` are matched literally'
            cand --limit 'Maximum number of matches'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;trace;sessions'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;trace;help'= {
            cand add 'Record a trace of an executed command and its resolution'
            cand list 'Print traces for a session'
            cand find 'Find recorded traces by a literal fragment of a command, error, or resolution'
            cand sessions 'List distinct trace session identifiers'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;trace;help;add'= {
        }
        &'do-harness;trace;help;list'= {
        }
        &'do-harness;trace;help;find'= {
        }
        &'do-harness;trace;help;sessions'= {
        }
        &'do-harness;trace;help;help'= {
        }
        &'do-harness;distill'= {
            cand --skill 'Skill the heuristic belongs to'
            cand --pattern 'Generalized pattern to record'
            cand --description 'When the pattern applies'
            cand --from-trace 'Source trace id; required as evidence of a resolved fix'
            cand --min-strikes 'Strike count at or above which a signature sculpts a scaffold (default: the fail-fast threshold)'
            cand --task 'Scope strike lookup to this task id'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --from-strikes 'Generate a starter skill scaffold from recorded sensor strikes (AGENTS.md §6 steering loop) instead of distilling from a trace'
            cand --to-fixture 'Raise the skill''s pass-rate bar after this recovery (review ticks anti-AI-slop checklist first)'
            cand --dry-run 'Perform dry run without modifying skill files'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;errors'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand list 'List fail-fast error signatures (prefixed with `sensor:`)'
            cand clear 'Clear fail-fast error signatures (`--sensor sensor:<name>`)'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;errors;list'= {
            cand --task 'Scope to one task id'
            cand --scope 'Filter by workstream scope (`branch:<name>`, `task:<id>`, `global`, or `all` for every workstream)'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;errors;clear'= {
            cand --sensor 'Only clear this signature key (e.g. `sensor:<name>`)'
            cand --task 'Only clear signatures for this task id'
            cand --scope 'Only clear signatures for this workstream scope (`branch:<name>`, `task:<id>`, `global`, or `all` for every workstream)'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --force 'Allow clearing every workstream without a filter'
            cand --dry-run 'Perform dry run without clearing'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;errors;help'= {
            cand list 'List fail-fast error signatures (prefixed with `sensor:`)'
            cand clear 'Clear fail-fast error signatures (`--sensor sensor:<name>`)'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;errors;help;list'= {
        }
        &'do-harness;errors;help;clear'= {
        }
        &'do-harness;errors;help;help'= {
        }
        &'do-harness;loc'= {
            cand --dir 'Scan directory, relative to workspace root (repeatable or comma-separated)'
            cand --ext 'Scan extension (repeatable or comma-separated, e.g. rs, ts, tsx)'
            cand --format 'Output format'
            cand --test-globs 'Glob for a file the ceiling does not gate (repeatable or comma-separated). Defaults to the conventional test paths (`tests/**`, `**/tests/**`, `**/*_test.*`, `**/*_tests.*`, `**/tests.*`); pass an empty value to gate every measured file'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --warn 'Show only files at or above the 450-line decomposition threshold'
            cand --strict 'Fail (exit 1) when any measured file exceeds the 500-line ceiling, or when the resolved scope matches no file at all. This is the gate the `loc` sensor runs; without it the command only reports'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;split'= {
            cand --target 'Name the sibling module instead of deriving it from the item'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --dry-run 'Print the plan without writing files'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;helpers'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand commitlint 'Enforce conventional commits with lowercase subjects (commitlint sensor)'
            cand deps 'Dependency-direction and cargo-deny gate (deps sensor)'
            cand ci-workflow-costs 'Machine-readable CI workflow cost report and baseline validity check (ci-workflow-costs sensor)'
            cand audit '`RustSec` advisory scan via cargo-audit (audit sensor)'
            cand privacy 'Non-placeholder email addresses in the shipped templates, skills, or `AGENTS.md` (privacy sensor)'
            cand promotions 'Coherence gate for recorded `*-promotion` decisions against the shipped guardian-proxy default features (check-promotions sensor)'
            cand untrusted-ingest 'Prove the attacker-controlled ingest skills hold no dynamic-execution sink (untrusted-ingest sensor)'
            cand repo-links 'No shipped surface may name this repository where the current one is meant (repo-links sensor)'
            cand magic-numbers 'Numeric literals that carry meaning must be named constants (magic-numbers sensor)'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;helpers;commitlint'= {
            cand --message 'Lint the single subject in FILE (git commit-msg hook)'
            cand --count 'History window size (default 1; env: `DO_HARNESS_COMMITLINT_COUNT`)'
            cand --range 'Lint every subject in a git rev-list range'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;helpers;deps'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;helpers;ci-workflow-costs'= {
            cand --baseline 'Baseline metrics dataset (default: `plans/ci-workflow-costs.json` under the workspace root)'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --check 'Validate the dataset and print the verdict instead of the report'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;helpers;audit'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;helpers;privacy'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;helpers;promotions'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;helpers;untrusted-ingest'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;helpers;repo-links'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --self-test 'Prove both directions over a synthetic tree instead of scanning'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;helpers;magic-numbers'= {
            cand --limit 'Findings printed before the count; `0` prints every finding'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;helpers;help'= {
            cand commitlint 'Enforce conventional commits with lowercase subjects (commitlint sensor)'
            cand deps 'Dependency-direction and cargo-deny gate (deps sensor)'
            cand ci-workflow-costs 'Machine-readable CI workflow cost report and baseline validity check (ci-workflow-costs sensor)'
            cand audit '`RustSec` advisory scan via cargo-audit (audit sensor)'
            cand privacy 'Non-placeholder email addresses in the shipped templates, skills, or `AGENTS.md` (privacy sensor)'
            cand promotions 'Coherence gate for recorded `*-promotion` decisions against the shipped guardian-proxy default features (check-promotions sensor)'
            cand untrusted-ingest 'Prove the attacker-controlled ingest skills hold no dynamic-execution sink (untrusted-ingest sensor)'
            cand repo-links 'No shipped surface may name this repository where the current one is meant (repo-links sensor)'
            cand magic-numbers 'Numeric literals that carry meaning must be named constants (magic-numbers sensor)'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;helpers;help;commitlint'= {
        }
        &'do-harness;helpers;help;deps'= {
        }
        &'do-harness;helpers;help;ci-workflow-costs'= {
        }
        &'do-harness;helpers;help;audit'= {
        }
        &'do-harness;helpers;help;privacy'= {
        }
        &'do-harness;helpers;help;promotions'= {
        }
        &'do-harness;helpers;help;untrusted-ingest'= {
        }
        &'do-harness;helpers;help;repo-links'= {
        }
        &'do-harness;helpers;help;magic-numbers'= {
        }
        &'do-harness;helpers;help;help'= {
        }
        &'do-harness;eval'= {
            cand --skill 'Restrict evaluation to this skill directory name'
            cand --format 'Output format'
            cand --approver 'Approver identity recorded with `--bless` (defaults to `DO_HARNESS_APPROVER` or the git user email)'
            cand --agent-cmd 'Run once per eval case instead of the deterministic walkthrough. cwd is the sandbox root; the prompt is in `$DO_HARNESS_PROMPT` and on stdin. Captured output is redacted and bounded; stdout is saved to `agent_stdout.txt` for assertions'
            cand --agent-timeout 'Kill an agent run after this many seconds'
            cand --agent-env 'Pass NAME from the caller''s environment into agent trials (repeatable). Unnamed inherited variables are scrubbed and HOME starts fresh per trial'
            cand --agent-executor 'Verify an external isolation mechanism (a container/VM wrapper) before any trial runs; a template with {cmd} (the agent command) and optional {root} (the sandbox path). A failed probe refuses the run instead of falling back to trusted-local'
            cand --agent-network 'Declared network reach of isolated trials: `blocked` (default) or `inherited`; recorded in the report and checked by the probe'
            cand --trials 'Repeated trials per eval arm, each in a fresh sandbox (default: 1)'
            cand --base 'Base revision for `--plan`; the comparison point is its merge base with `--head`'
            cand --head 'Head revision for `--plan` (default: `HEAD`)'
            cand --limit 'Runs listed per skill for `--history`'
            cand --compare-base 'Base revision for `--compare-revisions` (the "before" side)'
            cand --compare-head 'Head revision for `--compare-revisions` (default: `HEAD`)'
            cand --agent-model 'Model name to record in the run identity for `--agent-cmd` trials. It is a declared label only: the harness never infers a model from a command'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --bless 'Re-baseline graders and update pass-rate floor on green run'
            cand --list-skills 'List available skills'
            cand --fail-fast 'Halt on first failing evaluation'
            cand --dry-run 'Perform dry-run evaluation'
            cand --no-lift 'Skip the without-skill baseline run (no Skill Lift measured)'
            cand --strict-fixtures 'Fail skills whose fixture has dataset-quality gaps (thin cases, no negative out-of-scope case)'
            cand --drift 'Read-only drift diagnostics: report missing/duplicate case IDs, broken fixture and grader references, ungraded assertions, grader identity drift and uncovered mapped paths as review signals; run no trials, rewrite nothing, exit 0'
            cand --plan 'Plan which evals a committed change affects, read-only: resolve the revisions, match the changed paths against the `[eval-plan]` mappings and report the selected skills. Runs no trial, writes no state, and widens to the full suite whenever the change cannot be bounded'
            cand --history 'Read-only history: list the eval runs the harness recorded, with the comparison identity each one was recorded under'
            cand --compare 'With `--history`, pair each skill''s newest run with the newest earlier run recorded under the same identity and report the verdict'
            cand --compare-revisions 'Compare two revisions on frozen cases and report per-case regressions. Runs the same case set against clean isolated snapshots of `--compare-base` and `--compare-head`; the caller''s working tree is never touched'
            cand --root-skill 'Also discover a repository-root `SKILL.md` as a product skill alongside the tooling skills under `.agents/skills`. When a root skill exists and no explicit `--skill` is named, only the product skill is graded'
            cand --root-skill-only 'Select only the repository-root `SKILL.md`, ignoring `.agents/skills`'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;hook'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand install 'Write pre-commit and pre-push hooks into `.git/hooks/`'
            cand uninstall 'Remove managed hooks, leaving foreign hook files untouched'
            cand status 'Show whether the managed hooks and release binary are present'
            cand diff 'Show diff between installed hooks and current templates'
            cand guard 'Refuse a commit on a protected branch (run by the pre-commit hook)'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;hook;install'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --force 'Overwrite foreign (unmanaged) hook files'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;hook;uninstall'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;hook;status'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;hook;diff'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;hook;guard'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;hook;help'= {
            cand install 'Write pre-commit and pre-push hooks into `.git/hooks/`'
            cand uninstall 'Remove managed hooks, leaving foreign hook files untouched'
            cand status 'Show whether the managed hooks and release binary are present'
            cand diff 'Show diff between installed hooks and current templates'
            cand guard 'Refuse a commit on a protected branch (run by the pre-commit hook)'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;hook;help;install'= {
        }
        &'do-harness;hook;help;uninstall'= {
        }
        &'do-harness;hook;help;status'= {
        }
        &'do-harness;hook;help;diff'= {
        }
        &'do-harness;hook;help;guard'= {
        }
        &'do-harness;hook;help;help'= {
        }
        &'do-harness;doctor'= {
            cand --format 'Output format'
            cand --client-profile 'Opt-in client capability profile (JSON). Default diagnostics are unchanged when it is omitted'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --strict 'Strictly enforce warning checks as failures'
            cand --client-probe 'Run the profile''s pinned observation adapter instead of reading recorded observations. Requires `--client-profile`'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
            cand pr-policy 'Check repository PR merge policy against configured expectations'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;doctor;pr-policy'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;doctor;help'= {
            cand pr-policy 'Check repository PR merge policy against configured expectations'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;doctor;help;pr-policy'= {
        }
        &'do-harness;doctor;help;help'= {
        }
        &'do-harness;metrics'= {
            cand --format 'Output format'
            cand --sensor 'Filter by sensor name'
            cand --skill 'Filter by skill name'
            cand --since 'Filter metrics since a Unix timestamp in seconds'
            cand --scope 'Filter by workstream scope (e.g. `branch:main`, `task:1`, `global`, or `all`). Defaults to the current git branch'
            cand --task 'Filter by task id (equivalent to `--scope task:<ID>`)'
            cand --branch 'Filter by branch name (equivalent to `--scope branch:<NAME>`)'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --all 'Aggregate across all workstreams and scopes'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
            cand pr 'PR-loop measures: time-to-green, pushes per green, waivers, comments, cancelled runs, reruns'
            cand tokens 'Agent token usage: read one agent CLI''s session counters read-only, print the report, and record a metrics event'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;metrics;pr'= {
            cand --repo 'Repository as OWNER/NAME (any repository the caller can read)'
            cand --since 'Window: a duration (`30d`, `12h`, `2w`) or a date (`YYYY-MM-DD`)'
            cand --limit 'Maximum pull requests measured, newest first'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --recompute 'Ignore the cached snapshot and refetch'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;metrics;tokens'= {
            cand --source 'Which CLI''s counters to read'
            cand --store 'Session store: the `OpenCode` database (default `$XDG_DATA_HOME/opencode/opencode.db`) or the `Vibe` session logs directory (default `$VIBE_HOME/logs/session`)'
            cand --db 'Session store: the `OpenCode` database (default `$XDG_DATA_HOME/opencode/opencode.db`) or the `Vibe` session logs directory (default `$VIBE_HOME/logs/session`)'
            cand --session 'Restrict to these session ids (repeatable). Explicit ids work across directories and bypass the limit; every one must exist, or the run fails naming the missing id and writes no event'
            cand --limit 'Cap the number of sessions (default 1, or 20 with --all)'
            cand --directory 'Directory to scope the session selection to (default: the current directory). The scope is applied before the newest implicit session is chosen and before the limit, so another project''s session is never attributed to this one'
            cand --out 'Event file path (default: the dated events directory)'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --all 'Report every session in the directory, newest first'
            cand --report 'Print the report only; write no event file'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;metrics;help'= {
            cand pr 'PR-loop measures: time-to-green, pushes per green, waivers, comments, cancelled runs, reruns'
            cand tokens 'Agent token usage: read one agent CLI''s session counters read-only, print the report, and record a metrics event'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;metrics;help;pr'= {
        }
        &'do-harness;metrics;help;tokens'= {
        }
        &'do-harness;metrics;help;help'= {
        }
        &'do-harness;report'= {
            cand --format 'Output format'
            cand --sensor 'Filter by sensor name'
            cand --since 'Inclusive window start as a Unix timestamp in seconds'
            cand --until 'Inclusive window end as a Unix timestamp in seconds'
            cand --scope 'Filter by workstream scope (e.g. `branch:main`, `task:1`, `global`, or `all`). Defaults to the current git branch'
            cand --task 'Filter by task id (equivalent to `--scope task:<ID>`)'
            cand --branch 'Filter by branch name (equivalent to `--scope branch:<NAME>`)'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --all 'Aggregate across all workstreams and scopes'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;timeline'= {
            cand --evidence 'Saved evidence artifact, in attempt order (repeat once per attempt)'
            cand --status 'Captured `status --format json` snapshot (repeat once per observation)'
            cand --out 'Write the rendered timeline here; `-` writes to stdout (default: timeline.html for HTML, stdout for JSON)'
            cand --format 'Output format'
            cand --client 'Client namespace the capturing agent identifies itself with'
            cand --session 'Caller-chosen session id; resumed runs reuse it'
            cand --set 'Signal set to capture (`verify --set <SET>`)'
            cand --task 'Task to attribute the attempt to; recording stays off, so no beat is written'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --capture 'Capture one attempt for an explicit agent session instead of rendering'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;sensor'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand new 'Add a validated `[[sensors]]` entry to do-harness.toml'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;sensor;new'= {
            cand --arg 'One argv element; repeat once for the program and once per argument'
            cand --when-changed 'Restrict the sensor to changes matching this glob; repeatable'
            cand --set 'Add the sensor to this already-declared signal set'
            cand --script 'Scaffold an executable stub script at this path (never overwrites)'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;sensor;help'= {
            cand new 'Add a validated `[[sensors]]` entry to do-harness.toml'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;sensor;help;new'= {
        }
        &'do-harness;sensor;help;help'= {
        }
        &'do-harness;learn'= {
            cand --days 'Window in days the fires are counted over'
            cand --min-fires 'Fires a sensor needs to appear in the draft'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --draft 'Draft the steering actions without applying anything (required: `learn` writes nothing)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;overlap'= {
            cand --threshold 'Cosine similarity at or above which a pair prints as WARN'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;maintenance'= {
            cand --prune-beats 'Delete beats older than this many days (keeps the most recent per task)'
            cand --keep-per-task 'Minimum most-recent beats kept per task when pruning'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;cleanup'= {
            cand --scan-root '`--orphans` only: extra directory to scan for orphaned checkouts (repeatable)'
            cand --rescue '`--orphans` only: directory that receives each removed checkout''s rescue pack'
            cand --base '`--worktrees` only: comparison ref for the landed-work evidence (default `origin/main`)'
            cand --keep 'Build cleanup only: retain the N most recently used eligible build trees'
            cand --worktree 'Build cleanup only: restrict to this worktree (repeatable); default: every linked worktree'
            cand --target-dir 'Build cleanup only: a redirected build tree to consider alongside `<worktree>/target`'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --worktrees 'Checkout pass: reclaim provably-landed worktree checkouts instead of build output (dry run by default; `--apply` acts on landed work)'
            cand --orphans 'Checkout pass: reclaim checkout directories of this repository that the worktree registry no longer lists (dry run by default; `--apply` acts)'
            cand --apply 'Checkout passes only: act on the reported verdicts'
            cand --unmerged-checkouts 'Checkout passes only: also drop the checkouts of clean, local-only branches, keeping every branch ref'
            cand --include-shared 'Build cleanup only: permit a build tree outside the worktree it belongs to'
            cand --optimistic 'Build cleanup only: clean even when the merge proof is unavailable (documented risk)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;release'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand status 'Report the version, the newest reachable release tag, the commits since it, and the bump the policy table derives'
            cand next 'The same derivation as `status`, as `--format text` (the default) or `--format json` for a caller that parses instead of reads'
            cand eligible 'Report whether a derived bump clears the batch threshold: the gate the release workflow consumes before it opens a proposal'
            cand prepare 'Apply a version to every file the `[release]` table declares: the workspace version, dependency pins, package manifests, install pins, and the declared lockfile and generated-artifact steps'
            cand self-test 'Hermetic can-fail proofs for the derivation, the batch gate, the version guard, and the sweep: run it in any repository to prove the policy this binary ships still answers that history. Nothing touches the network or the checkout'
            cand notes 'Compose, validate, and seed the `GitHub` Release body'
            cand journal 'Record and validate the publication journal: one bounded record per stage, scoped to the repository, tag, release commit, run, and attempt'
            cand recovery 'Reconcile a journal against the remote state a caller observed, read-only. It names the first unverified stage and never authorizes a publication'
            cand scaffold 'Generate this repository''s release workflow from its own characteristics: the version source, the build targets, and the publish destinations'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;release;status'= {
            cand --ref 'Revision to derive from'
            cand --published 'Tags that have a published release, comma-separated. A basis tag missing from this list derives `bump=pending-release` and proposes no new version. Absent means "not told", which leaves the derivation as it was'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;release;next'= {
            cand --ref 'Revision to derive from'
            cand --format 'Output format'
            cand --published 'Tags that have a published release, comma-separated'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;release;eligible'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --force 'Bypass the batch threshold'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;release;prepare'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --no-lock 'Skip the declared lockfile step'
            cand --no-man 'Skip the declared generated-artifact step'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;release;self-test'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;release;notes'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand compose 'Compose the release body: a curated header, the Consumer Impact Matrix, the artifact-version table, and the conventional-commit regrouped changelog. Hermetic: every input is a file'
            cand check 'Fail unless the release body carries the sections a reader needs'
            cand seed 'Write the curated-header stub for one release, byte-identical to the template: the repository''s `.github/release-notes-template.md` when it exists, otherwise the copy embedded in the binary. An existing file is never overwritten'
            cand self-test 'Hermetic can-fail proofs: composition, regrouping, and every refusal'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;release;notes;compose'= {
            cand --tag 'Release tag (e.g. `v1.2.3`)'
            cand --generated '`GitHub`''s generated release notes for the range'
            cand --out 'Composed output file'
            cand --curated 'Curated header (default: `docs/releases/<tag>.md`, then `.github/release-notes-template.md`, then the embedded template)'
            cand --impact 'Consumer Impact Matrix section, heading included'
            cand --artifacts 'Artifact-version rows as a JSON array of `{ "name": ..., "version": ... }`'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;release;notes;check'= {
            cand --tag 'Release tag (e.g. `v1.2.3`)'
            cand --file 'Composed release notes to validate'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;release;notes;seed'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;release;notes;self-test'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;release;notes;help'= {
            cand compose 'Compose the release body: a curated header, the Consumer Impact Matrix, the artifact-version table, and the conventional-commit regrouped changelog. Hermetic: every input is a file'
            cand check 'Fail unless the release body carries the sections a reader needs'
            cand seed 'Write the curated-header stub for one release, byte-identical to the template: the repository''s `.github/release-notes-template.md` when it exists, otherwise the copy embedded in the binary. An existing file is never overwritten'
            cand self-test 'Hermetic can-fail proofs: composition, regrouping, and every refusal'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;release;notes;help;compose'= {
        }
        &'do-harness;release;notes;help;check'= {
        }
        &'do-harness;release;notes;help;seed'= {
        }
        &'do-harness;release;notes;help;self-test'= {
        }
        &'do-harness;release;notes;help;help'= {
        }
        &'do-harness;release;journal'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand record 'Record one stage, creating the journal when the file does not exist yet. A later record for the same stage replaces the earlier one and never downgrades a verified stage; a failure reason is redacted before it is written'
            cand check 'Validate a journal against the contract and print its summary'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;release;journal;record'= {
            cand --file 'Journal file to create or update'
            cand --stage 'The stage this record describes'
            cand --status 'What the run observed about the stage'
            cand --repository '`owner/repo` the release belongs to. Required when the journal is new; a different value than the existing journal carries is refused'
            cand --tag 'Release tag. Required when the journal is new'
            cand --sha 'Resolved release commit. Required when the journal is new'
            cand --run 'Workflow run that recorded the journal'
            cand --attempt 'Attempt number within that run (default: 1 for a new journal, the recorded attempt for an existing one)'
            cand --mode 'How the run was triggered. Required when the journal is new: a dry run is a mode, never a footnote'
            cand --expected 'An identity the stage is expected to produce, as `KEY=VALUE`. Repeatable, bounded to 12 per stage'
            cand --digest 'A digest the stage produced, as `ARTIFACT=SHA256`. Repeatable, bounded to 12 per stage'
            cand --evidence 'What the stage observed, as `KEY=VALUE`. Repeatable'
            cand --reason 'Why the stage failed or was skipped; secrets are redacted'
            cand --started-at 'When the stage started, RFC 3339 UTC'
            cand --finished-at 'When the stage ended, RFC 3339 UTC'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;release;journal;check'= {
            cand --file 'Journal file to validate'
            cand --format 'Output format: `json` prints the whole journal'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;release;journal;help'= {
            cand record 'Record one stage, creating the journal when the file does not exist yet. A later record for the same stage replaces the earlier one and never downgrades a verified stage; a failure reason is redacted before it is written'
            cand check 'Validate a journal against the contract and print its summary'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;release;journal;help;record'= {
        }
        &'do-harness;release;journal;help;check'= {
        }
        &'do-harness;release;journal;help;help'= {
        }
        &'do-harness;release;recovery'= {
            cand --journal 'The journal the run recorded. A path that does not exist means "no journal data", which reads as unknown rather than as proof'
            cand --observed 'The authoritative remote state, as one JSON observation'
            cand --max-attempts 'Attempt bound a retry proposal may not exceed'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;release;scaffold'= {
            cand --format 'Output format'
            cand --version-source 'The `[release]` kind that holds the version, when detection finds more than one source'
            cand --target 'A build target, repeated to replace the recommended set'
            cand --publish 'A publish destination (`github-release`, `crates-io`, `npm`, `pypi`), repeated to replace the detected set'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --force 'Overwrite a file whose content differs from the generated one. Without it an existing file is reported and left alone'
            cand --self-test 'Hermetic can-fail proofs for detection, rendering, and the write rules. Nothing touches the network or the checkout'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;release;help'= {
            cand status 'Report the version, the newest reachable release tag, the commits since it, and the bump the policy table derives'
            cand next 'The same derivation as `status`, as `--format text` (the default) or `--format json` for a caller that parses instead of reads'
            cand eligible 'Report whether a derived bump clears the batch threshold: the gate the release workflow consumes before it opens a proposal'
            cand prepare 'Apply a version to every file the `[release]` table declares: the workspace version, dependency pins, package manifests, install pins, and the declared lockfile and generated-artifact steps'
            cand self-test 'Hermetic can-fail proofs for the derivation, the batch gate, the version guard, and the sweep: run it in any repository to prove the policy this binary ships still answers that history. Nothing touches the network or the checkout'
            cand notes 'Compose, validate, and seed the `GitHub` Release body'
            cand journal 'Record and validate the publication journal: one bounded record per stage, scoped to the repository, tag, release commit, run, and attempt'
            cand recovery 'Reconcile a journal against the remote state a caller observed, read-only. It names the first unverified stage and never authorizes a publication'
            cand scaffold 'Generate this repository''s release workflow from its own characteristics: the version source, the build targets, and the publish destinations'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;release;help;status'= {
        }
        &'do-harness;release;help;next'= {
        }
        &'do-harness;release;help;eligible'= {
        }
        &'do-harness;release;help;prepare'= {
        }
        &'do-harness;release;help;self-test'= {
        }
        &'do-harness;release;help;notes'= {
            cand compose 'Compose the release body: a curated header, the Consumer Impact Matrix, the artifact-version table, and the conventional-commit regrouped changelog. Hermetic: every input is a file'
            cand check 'Fail unless the release body carries the sections a reader needs'
            cand seed 'Write the curated-header stub for one release, byte-identical to the template: the repository''s `.github/release-notes-template.md` when it exists, otherwise the copy embedded in the binary. An existing file is never overwritten'
            cand self-test 'Hermetic can-fail proofs: composition, regrouping, and every refusal'
        }
        &'do-harness;release;help;notes;compose'= {
        }
        &'do-harness;release;help;notes;check'= {
        }
        &'do-harness;release;help;notes;seed'= {
        }
        &'do-harness;release;help;notes;self-test'= {
        }
        &'do-harness;release;help;journal'= {
            cand record 'Record one stage, creating the journal when the file does not exist yet. A later record for the same stage replaces the earlier one and never downgrades a verified stage; a failure reason is redacted before it is written'
            cand check 'Validate a journal against the contract and print its summary'
        }
        &'do-harness;release;help;journal;record'= {
        }
        &'do-harness;release;help;journal;check'= {
        }
        &'do-harness;release;help;recovery'= {
        }
        &'do-harness;release;help;scaffold'= {
        }
        &'do-harness;release;help;help'= {
        }
        &'do-harness;docs'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand sync 'Compare the generated documentation blocks with the CLI definitions; `--write` rewrites the fixable ones in place'
            cand init 'Create the documentation contract an adopting repository does not have: `docs/cli.md` with a marker pair per generated block, the README `cli-commands` region, the rendered `tests/fixtures/cli-contract.json`, and a starter `docs/contracts.toml`. Existing files are never rewritten'
            cand links 'Check that every maintained document''s local links and anchors resolve'
            cand examples 'Verify every documented example against its fixture contract'
            cand pins 'Check that every documented install pin matches the workspace version'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;docs;sync'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --check 'Compare and report; the default, and the sensor''s mode'
            cand --write 'Rewrite the out-of-date blocks in place, then re-verify. Refused while `CI` is set; never inserts or deletes a marker pair'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;docs;init'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;docs;links'= {
            cand --contracts 'Policy file (default: `docs/contracts.toml`)'
            cand --mode 'Discovery mode: `local` also reads non-ignored untracked files, `ci` reads the index only'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;docs;examples'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;docs;pins'= {
            cand --contracts 'Policy file (default: `docs/contracts.toml`)'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;docs;help'= {
            cand sync 'Compare the generated documentation blocks with the CLI definitions; `--write` rewrites the fixable ones in place'
            cand init 'Create the documentation contract an adopting repository does not have: `docs/cli.md` with a marker pair per generated block, the README `cli-commands` region, the rendered `tests/fixtures/cli-contract.json`, and a starter `docs/contracts.toml`. Existing files are never rewritten'
            cand links 'Check that every maintained document''s local links and anchors resolve'
            cand examples 'Verify every documented example against its fixture contract'
            cand pins 'Check that every documented install pin matches the workspace version'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;docs;help;sync'= {
        }
        &'do-harness;docs;help;init'= {
        }
        &'do-harness;docs;help;links'= {
        }
        &'do-harness;docs;help;examples'= {
        }
        &'do-harness;docs;help;pins'= {
        }
        &'do-harness;docs;help;help'= {
        }
        &'do-harness;invariants'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand check 'Verify every decision header in `plans/invariants.json` — its required fields, its referenced scripts, and its invariant text'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;invariants;check'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;invariants;help'= {
            cand check 'Verify every decision header in `plans/invariants.json` — its required fields, its referenced scripts, and its invariant text'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;invariants;help;check'= {
        }
        &'do-harness;invariants;help;help'= {
        }
        &'do-harness;compliance'= {
            cand --framework 'Filter framework (owasp, nist, eu, soc; hyphenated ids accepted)'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;audit-chain'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;dora'= {
            cand --days 'Rolling window in days (overrides the pinned policy for this run)'
            cand --format 'Output format'
            cand --source 'Where the numbers come from'
            cand --now 'Measurement clock as Unix seconds (default: system clock)'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --record 'Persist the snapshot into the state database'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;ci-explain'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;ci'= {
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;completions'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;man'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;feedback'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand draft 'Generate a local feedback draft from recurring or severe failure evidence'
            cand submit 'Explicitly submit a feedback draft'
            cand auto 'Fully automated end-to-end feedback generation, deduplication, and submission'
            cand report 'File a defect report against the tool''s own repository'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;feedback;draft'= {
            cand --repo 'Target repository (`OWNER/REPO`)'
            cand --days 'Historical search window in days (default: 30)'
            cand --min-fires 'Minimum independent attributable fires required (default: 3)'
            cand --out 'Write draft to specific file path'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;feedback;submit'= {
            cand --draft 'Path to the prepared draft JSON file'
            cand --repo 'Target repository override'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --yes 'Skip interactive confirmation (unattended mode)'
            cand --dry-run 'Perform search and preview without creating an issue'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;feedback;auto'= {
            cand --repo 'Target repository (`OWNER/REPO`)'
            cand --days 'Historical search window in days (default: 30)'
            cand --min-fires 'Minimum independent attributable fires required (default: 3)'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --dry-run 'Perform candidate generation and deduplication search without publishing'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;feedback;report'= {
            cand --repo 'Target repository override (default: the tool''s own repository)'
            cand --error 'Failure message to report'
            cand --log 'Log file whose tail is attached to the report'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --warning 'Classify the report as a warning rather than an error'
            cand --yes 'Skip interactive confirmation (unattended mode)'
            cand --dry-run 'Perform search and preview without creating an issue'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;feedback;help'= {
            cand draft 'Generate a local feedback draft from recurring or severe failure evidence'
            cand submit 'Explicitly submit a feedback draft'
            cand auto 'Fully automated end-to-end feedback generation, deduplication, and submission'
            cand report 'File a defect report against the tool''s own repository'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;feedback;help;draft'= {
        }
        &'do-harness;feedback;help;submit'= {
        }
        &'do-harness;feedback;help;auto'= {
        }
        &'do-harness;feedback;help;report'= {
        }
        &'do-harness;feedback;help;help'= {
        }
        &'do-harness;job'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
            cand run 'Run an explicitly authorized unattended job from a spec'
            cand status 'Report durable job receipts without running anything'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;job;run'= {
            cand --spec 'Job spec (TOML) naming the task, revision, executor, and limits'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand --resume 'Continue an interrupted job with its remaining budget'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;job;status'= {
            cand --id 'Job id (default: every recorded job)'
            cand --format 'Output format'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;job;help'= {
            cand run 'Run an explicitly authorized unattended job from a spec'
            cand status 'Report durable job receipts without running anything'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;job;help;run'= {
        }
        &'do-harness;job;help;status'= {
        }
        &'do-harness;job;help;help'= {
        }
        &'do-harness;design-review'= {
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
            cand run 'Assemble a frozen packet from a design document, launch one fresh reviewer process, and record the sanitized outcome'
            cand dispose 'Disposition a recorded finding as confirmed, rejected, or unresolved'
            cand bridge 'Act as a host file-handoff reviewer bridge: packet on stdin, findings on stdout. Exit 9 with `capability unavailable` on stderr when no findings file appears within the wait'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;design-review;run'= {
            cand --design-doc 'Frozen design document (repository-relative path)'
            cand --revision 'Revision every packet path is pinned to'
            cand --record-out 'Write the sanitized record here (canonical JSON)'
            cand --review-id 'Opaque review identifier (default: record-out file stem)'
            cand --packet-out 'Write the assembled packet here (canonical JSON)'
            cand --objective 'The concrete design risk in one or two sentences'
            cand --intended-behavior 'Expected observable behavior'
            cand --constraint 'Explicit constraint (repeatable)'
            cand --proposed-contract 'The candidate contract (signatures, schemas, semantics)'
            cand --open-question 'Open question the author has genuinely not decided (repeatable)'
            cand --source-path 'Repository-relative source path (repeatable)'
            cand --test-path 'Repository-relative test path (repeatable)'
            cand --doc-path 'Repository-relative document path (repeatable)'
            cand --reviewer-command-json 'Reviewer process argv (JSON string array) that receives the packet on stdin. Explicit opt-in: without it nothing launches and the record says `not_run`'
            cand --parent-marker 'Parent-only isolation marker probed in the captured reviewer output; a leaked marker fails the review'
            cand --limit-timeout 'Reviewer deadline in seconds (default 300)'
            cand --limit-findings 'Material-findings cap (default 5)'
            cand --limit-output 'Reviewer output cap in bytes (default 65536)'
            cand --meta 'Host/client/model provenance recorded with the record (JSON object)'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;design-review;dispose'= {
            cand --record 'Record file to update'
            cand --finding-id 'Finding id to disposition'
            cand --status 'Disposition verdict'
            cand --note 'Evidence-backed note recorded with the disposition'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;design-review;bridge'= {
            cand --handoff-dir 'Handoff directory for `packet.json` and `findings.json`'
            cand --max-wait-s 'Seconds to wait for the findings file before reporting the capability unavailable'
            cand --root 'Workspace root override (default: walk up from cwd)'
            cand --config 'Explicit path to do-harness.toml'
            cand --output 'Default evidence artifact path for verify (overrides the --set default; an explicit --evidence still wins)'
            cand -q 'Suppress PASS/WARN verdict lines and the success footer'
            cand --quiet 'Suppress PASS/WARN verdict lines and the success footer'
            cand --dry-run 'Dry run without side effects'
            cand -h 'Print help'
            cand --help 'Print help'
            cand -V 'Print version'
            cand --version 'Print version'
        }
        &'do-harness;design-review;help'= {
            cand run 'Assemble a frozen packet from a design document, launch one fresh reviewer process, and record the sanitized outcome'
            cand dispose 'Disposition a recorded finding as confirmed, rejected, or unresolved'
            cand bridge 'Act as a host file-handoff reviewer bridge: packet on stdin, findings on stdout. Exit 9 with `capability unavailable` on stderr when no findings file appears within the wait'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;design-review;help;run'= {
        }
        &'do-harness;design-review;help;dispose'= {
        }
        &'do-harness;design-review;help;bridge'= {
        }
        &'do-harness;design-review;help;help'= {
        }
        &'do-harness;help'= {
            cand version 'Print CLI version information'
            cand verify 'Run computational sensors'
            cand migrate 'Migrate do-harness.toml to the current configuration schema'
            cand list 'List sensor names'
            cand revalidate 'Report which scenarios, sensors, and checks an observed change invalidates, without running anything'
            cand explain 'Explain which sensors the current change selects, without running them'
            cand lint 'Lint the feedforward guides (AGENTS.md and skills) against the sensors'
            cand status 'Report verification evidence freshness without running sensors'
            cand sync 'Refresh `origin/main` and reconcile the local `main` branch'
            cand pr 'Deterministic PR analysis (read-only; works in any git repository)'
            cand skills 'Inspect and select skills by progressive disclosure'
            cand init-db 'Apply pending database migrations'
            cand seed 'Seed invariants from plans/invariants.json'
            cand init 'Scaffold a harness workspace in a target directory'
            cand setup 'Configure optional web pack dependencies and environment after `init`'
            cand task 'Inspect and export task state'
            cand trace 'Record and list interaction traces'
            cand distill 'Extract a heuristic from a resolved trace into a skill. Review output against the anti-AI-slop checklist (.agents/skills/skill-creator/references/anti_ai_slop.md)'
            cand errors 'Inspect and clear fail-fast error signatures'
            cand loc 'Report line-of-code state for the 500-LOC invariant'
            cand split 'Extract a large top-level item into a sibling module'
            cand helpers 'Run the shipped helper sensors natively (commitlint/deps/audit/magic-numbers)'
            cand eval 'Validate skill structure and benchmark skill evals'
            cand hook 'Manage git hooks that run `do-harness verify`'
            cand doctor 'Run diagnostic checks on binary resolution and git hook health'
            cand metrics 'Report harness trends: sensor stats, strikes, eval pass-rate history'
            cand report 'Export recorded sensor executions (durations, exit codes, failures)'
            cand timeline 'Render an offline timeline of saved verification attempts (issue #647)'
            cand sensor 'Scaffold and validate a new sensor entry'
            cand learn 'Draft skill/guide updates from sensors that keep firing (never applies them)'
            cand overlap 'Rank skill pairs by guidance overlap (Tier-2 distinctiveness advisory)'
            cand maintenance 'Prune old beats and compact the state database'
            cand cleanup 'Reclaim build output, checkout worktrees, or orphaned checkouts'
            cand release 'Release tooling: derive the next version, compose, validate, and seed the `GitHub` Release body, and record or reconcile the publication journal'
            cand docs 'Verify the CLI-generated documentation blocks; `--write` rewrites them'
            cand invariants 'Guard the architecture decision record (`plans/invariants.json`)'
            cand compliance 'Print compliance mapping to OWASP Agentic Top 10, NIST AI RMF, and EU AI Act'
            cand audit-chain 'Recompute workflow event hash chain and report first divergence'
            cand dora 'Derive DORA deployment metrics from git history (deterministic, read-only)'
            cand ci-explain 'Explain a CI run''s failures and cancellations with local repro commands'
            cand completions 'Generate shell completions'
            cand man 'Generate man page documentation'
            cand feedback 'Manage impact-gated feedback and issue proposals'
            cand job 'Run and inspect explicitly invoked unattended jobs'
            cand design-review 'Run an opt-in fresh-context design review (works in any git repository)'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'do-harness;help;version'= {
        }
        &'do-harness;help;verify'= {
        }
        &'do-harness;help;migrate'= {
        }
        &'do-harness;help;list'= {
        }
        &'do-harness;help;revalidate'= {
        }
        &'do-harness;help;explain'= {
        }
        &'do-harness;help;lint'= {
        }
        &'do-harness;help;status'= {
        }
        &'do-harness;help;sync'= {
        }
        &'do-harness;help;pr'= {
            cand no-effect 'Report the prospective merge impact of a PR or revision range'
            cand review 'Emit the semantic residual: changed units evidence could not prove'
            cand ready 'Check whether a pull request is ready to merge: merge state, CI checks, and review conversations'
            cand approve-runs 'Approve the held workflow runs of a release pull request; anything outside the release policy (branch, workflow, actor) is listed and left for human review'
            cand checks 'Classify a pull request''s CI checks and commit statuses; fail closed on unknown'
            cand waivers 'Classify patch-coverage residue: waivable classes and lines needing tests'
            cand disposition 'Record a structured disposition for a review, thread, comment, or finding'
            cand findings 'Collect and classify findings (annotations, code scanning, artifacts) and track issues'
            cand sweep 'Orchestrate a deterministic, sequential PR sweep (read-only by default)'
            cand explain 'Explain one operation''s effective repository rule, read-only and without any `gh` call: `merge` currently resolves `author_policy` only'
            cand update-base 'Update a pull request''s branch to the latest base without overwriting author work (default is read-only; `--execute` acts only on an authorized own/known-bot head)'
        }
        &'do-harness;help;pr;no-effect'= {
        }
        &'do-harness;help;pr;review'= {
        }
        &'do-harness;help;pr;ready'= {
        }
        &'do-harness;help;pr;approve-runs'= {
        }
        &'do-harness;help;pr;checks'= {
        }
        &'do-harness;help;pr;waivers'= {
        }
        &'do-harness;help;pr;disposition'= {
        }
        &'do-harness;help;pr;findings'= {
        }
        &'do-harness;help;pr;sweep'= {
        }
        &'do-harness;help;pr;explain'= {
        }
        &'do-harness;help;pr;update-base'= {
        }
        &'do-harness;help;skills'= {
            cand suggest 'Rank skills by relevance to a query using metadata only'
            cand drift 'Check manifest-managed shared skills against their pinned digests'
            cand docs 'Check that `docs/skills.md` documents exactly the skills in the tree and that relative links in skill entry points resolve; `--fix` rebuilds the catalog table'
            cand refresh-validator 'Replace only the installed skill-creator structure validator'
        }
        &'do-harness;help;skills;suggest'= {
        }
        &'do-harness;help;skills;drift'= {
        }
        &'do-harness;help;skills;docs'= {
        }
        &'do-harness;help;skills;refresh-validator'= {
        }
        &'do-harness;help;init-db'= {
        }
        &'do-harness;help;seed'= {
        }
        &'do-harness;help;init'= {
        }
        &'do-harness;help;setup'= {
            cand web 'Bootstrap the web audit pack: check the playwright/@axe-core/playwright/ lighthouse peer dependencies, install what is missing, and patch `do-harness.toml` with the `WEB_AUDIT_*` environment block'
        }
        &'do-harness;help;setup;web'= {
        }
        &'do-harness;help;task'= {
            cand ready 'Print the deterministic readiness projection (read-only, #753)'
            cand claim 'Atomically claim a task for one worker (cooperative, opt-in)'
            cand release 'Release the caller''s own claim with its fencing token'
            cand recover 'Explicitly recover an abandoned claim; the old token becomes stale'
            cand claims 'List claims, active first, in stable task order'
            cand dep 'Manage dependency edges between tasks'
            cand barrier 'Record an integration barrier receipt after combined predecessor work was verified in the integration checkout'
            cand export 'Write the task list to plans/tasks.json or specified output'
            cand import 'Validate plans/tasks.json against the state database'
            cand list 'Print tasks from the state database'
            cand show 'Show details for a specific task'
            cand context 'Assemble a bounded, read-only resume context for a task'
            cand add 'Add a task in `pending` state'
            cand advance 'Advance the task''s subtask pointer'
            cand done 'Mark a task done once its sensor-gated subtasks have passed'
            cand fail 'Mark a task failed'
            cand remove 'Remove or cancel a task'
        }
        &'do-harness;help;task;ready'= {
        }
        &'do-harness;help;task;claim'= {
        }
        &'do-harness;help;task;release'= {
        }
        &'do-harness;help;task;recover'= {
        }
        &'do-harness;help;task;claims'= {
        }
        &'do-harness;help;task;dep'= {
            cand add 'Declare that a task must not start before another task is done'
            cand remove 'Remove a dependency edge'
            cand list 'List every dependency edge in stable order'
        }
        &'do-harness;help;task;dep;add'= {
        }
        &'do-harness;help;task;dep;remove'= {
        }
        &'do-harness;help;task;dep;list'= {
        }
        &'do-harness;help;task;barrier'= {
        }
        &'do-harness;help;task;export'= {
        }
        &'do-harness;help;task;import'= {
        }
        &'do-harness;help;task;list'= {
        }
        &'do-harness;help;task;show'= {
        }
        &'do-harness;help;task;context'= {
        }
        &'do-harness;help;task;add'= {
        }
        &'do-harness;help;task;advance'= {
        }
        &'do-harness;help;task;done'= {
        }
        &'do-harness;help;task;fail'= {
        }
        &'do-harness;help;task;remove'= {
        }
        &'do-harness;help;trace'= {
            cand add 'Record a trace of an executed command and its resolution'
            cand list 'Print traces for a session'
            cand find 'Find recorded traces by a literal fragment of a command, error, or resolution'
            cand sessions 'List distinct trace session identifiers'
        }
        &'do-harness;help;trace;add'= {
        }
        &'do-harness;help;trace;list'= {
        }
        &'do-harness;help;trace;find'= {
        }
        &'do-harness;help;trace;sessions'= {
        }
        &'do-harness;help;distill'= {
        }
        &'do-harness;help;errors'= {
            cand list 'List fail-fast error signatures (prefixed with `sensor:`)'
            cand clear 'Clear fail-fast error signatures (`--sensor sensor:<name>`)'
        }
        &'do-harness;help;errors;list'= {
        }
        &'do-harness;help;errors;clear'= {
        }
        &'do-harness;help;loc'= {
        }
        &'do-harness;help;split'= {
        }
        &'do-harness;help;helpers'= {
            cand commitlint 'Enforce conventional commits with lowercase subjects (commitlint sensor)'
            cand deps 'Dependency-direction and cargo-deny gate (deps sensor)'
            cand ci-workflow-costs 'Machine-readable CI workflow cost report and baseline validity check (ci-workflow-costs sensor)'
            cand audit '`RustSec` advisory scan via cargo-audit (audit sensor)'
            cand privacy 'Non-placeholder email addresses in the shipped templates, skills, or `AGENTS.md` (privacy sensor)'
            cand promotions 'Coherence gate for recorded `*-promotion` decisions against the shipped guardian-proxy default features (check-promotions sensor)'
            cand untrusted-ingest 'Prove the attacker-controlled ingest skills hold no dynamic-execution sink (untrusted-ingest sensor)'
            cand repo-links 'No shipped surface may name this repository where the current one is meant (repo-links sensor)'
            cand magic-numbers 'Numeric literals that carry meaning must be named constants (magic-numbers sensor)'
        }
        &'do-harness;help;helpers;commitlint'= {
        }
        &'do-harness;help;helpers;deps'= {
        }
        &'do-harness;help;helpers;ci-workflow-costs'= {
        }
        &'do-harness;help;helpers;audit'= {
        }
        &'do-harness;help;helpers;privacy'= {
        }
        &'do-harness;help;helpers;promotions'= {
        }
        &'do-harness;help;helpers;untrusted-ingest'= {
        }
        &'do-harness;help;helpers;repo-links'= {
        }
        &'do-harness;help;helpers;magic-numbers'= {
        }
        &'do-harness;help;eval'= {
        }
        &'do-harness;help;hook'= {
            cand install 'Write pre-commit and pre-push hooks into `.git/hooks/`'
            cand uninstall 'Remove managed hooks, leaving foreign hook files untouched'
            cand status 'Show whether the managed hooks and release binary are present'
            cand diff 'Show diff between installed hooks and current templates'
            cand guard 'Refuse a commit on a protected branch (run by the pre-commit hook)'
        }
        &'do-harness;help;hook;install'= {
        }
        &'do-harness;help;hook;uninstall'= {
        }
        &'do-harness;help;hook;status'= {
        }
        &'do-harness;help;hook;diff'= {
        }
        &'do-harness;help;hook;guard'= {
        }
        &'do-harness;help;doctor'= {
            cand pr-policy 'Check repository PR merge policy against configured expectations'
        }
        &'do-harness;help;doctor;pr-policy'= {
        }
        &'do-harness;help;metrics'= {
            cand pr 'PR-loop measures: time-to-green, pushes per green, waivers, comments, cancelled runs, reruns'
            cand tokens 'Agent token usage: read one agent CLI''s session counters read-only, print the report, and record a metrics event'
        }
        &'do-harness;help;metrics;pr'= {
        }
        &'do-harness;help;metrics;tokens'= {
        }
        &'do-harness;help;report'= {
        }
        &'do-harness;help;timeline'= {
        }
        &'do-harness;help;sensor'= {
            cand new 'Add a validated `[[sensors]]` entry to do-harness.toml'
        }
        &'do-harness;help;sensor;new'= {
        }
        &'do-harness;help;learn'= {
        }
        &'do-harness;help;overlap'= {
        }
        &'do-harness;help;maintenance'= {
        }
        &'do-harness;help;cleanup'= {
        }
        &'do-harness;help;release'= {
            cand status 'Report the version, the newest reachable release tag, the commits since it, and the bump the policy table derives'
            cand next 'The same derivation as `status`, as `--format text` (the default) or `--format json` for a caller that parses instead of reads'
            cand eligible 'Report whether a derived bump clears the batch threshold: the gate the release workflow consumes before it opens a proposal'
            cand prepare 'Apply a version to every file the `[release]` table declares: the workspace version, dependency pins, package manifests, install pins, and the declared lockfile and generated-artifact steps'
            cand self-test 'Hermetic can-fail proofs for the derivation, the batch gate, the version guard, and the sweep: run it in any repository to prove the policy this binary ships still answers that history. Nothing touches the network or the checkout'
            cand notes 'Compose, validate, and seed the `GitHub` Release body'
            cand journal 'Record and validate the publication journal: one bounded record per stage, scoped to the repository, tag, release commit, run, and attempt'
            cand recovery 'Reconcile a journal against the remote state a caller observed, read-only. It names the first unverified stage and never authorizes a publication'
            cand scaffold 'Generate this repository''s release workflow from its own characteristics: the version source, the build targets, and the publish destinations'
        }
        &'do-harness;help;release;status'= {
        }
        &'do-harness;help;release;next'= {
        }
        &'do-harness;help;release;eligible'= {
        }
        &'do-harness;help;release;prepare'= {
        }
        &'do-harness;help;release;self-test'= {
        }
        &'do-harness;help;release;notes'= {
            cand compose 'Compose the release body: a curated header, the Consumer Impact Matrix, the artifact-version table, and the conventional-commit regrouped changelog. Hermetic: every input is a file'
            cand check 'Fail unless the release body carries the sections a reader needs'
            cand seed 'Write the curated-header stub for one release, byte-identical to the template: the repository''s `.github/release-notes-template.md` when it exists, otherwise the copy embedded in the binary. An existing file is never overwritten'
            cand self-test 'Hermetic can-fail proofs: composition, regrouping, and every refusal'
        }
        &'do-harness;help;release;notes;compose'= {
        }
        &'do-harness;help;release;notes;check'= {
        }
        &'do-harness;help;release;notes;seed'= {
        }
        &'do-harness;help;release;notes;self-test'= {
        }
        &'do-harness;help;release;journal'= {
            cand record 'Record one stage, creating the journal when the file does not exist yet. A later record for the same stage replaces the earlier one and never downgrades a verified stage; a failure reason is redacted before it is written'
            cand check 'Validate a journal against the contract and print its summary'
        }
        &'do-harness;help;release;journal;record'= {
        }
        &'do-harness;help;release;journal;check'= {
        }
        &'do-harness;help;release;recovery'= {
        }
        &'do-harness;help;release;scaffold'= {
        }
        &'do-harness;help;docs'= {
            cand sync 'Compare the generated documentation blocks with the CLI definitions; `--write` rewrites the fixable ones in place'
            cand init 'Create the documentation contract an adopting repository does not have: `docs/cli.md` with a marker pair per generated block, the README `cli-commands` region, the rendered `tests/fixtures/cli-contract.json`, and a starter `docs/contracts.toml`. Existing files are never rewritten'
            cand links 'Check that every maintained document''s local links and anchors resolve'
            cand examples 'Verify every documented example against its fixture contract'
            cand pins 'Check that every documented install pin matches the workspace version'
        }
        &'do-harness;help;docs;sync'= {
        }
        &'do-harness;help;docs;init'= {
        }
        &'do-harness;help;docs;links'= {
        }
        &'do-harness;help;docs;examples'= {
        }
        &'do-harness;help;docs;pins'= {
        }
        &'do-harness;help;invariants'= {
            cand check 'Verify every decision header in `plans/invariants.json` — its required fields, its referenced scripts, and its invariant text'
        }
        &'do-harness;help;invariants;check'= {
        }
        &'do-harness;help;compliance'= {
        }
        &'do-harness;help;audit-chain'= {
        }
        &'do-harness;help;dora'= {
        }
        &'do-harness;help;ci-explain'= {
        }
        &'do-harness;help;completions'= {
        }
        &'do-harness;help;man'= {
        }
        &'do-harness;help;feedback'= {
            cand draft 'Generate a local feedback draft from recurring or severe failure evidence'
            cand submit 'Explicitly submit a feedback draft'
            cand auto 'Fully automated end-to-end feedback generation, deduplication, and submission'
            cand report 'File a defect report against the tool''s own repository'
        }
        &'do-harness;help;feedback;draft'= {
        }
        &'do-harness;help;feedback;submit'= {
        }
        &'do-harness;help;feedback;auto'= {
        }
        &'do-harness;help;feedback;report'= {
        }
        &'do-harness;help;job'= {
            cand run 'Run an explicitly authorized unattended job from a spec'
            cand status 'Report durable job receipts without running anything'
        }
        &'do-harness;help;job;run'= {
        }
        &'do-harness;help;job;status'= {
        }
        &'do-harness;help;design-review'= {
            cand run 'Assemble a frozen packet from a design document, launch one fresh reviewer process, and record the sanitized outcome'
            cand dispose 'Disposition a recorded finding as confirmed, rejected, or unresolved'
            cand bridge 'Act as a host file-handoff reviewer bridge: packet on stdin, findings on stdout. Exit 9 with `capability unavailable` on stderr when no findings file appears within the wait'
        }
        &'do-harness;help;design-review;run'= {
        }
        &'do-harness;help;design-review;dispose'= {
        }
        &'do-harness;help;design-review;bridge'= {
        }
        &'do-harness;help;help'= {
        }
    ]
    $completions[$command]
}
